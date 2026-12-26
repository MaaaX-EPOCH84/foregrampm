// ForegramPM — rasterisation of an emoji in colour, on a tile of its own.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The layers of an emoji are laid on a transparent tile the size of its
//! ink, then the tile on the image. A pixel holds its colour multiplied by
//! its opacity, each from 0 to [`WHOLE`]; colours are mixed as they are
//! written, in sRGB, as the viewers of the SVG do. Integers only, fixed
//! rounding, like the rest of the rasteriser.

use crate::emoji::{At, Axis, FULL, Fill, Matrix, ONE, Part, Stop};
use crate::picture::Color;
use crate::raster::{SUB, UNIT, flatten, sweep};
use crate::scene::{div_round, isqrt};

/// Full colour and full opacity.
pub(crate) const WHOLE: i64 = 1 << 16;

/// A pixel: red, green and blue, multiplied by the opacity, then it.
pub(crate) type Pixel = [i64; 4];

/// `a × b / WHOLE`, rounded.
fn times(a: i64, b: i64) -> i64 {
    div_round(i128::from(a) * i128::from(b), i128::from(WHOLE))
}

/// Where the glyph stands in the image: `x = (x0 + unit·u) / den` pixels for
/// `u` in font units, and `y = (y0 − unit·v) / den`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub(crate) x0: i128,
    pub(crate) y0: i128,
    pub(crate) unit: i128,
    pub(crate) den: i128,
}

impl Place {
    /// A point of a contour, in units of the font times `k`, in the
    /// [`UNIT`]ths of a pixel of the image.
    fn device(&self, (x, y): (i128, i128), k: i128) -> (i64, i64) {
        let unit = i128::from(UNIT);
        (
            div_round((self.x0 * k + self.unit * x) * unit, self.den * k),
            div_round((self.y0 * k - self.unit * y) * unit, self.den * k),
        )
    }

    /// The centre of a pixel of the image, in 65536ths of a font unit.
    fn font(&self, x: i64, y: i64) -> (i64, i64) {
        let twice = |p: i64| (2 * i128::from(p) + 1) * self.den;
        let one = i128::from(ONE);
        (
            div_round((twice(x) - 2 * self.x0) * one, 2 * self.unit),
            div_round((2 * self.y0 - twice(y)) * one, 2 * self.unit),
        )
    }
}

/// A rectangle of pixels of the image.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Window {
    pub(crate) left: i64,
    pub(crate) top: i64,
    pub(crate) width: i64,
    pub(crate) height: i64,
}

impl Window {
    /// The pixels the parts may touch, within an image.
    pub(crate) fn around(parts: &[Part], place: &Place, width: i64, height: i64) -> Window {
        let mut bounds = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
        extend(&mut bounds, parts, place);
        let [left, top, right, bottom] = bounds.map(|v| v.div_euclid(UNIT));
        let (left, top) = (left.clamp(0, width), top.clamp(0, height));
        // fallback: parts without a point have no window, their bounds crossed
        let past = |v: i64, start: i64, end: i64| v.saturating_add(1).clamp(start, end) - start;
        Window {
            left,
            top,
            width: past(right, left, width),
            height: past(bottom, top, height),
        }
    }

    /// The number of its pixels.
    fn len(&self) -> usize {
        // fallback: a window is part of an image, bounded by DRW002
        usize::try_from(self.width * self.height).unwrap_or(0)
    }
}

/// Extends bounds, left, top, right and bottom, by the points of parts.
fn extend(bounds: &mut [i64; 4], parts: &[Part], place: &Place) {
    for part in parts {
        match part {
            Part::Shape { contours, at, .. } => {
                for &(x, y, _) in contours.iter().flatten() {
                    let point = at.apply(i128::from(x), i128::from(y), 1);
                    let (x, y) = place.device(point, i128::from(ONE));
                    let [left, top, right, bottom] = *bounds;
                    *bounds = [left.min(x), top.min(y), right.max(x), bottom.max(y)];
                }
            }
            Part::Faded(parts, _) | Part::Lit(parts, _) => extend(bounds, parts, place),
        }
    }
}

