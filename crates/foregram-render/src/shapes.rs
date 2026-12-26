// ForegramPM — the emoji of a drawing as SVG shapes.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! An emoji goes into the SVG as shapes and not as a font: a viewer that
//! reads no `COLR` table, version 1, still shows it. Each one a drawing uses
//! is defined once, in the units of its font with y pointing down, then set
//! where the texts have it. Its identifier is made of its code points: two
//! drawings in one page that hold the same emoji define the same shapes.

use std::fmt::Write;

use foregram_graph::Emoji;

use crate::emoji::{Axis, Faces, Fill, Matrix, ONE, Part};
use crate::font::{Contour, Piece};
use crate::picture::Color;
use crate::scene::div_round;

/// The identifier of an emoji of a text: its code points, without the
/// selectors.
pub(crate) fn identifier(emoji: Emoji, piece: &Piece, text: &str) -> String {
    let mut out = String::from(match emoji {
        Emoji::Color => "emoji",
        Emoji::Mono => "emoji-mono",
    });
    for c in text.chars().skip(piece.index).take(piece.len) {
        if !matches!(c, '\u{FE0E}' | '\u{FE0F}') {
            out.push_str(&format!("-{:x}", u32::from(c)));
        }
    }
    out
}

/// The definition of an emoji: a group under its identifier.
pub(crate) fn define(id: &str, faces: &Faces, emoji: Emoji, glyph: u16) -> String {
    let mut writer = Writer {
        id,
        out: format!("<g id=\"{id}\">\n"),
        fills: 0,
        clips: 0,
    };
    match emoji {
        Emoji::Color => writer.parts(&faces.parts(glyph)),
        // The ink is that of the text, inherited.
        Emoji::Mono => {
            let outline = outline(&faces.outline(glyph), &Matrix::IDENTITY);
            writer.out.push_str(&format!("<path d=\"{outline}\"/>\n"));
        }
    }
    writer.out.push_str("</g>\n");
    writer.out
}

/// The emoji being written, and the gradients and clips it has numbered.
struct Writer<'a> {
    id: &'a str,
    out: String,
    fills: usize,
    clips: usize,
}

impl Writer<'_> {
    fn parts(&mut self, parts: &[Part]) {
        for part in parts {
            match part {
                Part::Shape { contours, at, fill } => {
                    let paint = self.fill(fill);
                    let outline = outline(contours, at);
                    self.out
                        .push_str(&format!("<path{paint} d=\"{outline}\"/>\n"));
                }
                Part::Faded(parts, alpha) => {
                    let alpha = opacity(*alpha);
                    self.out.push_str(&format!("<g opacity=\"{alpha}\">\n"));
                    self.parts(parts);
                    self.out.push_str("</g>\n");
                }
                Part::Lit(parts, light) => {
                    self.clips += 1;
                    let clip = format!("{}-clip{}", self.id, self.clips);
                    let (shapes, [left, top, right, bottom]) = clip_shapes(parts);
                    self.out
                        .push_str(&format!("<clipPath id=\"{clip}\">\n{shapes}</clipPath>\n"));
                    self.out.push_str("<g style=\"isolation:isolate\">\n");
                    self.parts(parts);
                    let paint = self.fill(light);
                    self.out.push_str(&format!(
                        "<g clip-path=\"url(#{clip})\" style=\"mix-blend-mode:soft-light\"><path{paint} d=\"M{left} {top}H{right}V{bottom}H{left}z\"/></g>\n</g>\n"
                    ));
                }
            }
        }
    }

    /// The attributes of a fill, its gradient written before the shape that
    /// takes it.
    fn fill(&mut self, fill: &Fill) -> String {
        let (axis, at, stops) = match fill {
            Fill::Solid(color, alpha) => {
                return format!(" fill=\"{}\"{}", hex(*color), faded("fill", *alpha));
            }
            Fill::Gradient { axis, at, stops } => (axis, at, stops),
        };
        self.fills += 1;
        let id = format!("{}-fill{}", self.id, self.fills);
        let (tag, line) = match axis {
            Axis::Linear(start, end, turn) => {
                let end = along(*start, *end, *turn);
                (
                    "linearGradient",
                    format!(
                        "x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"",
                        start.0,
                        start.1,
                        fixed(end.0),
                        fixed(end.1)
                    ),
                )
            }
            Axis::Radial(from, small, to, large) => (
                "radialGradient",
                format!(
                    "fx=\"{}\" fy=\"{}\" fr=\"{small}\" cx=\"{}\" cy=\"{}\" r=\"{large}\"",
                    from.0, from.1, to.0, to.1
                ),
            ),
        };
        // The axis stands in font units with y pointing up: the matrix turns
        // it over with the outlines.
        let matrix = [at.xx, -at.yx, at.xy, -at.yy, at.dx, -at.dy].map(fixed);
        self.out.push_str(&format!(
            "<{tag} id=\"{id}\" gradientUnits=\"userSpaceOnUse\" {line} gradientTransform=\"matrix({})\">",
            matrix.join(" ")
        ));
        for stop in stops {
            self.out.push_str(&format!(
                "<stop offset=\"{}\" stop-color=\"{}\"{}/>",
                opacity(stop.offset),
                hex(stop.color),
                faded("stop", stop.alpha)
            ));
        }
        self.out.push_str(&format!("</{tag}>\n"));
        format!(" fill=\"url(#{id})\"")
    }
}

