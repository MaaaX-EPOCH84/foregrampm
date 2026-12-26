// ForegramPM — rasterisation of a scene to greyscale and of a picture to colour, then PNG.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything is a polygon: a filled rectangle, the ring of a border, the
//! quadrilateral of each segment of a stroke, the octagons of its joints, the
//! dashes of a label, the triangle of an arrowhead. A polygon is filled by the
//! non-zero winding rule, with anti-aliasing: each pixel row is swept in
//! [`SUB`] sub-scanlines, and on each one the horizontal coverage is exact, to
//! the [`UNIT`]th of a pixel. Integers only, fixed rounding: the same scene
//! gives the same pixels everywhere. An emoji in colour is drawn apart, on a
//! tile of its own: see `tile.rs`.

use std::collections::BTreeMap;

use foregram_graph::{CURVE_STEPS, Diagnostic, Message, Point, Pos, Rect, polyline};

use crate::cff::{self, Dot, Step};
use crate::font::{Contour, EM, Font, Outline, Weight};
use crate::picture::{Color, Paint, Picture};
use crate::scene::{Class, Scene, Shape, Style, Text, div_round, isqrt};
use crate::tile::{self, Place, WHOLE, Window};
use crate::{PIXELS_MAX, SCALE_MAX};

/// Sub-scanlines per pixel row.
pub(crate) const SUB: i64 = 16;
/// Units per pixel in image coordinates.
pub(crate) const UNIT: i64 = 256;

/// Rasterises the scene and encodes it as PNG, in greyscale, at `scale`
/// image pixels per drawing pixel. The texts' fonts, `fonts`, are read and
/// their characters checked by the caller.
pub(crate) fn render(
    scene: &Scene,
    style: &Style,
    scale: i64,
    fonts: &BTreeMap<Weight, Font>,
) -> Result<Vec<u8>, Diagnostic> {
    let mut canvas = Canvas::new(scene.view, scale, [style.sheet])?;
    for item in &scene.items {
        canvas.paint(item.class, &item.shape, style, fonts);
    }
    encode(
        canvas.width,
        canvas.height,
        png::ColorType::Grayscale,
        &canvas.pixels,
    )
}

/// Rasterises the picture and encodes it as PNG, in colour, like
/// [`render`].
pub(crate) fn render_picture(
    picture: &Picture,
    scale: i64,
    fonts: &BTreeMap<Weight, Font>,
) -> Result<Vec<u8>, Diagnostic> {
    let mut canvas = Canvas::new(picture.view, scale, channels(picture.sheet))?;
    for layer in &picture.layers {
        for mark in &layer.marks {
            canvas.mark(&mark.shape, &layer.paint, fonts);
        }
    }
    encode(
        canvas.width,
        canvas.height,
        png::ColorType::Rgb,
        &canvas.pixels,
    )
}

/// The channels of a colour, in the order of the image.
fn channels(color: Color) -> [u8; 3] {
    [color.red, color.green, color.blue]
}

/// Hundredths of a pixel to image pixels, rounded to the nearest.
fn pixels(hundredths: i64, scale: i64) -> i64 {
    div_round(i128::from(hundredths) * i128::from(scale), 100)
}

/// The image under construction: `N` channels a pixel — one for the greys,
/// three for the colours —, one row after another.
struct Canvas<const N: usize> {
    width: i64,
    height: i64,
    scale: i64,
    /// The top-left corner of the window, in hundredths.
    origin: Point,
    pixels: Vec<u8>,
}

/// A polygon side oriented downwards, with its original direction.
struct Side {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    winding: i64,
}

