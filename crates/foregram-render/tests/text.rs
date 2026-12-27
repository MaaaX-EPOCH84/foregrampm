// ForegramPM — tests of the text in the rendering: SVG and PNG golden files, glyphs placed as measured.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop dead: the product's rules do not apply here.
#![allow(clippy::unwrap_used, clippy::panic)]

#[cfg(feature = "cjk")]
use foregram_graph::Lang;
#[cfg(feature = "emoji")]
use foregram_graph::{Emoji, Writing};
use foregram_graph::{Point, Rect};
use foregram_render::{Class, Font, Item, Scene, Shape, Style, Text, Weight};

/// A golden file of this folder.
fn golden(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path} : {e}"))
}

/// Decodes a PNG: dimensions and grey pixels.
fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = ::png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    assert_eq!(info.color_type, ::png::ColorType::Grayscale);
    buffer.truncate(info.buffer_size());
    (info.width, info.height, buffer)
}

/// A text item.
fn text(x: i64, y: i64, size: i64, weight: Weight, text: &str) -> Item {
    Item {
        class: Class::Text,
        shape: Shape::Text(Text {
            origin: Point { x, y },
            size,
            weight,
            text: text.to_string(),
        }),
        title: None,
    }
}

/// A scene of an entity box and its texts: both weights, escapes, spaces
/// kept, composite glyphs, and two texts that are not drawn.
fn scene() -> Scene {
    let view = Rect {
        x: 0,
        y: 0,
        width: 24000,
        height: 9000,
    };
    Scene {
        title: "text".to_string(),
        view,
        items: vec![
            Item {
                class: Class::Sheet,
                shape: Shape::Rect(view),
                title: None,
            },
            Item {
                class: Class::Leaf,
                shape: Shape::Rect(Rect {
                    x: 1000,
                    y: 1000,
                    width: 14000,
                    height: 7000,
                }),
                title: Some("MEMBRE".to_string()),
            },
            text(2000, 2700, 1300, Weight::Bold, "MEMBRE"),
            text(2000, 4300, 1300, Weight::Regular, "#id_membre"),
            text(2000, 5900, 1300, Weight::Regular, "Prénom & nom <x>"),
            text(2000, 7500, 1300, Weight::Regular, "  Œuvre «  Ǻ  »"),
            text(16000, 3000, 2400, Weight::Regular, "0,n"),
            text(16000, 6000, 0, Weight::Regular, "invisible"),
            text(16000, 6000, 1300, Weight::Bold, ""),
        ],
    }
}

#[test]
fn the_text_scene_renders_to_the_golden_svg_and_png() {
    let style = Style::default();
    let svg = scene().svg(&style).unwrap();
    assert_eq!(svg.as_bytes(), golden("text.svg"));
    assert_eq!(svg, scene().svg(&style).unwrap());
    // The PNG is compared by its pixels: the bytes of the encoding are the
    // `png` crate's business.
    let png = scene().png(&style, 2).unwrap();
    assert_eq!(decode(&png), decode(&golden("text.png")));
    assert_eq!(png, scene().png(&style, 2).unwrap());
}

#[test]
fn the_svg_keeps_the_texts_searchable_and_embeds_one_subset_per_weight() {
    let svg = scene().svg(&Style::default()).unwrap();
    // Each drawn text is a `<text>` holding its characters, escaped, spaces
    // kept; the empty one and the one of size zero are not written.
    for line in [
        "<text class=\"text\" x=\"20\" y=\"27\" font-size=\"13\" font-weight=\"700\" xml:space=\"preserve\">MEMBRE</text>",
        "<text class=\"text\" x=\"20\" y=\"59\" font-size=\"13\" xml:space=\"preserve\">Prénom &amp; nom &lt;x&gt;</text>",
        "<text class=\"text\" x=\"20\" y=\"75\" font-size=\"13\" xml:space=\"preserve\">  Œuvre «  Ǻ  »</text>",
    ] {
        assert!(svg.lines().any(|l| l == line), "{line}");
    }
    assert_eq!(svg.matches("<text").count(), 5);
    assert!(!svg.contains("invisible"));
    assert!(svg.contains(
        ".text{fill:#333333;font-family:\"Lato\",sans-serif;font-kerning:none;font-variant-ligatures:none}"
    ));
    // One face per weight, carrying exactly the subset of the characters of
    // that weight.
    let faces: Vec<&str> = svg
        .lines()
        .filter(|l| l.starts_with("@font-face"))
        .collect();
    assert_eq!(faces.len(), 2);
    for (face, (weight, number, chars)) in faces.iter().zip([
        (
            Weight::Regular,
            400,
            "#id_membrePrénom & nom <x>  Œuvre «  Ǻ  »0,n",
        ),
        (Weight::Bold, 700, "MEMBRE"),
    ]) {
        let head = format!(
            "@font-face{{font-family:\"Lato\";font-weight:{number};src:url(data:font/ttf;base64,"
        );
        let data = face
            .strip_prefix(&head)
            .and_then(|f| f.strip_suffix(") format(\"truetype\")}"))
            .unwrap();
        let subset = Font::embedded(weight).unwrap().subset(chars).unwrap();
        assert_eq!(unbase64(data), subset, "{weight:?}");
    }
}

