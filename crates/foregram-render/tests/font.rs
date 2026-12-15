// ForegramPM — tests of the embedded font: widths, coverage, subsets.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop short: the product rules do not apply here.
#![allow(clippy::unwrap_used, clippy::panic)]

use foregram_graph::{Catalog, Pos};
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
    // `fonts/SHA256SUMS`; here, that the list names both fonts and the
    // licence, and nothing else.
    let sums = include_str!("../fonts/SHA256SUMS");
    let names: Vec<&str> = sums
        .lines()
        .map(|l| l.split_whitespace().nth(1).unwrap())
        .collect();
    assert_eq!(names, ["Lato-Bold.ttf", "Lato-Regular.ttf", "OFL.txt"]);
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
        font.uncovered("a中b😀"),
        [uncovered(1, '中', false), uncovered(3, '😀', false)]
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
    for code in 0..=0x10FFFF {
        let Some(c) = char::from_u32(code) else {
            continue;
        };
        let text = c.to_string();
        assert_eq!(regular.uncovered(&text), bold.uncovered(&text), "{text:?}");
        if regular.uncovered(&text).is_empty() {
            covered += 1;
        }
    }
    // 2164 characters mapped, less U+0000 and 136 combining marks.
    assert_eq!(covered, 2027);
}

#[test]
fn the_refusal_names_the_code_point() {
    let at = Pos { line: 3, col: 7 };
    let diag = uncovered(0, '中', false).diagnostic(at);
    assert_eq!(diag.code, "FNT001");
    assert_eq!(diag.pos, at);
    assert_eq!(
        diag.render(Catalog::english()),
        "3:7: error[FNT001]: character U+4E2D is not in the embedded font, Lato 2.015"
    );
    let diag = uncovered(1, '\u{301}', true).diagnostic(at);
    assert_eq!(diag.code, "FNT001");
    assert_eq!(
        diag.render(Catalog::french()),
        "3:7: erreur[FNT001]\u{a0}: la marque combinante U+0301 ne se place pas sans mise en forme\u{a0}: écrire le caractère précomposé"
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