/// The parts drawn one over the other, a row of the window after another.
pub(crate) fn draw(parts: &[Part], place: &Place, window: &Window) -> Vec<Pixel> {
    let mut tile = vec![[0; 4]; window.len()];
    for part in parts {
        match part {
            Part::Shape { contours, at, fill } => {
                shape(&mut tile, contours, at, fill, place, window);
            }
            Part::Faded(parts, alpha) => {
                let alpha = WHOLE / FULL * alpha;
                let layer = draw(parts, place, window);
                for (under, over) in tile.iter_mut().zip(layer) {
                    lay(under, over.map(|c| times(c, alpha)));
                }
            }
            Part::Lit(parts, light) => {
                let mut layer = draw(parts, place, window);
                let light = Light::new(light);
                for (at, pixel) in pixels(window).zip(&mut layer) {
                    if pixel[3] > 0
                        && let Some(source) = light.at(place.font(at.0, at.1))
                    {
                        *pixel = lit(*pixel, source);
                    }
                }
                for (under, over) in tile.iter_mut().zip(layer) {
                    lay(under, over);
                }
            }
        }
    }
    tile
}

/// The pixels of a window, in the coordinates of the image.
fn pixels(window: &Window) -> impl Iterator<Item = (i64, i64)> {
    let w = *window;
    (0..w.height).flat_map(move |y| (0..w.width).map(move |x| (w.left + x, w.top + y)))
}

/// Lays a pixel over another.
pub(crate) fn lay(under: &mut Pixel, over: Pixel) {
    let left = WHOLE - over[3];
    for (u, o) in under.iter_mut().zip(over) {
        *u = o + times(*u, left);
    }
}

/// Fills an outline.
fn shape(
    tile: &mut [Pixel],
    contours: &[crate::font::Contour],
    at: &Matrix,
    fill: &Fill,
    place: &Place,
    window: &Window,
) {
    let light = Light::new(fill);
    let (left, top) = (window.left * UNIT, window.top * UNIT);
    let device: Vec<Vec<(i64, i64)>> = contours
        .iter()
        .map(|contour| {
            let (points, k) = flatten(contour);
            let points = points.into_iter();
            points
                .map(|(x, y)| {
                    let (x, y) = place.device(at.apply(x, y, k), i128::from(ONE) * k);
                    (x - left, y - top)
                })
                .collect()
        })
        .collect();
    sweep(&device, window.width, window.height, |row, cover| {
        // fallback: the row is one of the window
        let start = usize::try_from(row * window.width).unwrap_or(usize::MAX);
        let line = tile.iter_mut().skip(start);
        for ((pixel, &cover), x) in line.zip(cover).zip(0..) {
            if cover == 0 {
                continue;
            }
            let point = place.font(window.left + x, window.top + row);
            if let Some(source) = light.at(point) {
                let cover = (WHOLE / (UNIT * SUB) * cover).min(WHOLE);
                lay(pixel, source.map(|c| times(c, cover)));
            }
        }
    });
}

/// A colour with its opacity, as a pixel holds it.
fn pixel(color: Color, alpha: i64) -> Pixel {
    let alpha = WHOLE / FULL * alpha;
    let channel = |c: u8| div_round(i128::from(c) * i128::from(alpha), 255);
    [
        channel(color.red),
        channel(color.green),
        channel(color.blue),
        alpha,
    ]
}

/// A fill ready to be read at any point.
struct Light<'a> {
    fill: &'a Fill,
    /// The determinant of the transform of a gradient, in 32.32.
    det: i128,
}

impl Light<'_> {
    fn new(fill: &Fill) -> Light<'_> {
        let det = match fill {
            Fill::Solid(..) => 0,
            Fill::Gradient { at, .. } => {
                i128::from(at.xx) * i128::from(at.yy) - i128::from(at.xy) * i128::from(at.yx)
            }
        };
        Light { fill, det }
    }

    /// The colour at a point given in 65536ths of a font unit; none where a
    /// gradient has none.
    fn at(&self, (x, y): (i64, i64)) -> Option<Pixel> {
        let (axis, at, stops) = match self.fill {
            Fill::Solid(color, alpha) => return Some(pixel(*color, *alpha)),
            Fill::Gradient { axis, at, stops } => (axis, at, stops),
        };
        // The point back in the units of the axis, times 65536.
        let (sign, det) = (self.det.signum(), self.det.abs());
        if det == 0 {
            return None;
        }
        let (x, y) = (i128::from(x - at.dx), i128::from(y - at.dy));
        let back = |a: i64, b: i64| {
            let value = i128::from(a) * x - i128::from(b) * y;
            i128::from(div_round(sign * value * i128::from(ONE), det))
        };
        let point = (back(at.yy, at.xy), -back(at.yx, at.xx));
        let along = match *axis {
            Axis::Linear(start, end, turn) => linear(point, start, end, turn)?,
            Axis::Radial(from, small, to, large) => radial(point, from, small, to, large)?,
        };
        between(stops, along)
    }
}