impl<const N: usize> Canvas<N> {
    /// A canvas the size of a view at `scale` image pixels per drawing
    /// pixel, all of it the sheet; refuses a scale or a size out of bounds.
    fn new(view: Rect, scale: i64, sheet: [u8; N]) -> Result<Canvas<N>, Diagnostic> {
        if !(1..=SCALE_MAX).contains(&scale) {
            return Err(Diagnostic::new(
                Pos::NONE,
                Message::new("DRW001")
                    .text("scale", scale)
                    .text("max", SCALE_MAX),
            ));
        }
        let width = pixels(view.width, scale).max(1);
        let height = pixels(view.height, scale).max(1);
        if i128::from(width) * i128::from(height) > i128::from(PIXELS_MAX) {
            return Err(Diagnostic::new(
                Pos::NONE,
                Message::new("DRW002")
                    .text("width", width)
                    .text("height", height)
                    .text("max", PIXELS_MAX),
            ));
        }
        // fallback: the size is bounded by DRW002 above
        let count = usize::try_from(width * height).unwrap_or(0);
        Ok(Canvas {
            width,
            height,
            scale,
            origin: Point {
                x: view.x,
                y: view.y,
            },
            pixels: sheet.repeat(count),
        })
    }

    /// A drawing point in image coordinates, to the [`UNIT`]th of a pixel.
    fn device(&self, p: Point) -> (i64, i64) {
        let to = |v: i64, o: i64| {
            div_round(
                i128::from(v - o) * i128::from(self.scale) * i128::from(UNIT),
                100,
            )
        };
        (to(p.x, self.origin.x), to(p.y, self.origin.y))
    }
}

impl Canvas<1> {
    /// Draws an item of a scene in the look of its class.
    fn paint(
        &mut self,
        class: Class,
        shape: &Shape,
        style: &Style,
        fonts: &BTreeMap<Weight, Font>,
    ) {
        match (class, shape) {
            // The sheet is already the image background.
            (Class::Sheet, _) => {}
            (Class::Leaf, Shape::Rect(rect)) => {
                self.fill(&[corners(*rect)], [style.leaf_fill]);
                self.fill(&ring(*rect, style.thick), [style.ink]);
            }
            (Class::Container, Shape::Rect(rect)) => {
                self.fill(&ring(*rect, style.thin), [style.container_ink]);
            }
            (Class::Label, Shape::Rect(rect)) => {
                self.fill(&dashes(*rect, style), [style.ink]);
            }
            // A hollow square: the sheet background, then a thin border, so
            // that the port stands out from the node border and the link end.
            (Class::Port, Shape::Rect(rect)) => {
                self.fill(&[corners(*rect)], [style.sheet]);
                self.fill(&ring(*rect, style.thin), [style.ink]);
            }
            (Class::Edge, Shape::Route(route)) => {
                self.fill(&stroke(&polyline(route), style.thick), [style.ink]);
            }
            (Class::Arrow, Shape::Polygon(points)) => {
                self.fill(std::slice::from_ref(points), [style.ink])
            }
            (Class::Text, Shape::Text(text)) if text.drawn() => {
                // fallback: the fonts were read for the weights of the drawn texts
                if let Some(font) = fonts.get(&text.weight) {
                    self.fill(&glyphs(font, text), [style.ink]);
                    // The grey of a colour: its luma, by the weights of BT.601.
                    self.emoji(font, text, |[red, green, blue]| {
                        [(299 * red + 587 * green + 114 * blue) / 1000]
                    });
                }
            }
            // A class on a shape it does not take: nothing to draw.
            _ => {}
        }
    }
}

impl Canvas<3> {
    /// Draws a shape of a picture: the inside, then the line along the
    /// outline.
    fn mark(&mut self, shape: &Shape, paint: &Paint, fonts: &BTreeMap<Weight, Font>) {
        // The outline as a polyline, closed or not.
        let (outline, closed) = match shape {
            Shape::Rect(rect) => (corners(*rect), true),
            Shape::Polygon(points) => (points.clone(), true),
            Shape::Route(route) => (polyline(route), false),
            Shape::Text(text) => {
                // fallback: the fonts were read for the weights of the drawn texts
                if let (true, Some(font), Some(fill)) =
                    (text.drawn(), fonts.get(&text.weight), paint.fill)
                {
                    self.fill(&glyphs(font, text), channels(fill));
                    self.emoji(font, text, |color| color);
                }
                return;
            }
        };
        if let Some(fill) = paint.fill {
            self.fill(std::slice::from_ref(&outline), channels(fill));
        }
        if let Some(line) = paint.line() {
            let contours = if closed {
                closed_stroke(&outline, line.width)
            } else {
                stroke(&outline, line.width)
            };
            self.fill(&contours, channels(line.color));
        }
    }
}

