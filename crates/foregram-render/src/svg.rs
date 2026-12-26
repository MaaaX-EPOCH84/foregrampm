// ForegramPM — SVG output for a scene and for a picture.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use foregram_graph::{Diagnostic, Lang, Point, Pos, Rect, Segment};

use crate::cjk;
use crate::font::{EM, Font, Glyph, Uncovered, Weight};
use crate::picture::{Color, Picture};
use crate::scene::{Class, Scene, Shape, Style, Text, div_round};
use crate::shapes;

/// The SVG of a scene: coordinates in pixels, written from hundredths of a
/// pixel without going through a float; one stylesheet rule per class, which
/// the bench can replace; a `<title>` on each element that has an identifier.
/// The texts' fonts, `fonts`, read and their characters checked by the
/// caller, are embedded as one subset per weight and font; a scene without text
/// carries neither font nor text rule. The emoji of the texts are shapes,
/// defined once each before the items.
pub(crate) fn write(
    scene: &Scene,
    style: &Style,
    fonts: &BTreeMap<Weight, Font>,
) -> Result<String, Diagnostic> {
    let stylesheet = stylesheet(style, &faces(scene.texts(), fonts)?);
    let mut emoji = Defs::new();
    let mut items = String::new();
    for item in &scene.items {
        let class = Some(item.class.name());
        let title = item.title.as_deref();
        items.push_str(&element(&item.shape, class, title, fonts, &mut emoji));
    }
    let mut out = head(&scene.title, scene.view, !emoji.is_empty());
    out.push_str(&stylesheet);
    out.push_str(&definitions(&emoji));
    out.push_str(&items);
    out.push_str("</svg>\n");
    Ok(out)
}

/// The SVG of a picture: the sheet, then a group per layer that has a shape,
/// its class and its paint on the group, inherited by its shapes. A rule on
/// the class wins over these attributes, so a page can still restyle a
/// layer. The only rule written is that of the texts, with their fonts.
pub(crate) fn write_picture(
    picture: &Picture,
    fonts: &BTreeMap<Weight, Font>,
) -> Result<String, Diagnostic> {
    let mut stylesheet = String::new();
    let faces = faces(picture.texts(), fonts)?;
    if faces.texts {
        stylesheet.push_str(&format!(
            "<style>\n{}.{}{{stroke:none;{}}}\n</style>\n",
            faces.rules,
            Class::Text.name(),
            family(faces.cjk)
        ));
    }
    let mut emoji = Defs::new();
    let mut groups = format!(
        "{} fill=\"{}\"/>\n",
        rect_attrs(picture.view, Some(Class::Sheet.name())),
        color(picture.sheet)
    );
    for layer in &picture.layers {
        let mut shapes = String::new();
        for mark in &layer.marks {
            let class = match mark.shape {
                Shape::Text(_) => Some(Class::Text.name()),
                _ => None,
            };
            let title = mark.title.as_deref();
            shapes.push_str(&element(&mark.shape, class, title, fonts, &mut emoji));
        }
        if shapes.is_empty() {
            continue;
        }
        let fill = match layer.paint.fill {
            Some(fill) => color(fill),
            None => "none".to_string(),
        };
        let stroke = match layer.paint.line() {
            Some(stroke) => format!(
                " stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"",
                color(stroke.color),
                px(stroke.width)
            ),
            None => String::new(),
        };
        groups.push_str(&format!(
            "<g class=\"{}\" fill=\"{fill}\"{stroke}>\n{shapes}</g>\n",
            layer.class
        ));
    }
    let mut out = head(&picture.title, picture.view, !emoji.is_empty());
    out.push_str(&stylesheet);
    out.push_str(&definitions(&emoji));
    out.push_str(&groups);
    out.push_str("</svg>\n");
    Ok(out)
}

/// The start of the file: the declaration, the `<svg>` of a view, the title.
/// A drawing that uses definitions names them by `xlink:href`, the attribute
/// of SVG 1.1: viewers still in use do not follow the plain `href` of SVG 2.
fn head(title: &str, view: Rect, links: bool) -> String {
    let xlink = if links {
        " xmlns:xlink=\"http://www.w3.org/1999/xlink\""
    } else {
        ""
    };
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\"{xlink} width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\">\n",
        px(view.width),
        px(view.height),
        px(view.x),
        px(view.y),
        px(view.width),
        px(view.height)
    ));
    out.push_str(&format!("<title>{}</title>\n", escape(title)));
    out
}