#[test]
fn a_scene_without_a_drawn_text_carries_no_font() {
    let mut scene = scene();
    scene.items.retain(|item| match &item.shape {
        Shape::Text(text) => text.size <= 0 || text.text.is_empty(),
        _ => true,
    });
    let svg = scene.svg(&Style::default()).unwrap();
    assert!(!svg.contains("@font-face") && !svg.contains(".text{") && !svg.contains("<text"));
    // One weight only: one face.
    scene
        .items
        .push(text(1000, 2000, 1300, Weight::Regular, "a"));
    let svg = scene.svg(&Style::default()).unwrap();
    assert_eq!(svg.matches("@font-face").count(), 1);
    assert!(svg.contains("font-weight:400;"));
}

/// The scene of one sheet and the given texts, 30 × 6 px.
fn texts(items: Vec<Item>) -> Scene {
    let view = Rect {
        x: 0,
        y: 0,
        width: 13000,
        height: 3000,
    };
    let mut all = vec![Item {
        class: Class::Sheet,
        shape: Shape::Rect(view),
        title: None,
    }];
    all.extend(items);
    Scene {
        title: "t".to_string(),
        view,
        items: all,
    }
}

#[test]
fn a_text_ends_where_its_width_says() {
    // At 20 px, 2000 hundredths for 2000 font units: a pen position falls on
    // a whole hundredth, so a text cut in two at its measured width draws
    // the same pixels as the whole.
    let style = Style::default();
    let bold = Font::embedded(Weight::Bold).unwrap();
    let width = bold.width("MEMBRE", 2000).unwrap();
    let whole = texts(vec![text(500, 2200, 2000, Weight::Bold, "MEMBRE|")]);
    let cut = texts(vec![
        text(500, 2200, 2000, Weight::Bold, "MEMBRE"),
        text(500 + width, 2200, 2000, Weight::Bold, "|"),
    ]);
    let whole = decode(&whole.png(&style, 4).unwrap());
    assert_eq!(whole, decode(&cut.png(&style, 4).unwrap()));
    // And the ink of the text alone stops before its width: the last
    // glyph's right side bearing is blank.
    let (w, h, pixels) = decode(
        &texts(vec![text(500, 2200, 2000, Weight::Bold, "MEMBRE")])
            .png(&style, 4)
            .unwrap(),
    );
    let last_ink = (0..w)
        .filter(|&x| (0..h).any(|y| pixels[(y * w + x) as usize] < 255))
        .max()
        .unwrap();
    let end = (500 + width) * 4 / 100;
    assert!(i64::from(last_ink) < end, "{last_ink} {end}");
    assert!(i64::from(last_ink) > end - 12, "{last_ink} {end}");
}

/// The first and last rows of a text's ink, in pixels at scale 4.
fn rows(text: Item) -> (i64, i64) {
    let (w, h, pixels) = decode(&texts(vec![text]).png(&Style::default(), 4).unwrap());
    let rows: Vec<u32> = (0..h)
        .filter(|&y| (0..w).any(|x| pixels[(y * w + x) as usize] < 255))
        .collect();
    (i64::from(rows[0]), i64::from(*rows.last().unwrap()) + 1)
}