impl<const N: usize> Canvas<N> {
    /// Fills the union of the contours, by the non-zero winding number. Each
    /// contour is first oriented the same way, except a hole, already
    /// oriented the opposite way by whoever built it.
    fn fill(&mut self, contours: &[Vec<Point>], ink: [u8; N]) {
        let device: Vec<Vec<(i64, i64)>> = contours
            .iter()
            .map(|contour| contour.iter().map(|p| self.device(*p)).collect())
            .collect();
        let pixels = &mut self.pixels;
        sweep(&device, self.width, self.height, |row, cover| {
            // fallback: the size is bounded by DRW002
            let Ok(row_start) = usize::try_from(row * self.width) else {
                return;
            };
            for (px, &c) in cover.iter().enumerate() {
                if c == 0 {
                    continue;
                }
                let alpha = div_round(i128::from(c) * 255, i128::from(UNIT * SUB)).min(255);
                let at = (row_start + px) * N;
                for (dst, ink) in pixels[at..at + N].iter_mut().zip(ink) {
                    let d = i64::from(*dst);
                    let v = d + div_round(i128::from(i64::from(ink) - d) * i128::from(alpha), 255);
                    // fallback: clamped to a byte just before
                    *dst = u8::try_from(v.clamp(0, 255)).unwrap_or(0);
                }
            }
        });
    }

    /// Lays the emoji in colour of a text over the image, each where the pen
    /// stands; `channels` brings a colour to those of the image.
    fn emoji(&mut self, font: &Font, text: &Text, channels: fn([i64; 3]) -> [i64; N]) {
        // fallback: the characters were checked with the fonts
        let pens = font.pens(&text.text).unwrap_or_default();
        for (pen, piece) in pens {
            let Outline::Layers(parts, units) = font.drawn(piece.glyph) else {
                continue;
            };
            // Hundredths of a pixel times the em, then times the scale.
            let (em, scale) = (i128::from(EM), i128::from(self.scale));
            let size = i128::from(text.size);
            let start = i128::from(text.origin.x - self.origin.x) * em + i128::from(pen) * size;
            let place = Place {
                x0: start * scale,
                y0: i128::from(text.origin.y - self.origin.y) * em * scale,
                unit: em / i128::from(units) * size * scale,
                den: 100 * em,
            };
            let window = Window::around(&parts, &place, self.width, self.height);
            let tile = tile::draw(&parts, &place, &window);
            for (pixel, at) in tile.into_iter().zip(0..) {
                let [red, green, blue, alpha] = pixel;
                if alpha == 0 {
                    continue;
                }
                let (x, y) = (at % window.width, at / window.width);
                let at = (window.top + y) * self.width + window.left + x;
                // fallback: the window is part of the image, bounded by DRW002
                let at = usize::try_from(at).unwrap_or(0) * N;
                let over = channels([red, green, blue]);
                for (dst, over) in self.pixels[at..at + N].iter_mut().zip(over) {
                    let under = i128::from(*dst) * i128::from(WHOLE - alpha);
                    let v = div_round(i128::from(over) * 255 + under, i128::from(WHOLE));
                    // fallback: clamped to a byte just before
                    *dst = u8::try_from(v.clamp(0, 255)).unwrap_or(0);
                }
            }
        }
    }
}