/// A point of the axis, in the units of [`Light::at`].
fn fine((x, y): At) -> (i128, i128) {
    let one = i128::from(ONE);
    (one * i128::from(x), one * i128::from(y))
}

/// How far along a linear gradient a point is, in 65536ths of its length;
/// none when the gradient has no direction.
fn linear(point: (i128, i128), start: At, end: At, turn: At) -> Option<i64> {
    let cross = |a: (i128, i128), b: (i128, i128)| a.0 * b.1 - a.1 * b.0;
    let sub = |a: At| (i128::from(a.0 - start.0), i128::from(a.1 - start.1));
    let origin = fine(start);
    let whole = cross(sub(end), sub(turn));
    if whole == 0 {
        return None;
    }
    let part = cross((point.0 - origin.0, point.1 - origin.1), sub(turn));
    Some(div_round(part * whole.signum(), whole.abs()))
}

/// How far a point is from the first circle to the second, in 65536ths: on
/// the largest circle between or past them that goes through it; none
/// outside of them all.
fn radial(point: (i128, i128), from: At, small: i64, to: At, large: i64) -> Option<i64> {
    let one = i128::from(ONE);
    let origin = fine(from);
    let (px, py) = (point.0 - origin.0, point.1 - origin.1);
    let (dx, dy) = (i128::from(to.0 - from.0), i128::from(to.1 - from.1));
    let (r, dr) = (i128::from(small), i128::from(large - small));
    // The circle at `t` goes through the point: a·t² − 2b·t + c = 0, with
    // `a` in units, `b` times 65536 and `c` times 65536².
    let a = dx * dx + dy * dy - dr * dr;
    let b = px * dx + py * dy + r * dr * one;
    let c = px * px + py * py - r * r * one * one;
    let quotient = |n: i128, d: i128| i128::from(div_round(n * d.signum(), d.abs()));
    let fits = |t: &i128| r * one + t * dr >= 0;
    let roots = if a == 0 {
        if b == 0 {
            return None;
        }
        let t = quotient(c, 2 * b);
        [t, t]
    } else {
        let square = b * b - a * c;
        if square < 0 {
            return None;
        }
        let root = isqrt(square);
        [quotient(b + root, a), quotient(b - root, a)]
    };
    let t = roots.into_iter().filter(fits).max()?;
    // fallback: a point too far for an i64 is past the end of the gradient
    Some(i64::try_from(t).unwrap_or(i64::MAX))
}

/// The colour of a line of stops at a place in 65536ths; that of its ends
/// past them.
fn between(stops: &[Stop], along: i64) -> Option<Pixel> {
    let place = |stop: &Stop| WHOLE / FULL * stop.offset;
    let after = stops.iter().position(|stop| place(stop) > along);
    let (one, two) = match after {
        None => return stops.last().map(|stop| pixel(stop.color, stop.alpha)),
        Some(0) => return stops.first().map(|stop| pixel(stop.color, stop.alpha)),
        Some(i) => (stops.get(i - 1)?, stops.get(i)?),
    };
    // The channels and the opacity each go straight from one to the other,
    // as in SVG; the pixel is multiplied after.
    let (start, length) = (place(one), place(two) - place(one));
    let mix = |a: i64, b: i64| {
        a + div_round(
            i128::from(b - a) * i128::from(along - start),
            i128::from(length),
        )
    };
    let whole = |c: u8| div_round(i128::from(c) * i128::from(WHOLE), 255);
    let alpha = mix(WHOLE / FULL * one.alpha, WHOLE / FULL * two.alpha);
    let (a, b) = (one.color, two.color);
    let channel = |a: u8, b: u8| times(mix(whole(a), whole(b)), alpha);
    Some([
        channel(a.red, b.red),
        channel(a.green, b.green),
        channel(a.blue, b.blue),
        alpha,
    ])
}

/// A pixel lit by another within its own shape, in the blend mode soft light
/// of the W3C, « Compositing and Blending ».
fn lit(under: Pixel, light: Pixel) -> Pixel {
    let [.., opacity] = under;
    let plain = |pixel: Pixel| {
        let alpha = i128::from(pixel[3].max(1));
        pixel.map(|c| div_round(i128::from(c) * i128::from(WHOLE), alpha).min(WHOLE))
    };
    let (below, above) = (plain(under), plain(light));
    // The light is cut to the pixel: only its own opacity mixes them.
    let mut out = [0, 0, 0, opacity];
    for ((o, b), s) in out.iter_mut().zip(below).zip(above).take(3) {
        let blended = b + times(light[3], soft_light(b, s) - b);
        *o = times(blended, opacity);
    }
    out
}

