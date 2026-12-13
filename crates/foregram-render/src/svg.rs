// ForegramPM — SVG output for a scene.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use foregram_graph::{Diagnostic, Point, Pos, Rect, Segment};

use crate::font::{Font, Weight};
use crate::scene::{Class, Scene, Shape, Style, Text};

/// The SVG of a scene: coordinates in pixels, written from hundredths of a
/// pixel without going through a float; one stylesheet rule per class, which
/// the bench can replace; a `<title>` on each element that has an identifier.
/// The texts' fonts, `fonts`, read and their characters checked by the
/// caller, are embedded as one subset per weight; a scene without text
/// carries neither font nor text rule.
pub(crate) fn write(
    scene: &Scene,
    style: &Style,
    fonts: &BTreeMap<Weight, Font>,
) -> Result<String, Diagnostic> {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\">\n",
        px(scene.view.width),
        px(scene.view.height),
        px(scene.view.x),
        px(scene.view.y),
        px(scene.view.width),
        px(scene.view.height)
    ));
    out.push_str(&format!("<title>{}</title>\n", escape(&scene.title)));
    out.push_str(&stylesheet(style, &faces(scene, fonts)?));
    for item in &scene.items {
        if let Shape::Text(text) = &item.shape
            && !text.drawn()
        {
            continue;
        }
        let class = item.class.name();
        let title = item
            .title
            .as_deref()
            .map(|t| format!("<title>{}</title>", escape(t)));
        let open = match &item.shape {
            Shape::Rect(rect) => rect_attrs(*rect, class),
            Shape::Route(route) => format!("<path class=\"{class}\" d=\"{}\"", path(route)),
            Shape::Polygon(points) => {
                format!("<polygon class=\"{class}\" points=\"{}\"", list(points))
            }
            Shape::Text(text) => text_attrs(text, class),
        };
        let content = match &item.shape {
            Shape::Text(text) => escape(&text.text),
            _ => String::new(),
        };
        match title {
            Some(title) => {
                out.push_str(&format!("{open}>{title}{content}</{}>\n", tag(&item.shape)))
            }
            None if content.is_empty() => out.push_str(&format!("{open}/>\n")),
            None => out.push_str(&format!("{open}>{content}</{}>\n", tag(&item.shape))),
        }
    }
    out.push_str("</svg>\n");
    Ok(out)
}

/// The attributes of a text: the start of its baseline, its size, and its
/// weight when bold. Spaces are kept as written, so that the text keeps the
/// width it was measured with.
fn text_attrs(text: &Text, class: &str) -> String {
    let weight = match text.weight {
        Weight::Regular => "",
        Weight::Bold => " font-weight=\"700\"",
    };
    format!(
        "<text class=\"{class}\" x=\"{}\" y=\"{}\" font-size=\"{}\"{weight} xml:space=\"preserve\"",
        px(text.origin.x),
        px(text.origin.y),
        px(text.size)
    )
}

/// The `@font-face` rules of the scene: one per weight its texts use, the
/// subset of that weight holding their characters, in base 64.
fn faces(scene: &Scene, fonts: &BTreeMap<Weight, Font>) -> Result<String, Diagnostic> {
    let mut chars: BTreeMap<Weight, String> = BTreeMap::new();
    for text in scene.texts() {
        chars.entry(text.weight).or_default().push_str(&text.text);
    }
    let mut out = String::new();
    for (weight, font) in fonts {
        // fallback: the fonts were read for the weights of the texts, so each has its characters
        let text = chars.get(weight).map_or("", String::as_str);
        // The characters were checked with the fonts: a refusal here would
        // still be told, without a position, as there.
        let subset = font
            .subset(text)
            .map_err(|uncovered| uncovered.diagnostic(Pos::NONE))?;
        let number = match weight {
            Weight::Regular => 400,
            Weight::Bold => 700,
        };
        out.push_str(&format!(
            "@font-face{{font-family:\"Lato\";font-weight:{number};src:url(data:font/ttf;base64,{}) format(\"truetype\")}}\n",
            base64(&subset)
        ));
    }
    Ok(out)
}

fn tag(shape: &Shape) -> &'static str {
    match shape {
        Shape::Rect(_) => "rect",
        Shape::Route(_) => "path",
        Shape::Polygon(_) => "polygon",
        Shape::Text(_) => "text",
    }
}

fn rect_attrs(rect: Rect, class: &str) -> String {
    format!(
        "<rect class=\"{class}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
        px(rect.x),
        px(rect.y),
        px(rect.width),
        px(rect.height)
    )
}