/// The emoji a drawing uses, defined, by their identifiers.
type Defs = BTreeMap<String, String>;

/// The definitions of the emoji of a drawing; nothing without any.
fn definitions(emoji: &Defs) -> String {
    if emoji.is_empty() {
        return String::new();
    }
    let all: String = emoji.values().map(String::as_str).collect();
    format!("<defs>\n{all}</defs>\n")
}

/// The line of a shape, with its class and its tooltip; nothing for a text
/// that is not drawn. The emoji of a text come after it, a line each.
fn element(
    shape: &Shape,
    class: Option<&str>,
    title: Option<&str>,
    fonts: &BTreeMap<Weight, Font>,
    defs: &mut Defs,
) -> String {
    let open = match shape {
        Shape::Rect(rect) => rect_attrs(*rect, class),
        Shape::Route(route) => format!("<path{} d=\"{}\"", class_attr(class), path(route)),
        Shape::Polygon(points) => {
            format!("<polygon{} points=\"{}\"", class_attr(class), list(points))
        }
        Shape::Text(text) if !text.drawn() => return String::new(),
        Shape::Text(text) => text_attrs(text, class),
    };
    let (content, emoji) = match shape {
        // fallback: the fonts were read for the weights of the drawn texts
        Shape::Text(text) => match fonts.get(&text.weight) {
            Some(font) => set(text, class, font, defs),
            None => (escape(&text.text), String::new()),
        },
        _ => (String::new(), String::new()),
    };
    let line = match title {
        Some(title) => format!(
            "{open}><title>{}</title>{content}</{}>\n",
            escape(title),
            tag(shape)
        ),
        None if content.is_empty() => format!("{open}/>\n"),
        None => format!("{open}>{content}</{}>\n", tag(shape)),
    };
    line + &emoji
}

/// The characters of a text, and its emoji beside. An emoji stays in the
/// text, where a search and a copy find it, but transparent: a viewer has
/// its own idea of its shape and width. What shows is its definition, set at
/// the same place; and the text after it starts again where it was measured.
fn set(text: &Text, class: Option<&str>, font: &Font, defs: &mut Defs) -> (String, String) {
    let mut content = String::new();
    let mut shown = String::new();
    // fallback: the characters were checked with the fonts
    let pens = font.pens(&text.text).unwrap_or_default();
    // Whether the pen of the viewer is no longer where it was measured.
    let mut lost = false;
    let mut open = false;
    for (pen, piece) in &pens {
        let x = text.origin.x + div_round(i128::from(*pen) * i128::from(text.size), i128::from(EM));
        let chars: String = text
            .text
            .chars()
            .skip(piece.index)
            .take(piece.len)
            .collect();
        let chars = escape(&chars);
        if let (Glyph::Emoji(emoji, glyph), Some(faces)) = (piece.glyph, font.emoji()) {
            if open {
                content.push_str("</tspan>");
                open = false;
            }
            content.push_str(&format!(
                "<tspan x=\"{}\" fill-opacity=\"0\">{chars}</tspan>",
                px(x)
            ));
            lost = true;
            let id = shapes::identifier(emoji, piece, &text.text);
            shown.push_str(&format!(
                "<use{} xlink:href=\"#{id}\" transform=\"translate({} {}) scale({})\"/>\n",
                class_attr(class),
                px(x),
                px(text.origin.y),
                shapes::scale(text.size, faces.units_per_em(emoji))
            ));
            defs.entry(id)
                .or_insert_with_key(|id| shapes::define(id, faces, emoji, glyph));
        } else {
            if lost {
                content.push_str(&format!("<tspan x=\"{}\">", px(x)));
                (lost, open) = (false, true);
            }
            content.push_str(&chars);
        }
    }
    if open {
        content.push_str("</tspan>");
    }
    (content, shown)
}

/// The class attribute, or nothing.
fn class_attr(class: Option<&str>) -> String {
    match class {
        Some(class) => format!(" class=\"{class}\""),
        None => String::new(),
    }
}