#[test]
fn the_glyphs_stand_between_the_ascent_and_the_descent() {
    let font = Font::embedded(Weight::Regular).unwrap();
    let (base, size) = (2000, 1300);
    let (top, bottom) = rows(text(500, base, size, Weight::Regular, "ÉÂg|"));
    assert!(top * 100 >= (base - font.ascent(size)) * 4, "{top}");
    assert!(bottom * 100 <= (base + font.descent(size)) * 4, "{bottom}");
    // The accents reach above the capitals, `g` well below the baseline.
    assert!(top * 100 < (base - size * 3 / 4) * 4);
    assert!(bottom * 100 > (base + size / 10) * 4);
    // But a capital with two stacked marks goes past the ascent of `hhea`:
    // a box sized from the ascent alone would cut it.
    let (top, _) = rows(text(500, base, size, Weight::Regular, "Ǻ"));
    assert!(top * 100 < (base - font.ascent(size)) * 4, "{top}");
}

#[test]
fn bold_and_regular_draw_differently() {
    let style = Style::default();
    let regular = texts(vec![text(500, 2200, 1300, Weight::Regular, "MEMBRE")]);
    let bold = texts(vec![text(500, 2200, 1300, Weight::Bold, "MEMBRE")]);
    let ink = |scene: &Scene| {
        decode(&scene.png(&style, 1).unwrap())
            .2
            .iter()
            .map(|&p| u64::from(255 - p))
            .sum::<u64>()
    };
    assert!(ink(&bold) > ink(&regular) * 11 / 10);
}

#[test]
fn a_character_the_font_does_not_draw_is_refused_without_a_position() {
    let style = Style::default();
    let scene = texts(vec![
        text(500, 2200, 1300, Weight::Regular, "ok"),
        text(500, 2200, 1300, Weight::Bold, "xԱ"),
        text(500, 2200, 1300, Weight::Regular, "😀"),
    ]);
    for fault in [
        scene.svg(&style).unwrap_err(),
        scene.png(&style, 1).unwrap_err(),
    ] {
        assert_eq!(fault.code, "FNT001");
        assert!(fault.pos.is_none());
        assert_eq!(
            fault.text(),
            "character U+0531 is not in the embedded fonts"
        );
    }
    // A text that is not drawn is not judged.
    let scene = texts(vec![text(500, 2200, 0, Weight::Regular, "中")]);
    assert!(scene.svg(&style).is_ok());
}

/// A scene of texts across both fonts, in both weights, one character past
/// U+FFFF.
#[cfg(feature = "cjk")]
fn cjk_scene() -> Scene {
    texts(vec![
        text(500, 1300, 1300, Weight::Bold, "顧客 (client)"),
        text(500, 2700, 1300, Weight::Regular, "直骨、한글 かな𠮟 é"),
    ])
}

#[cfg(feature = "cjk")]
#[test]
fn a_scene_in_a_language_renders_to_the_golden_svg_and_png() {
    let style = Style::default();
    let svg = cjk_scene().svg_in(&style, Some(Lang::Ja)).unwrap();
    assert_eq!(svg.as_bytes(), golden("cjk.svg"));
    let png = cjk_scene().png_in(&style, 4, Some(Lang::Ja)).unwrap();
    assert_eq!(decode(&png), decode(&golden("cjk.png")));

    // Two faces a weight, Lato first, then the CJK font under its name.
    let faces: Vec<&str> = svg
        .lines()
        .filter_map(|l| l.strip_prefix("@font-face{font-family:"))
        .map(|l| l.split(";src").next().unwrap())
        .collect();
    assert_eq!(
        faces,
        [
            "\"Lato\";font-weight:400",
            "\"Noto Sans CJK JP\";font-weight:400",
            "\"Lato\";font-weight:700",
            "\"Noto Sans CJK JP\";font-weight:700",
        ]
    );
    assert!(svg.contains(
        "font-family:\"Lato\",\"Noto Sans CJK JP\",sans-serif;font-kerning:none;font-variant-ligatures:none;text-autospace:no-autospace;text-spacing-trim:space-all}"
    ));

    // Each language draws its own forms.
    let mut drawn: Vec<Vec<u8>> = Lang::ALL
        .iter()
        .map(|&lang| decode(&cjk_scene().png_in(&style, 4, Some(lang)).unwrap()).2)
        .collect();
    drawn.sort();
    drawn.dedup();
    assert!(drawn.len() >= 3, "{}", drawn.len());
}