/// The stylesheet: the font faces, then one rule per class, the values
/// coming from the style; the rule of the texts only when there are fonts,
/// hence texts.
fn stylesheet(style: &Style, faces: &str) -> String {
    let rules = [
        (Class::Sheet, format!("fill:{}", gray(style.sheet))),
        (
            Class::Leaf,
            format!(
                "fill:{};stroke:{};stroke-width:{}",
                gray(style.leaf_fill),
                gray(style.ink),
                px(style.thick)
            ),
        ),
        (
            Class::Container,
            format!(
                "fill:none;stroke:{};stroke-width:{}",
                gray(style.container_ink),
                px(style.thin)
            ),
        ),
        (
            Class::Edge,
            format!(
                "fill:none;stroke:{};stroke-width:{};stroke-linejoin:round",
                gray(style.ink),
                px(style.thick)
            ),
        ),
        (Class::Arrow, format!("fill:{}", gray(style.ink))),
        (
            Class::Label,
            format!(
                "fill:none;stroke:{};stroke-width:{};stroke-dasharray:{} {}",
                gray(style.ink),
                px(style.thin),
                px(style.dash),
                px(style.gap)
            ),
        ),
        (
            Class::Port,
            format!(
                "fill:{};stroke:{};stroke-width:{}",
                gray(style.sheet),
                gray(style.ink),
                px(style.thin)
            ),
        ),
    ];
    let mut out = String::from("<style>\n");
    out.push_str(faces);
    for (class, rule) in rules {
        out.push_str(&format!(".{}{{{rule}}}\n", class.name()));
    }
    if !faces.is_empty() {
        // A font the viewer substitutes for the embedded one, when it ignores
        // it, is kept from kerning and ligatures: the embedded subset has no
        // table for either.
        out.push_str(&format!(
            ".{}{{fill:{};font-family:\"Lato\",sans-serif;font-kerning:none;font-variant-ligatures:none}}\n",
            Class::Text.name(),
            gray(style.ink)
        ));
    }
    out.push_str("</style>\n");
    out
}

/// Bytes in base 64, standard alphabet, padded.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut word = [0u8; 3];
        for (w, b) in word.iter_mut().zip(chunk) {
            *w = *b;
        }
        let n = u32::from(word[0]) << 16 | u32::from(word[1]) << 8 | u32::from(word[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                let six = (n >> (18 - 6 * i)) & 0x3F;
                // fallback: six bits always index the 64-letter alphabet
                out.push(char::from(
                    ALPHABET.get(six as usize).copied().unwrap_or(b'A'),
                ));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The SVG path of a route: `M`, then `L` or `C` for each segment.
fn path(route: &[Segment]) -> String {
    let mut out = String::new();
    for (i, segment) in route.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        match segment {
            Segment::Line(p) if i == 0 => out.push_str(&format!("M{} {}", px(p.x), px(p.y))),
            Segment::Line(p) => out.push_str(&format!("L{} {}", px(p.x), px(p.y))),
            Segment::Cubic { c1, c2, end } => out.push_str(&format!(
                "C{} {} {} {} {} {}",
                px(c1.x),
                px(c1.y),
                px(c2.x),
                px(c2.y),
                px(end.x),
                px(end.y)
            )),
        }
    }
    out
}

fn list(points: &[Point]) -> String {
    points
        .iter()
        .map(|p| format!("{},{}", px(p.x), px(p.y)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A gray as `#rrggbb`.
fn gray(level: u8) -> String {
    format!("#{level:02x}{level:02x}{level:02x}")
}

/// Hundredths of a pixel written as pixels: `4950` gives `49.5`, `100`
/// gives `1`, `-150` gives `-1.5`. Never a float.
pub(crate) fn px(hundredths: i64) -> String {
    let sign = if hundredths < 0 { "-" } else { "" };
    let abs = hundredths.unsigned_abs();
    let (whole, frac) = (abs / 100, abs % 100);
    if frac == 0 {
        format!("{sign}{whole}")
    } else if frac % 10 == 0 {
        format!("{sign}{whole}.{}", frac / 10)
    } else {
        format!("{sign}{whole}.{frac:02}")
    }
}

/// The text of a `<title>`, escaped for XML.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hundredths_become_pixels_without_floats() {
        assert_eq!(px(4950), "49.5");
        assert_eq!(px(100), "1");
        assert_eq!(px(0), "0");
        assert_eq!(px(-150), "-1.5");
        assert_eq!(px(-5), "-0.05");
        assert_eq!(px(1234), "12.34");
        assert_eq!(px(1230), "12.3");
        assert_eq!(px(i64::MIN), "-92233720368547758.08");
    }

    #[test]
    fn base64_follows_the_standard_alphabet_and_pads() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foob"), "Zm9vYg==");
        assert_eq!(base64(&[0xFB, 0xFF, 0xBF]), "+/+/");
    }

    #[test]
    fn titles_are_escaped() {
        assert_eq!(escape("a<b>&c"), "a&lt;b&gt;&amp;c");
    }
}