/// The attributes of a text: the start of its baseline, its size, and its
/// weight when bold. Spaces are kept as written, so that the text keeps the
/// width it was measured with.
fn text_attrs(text: &Text, class: Option<&str>) -> String {
    let weight = match text.weight {
        Weight::Regular => "",
        Weight::Bold => " font-weight=\"700\"",
    };
    format!(
        "<text{} x=\"{}\" y=\"{}\" font-size=\"{}\"{weight} xml:space=\"preserve\"",
        class_attr(class),
        px(text.origin.x),
        px(text.origin.y),
        px(text.size)
    )
}

/// The fonts a drawing embeds.
struct Faces {
    /// Whether the drawing has a text, hence a rule for them.
    texts: bool,
    /// Their `@font-face` rules; empty for texts of emoji alone.
    rules: String,
    /// The language of the CJK font, when a text takes a character from it.
    cjk: Option<Lang>,
}

/// The fonts of the drawn texts: for each weight they use, the subset of
/// Lato holding their characters, then that of the CJK font for those Lato
/// does not have, in base 64. A font that draws none of them is left out.
fn faces<'a>(
    texts: impl Iterator<Item = &'a Text>,
    fonts: &BTreeMap<Weight, Font>,
) -> Result<Faces, Diagnostic> {
    let mut chars: BTreeMap<Weight, String> = BTreeMap::new();
    for text in texts {
        chars.entry(text.weight).or_default().push_str(&text.text);
    }
    let mut out = Faces {
        texts: !fonts.is_empty(),
        rules: String::new(),
        cjk: None,
    };
    for (weight, font) in fonts {
        // fallback: the fonts were read for the weights of the texts, so each has its characters
        let text = chars.get(weight).map_or("", String::as_str);
        // The characters were checked with the fonts: a refusal here would
        // still be told, without a position, as there.
        let refused = |uncovered: Uncovered| uncovered.diagnostic(Pos::NONE);
        let number = match weight {
            Weight::Regular => 400,
            Weight::Bold => 700,
        };
        let (lato, _) = font.split(text).map_err(refused)?;
        if !lato.is_empty() {
            let subset = font.subset(text).map_err(refused)?;
            out.rules.push_str(&format!(
                "@font-face{{font-family:\"Lato\";font-weight:{number};src:url(data:font/ttf;base64,{}) format(\"truetype\")}}\n",
                base64(&subset)
            ));
        }
        if let Some(lang) = font.lang()
            && let Some(subset) = font.cjk_subset(text).map_err(refused)?
        {
            out.cjk = Some(lang);
            out.rules.push_str(&format!(
                "@font-face{{font-family:\"{}\";font-weight:{number};src:url(data:font/otf;base64,{}) format(\"opentype\")}}\n",
                cjk::family(lang),
                base64(&subset)
            ));
        }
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

fn rect_attrs(rect: Rect, class: Option<&str>) -> String {
    format!(
        "<rect{} x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
        class_attr(class),
        px(rect.x),
        px(rect.y),
        px(rect.width),
        px(rect.height)
    )
}

/// The stylesheet: the font faces, then one rule per class, the values
/// coming from the style; the rule of the texts only when there are some.
fn stylesheet(style: &Style, faces: &Faces) -> String {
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
    out.push_str(&faces.rules);
    for (class, rule) in rules {
        out.push_str(&format!(".{}{{{rule}}}\n", class.name()));
    }
    if faces.texts {
        out.push_str(&format!(
            ".{}{{fill:{};{}}}\n",
            Class::Text.name(),
            gray(style.ink),
            family(faces.cjk)
        ));
    }
    out.push_str("</style>\n");
    out
}

/// The font of the texts. A font the viewer substitutes for the embedded one,
/// when it ignores it, is kept from kerning and ligatures: the embedded
/// subsets have no table for either. With CJK characters, their font comes
/// second, and the viewer is kept from the spaces it may add between scripts
/// or trim around the punctuation: the widths were measured without.
fn family(cjk: Option<Lang>) -> String {
    let (second, spacing) = match cjk {
        None => (String::new(), ""),
        Some(lang) => (
            format!("\"{}\",", cjk::family(lang)),
            ";text-autospace:no-autospace;text-spacing-trim:space-all",
        ),
    };
    format!(
        "font-family:\"Lato\",{second}sans-serif;font-kerning:none;font-variant-ligatures:none{spacing}"
    )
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

/// A colour as `#rrggbb`.
fn color(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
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