#[cfg(feature = "cjk")]
#[test]
fn a_language_changes_nothing_to_a_text_lato_covers() {
    let style = Style::default();
    for lang in Lang::ALL {
        let svg = scene().svg_in(&style, Some(lang)).unwrap();
        assert_eq!(svg.as_bytes(), golden("text.svg"));
        let png = scene().png_in(&style, 2, Some(lang)).unwrap();
        assert_eq!(decode(&png), decode(&golden("text.png")));
    }
    // A text the CJK font draws alone embeds no font of Latin letters.
    let scene = texts(vec![text(500, 2200, 1300, Weight::Regular, "中")]);
    let svg = scene.svg_in(&style, Some(Lang::Ko)).unwrap();
    assert_eq!(svg.matches("@font-face").count(), 1);
    assert!(svg.contains("@font-face{font-family:\"Noto Sans CJK KR\""));
}

#[cfg(feature = "cjk")]
#[test]
fn an_ideograph_is_drawn_where_its_width_says() {
    // `口` is a frame inside the em: 20 px wide at 20 px, its ink inside,
    // and a text after it starts at its advance.
    let style = Style::default();
    let png = |items| {
        let scene = texts(items);
        decode(&scene.png_in(&style, 4, Some(Lang::Ja)).unwrap())
    };
    let whole = png(vec![text(500, 2200, 2000, Weight::Regular, "口|口")]);
    let bar = Font::embedded(Weight::Regular).unwrap();
    let bar = bar.width("|", 2000).unwrap();
    let cut = png(vec![
        text(500, 2200, 2000, Weight::Regular, "口"),
        text(2500, 2200, 2000, Weight::Regular, "|"),
        text(2500 + bar, 2200, 2000, Weight::Regular, "口"),
    ]);
    assert_eq!(whole, cut);
    let (w, h, pixels) = png(vec![text(500, 2200, 2000, Weight::Regular, "口")]);
    let ink = |x: u32, y: u32| pixels[(y * w + x) as usize] < 255;
    let columns: Vec<u32> = (0..w).filter(|&x| (0..h).any(|y| ink(x, y))).collect();
    let rows: Vec<u32> = (0..h).filter(|&y| (0..w).any(|x| ink(x, y))).collect();
    assert!(
        columns[0] > 20 && *columns.last().unwrap() < 100,
        "{columns:?}"
    );
    assert!(
        rows[0] > 88 - 80 && *rows.last().unwrap() < 88 + 10,
        "{rows:?}"
    );
    // A frame: its middle is empty.
    assert!(!ink(60, 58));
}

/// A scene of emoji and text: a solid, gradients, a flag and its folds, a
/// sequence, one in the ink of the text whatever the drawing asks.
#[cfg(feature = "emoji")]
fn emoji_scene() -> Scene {
    texts(vec![
        text(500, 1300, 1300, Weight::Bold, "Go 🚀 & 🇫🇷!"),
        text(500, 2700, 1300, Weight::Regular, "🚀 1️⃣ ©⚠\u{FE0E}👩🏽‍💻é"),
    ])
}

#[cfg(feature = "emoji")]
const INK: Writing = Writing {
    lang: None,
    emoji: Emoji::Mono,
};

#[cfg(feature = "emoji")]
#[test]
fn a_scene_with_emoji_renders_to_the_golden_svg_and_png() {
    let style = Style::default();
    for (writing, name) in [(Writing::default(), "emoji"), (INK, "emoji-mono")] {
        let svg = emoji_scene().svg_with(&style, writing).unwrap();
        assert_eq!(svg.as_bytes(), golden(&format!("{name}.svg")), "{name}");
        let png = emoji_scene().png_with(&style, 4, writing).unwrap();
        assert_eq!(decode(&png), decode(&golden(&format!("{name}.png"))));
    }
    // In colour is what a scene does by itself.
    let svg = emoji_scene().svg(&style).unwrap();
    assert_eq!(svg.as_bytes(), golden("emoji.svg"));
}