/// Sweeps the union of polygons, given in [`UNIT`]ths of a pixel, over an
/// image: calls `paint` with each row they touch and the coverage of its
/// pixels, from 0 to `UNIT · SUB`.
pub(crate) fn sweep(
    contours: &[Vec<(i64, i64)>],
    width: i64,
    height: i64,
    mut paint: impl FnMut(i64, &[i64]),
) {
    let mut sides: Vec<Side> = Vec::new();
    for device in contours {
        for (i, &(x0, y0)) in device.iter().enumerate() {
            let (x1, y1) = device[(i + 1) % device.len()];
            if y0 == y1 {
                continue;
            }
            sides.push(if y0 < y1 {
                Side {
                    x0,
                    y0,
                    x1,
                    y1,
                    winding: 1,
                }
            } else {
                Side {
                    x0: x1,
                    y0: y1,
                    x1: x0,
                    y1: y0,
                    winding: -1,
                }
            });
        }
    }
    if sides.is_empty() {
        return;
    }
    sides.sort_by_key(|s| s.y0);
    let top = sides[0].y0.max(0);
    // fallback: no side means nothing to fill, caught by `bottom <= top`
    let bottom = sides
        .iter()
        .map(|s| s.y1)
        .max()
        .unwrap_or(0)
        .min(height * UNIT);
    if bottom <= top {
        return;
    }
    // fallback: the width is bounded by DRW002
    let row_width = usize::try_from(width).unwrap_or(0);
    let mut cover = vec![0i64; row_width + 1];
    let mut active: Vec<usize> = Vec::new();
    let mut crossings: Vec<(i64, i64)> = Vec::new();
    let mut next = 0;
    for row in top.div_euclid(UNIT)..=(bottom - 1).div_euclid(UNIT) {
        cover.fill(0);
        let mut touched = false;
        for s in 0..SUB {
            let ys = row * UNIT + (2 * s + 1) * (UNIT / (2 * SUB));
            while next < sides.len() && sides[next].y0 <= ys {
                active.push(next);
                next += 1;
            }
            active.retain(|&i| sides[i].y1 > ys);
            crossings.clear();
            for &i in &active {
                let side = &sides[i];
                let x = side.x0
                    + div_round(
                        i128::from(ys - side.y0) * i128::from(side.x1 - side.x0),
                        i128::from(side.y1 - side.y0),
                    );
                crossings.push((x, side.winding));
            }
            crossings.sort_unstable();
            let mut winding = 0;
            let mut start = 0;
            for &(x, w) in &crossings {
                if winding == 0 {
                    start = x;
                }
                winding += w;
                if winding == 0 {
                    touched |= span(&mut cover, start, x, width);
                }
            }
        }
        if touched {
            paint(row, &cover[..row_width]);
        }
    }
}

/// Adds the coverage of the interval `[xa, xb)` of a sub-scanline, in
/// [`UNIT`]ths of a pixel, to the row; true if anything was added.
fn span(cover: &mut [i64], xa: i64, xb: i64, width: i64) -> bool {
    let xa = xa.max(0);
    let xb = xb.min(width * UNIT);
    if xb <= xa {
        return false;
    }
    let (pa, pb) = (xa / UNIT, xb / UNIT);
    // fallback: the span is clipped to the row above, so `p` is never negative
    let at = |p: i64| usize::try_from(p).unwrap_or(0);
    if pa == pb {
        cover[at(pa)] += xb - xa;
    } else {
        cover[at(pa)] += UNIT - xa % UNIT;
        for p in pa + 1..pb {
            cover[at(p)] += UNIT;
        }
        cover[at(pb)] += xb % UNIT;
    }
    true
}

/// The outlines of a text's glyphs as polygons, in hundredths of a pixel:
/// each glyph set at its pen position on the baseline, each arc
/// cut into [`CURVE_STEPS`] straight steps, every point rounded once, from
/// font units, to the nearest hundredth. All the glyphs fill as one shape, by
/// the non-zero winding rule, as both formats of outlines ask. The emoji in
/// colour are left out.
fn glyphs(font: &Font, text: &Text) -> Vec<Vec<Point>> {
    // fallback: the characters were checked with the fonts
    let Ok(pens) = font.pens(&text.text) else {
        return Vec::new();
    };
    let em = i128::from(EM);
    let size = i128::from(text.size);
    let mut out = Vec::new();
    for (pen, piece) in pens {
        // The polygons of the glyph, in units of its font times `times`: the
        // weights of a step of an arc, and the halves of the implied
        // on-curve points, stay exact until the one rounding.
        let mut times = i128::from(CURVE_STEPS * CURVE_STEPS * CURVE_STEPS * cff::ONE);
        let (polygons, units): (Vec<Vec<(i128, i128)>>, i64) = match font.drawn(piece.glyph) {
            Outline::Quadratic(contours, units) => {
                let mut polygons = Vec::with_capacity(contours.len());
                for contour in &contours {
                    let (polygon, k) = flatten(contour);
                    times = k;
                    polygons.push(polygon);
                }
                (polygons, units)
            }
            Outline::Cubic(path, units) => (flatten_cubic(&path), units),
            Outline::Layers(..) => continue,
        };
        // The pen is in the units the fonts are measured in together, whose
        // em is a multiple of that of each.
        let pen = i128::from(pen) * times;
        let scale = em / i128::from(units);
        for polygon in polygons {
            if polygon.len() < 3 {
                continue;
            }
            let place = |(x, y): (i128, i128)| Point {
                x: text.origin.x + div_round((pen + scale * x) * size, times * em),
                y: text.origin.y + div_round(-scale * y * size, times * em),
            };
            out.push(polygon.into_iter().map(place).collect());
        }
    }
    out
}