/// The blend of one channel.
fn soft_light(below: i64, above: i64) -> i64 {
    let twice = 2 * above - WHOLE;
    if twice <= 0 {
        return below + times(times(twice, below), WHOLE - below);
    }
    let raised = if 4 * below <= WHOLE {
        times(times(16 * below - 12 * WHOLE, below) + 4 * WHOLE, below)
    } else {
        // fallback: the root of a channel is within a channel
        i64::try_from(isqrt(i128::from(below) * i128::from(WHOLE))).unwrap_or(WHOLE)
    };
    below + times(twice, raised - below)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = Color::hex(0xff0000);
    const BLUE: Color = Color::hex(0x0000ff);

    fn stop(offset: i64, color: Color, alpha: i64) -> Stop {
        Stop {
            offset,
            color,
            alpha,
        }
    }

    #[test]
    fn a_line_of_stops_goes_straight_between_them_and_on_past_them() {
        let stops = [stop(FULL / 4, RED, FULL), stop(FULL / 2, BLUE, FULL)];
        let red = [WHOLE, 0, 0, WHOLE];
        let blue = [0, 0, WHOLE, WHOLE];
        assert_eq!(between(&stops, -5 * WHOLE), Some(red));
        assert_eq!(between(&stops, WHOLE / 4), Some(red));
        assert_eq!(
            between(&stops, WHOLE * 3 / 8),
            Some([WHOLE / 2, 0, WHOLE / 2, WHOLE])
        );
        assert_eq!(between(&stops, WHOLE / 2), Some(blue));
        assert_eq!(between(&stops, 5 * WHOLE), Some(blue));
        // Two stops at one place: the colour changes at once.
        let cut = [stop(0, RED, FULL), stop(0, BLUE, FULL / 2)];
        assert_eq!(between(&cut, -1), Some(red));
        assert_eq!(between(&cut, 0), Some([0, 0, WHOLE / 2, WHOLE / 2]));
    }

    #[test]
    fn a_linear_gradient_is_constant_along_its_turn() {
        let at = |x, y| linear(fine((x, y)), (0, 0), (10, 0), (0, 10));
        assert_eq!(at(5, 0), Some(WHOLE / 2));
        assert_eq!(at(5, 7), Some(WHOLE / 2));
        assert_eq!(at(-10, 3), Some(-WHOLE));
        // Along the diagonal.
        let at = |x, y| linear(fine((x, y)), (0, 0), (10, 0), (10, 10));
        assert_eq!(at(5, 0), at(8, 3));
        assert_eq!(linear(fine((1, 1)), (0, 0), (10, 0), (20, 0)), None);
    }

    #[test]
    fn a_radial_gradient_grows_with_the_distance() {
        let at = |x, y| radial(fine((x, y)), (0, 0), 0, (0, 0), 10);
        assert_eq!(at(0, 0), Some(0));
        assert_eq!(at(3, 4), Some(WHOLE / 2));
        assert_eq!(at(0, -20), Some(2 * WHOLE));
        // From a point aside: the circle through it, whose centre moves.
        let at = |x, y| radial(fine((x, y)), (5, 0), 0, (0, 0), 10);
        assert_eq!(at(5, 0), Some(0));
        assert_eq!(at(10, 0), Some(WHOLE));
        assert_eq!(at(-10, 0), Some(WHOLE));
        // Two circles of one size: nothing outside of the band they sweep.
        let at = |x, y| radial(fine((x, y)), (0, 0), 5, (10, 0), 5);
        assert_eq!(at(0, 6), None);
        assert_eq!(at(10, 0), Some(WHOLE * 3 / 2));
    }

    #[test]
    fn soft_light_darkens_below_the_half_and_lightens_above() {
        let half = WHOLE / 2;
        assert_eq!(soft_light(half, half), half);
        assert_eq!(soft_light(half, 0), WHOLE / 4);
        // The root of a half, 0.7071.
        assert_eq!(soft_light(half, WHOLE), 46341);
        for end in [0, WHOLE] {
            assert_eq!(soft_light(end, 0), end);
            assert_eq!(soft_light(end, WHOLE), end);
        }
        // Lit by nothing, a pixel is itself.
        let pixel = [half / 2, 0, half, half];
        assert_eq!(lit(pixel, [0; 4]), pixel);
    }

    #[test]
    fn a_pixel_laid_over_another_hides_it_by_its_opacity() {
        let mut under = [0, 0, WHOLE, WHOLE];
        lay(&mut under, [WHOLE / 2, 0, 0, WHOLE / 2]);
        assert_eq!(under, [WHOLE / 2, 0, WHOLE / 2, WHOLE]);
    }
}