#[cfg(feature = "emoji")]
#[test]
fn an_emoji_stays_in_the_text_under_its_shape() {
    let svg = emoji_scene().svg(&Style::default()).unwrap();
    // The characters of each line, tags out, are those of its text.
    let texts: Vec<String> = svg
        .lines()
        .filter(|l| l.starts_with("<text"))
        .map(|l| {
            let mut out = String::new();
            for part in l.split('<') {
                out.push_str(part.split_once('>').map_or("", |(_, rest)| rest));
            }
            out
        })
        .collect();
    assert_eq!(texts, ["Go 🚀 &amp; 🇫🇷!", "🚀 1️⃣ ©⚠\u{FE0E}👩🏽‍💻é"]);
    // Defined once each, before the items, and used where the pen stands.
    assert_eq!(svg.matches("<defs>").count(), 1);
    let ids: Vec<&str> = svg
        .lines()
        .filter_map(|l| l.strip_prefix("<g id=\"")?.strip_suffix("\">"))
        .collect();
    assert_eq!(
        ids,
        [
            "emoji-1f1eb-1f1f7",
            "emoji-1f469-1f3fd-200d-1f4bb",
            "emoji-1f680",
            "emoji-31-20e3",
            "emoji-mono-26a0",
        ]
    );
    assert_eq!(svg.matches("xlink:href=\"#emoji-1f680\"").count(), 2);
    assert_eq!(svg.matches("<use ").count(), 6);
    let bold = Font::embedded(Weight::Bold).unwrap();
    let x = 500 + bold.width("Go ", 1300).unwrap();
    let place = format!(
        "<use class=\"text\" xlink:href=\"#emoji-1f680\" transform=\"translate({}.{:02} 13) scale(0.0126953125)\"/>",
        x / 100,
        x % 100
    );
    assert!(svg.contains(&place), "{place}");
    // Every reference inside has its definition.
    for part in svg.split("url(#").skip(1) {
        let id = part.split(')').next().unwrap();
        assert!(svg.contains(&format!(" id=\"{id}\"")), "{id}");
    }
}

#[cfg(feature = "emoji")]
#[test]
fn a_text_of_emoji_alone_embeds_no_font() {
    let scene = texts(vec![text(500, 2200, 1300, Weight::Regular, "🚀")]);
    let svg = scene.svg_with(&Style::default(), INK).unwrap();
    assert!(!svg.contains("@font-face") && !svg.contains("base64"));
    // The rule of the texts stays: it gives the emoji its ink.
    assert!(svg.contains(".text{fill:#333333;"), "{svg}");
}

#[cfg(feature = "emoji")]
#[test]
fn a_text_goes_on_after_an_emoji_where_its_width_says() {
    let style = Style::default();
    for writing in [Writing::default(), INK] {
        let font = Font::embedded_with(Weight::Regular, writing).unwrap();
        // 1024 hundredths: an advance of each font is whole at that size.
        let after = font.width("🚀", 1024).unwrap();
        let png = |items| decode(&texts(items).png_with(&style, 4, writing).unwrap());
        let whole = png(vec![text(500, 2200, 1024, Weight::Regular, "🚀|")]);
        let cut = png(vec![
            text(500, 2200, 1024, Weight::Regular, "🚀"),
            text(500 + after, 2200, 1024, Weight::Regular, "|"),
        ]);
        assert_eq!(whole, cut);
        // An emoji past the edges of the sheet is cut to it.
        let out = png(vec![
            text(-700, 400, 2000, Weight::Regular, "🇫🇷"),
            text(12500, 3400, 2000, Weight::Regular, "🚀"),
            text(90000, 90000, 2000, Weight::Regular, "🚀"),
        ]);
        assert!(out.2.iter().any(|&p| p < 255));
    }
}

#[cfg(feature = "emoji")]
#[test]
fn an_emoji_the_ink_has_not_is_refused_by_both_outputs() {
    let style = Style::default();
    let scene = texts(vec![text(500, 2200, 1300, Weight::Regular, "ok 🫩")]);
    assert!(scene.svg(&style).is_ok());
    for fault in [
        scene.svg_with(&style, INK).unwrap_err(),
        scene.png_with(&style, 1, INK).unwrap_err(),
    ] {
        assert_eq!(fault.code, "FNT004");
        assert!(fault.text().starts_with("the monochrome emoji font "));
    }
}

/// Base 64 back to bytes, standard alphabet, padded.
fn unbase64(text: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    assert_eq!(text.len() % 4, 0);
    let mut out = Vec::new();
    for chunk in text.as_bytes().chunks(4) {
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        let mut n: u32 = 0;
        for &c in chunk {
            let v = if c == b'=' {
                0
            } else {
                alphabet.iter().position(|&a| a == c).unwrap() as u32
            };
            n = n << 6 | v;
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend(&bytes[..3 - pad]);
    }
    out
}