/// The contours of a cubic outline as polygons, in font units times 65536 ·
/// STEPS³, each arc cut into [`CURVE_STEPS`] steps.
fn flatten_cubic(path: &[Step]) -> Vec<Vec<(i128, i128)>> {
    let steps = i128::from(CURVE_STEPS);
    let cube = steps * steps * steps;
    let exact = |dot: Dot| (cube * i128::from(dot.0), cube * i128::from(dot.1));
    let mut out: Vec<Vec<(i128, i128)>> = Vec::new();
    let mut from = (0, 0);
    for step in path {
        if let Step::Move(dot) = *step {
            out.push(vec![exact(dot)]);
            from = dot;
            continue;
        }
        // fallback: an outline starts with a move, checked when it was read
        let Some(polygon) = out.last_mut() else {
            continue;
        };
        match *step {
            Step::Move(_) => {}
            Step::Line(dot) => {
                polygon.push(exact(dot));
                from = dot;
            }
            Step::Curve(one, two, end) => {
                for k in 1..steps {
                    let l = steps - k;
                    let weights = [l * l * l, 3 * k * l * l, 3 * k * k * l, k * k * k];
                    let dots = [from, one, two, end];
                    let sum = |part: fn(&Dot) -> i64| -> i128 {
                        let terms = weights.iter().zip(&dots);
                        terms.map(|(w, dot)| w * i128::from(part(dot))).sum()
                    };
                    polygon.push((sum(|dot| dot.0), sum(|dot| dot.1)));
                }
                polygon.push(exact(end));
                from = end;
            }
        }
    }
    out
}

/// A quadratic contour as a polygon, in font units times the factor beside
/// it, 2 · STEPS²: two points off the curve in a row imply one on it,
/// halfway; each arc from an on-curve point through an off-curve one is cut
/// into [`CURVE_STEPS`] steps.
pub(crate) fn flatten(contour: &Contour) -> (Vec<(i128, i128)>, i128) {
    let steps = i128::from(CURVE_STEPS);
    let times = 2 * steps * steps;
    // Every point doubled, so that an implied point is exact.
    let mut points: Vec<(i128, i128, bool)> = Vec::new();
    for (i, &(x, y, on)) in contour.iter().enumerate() {
        let (x, y) = (2 * i128::from(x), 2 * i128::from(y));
        let (px, py, previous_on) = contour[(i + contour.len() - 1) % contour.len()];
        if !on && !previous_on {
            points.push((
                (2 * i128::from(px) + x) / 2,
                (2 * i128::from(py) + y) / 2,
                true,
            ));
        }
        points.push((x, y, on));
    }
    // Start on a point of the curve; a contour has one once the implied
    // ones are added, unless it has a single point off the curve.
    // fallback: a lone point off the curve encloses nothing to fill
    let Some(first) = points.iter().position(|p| p.2) else {
        return (Vec::new(), times);
    };
    points.rotate_left(first);
    let mut out = Vec::new();
    let n = points.len();
    let mut i = 0;
    while i < n {
        let (x0, y0, _) = points[i];
        out.push((x0 * steps * steps, y0 * steps * steps));
        let (x1, y1, on1) = points[(i + 1) % n];
        if on1 {
            i += 1;
            continue;
        }
        let (x2, y2, _) = points[(i + 2) % n];
        for k in 1..steps {
            let (a, b, c) = ((steps - k) * (steps - k), 2 * k * (steps - k), k * k);
            out.push((a * x0 + b * x1 + c * x2, a * y0 + b * y1 + c * y2));
        }
        i += 2;
    }
    (out, times)
}

