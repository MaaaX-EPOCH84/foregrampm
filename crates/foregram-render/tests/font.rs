// ForegramPM — tests of the embedded font: widths, coverage, subsets.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop short: the product rules do not apply here.
#![allow(clippy::unwrap_used, clippy::panic)]

use foregram_graph::{Catalog, Emoji, Lang, Pos, Writing};
use foregram_render::{Font, Uncovered, Weight};

fn regular() -> Font {
    Font::embedded(Weight::Regular).unwrap()
}

fn bold() -> Font {
    Font::embedded(Weight::Bold).unwrap()
}

#[test]
fn both_weights_read() {
    for weight in Weight::ALL {
        Font::embedded(weight).unwrap();
    }
}

#[test]
fn the_files_are_those_of_the_release() {
    // The fingerprints are checked by `scripts/check.sh` against
    // `fonts/SHA256SUMS`; here, that the list names the fonts and their
    // licences, and nothing else.
    let sums = include_str!("../fonts/SHA256SUMS");
    let names: Vec<&str> = sums
        .lines()
        .map(|l| l.split_whitespace().nth(1).unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Lato-Bold.ttf",
            "Lato-Regular.ttf",
            "Noto-COLRv1.ttf",
            "NotoEmoji[wght].ttf",
            "NotoSansCJK-Bold.ttc",
            "NotoSansCJK-Regular.ttc",
            "OFL-NotoColorEmoji.txt",
            "OFL-NotoEmoji.txt",
            "OFL-NotoSansCJK.txt",
            "OFL.txt"
        ]
    );
    // The documentation shows the list as it is.
    let doc = std::fs::read_to_string(format!(
        "{}/../../docs/exchange-format.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert!(doc.contains(&format!("```\n{sums}```")));
    let ofl = include_str!("../fonts/OFL.txt");
    assert!(ofl.contains("SIL OPEN FONT LICENSE Version 1.1"));
    assert!(ofl.contains("Reserved Font Name Lato"));
    for ofl in [
        include_str!("../fonts/OFL-NotoSansCJK.txt"),
        include_str!("../fonts/OFL-NotoColorEmoji.txt"),
        include_str!("../fonts/OFL-NotoEmoji.txt"),
    ] {
        assert!(ofl.contains("SIL OPEN FONT LICENSE Version 1.1"));
    }
}

#[test]
fn widths_are_the_advances_scaled_and_rounded_once() {
    // Expected values from the advances of `hmtx`, read by another tool:
    // `(units × size + 1000) / 2000`, units per em 2000.
    let font = regular();
    for (text, units, at_13px) in [
        ("MEMBRE", 8570, 5571),
        ("gestion des prêts", 14963, 9726),
        ("#id_membre", 10928, 7103),
        ("0,n", 2730, 1775),
        ("A", 1354, 880),
        ("Œuvre — « été »", 14293, 9290),
        (" ", 512, 333),
    ] {
        assert_eq!(font.width(text, 1300), Ok(at_13px), "{text}");
        // At the size of the em, the width is the advances themselves.
        assert_eq!(font.width(text, 2000), Ok(units), "{text}");
    }
    let font = bold();
    assert_eq!(font.width("MEMBRE", 1300), Ok(5644));
    assert_eq!(font.width("gestion des prêts", 1300), Ok(9853));
    assert_eq!(font.width(" ", 1300), Ok(316));
}

#[test]
fn rounding_is_to_the_nearest_a_half_up() {
    let font = regular();
    // A: 1354 units. 1354 × 1 / 2000 = 0.677 → 1; × 3 = 2.031 → 2.
    assert_eq!(font.width("A", 1), Ok(1));
    assert_eq!(font.width("A", 3), Ok(2));
    // Space: 512 units; × 125 / 2000 = 32 exactly; × 1 = 0.256 → 0.
    assert_eq!(font.width(" ", 125), Ok(32));
    assert_eq!(font.width(" ", 1), Ok(0));
    // 1354 × 5 / 2000 = 3.385 → 3; two A: 6.77 → 7, rounded once and not twice.
    assert_eq!(font.width("A", 5), Ok(3));
    assert_eq!(font.width("AA", 5), Ok(7));
    assert_eq!(font.width("", 1300), Ok(0));
    assert_eq!(font.width("A", 0), Ok(0));
}

#[test]
fn ascent_and_descent_come_from_hhea() {
    for font in [regular(), bold()] {
        assert_eq!(font.ascent(2000), 1974);
        assert_eq!(font.descent(2000), 426);
        // 1974 × 1300 / 2000 = 1283.1; 426 × 1300 / 2000 = 276.9.
        assert_eq!(font.ascent(1300), 1283);
        assert_eq!(font.descent(1300), 277);
    }
}

#[test]
fn the_ink_goes_beyond_the_ascent_and_the_descent() {
    // The highest character drawn is U+1E4C, an O under a tilde and an
    // acute; the lowest a modifier letter, U+02F2 or U+02F1. Read from the
    // glyph boxes of the release by another reader: 2126 and -515 units in
    // the regular, 2156 and -540 in the bold.
    assert_eq!(regular().ink_ascent(2000), 2126);
    assert_eq!(regular().ink_descent(2000), 515);
    assert_eq!(bold().ink_ascent(2000), 2156);
    assert_eq!(bold().ink_descent(2000), 540);
    // 2156 × 1200 / 2000 = 1293.6.
    assert_eq!(bold().ink_ascent(1200), 1294);
    for font in [regular(), bold()] {
        assert!(font.ink_ascent(2000) > font.ascent(2000));
        assert!(font.ink_descent(2000) > font.descent(2000));
    }
}

fn uncovered(index: usize, char: char, combining: bool) -> Uncovered {
    Uncovered {
        index,
        char,
        combining,
    }
}

#[test]
fn a_character_outside_lato_is_uncovered_with_its_rank() {
    let font = regular();
    assert_eq!(font.uncovered("MEMBRE été « ok » — 0,n"), []);
    assert_eq!(
        font.uncovered("a中bก"),
        [uncovered(1, '中', false), uncovered(3, 'ก', false)]
    );
    assert_eq!(font.width("ab中", 1300), Err(uncovered(2, '中', false)));
    assert_eq!(font.subset("中").unwrap_err(), uncovered(0, '中', false));
}

#[test]
fn control_characters_and_combining_marks_are_uncovered() {
    let font = regular();
    // Lato maps U+0000, but a control character is never drawn; tab and
    // line feed, which a string may hold, are not mapped.
    assert_eq!(
        font.uncovered("\0\t\n"),
        [
            uncovered(0, '\0', false),
            uncovered(1, '\t', false),
            uncovered(2, '\n', false)
        ]
    );
    // Mapped, but placed only by the font's layout tables.
    assert_eq!(font.uncovered("e\u{301}"), [uncovered(1, '\u{301}', true)]);
    for c in [
        '\u{300}', '\u{36F}', '\u{483}', '\u{489}', '\u{1DC0}', '\u{20DD}', '\u{FE23}',
    ] {
        assert_eq!(font.uncovered(&c.to_string()), [uncovered(0, c, true)]);
    }
    // Lato does not map U+0487: refused, but not as a mark it holds.
    assert_eq!(font.uncovered("\u{487}"), [uncovered(0, '\u{487}', false)]);
    // The precomposed letter is drawn.
    assert_eq!(font.uncovered("é"), []);
}

#[test]
fn both_weights_cover_the_same_characters() {
    let (regular, bold) = (regular(), bold());
    let mut covered = 0;
    // A thousand characters a text: the refusals of each are compared. A
    // space parts them, so that no two make an emoji.
    let all: Vec<char> = ('\0'..=char::MAX).collect();
    for part in all.chunks(1000) {
        let text: String = part.iter().flat_map(|&c| [c, ' ']).collect();
        let refused = regular.uncovered(&text);
        assert_eq!(refused, bold.uncovered(&text));
        covered += part.len() - refused.len();
    }
    // 2164 characters mapped, less U+0000 and 136 combining marks.
    assert_eq!(covered, 2026 + if EMOJI { 1409 - 13 } else { 0 });
}

/// Whether this build holds the emoji fonts: 1409 characters are an emoji
/// by themselves, 13 of which Lato draws.
const EMOJI: bool = cfg!(feature = "emoji");

#[test]
fn the_refusal_names_the_code_point() {
    let at = Pos { line: 3, col: 7 };
    let diag = uncovered(0, 'Ա', false).diagnostic(at);
    assert_eq!(diag.code, "FNT001");
    assert_eq!(diag.pos, at);
    assert_eq!(
        diag.render(Catalog::english()),
        "3:7: error[FNT001]: character U+0531 is not in the embedded fonts"
    );
    let diag = uncovered(1, '\u{301}', true).diagnostic(at);
    assert_eq!(diag.code, "FNT001");
    assert_eq!(
        diag.render(Catalog::french()),
        "3:7: erreur[FNT001]\u{a0}: la marque combinante U+0301 ne se place pas sans mise en forme\u{a0}: écrire le caractère précomposé"
    );
}

#[test]
fn a_script_left_out_is_refused_by_its_name_and_why() {
    let at = Pos { line: 3, col: 7 };
    let refused = |c| uncovered(0, c, false).diagnostic(at);
    for (c, text) in [
        (
            'ก',
            "3:7: error[FNT006]: the Thai script is not drawn, first at character U+0E01: the shape or the place of its letters depends on their neighbours",
        ),
        (
            'ב',
            "3:7: error[FNT006]: the Hebrew script is not drawn, first at character U+05D1: it is written from right to left",
        ),
        (
            'ب',
            "3:7: error[FNT006]: the Arabic script is not drawn, first at character U+0628: it is written from right to left, and the shape of its letters depends on their neighbours",
        ),
    ] {
        let diag = refused(c);
        assert_eq!((diag.code, diag.pos), ("FNT006", at));
        assert_eq!(diag.render(Catalog::english()), text);
    }
    assert_eq!(
        refused('ब').render(Catalog::french()),
        "3:7: erreur[FNT006]\u{a0}: l'écriture Devanagari (nom Unicode) n'est pas dessinée, premier caractère U+092C\u{a0}: la forme ou la place de ses lettres dépend de leurs voisines"
    );
    // The baht sign is in the block of Thai, and Lato has it.
    assert_eq!(regular().uncovered("฿"), []);
}

#[test]
fn a_character_that_turns_the_text_is_refused() {
    // A browser obeys U+200F, which Lato maps, and moves what follows it.
    for c in ['\u{200F}', '\u{202A}', '\u{202E}', '\u{2066}', '\u{2069}'] {
        for lang in std::iter::once(None).chain(Lang::ALL.map(Some)) {
            let font = Font::embedded_in(Weight::Regular, lang).unwrap();
            assert_eq!(font.uncovered(&format!("a{c}")), [uncovered(1, c, false)]);
        }
        let diag = uncovered(1, c, false).diagnostic(Pos::NONE);
        assert_eq!(
            (diag.code, diag.message.key),
            ("FNT001", "FNT001.direction")
        );
    }
    assert_eq!(
        uncovered(0, '\u{200F}', false).diagnostic(Pos::NONE).text(),
        "character U+200F changes the direction of the text, which is drawn from left to right only: remove it"
    );
}

#[test]
fn a_file_is_told_once_of_what_one_answer_settles() {
    let font = regular();
    // Two scripts, two characters without a font, two marks.
    let text = "بب ก Ա ب กก Ա e\u{301}e\u{301}";
    let refused = |uncovered: Uncovered| {
        let col = u32::try_from(uncovered.index).unwrap() + 1;
        font.refusal(text, uncovered, Pos { line: 1, col })
    };
    let mut diags: Vec<_> = font.uncovered(text).into_iter().map(refused).collect();
    assert_eq!(diags.len(), 10);
    Font::first_refusals(&mut diags);
    let kept: Vec<_> = diags.iter().map(|d| (d.message.key, d.pos.col)).collect();
    assert_eq!(
        kept,
        [
            ("FNT006.both", 1),
            ("FNT006", 4),
            ("FNT001", 6),
            ("FNT001", 13),
            ("FNT001.combining", 16),
            ("FNT001.combining", 18)
        ]
    );
}

#[test]
fn a_subset_is_the_same_bytes_every_time_and_whatever_the_order() {
    let font = regular();
    let one = font.subset("gestion des prêts").unwrap();
    assert_eq!(one, font.subset("gestion des prêts").unwrap());
    // The characters, not their order or repetition, make the subset.
    assert_eq!(one, font.subset("prêts gestion des des").unwrap());
    assert_ne!(one, font.subset("gestion des prets").unwrap());
    assert_ne!(one, bold().subset("gestion des prêts").unwrap());
}

#[test]
fn a_subset_is_a_truetype_file_with_ten_tables() {
    let font = regular();
    let subset = font.subset("MEMBRE").unwrap();
    assert_eq!(&subset[..4], &[0, 1, 0, 0]);
    assert_eq!(u16::from_be_bytes([subset[4], subset[5]]), 10);
    let tags: Vec<&[u8]> = (0..10).map(|i| &subset[12 + 16 * i..16 + 16 * i]).collect();
    assert_eq!(
        tags,
        [
            &b"OS/2"[..],
            b"cmap",
            b"glyf",
            b"head",
            b"hhea",
            b"hmtx",
            b"loca",
            b"maxp",
            b"name",
            b"post"
        ]
    );
    // The whole file sums to the magic number, as the format requires.
    let sum = subset.chunks(4).fold(0u32, |sum, w| {
        sum.wrapping_add(u32::from_be_bytes([w[0], w[1], w[2], w[3]]))
    });
    assert_eq!(sum, 0xB1B0_AFBA);
    // Far smaller than the font it comes from.
    assert!(subset.len() < 8_000, "{}", subset.len());
}

/// A character of the CJK font lacks a language, or the font itself in a
/// build without the feature.
#[test]
fn a_cjk_character_without_a_language_says_what_it_lacks() {
    let at = Pos { line: 3, col: 7 };
    let refused = |c| uncovered(0, c, false).diagnostic(at);
    if cfg!(feature = "cjk") {
        for c in ['中', 'あ', '한', '、', '𠮟', '✓'] {
            assert_eq!(refused(c).code, "FNT002", "{c}");
        }
        assert_eq!(
            refused('中').render(Catalog::english()),
            "3:7: error[FNT002]: character U+4E2D takes the CJK font, whose forms depend on the language: `@lang` declares one of `ja`, `zh-Hans`, `zh-Hant`, `ko`"
        );
    } else {
        for c in ['中', 'あ', '한', '、', '𠮟'] {
            assert_eq!(refused(c).code, "FNT003", "{c}");
        }
        assert_eq!(
            refused('中').render(Catalog::english()),
            "3:7: error[FNT003]: character U+4E2D takes the CJK font, which this build does not hold (Cargo feature `cjk`)"
        );
        // A language changes nothing there, and Lato is as without one.
        let font = Font::embedded_in(Weight::Regular, Some(Lang::Ja)).unwrap();
        assert_eq!(font.uncovered("a中"), [uncovered(1, '中', false)]);
        assert_eq!(font.cjk_subset("a").unwrap(), None);
    }
}

#[test]
fn the_marks_and_the_letters_only_shaping_places_are_refused_in_every_language() {
    // The voiced mark of kana, a tone mark, the letters `한` is made of.
    for lang in std::iter::once(None).chain(Lang::ALL.map(Some)) {
        let font = Font::embedded_in(Weight::Regular, lang).unwrap();
        for c in ['\u{3099}', '\u{302A}', '\u{1112}', '\u{1161}', '\u{11AB}'] {
            assert_eq!(font.uncovered(&c.to_string()), [uncovered(0, c, true)]);
        }
        assert_eq!(font.uncovered("\u{7}"), [uncovered(0, '\u{7}', false)]);
    }
}

fn written(emoji: Emoji) -> Font {
    let writing = Writing { lang: None, emoji };
    Font::embedded_with(Weight::Regular, writing).unwrap()
}

#[cfg(not(feature = "emoji"))]
#[test]
fn an_emoji_in_a_build_without_its_fonts_says_what_it_lacks() {
    let at = Pos { line: 3, col: 7 };
    for emoji in Emoji::ALL {
        let font = written(emoji);
        // Lato keeps its own, unless the colours are asked for.
        assert_eq!(font.uncovered("© ↔ ☀\u{FE0E}"), []);
        let text = "a👩\u{200D}💻 ©\u{FE0F}";
        let refused = font.uncovered(text);
        assert_eq!(
            refused,
            [uncovered(1, '👩', false), uncovered(5, '©', false)]
        );
        for diag in [
            refused[0].diagnostic(at),
            font.refusal(text, refused[0], at),
        ] {
            assert_eq!(diag.code, "FNT005");
            assert_eq!(
                diag.render(Catalog::english()),
                "3:7: error[FNT005]: emoji U+1F469 takes the emoji fonts, which this build does not hold (Cargo feature `emoji`)"
            );
        }
    }
}

#[cfg(feature = "emoji")]
mod emoji {
    use super::*;

    /// The first refusal of a text, as the English catalogue says it.
    fn refusal(font: &Font, text: &str) -> (usize, &'static str, String) {
        let refused = font.uncovered(text)[0];
        let diag = font.refusal(text, refused, Pos::NONE);
        let said = diag.text();
        (refused.index, diag.code, said)
    }

    #[test]
    fn an_emoji_is_one_advance_whatever_its_characters() {
        // The advances of the fonts: 1275 units of 1024 to the em in
        // colour, 2600 of 2048 in one ink.
        let (color, mono) = (written(Emoji::Color), written(Emoji::Mono));
        for text in ["🚀", "🇫🇷", "1\u{20E3}", "👩\u{200D}💻", "👍🏽"] {
            assert_eq!(color.width(text, 1024), Ok(1275), "{text}");
            assert_eq!(mono.width(text, 2048), Ok(2600), "{text}");
        }
        assert_eq!(color.width("🚀🚀", 1024), Ok(2550));
        // With Lato, one sum and one rounding: 1354 / 2000 + 1275 / 1024
        // at 13 px is 8.801 + 16.187, 2498.7 hundredths.
        assert_eq!(color.width("A🚀", 1300), Ok(2499));
        assert_eq!(bold().width("🚀", 1300), regular().width("🚀", 1300));
        // The line is as high as ever, and the ink inside that of Lato.
        assert_eq!(color.ascent(1300), 1283);
        assert_eq!(color.ink_ascent(2000), 2126);
    }

    #[test]
    fn the_selector_wins_over_the_drawing_and_lato_over_the_emoji_fonts() {
        let (color, mono) = (written(Emoji::Color), written(Emoji::Mono));
        let (in_color, in_ink) = (Ok(1245), Ok(1270));
        for font in [&color, &mono] {
            // At 1000 units: 1275 / 1024 and 2600 / 2048.
            assert_eq!(font.width("⚠\u{FE0F}", 1000), in_color);
            assert_eq!(font.width("⚠\u{FE0E}", 1000), in_ink);
            assert_eq!(font.width("©\u{FE0F}", 1000), in_color);
            // Lato's own sign, with the text selector or none.
            let own = font.width("©", 1000);
            assert_ne!(own, in_color);
            assert_eq!(font.width("©\u{FE0E}", 1000), own);
        }
        assert_eq!(color.width("⚠", 1000), in_color);
        assert_eq!(mono.width("⚠", 1000), in_ink);
    }

    #[test]
    fn an_emoji_the_font_lacks_is_refused_whole_and_told() {
        let (color, mono) = (written(Emoji::Color), written(Emoji::Mono));
        // In colour every character has its emoji, not every sequence.
        assert_eq!(color.uncovered("🫩 🚀"), []);
        assert_eq!(
            refusal(&color, "a 🚀\u{200D}🚀!"),
            (
                2,
                "FNT004",
                "the colour emoji font has no emoji for this sequence of 3 characters, from U+1F680"
                    .to_string()
            )
        );
        assert_eq!(color.uncovered("🚀\u{200D}🚀!").len(), 1);
        assert_eq!(refusal(&color, "🇫").1, "FNT004");
        assert_eq!(
            refusal(&mono, "é🫩"),
            (
                1,
                "FNT004",
                "the monochrome emoji font has no emoji U+1FAE9: U+FE0F after it, or `@emoji color`, shows it in colour"
                    .to_string()
            )
        );
        assert_eq!(mono.uncovered("🫩\u{FE0F}"), []);
        assert!(refusal(&mono, "🚀\u{200D}🚀").2.contains("sequence of 3"));
        assert_eq!(refusal(&color, "🫩\u{FE0E}").1, "FNT004");
        // A selector after a character that is no emoji is refused itself; a
        // joiner with nothing to join, with the emoji before it.
        assert_eq!(
            color.uncovered("1\u{FE0F}"),
            [uncovered(1, '\u{FE0F}', false)]
        );
        assert_eq!(refusal(&color, "1\u{FE0F}").1, "FNT001");
        assert_eq!(color.uncovered("🚀\u{200D}x"), [uncovered(0, '🚀', false)]);
        assert_eq!(refusal(&color, "🚀\u{200D}x").1, "FNT004");
        // Without the text, the refusal knows the character alone.
        let alone = uncovered(0, '🫩', false).diagnostic(Pos::NONE);
        assert_eq!(alone.code, "FNT004");
        assert_eq!(alone.text(), "the colour emoji font has no emoji U+1FAE9");
    }

    #[test]
    fn a_subset_leaves_the_emoji_out() {
        let font = regular();
        assert_eq!(font.subset("ab🚀 1\u{FE0F}\u{20E3}"), font.subset("ab "));
        assert_eq!(font.cjk_subset("🚀"), Ok(None));
    }

    #[test]
    fn a_language_changes_nothing_to_an_emoji() {
        // The CJK font has a glyph for some, `☎` for one: never taken.
        for lang in Lang::ALL {
            let font = Font::embedded_in(Weight::Bold, Some(lang)).unwrap();
            assert_eq!(font.width("☎㊗", 1024), Ok(2550));
            assert_eq!(font.cjk_subset("☎㊗"), Ok(None));
        }
    }
}

#[cfg(feature = "cjk")]
mod cjk {
    use super::*;

    fn font(lang: Lang) -> Font {
        Font::embedded_in(Weight::Regular, Some(lang)).unwrap()
    }

    #[test]
    fn a_text_is_measured_across_both_fonts_and_rounded_once() {
        let font = font(Lang::Ja);
        // 1000 units to the em against Lato's 2000: an ideograph is the em.
        assert_eq!(font.width("中文", 1300), Ok(2600));
        // `A` is 1354 units of Lato, a syllable of hangul 920 of its font.
        assert_eq!(font.width("A한", 2000), Ok(1354 + 1840));
        // (1354 + 2000) × 1300 / 2000 = 2180.1.
        assert_eq!(font.width("A中", 1300), Ok(2180));
        // Lato's own characters are measured as without the language.
        let lato = regular();
        let text = "Œuvre — « été » · 0,n €";
        assert_eq!(font.width(text, 1300), lato.width(text, 1300));
        assert_eq!(font.ascent(1300), lato.ascent(1300));
        assert_eq!(font.descent(1300), lato.descent(1300));
        assert_eq!(font.subset(text), lato.subset(text));
        assert_eq!(font.cjk_subset(text), Ok(None));
    }

    #[test]
    fn a_language_without_the_character_still_refuses_it() {
        assert_eq!(
            font(Lang::Ko).uncovered("中ก文"),
            [uncovered(1, 'ก', false)]
        );
        assert_eq!(
            font(Lang::Ko).cjk_subset("中ก"),
            Err(uncovered(1, 'ก', false))
        );
    }

    #[test]
    fn both_fonts_and_both_weights_cover_the_same_characters() {
        let fonts = Weight::ALL.map(|w| Font::embedded_in(w, Some(Lang::ZhHant)).unwrap());
        let mut covered = 0;
        // A thousand characters a text: the refusals of each are compared.
        let all: Vec<char> = ('\0'..=char::MAX).collect();
        for part in all.chunks(1000) {
            let text: String = part.iter().flat_map(|&c| [c, ' ']).collect();
            let [regular, bold] = fonts.each_ref().map(|font| font.uncovered(&text));
            assert_eq!(regular, bold);
            covered += part.len() - regular.len();
        }
        // 2026 of Lato, 44221 only the CJK font maps, less its 366 marks
        // and conjoining letters, and the 62 of them that are an emoji,
        // which only the emoji fonts draw.
        let emoji = if EMOJI { 1409 - 13 } else { 0 };
        assert_eq!(covered, 2026 + 44221 - MARKS - 62 + emoji);
    }

    /// The marks and conjoining letters of the CJK font.
    const MARKS: usize = 366;

    #[test]
    fn each_language_draws_its_own_form() {
        // `直` has a form of its own in three languages at least; kana and
        // hangul are the same in all.
        let subsets = |text: &str| -> Vec<Vec<u8>> {
            let mut all: Vec<Vec<u8>> = Lang::ALL
                .iter()
                .map(|&lang| outlines(&font(lang).cjk_subset(text).unwrap().unwrap()))
                .collect();
            all.sort();
            all.dedup();
            all
        };
        assert!(subsets("直").len() >= 2);
        assert!(subsets("、").len() >= 2);
        assert_eq!(subsets("アあ한글").len(), 1);
    }

    /// The `CFF ` table of a font file, its first by tag.
    fn outlines(font: &[u8]) -> Vec<u8> {
        assert_eq!(&font[12..16], b"CFF ");
        let word = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().unwrap()) as usize;
        font[word(20)..word(20) + word(24)].to_vec()
    }

    #[test]
    fn a_cjk_subset_is_the_same_bytes_whatever_the_order_and_sums_right() {
        let font = font(Lang::Ja);
        let one = font.cjk_subset("顧客 client 番号").unwrap().unwrap();
        assert_eq!(font.cjk_subset("番号号顧客").unwrap().unwrap(), one);
        assert_ne!(font.cjk_subset("番号").unwrap().unwrap(), one);
        assert_eq!(&one[..6], b"OTTO\0\x09");
        let sum = one.chunks(4).fold(0u32, |sum, w| {
            sum.wrapping_add(u32::from_be_bytes([w[0], w[1], w[2], w[3]]))
        });
        assert_eq!(sum, 0xB1B0_AFBA);
        assert!(one.len() < 8_000, "{}", one.len());
    }
}