/// The end of a linear gradient as SVG writes it, in 65536ths of a unit: the
/// colours of a font's gradient are constant along the line from the start
/// to the turn, those of SVG across the axis, so the end is brought onto the
/// perpendicular of that line.
fn along(start: (i64, i64), end: (i64, i64), turn: (i64, i64)) -> (i64, i64) {
    let one = i128::from(ONE);
    let sub = |a: (i64, i64)| (i128::from(a.0 - start.0), i128::from(a.1 - start.1));
    let (axis, line) = (sub(end), sub(turn));
    let normal = (-line.1, line.0);
    let square = normal.0 * normal.0 + normal.1 * normal.1;
    if square == 0 {
        return (ONE * start.0, ONE * start.1);
    }
    let dot = axis.0 * normal.0 + axis.1 * normal.1;
    let place = |start: i64, normal: i128| ONE * start + div_round(one * dot * normal, square);
    (place(start.0, normal.0), place(start.1, normal.1))
}

/// The outlines of parts as the shapes of a clip, and the box around them:
/// left, top, right, bottom, in whole units.
fn clip_shapes(parts: &[Part]) -> (String, [i64; 4]) {
    let mut out = String::new();
    let mut bounds = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    let mut join = |other: [i64; 4]| {
        let [left, top, right, bottom] = bounds;
        bounds = [
            left.min(other[0]),
            top.min(other[1]),
            right.max(other[2]),
            bottom.max(other[3]),
        ];
    };
    for part in parts {
        match part {
            Part::Shape { contours, at, .. } => {
                out.push_str(&format!("<path d=\"{}\"/>\n", outline(contours, at)));
                for &(x, y, _) in contours.iter().flatten() {
                    let (x, y) = tenths(at, 2 * x, 2 * y);
                    let (left, top) = (x.div_euclid(10), y.div_euclid(10));
                    join([left, top, left + 1, top + 1]);
                }
            }
            Part::Faded(parts, _) | Part::Lit(parts, _) => {
                let (shapes, bounds) = clip_shapes(parts);
                out.push_str(&shapes);
                join(bounds);
            }
        }
    }
    (out, bounds)
}

/// A point given in half units, transformed, in tenths of a unit with y
/// pointing down.
fn tenths(at: &Matrix, x: i64, y: i64) -> (i64, i64) {
    let (x, y) = at.apply(i128::from(x), i128::from(y), 2);
    let round = |v: i128| div_round(10 * v, 2 * i128::from(ONE));
    (round(x), round(-y))
}

/// The path of an outline, transformed: each contour starts at a point of
/// the curve, then goes by lines and quadratic arcs from one point to the
/// next, to the tenth of a unit.
fn outline(contours: &[Contour], at: &Matrix) -> String {
    let mut out = String::new();
    for contour in contours {
        // In half units, so that the point two points off the curve imply
        // halfway between them is exact.
        let mut points: Vec<(i64, i64, bool)> = Vec::with_capacity(2 * contour.len());
        // fallback: a contour without a point draws nothing
        let Some(&last) = contour.last() else {
            continue;
        };
        let mut previous = last;
        for &(x, y, on) in contour {
            if !on && !previous.2 {
                points.push((previous.0 + x, previous.1 + y, true));
            }
            points.push((2 * x, 2 * y, on));
            previous = (x, y, on);
        }
        // fallback: a lone point off the curve encloses nothing to fill
        let Some(first) = points.iter().position(|p| p.2) else {
            continue;
        };
        points.rotate_left(first);
        let mut placed = points.iter().map(|&(x, y, on)| (tenths(at, x, y), on));
        // fallback: the list has the point just found
        let Some((start, _)) = placed.next() else {
            continue;
        };
        out.push('M');
        number(&mut out, start.0);
        number(&mut out, start.1);
        let mut pen = start;
        let mut control = None;
        // The last point goes back to the start: `z` draws a line, and an
        // arc is written with its end.
        let mut end = |out: &mut String, control: Option<(i64, i64)>, to: (i64, i64)| {
            match control {
                Some(control) => {
                    out.push('q');
                    number(out, control.0 - pen.0);
                    number(out, control.1 - pen.1);
                }
                None => out.push('l'),
            }
            number(out, to.0 - pen.0);
            number(out, to.1 - pen.1);
            pen = to;
        };
        for (to, on) in placed {
            if on {
                end(&mut out, control.take(), to);
            } else {
                control = Some(to);
            }
        }
        if control.is_some() {
            end(&mut out, control, start);
        }
        out.push('z');
    }
    out
}