/// The four corners of a rectangle, clockwise on screen (the y axis pointing
/// down).
fn corners(rect: Rect) -> Vec<Point> {
    let (r, b) = (rect.x + rect.width, rect.y + rect.height);
    vec![
        Point {
            x: rect.x,
            y: rect.y,
        },
        Point { x: r, y: rect.y },
        Point { x: r, y: b },
        Point { x: rect.x, y: b },
    ]
}

/// The border of a rectangle, of thickness `width` centred on the contour: the
/// enlarged rectangle, with the shrunk rectangle cut out when one remains.
fn ring(rect: Rect, width: i64) -> Vec<Vec<Point>> {
    let h = width / 2;
    let outer = corners(Rect {
        x: rect.x - h,
        y: rect.y - h,
        width: rect.width + 2 * h,
        height: rect.height + 2 * h,
    });
    let inner = Rect {
        x: rect.x + h,
        y: rect.y + h,
        width: rect.width - 2 * h,
        height: rect.height - 2 * h,
    };
    if inner.width <= 0 || inner.height <= 0 {
        return vec![outer];
    }
    let mut hole = corners(inner);
    hole.reverse();
    vec![outer, hole]
}

/// A stroke along a polyline: one quadrilateral per segment, one octagon at
/// each interior vertex to close the joints.
fn stroke(points: &[Point], width: i64) -> Vec<Vec<Point>> {
    let mut out = Vec::new();
    for pair in points.windows(2) {
        if let Some(quad) = quad(pair[0], pair[1], width) {
            out.push(quad);
        }
    }
    // fallback: a polyline of two points or fewer has no inner vertex
    for p in points.iter().skip(1).take(points.len().saturating_sub(2)) {
        out.push(octagon(*p, width / 2));
    }
    out
}

/// A stroke along the outline of a polygon: that of the polyline which comes
/// back to its start, with the joint of the start.
fn closed_stroke(points: &[Point], width: i64) -> Vec<Vec<Point>> {
    // fallback: a polygon without a point has no outline
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let mut round = points.to_vec();
    round.push(first);
    let mut out = stroke(&round, width);
    out.push(octagon(first, width / 2));
    out
}

/// The quadrilateral of a thick segment, oriented like [`corners`]; none for
/// a zero-length segment.
fn quad(a: Point, b: Point, width: i64) -> Option<Vec<Point>> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = isqrt(i128::from(dx) * i128::from(dx) + i128::from(dy) * i128::from(dy));
    if len == 0 {
        return None;
    }
    let h = i128::from(width / 2);
    let nx = div_round(-i128::from(dy) * h, len);
    let ny = div_round(i128::from(dx) * h, len);
    Some(oriented(vec![
        Point {
            x: a.x + nx,
            y: a.y + ny,
        },
        Point {
            x: b.x + nx,
            y: b.y + ny,
        },
        Point {
            x: b.x - nx,
            y: b.y - ny,
        },
        Point {
            x: a.x - nx,
            y: a.y - ny,
        },
    ]))
}

/// An octagon of radius `r` around a point, oriented like [`corners`].
fn octagon(c: Point, r: i64) -> Vec<Point> {
    // r · cos 45°, rounded.
    let d = div_round(i128::from(r) * 7071, 10000);
    [
        (r, 0),
        (d, d),
        (0, r),
        (-d, d),
        (-r, 0),
        (-d, -d),
        (0, -r),
        (d, -d),
    ]
    .into_iter()
    .map(|(x, y)| Point {
        x: c.x + x,
        y: c.y + y,
    })
    .collect()
}