/// A number of a path, given in tenths: a space before it only where it
/// would run into the one before.
fn number(out: &mut String, tenths: i64) {
    if tenths >= 0 && out.ends_with(|c: char| c.is_ascii_digit()) {
        out.push(' ');
    }
    out.push_str(&decimal(i128::from(tenths), 1));
}

/// A value in 65536ths, to the fifth decimal.
fn fixed(value: i64) -> String {
    let rounded = div_round(i128::from(value) * 100_000, i128::from(ONE));
    decimal(i128::from(rounded), 5)
}

/// An opacity, or the place of a stop, to the fourth decimal.
fn opacity(value: i64) -> String {
    let rounded = div_round(i128::from(value) * 10_000, i128::from(crate::emoji::FULL));
    decimal(i128::from(rounded), 4)
}

/// The opacity attribute of a fill or of a stop, nothing for an opaque one.
fn faded(what: &str, alpha: i64) -> String {
    if alpha == crate::emoji::FULL {
        return String::new();
    }
    format!(" {what}-opacity=\"{}\"", opacity(alpha))
}

fn hex(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
}

/// The scale of a glyph at a size in hundredths of a pixel, exactly: a
/// hundred times the em, 1024 or 2048 units, divides the thirteenth power
/// of ten.
pub(crate) fn scale(size: i64, units_per_em: i64) -> String {
    let power = 10_000_000_000_000;
    let value = i128::from(size) * power / (100 * i128::from(units_per_em));
    decimal(value, 13)
}

/// An integer divided by a power of ten, without the zeros that end it.
/// Never a float.
fn decimal(value: i128, places: usize) -> String {
    // fallback: a power of ten past u128 would need 39 decimals
    let power = u32::try_from(places).map_or(1, |places| 10u128.pow(places));
    let abs = value.unsigned_abs();
    let mut out = String::new();
    if value < 0 {
        out.push('-');
    }
    // fallback: writing to a string cannot fail
    write!(out, "{}", abs / power).unwrap_or_default();
    let rest = abs % power;
    if rest > 0 {
        let digits = format!("{rest:0places$}");
        out.push('.');
        out.push_str(digits.trim_end_matches('0'));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decimal_has_no_zero_to_spare() {
        assert_eq!(decimal(0, 5), "0");
        assert_eq!(decimal(-15, 1), "-1.5");
        assert_eq!(decimal(100_000, 5), "1");
        assert_eq!(decimal(-1, 5), "-0.00001");
        assert_eq!(fixed(ONE / 2), "0.5");
        assert_eq!(opacity(crate::emoji::FULL / 4), "0.25");
        // 11 px over the em of each font, exactly.
        assert_eq!(scale(1100, 1024), "0.0107421875");
        assert_eq!(scale(1, 2048), "0.0000048828125");
    }

    #[test]
    fn an_outline_starts_on_the_curve_and_goes_by_steps() {
        let square = vec![(0, 0, true), (10, 0, true), (10, 10, true), (0, 10, true)];
        assert_eq!(
            outline(&[square], &Matrix::IDENTITY),
            "M0 0l10 0l0-10l-10 0z"
        );
        // Four points off the curve: a round, from an implied point on.
        let round = vec![
            (0, 0, false),
            (10, 0, false),
            (10, 11, false),
            (0, 11, false),
        ];
        assert_eq!(
            outline(&[round], &Matrix::IDENTITY),
            "M0-5.5q0 5.5 5 5.5q5 0 5-5.5q0-5.5-5-5.5q-5 0-5 5.5z"
        );
        // Moved and halved.
        let at = Matrix {
            xx: ONE / 2,
            dx: 3 * ONE,
            ..Matrix::IDENTITY
        };
        let line = vec![(0, 0, true), (10, 0, true), (10, 10, true)];
        assert_eq!(outline(&[line], &at), "M3 0l5 0l0-10z");
    }

    #[test]
    fn the_end_of_a_slanted_gradient_comes_onto_its_perpendicular() {
        // Straight already: the end stays.
        assert_eq!(along((0, 0), (10, 0), (0, 5)), (10 * ONE, 0));
        // The colours constant along the diagonal.
        assert_eq!(along((0, 0), (10, 0), (5, 5)), (5 * ONE, -5 * ONE));
        // Without a direction, no line: every point is past the end.
        assert_eq!(along((2, 3), (10, 0), (2, 3)), (2 * ONE, 3 * ONE));
    }
}