/// The dashes of a label's contour, following the perimeter from the top-left
/// corner, with the style's dash and gap lengths.
fn dashes(rect: Rect, style: &Style) -> Vec<Vec<Point>> {
    let c = corners(rect);
    let sides = [(c[0], c[1]), (c[1], c[2]), (c[2], c[3]), (c[3], c[0])];
    let mut out = Vec::new();
    let (dash, gap) = (style.dash.max(1), style.gap.max(1));
    let mut on = true;
    let mut left = dash;
    for (a, b) in sides {
        let length = (b.x - a.x).abs() + (b.y - a.y).abs();
        let (ux, uy) = ((b.x - a.x).signum(), (b.y - a.y).signum());
        let mut pos = 0;
        while pos < length {
            let take = left.min(length - pos);
            if on {
                let from = Point {
                    x: a.x + ux * pos,
                    y: a.y + uy * pos,
                };
                let to = Point {
                    x: a.x + ux * (pos + take),
                    y: a.y + uy * (pos + take),
                };
                if let Some(q) = quad(from, to, style.thin) {
                    out.push(q);
                }
            }
            pos += take;
            left -= take;
            if left == 0 {
                on = !on;
                left = if on { dash } else { gap };
            }
        }
    }
    out
}

/// The polygon oriented like [`corners`]: positive signed area on screen.
fn oriented(mut points: Vec<Point>) -> Vec<Point> {
    let mut area: i128 = 0;
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        area += i128::from(p.x) * i128::from(q.y) - i128::from(q.x) * i128::from(p.y);
    }
    if area < 0 {
        points.reverse();
    }
    points
}

/// Encodes the image as PNG, 8 bits a channel.
fn encode(
    width: i64,
    height: i64,
    color: png::ColorType,
    pixels: &[u8],
) -> Result<Vec<u8>, Diagnostic> {
    let fail = |error: png::EncodingError| {
        Diagnostic::new(Pos::NONE, Message::new("DRW003").text("error", error))
    };
    // fallback: the size is bounded by DRW002
    let (w, h) = (
        u32::try_from(width).unwrap_or(0),
        u32::try_from(height).unwrap_or(0),
    );
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(fail)?;
    writer.write_image_data(pixels).map_err(fail)?;
    writer.finish().map_err(fail)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(width: i64, height: i64) -> Canvas<1> {
        Canvas {
            width,
            height,
            scale: 1,
            origin: Point { x: 0, y: 0 },
            pixels: vec![255; usize::try_from(width * height).unwrap_or(0)],
        }
    }

    fn rect(x: i64, y: i64, width: i64, height: i64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_pixel_aligned_rectangle_is_full_inside_and_empty_outside() {
        let mut c = canvas(4, 4);
        c.fill(&[corners(rect(100, 100, 200, 200))], [0]);
        let expected = [
            255, 255, 255, 255, //
            255, 0, 0, 255, //
            255, 0, 0, 255, //
            255, 255, 255, 255,
        ];
        assert_eq!(c.pixels, expected);
    }

    #[test]
    fn a_half_pixel_edge_is_half_covered() {
        let mut c = canvas(3, 1);
        // From 0.5 to 2.5: the middle pixel full, the other two half covered.
        c.fill(&[corners(rect(50, 0, 200, 100))], [0]);
        assert_eq!(c.pixels, [127, 0, 127]);
        // A quarter of the height: quarter coverage, over the sixteen
        // sub-scanlines.
        let mut c = canvas(1, 1);
        c.fill(&[corners(rect(0, 0, 100, 25))], [0]);
        assert_eq!(c.pixels, [191]);
    }

    #[test]
    fn a_diagonal_is_symmetric_and_a_ring_has_a_hole() {
        let mut c = canvas(4, 4);
        c.fill(
            &[vec![
                Point { x: 0, y: 0 },
                Point { x: 400, y: 0 },
                Point { x: 0, y: 400 },
            ]],
            [0],
        );
        for i in 0..4 {
            for j in 0..4 {
                assert_eq!(c.pixels[i * 4 + j], c.pixels[j * 4 + i], "({i}, {j})");
            }
        }
        assert_eq!(c.pixels[0], 0);
        assert_eq!(c.pixels[15], 255);
        assert_eq!(c.pixels[3], c.pixels[12]);
        assert!(c.pixels[3] > 0 && c.pixels[3] < 255);

        // A 2 px border centred on the contour: it covers pixels 1 to 5, the
        // hole is pixel 3.
        let mut c = canvas(7, 7);
        c.fill(&ring(rect(200, 200, 300, 300), 200), [0]);
        assert_eq!(c.pixels[3 * 7 + 3], 255, "le centre est un trou");
        assert_eq!(c.pixels[7 + 1], 0, "le bord est plein");
        assert_eq!(c.pixels[2 * 7 + 5], 0, "le bord est plein");
        assert_eq!(c.pixels[0], 255, "rien hors du bord");
        assert_eq!(c.pixels[6 * 7 + 6], 255, "rien hors du bord");
    }

    #[test]
    fn a_too_thin_rectangle_has_no_hole() {
        assert_eq!(ring(rect(0, 0, 1, 1), 100).len(), 1);
    }

    #[test]
    fn overlapping_quads_do_not_cancel() {
        // Two opposite segments: the quadrilaterals overlap, both oriented the
        // same way, so the winding stays non-zero.
        let mut c = canvas(4, 1);
        let a = Point { x: 0, y: 50 };
        let b = Point { x: 400, y: 50 };
        c.fill(&stroke(&[a, b, a], 100), [0]);
        assert_eq!(c.pixels, [0, 0, 0, 0]);
    }

    #[test]
    fn dashes_follow_the_perimeter() {
        let style = Style {
            dash: 100,
            gap: 100,
            thin: 100,
            ..Style::default()
        };
        // Perimeter of 800: four dashes.
        assert_eq!(dashes(rect(0, 0, 200, 200), &style).len(), 4);
    }

    #[test]
    fn a_contour_of_points_on_the_curve_is_its_polygon() {
        let k = 2 * i128::from(CURVE_STEPS * CURVE_STEPS);
        let square = vec![(0, 0, true), (10, 0, true), (10, 10, true), (0, 10, true)];
        let expected: Vec<(i128, i128)> = [(0, 0), (10, 0), (10, 10), (0, 10)]
            .iter()
            .map(|&(x, y)| (x * k, y * k))
            .collect();
        assert_eq!(flatten(&square), (expected, k));
    }

    #[test]
    fn an_arc_is_cut_into_steps_and_two_points_off_the_curve_imply_one_on_it() {
        let k = 2 * i128::from(CURVE_STEPS * CURVE_STEPS);
        // One arc from (0, 0) through (10, 10) to (20, 0), then back along
        // the baseline: the start, the steps of the arc, the end.
        let (arc, _) = flatten(&vec![(0, 0, true), (10, 10, false), (20, 0, true)]);
        assert_eq!(arc.len(), 1 + 15 + 1);
        assert_eq!(arc[0], (0, 0));
        assert_eq!(arc[16], (20 * k, 0));
        // Halfway, the curve is at half the height of its control point.
        assert_eq!(arc[8], (10 * k, 5 * k));
        // Two points off the curve, with the start on it: the one implied
        // halfway between them, (5, 10), lies on the polygon.
        let (two, _) = flatten(&vec![(0, 0, true), (0, 10, false), (10, 10, false)]);
        assert!(two.contains(&(5 * k, 10 * k)));
        // A contour with no point on the curve starts on an implied one.
        let (round, _) = flatten(&vec![
            (0, 0, false),
            (10, 0, false),
            (10, 10, false),
            (0, 10, false),
        ]);
        assert_eq!(round.len(), 4 * 16);
        assert_eq!(round[0], (0, 5 * k));
    }

    #[test]
    fn the_encoder_refuses_a_short_buffer() {
        let diag = encode(2, 2, png::ColorType::Grayscale, &[0; 3]).unwrap_err();
        assert_eq!(diag.code, "DRW003");
        assert!(encode(2, 2, png::ColorType::Grayscale, &[0; 4]).is_ok());
    }
}
