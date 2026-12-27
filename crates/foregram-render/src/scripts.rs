// ForegramPM — the scripts left out: right-to-left, or drawn by shaping only.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which characters belong to a script that a font alone would not be
//! enough to draw. The drawing sets one glyph after the other, from left to
//! right, each by its character: it has no bidirectional algorithm, and
//! reads no layout table of a font. A character of these scripts is
//! refused by the name of its script; one of the others, Armenian or
//! Georgian, only lacks a font, and is refused by itself.

/// Why a script is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    /// The shape or the place of its letters depends on their neighbours.
    Shaping,
    /// It is written from right to left.
    RightToLeft,
    /// Both.
    Both,
}

use Reason::{Both, RightToLeft, Shaping};

/// The scripts left out, by the data of Unicode 18.0: from right to left,
/// a script with characters of bidirectional class `R` or `AL`; by shaping,
/// one with characters of joining type `D`, `R` or `L`, or with a dependent
/// vowel (`Indic_Syllabic_Category`) that is a mark, `Mn` or `Mc`. As
/// inclusive ranges, in order, each with the Unicode name of the script.
/// A range runs over the characters of no script inside its block, such as
/// U+060C, the Arabic comma, and over those not assigned.
#[rustfmt::skip]
const SCRIPTS: &[(u32, u32, &str, Reason)] = &[
    (0x0591, 0x05F4, "Hebrew", RightToLeft), (0x0600, 0x06FF, "Arabic", Both),
    (0x0700, 0x074F, "Syriac", Both), (0x0750, 0x077F, "Arabic", Both),
    (0x0780, 0x07B1, "Thaana", RightToLeft), (0x07C0, 0x07FF, "Nko", Both),
    (0x0800, 0x083E, "Samaritan", RightToLeft), (0x0840, 0x085E, "Mandaic", Both),
    (0x0860, 0x086A, "Syriac", Both), (0x0870, 0x08FF, "Arabic", Both),
    (0x0900, 0x097F, "Devanagari", Shaping), (0x0980, 0x09FE, "Bengali", Shaping),
    (0x0A01, 0x0A76, "Gurmukhi", Shaping), (0x0A81, 0x0AFF, "Gujarati", Shaping),
    (0x0B01, 0x0B77, "Oriya", Shaping), (0x0B82, 0x0BFA, "Tamil", Shaping),
    (0x0C00, 0x0C7F, "Telugu", Shaping), (0x0C80, 0x0CF3, "Kannada", Shaping),
    (0x0D00, 0x0D7F, "Malayalam", Shaping), (0x0D81, 0x0DF4, "Sinhala", Shaping),
    (0x0E01, 0x0E5B, "Thai", Shaping), (0x0E81, 0x0EDF, "Lao", Shaping),
    (0x0F00, 0x0FDA, "Tibetan", Shaping), (0x1000, 0x109F, "Myanmar", Shaping),
    (0x1700, 0x171F, "Tagalog", Shaping), (0x1720, 0x1734, "Hanunoo", Shaping),
    (0x1740, 0x1753, "Buhid", Shaping), (0x1760, 0x1773, "Tagbanwa", Shaping),
    (0x1780, 0x17F9, "Khmer", Shaping), (0x1800, 0x18AA, "Mongolian", Shaping),
    (0x1900, 0x194F, "Limbu", Shaping), (0x19E0, 0x19FF, "Khmer", Shaping),
    (0x1A00, 0x1A1F, "Buginese", Shaping), (0x1A20, 0x1AAD, "Tai Tham", Shaping),
    (0x1B00, 0x1B7F, "Balinese", Shaping), (0x1B80, 0x1BBF, "Sundanese", Shaping),
    (0x1BC0, 0x1BFF, "Batak", Shaping), (0x1C00, 0x1C4F, "Lepcha", Shaping),
    (0x1CC0, 0x1CC7, "Sundanese", Shaping), (0xA800, 0xA82C, "Syloti Nagri", Shaping),
    (0xA840, 0xA877, "Phags Pa", Shaping), (0xA880, 0xA8D9, "Saurashtra", Shaping),
    (0xA8E0, 0xA8FF, "Devanagari", Shaping), (0xA930, 0xA95F, "Rejang", Shaping),
    (0xA980, 0xA9DF, "Javanese", Shaping), (0xA9E0, 0xA9FE, "Myanmar", Shaping),
    (0xAA00, 0xAA5F, "Cham", Shaping), (0xAA60, 0xAA7F, "Myanmar", Shaping),
    (0xAA80, 0xAADF, "Tai Viet", Shaping), (0xAAE0, 0xAAF6, "Meetei Mayek", Shaping),
    (0xABC0, 0xABF9, "Meetei Mayek", Shaping), (0xFB1D, 0xFB4F, "Hebrew", RightToLeft),
    (0xFB50, 0xFDFF, "Arabic", Both), (0xFE70, 0xFEFC, "Arabic", Both),
    (0x10800, 0x1083F, "Cypriot", RightToLeft), (0x10840, 0x1085F, "Imperial Aramaic", RightToLeft),
    (0x10860, 0x1087F, "Palmyrene", RightToLeft), (0x10880, 0x108AF, "Nabataean", RightToLeft),
    (0x108E0, 0x108FF, "Hatran", RightToLeft), (0x10900, 0x1091F, "Phoenician", RightToLeft),
    (0x10920, 0x1093F, "Lydian", RightToLeft), (0x10940, 0x10959, "Sidetic", RightToLeft),
    (0x10980, 0x1099F, "Meroitic Hieroglyphs", RightToLeft),
    (0x109A0, 0x109FF, "Meroitic Cursive", RightToLeft), (0x10A00, 0x10A58, "Kharoshthi", Both),
    (0x10A60, 0x10A7F, "Old South Arabian", RightToLeft),
    (0x10A80, 0x10A9F, "Old North Arabian", RightToLeft), (0x10AC0, 0x10AF6, "Manichaean", Both),
    (0x10B00, 0x10B3F, "Avestan", RightToLeft),
    (0x10B40, 0x10B5F, "Inscriptional Parthian", RightToLeft),
    (0x10B60, 0x10B7F, "Inscriptional Pahlavi", RightToLeft),
    (0x10B80, 0x10BAF, "Psalter Pahlavi", Both), (0x10C00, 0x10C48, "Old Turkic", RightToLeft),
    (0x10C80, 0x10CFF, "Old Hungarian", RightToLeft), (0x10D00, 0x10D39, "Hanifi Rohingya", Both),
    (0x10D40, 0x10D8F, "Garay", RightToLeft), (0x10E60, 0x10E7E, "Arabic", Both),
    (0x10E80, 0x10EB1, "Yezidi", RightToLeft), (0x10EC2, 0x10EFF, "Arabic", Both),
    (0x10F00, 0x10F27, "Old Sogdian", RightToLeft), (0x10F30, 0x10F59, "Sogdian", Both),
    (0x10F70, 0x10F89, "Old Uyghur", Both), (0x10FB0, 0x10FCB, "Chorasmian", Both),
    (0x10FE0, 0x10FF6, "Elymaic", RightToLeft), (0x11000, 0x1107F, "Brahmi", Shaping),
    (0x11080, 0x110CD, "Kaithi", Shaping), (0x11100, 0x11147, "Chakma", Shaping),
    (0x11180, 0x111DF, "Sharada", Shaping), (0x111E1, 0x111F4, "Sinhala", Shaping),
    (0x11200, 0x11241, "Khojki", Shaping), (0x112B0, 0x112F9, "Khudawadi", Shaping),
    (0x11300, 0x11374, "Grantha", Shaping), (0x11380, 0x113E2, "Tulu Tigalari", Shaping),
    (0x11400, 0x11461, "Newa", Shaping), (0x11480, 0x114D9, "Tirhuta", Shaping),
    (0x11580, 0x115DD, "Siddham", Shaping), (0x11600, 0x11659, "Modi", Shaping),
    (0x11660, 0x1166C, "Mongolian", Shaping), (0x11680, 0x116C9, "Takri", Shaping),
    (0x116D0, 0x116E3, "Myanmar", Shaping), (0x11700, 0x11746, "Ahom", Shaping),
    (0x11800, 0x1183B, "Dogra", Shaping), (0x11900, 0x11959, "Dives Akuru", Shaping),
    (0x119A0, 0x119E4, "Nandinagari", Shaping), (0x11A00, 0x11A47, "Zanabazar Square", Shaping),
    (0x11A50, 0x11AA2, "Soyombo", Shaping), (0x11B00, 0x11B0A, "Devanagari", Shaping),
    (0x11B60, 0x11B67, "Sharada", Shaping), (0x11C00, 0x11C6C, "Bhaiksuki", Shaping),
    (0x11C70, 0x11CB6, "Marchen", Shaping), (0x11D00, 0x11D59, "Masaram Gondi", Shaping),
    (0x11D60, 0x11DA9, "Gunjala Gondi", Shaping), (0x11DF0, 0x11DF1, "Bengali", Shaping),
    (0x11EE0, 0x11EF8, "Makasar", Shaping), (0x11F00, 0x11F5A, "Kawi", Shaping),
    (0x11FC0, 0x11FFF, "Tamil", Shaping), (0x16100, 0x16139, "Gurung Khema", Shaping),
    (0x1E800, 0x1E8D6, "Mende Kikakui", RightToLeft), (0x1E900, 0x1E95F, "Adlam", Both),
    (0x1EE00, 0x1EEF1, "Arabic", Both),
];

/// The script of a character, by its Unicode name, and why it is left out;
/// `None` for a character of any other script.
pub(crate) fn left_out(c: char) -> Option<(&'static str, Reason)> {
    let code = u32::from(c);
    let after = SCRIPTS.partition_point(|&(first, ..)| first <= code);
    // fallback: a character before the first range is of no script left out
    let &(_, last, name, reason) = SCRIPTS.get(after.checked_sub(1)?)?;
    (code <= last).then_some((name, reason))
}

/// Whether a character only turns the text around it from right to left, or
/// sets its direction apart: the mark U+200F, the embeddings, overrides and
/// isolates. Lato maps the first, as a sign to see; a browser obeys it and
/// moves the characters that follow, which the drawing has not measured so.
pub(crate) fn directs(c: char) -> bool {
    matches!(c, '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn the_ranges_are_in_order_and_a_script_has_one_reason() {
        let mut reasons = BTreeMap::new();
        let mut end = 0;
        for &(first, last, name, reason) in SCRIPTS {
            assert!(end < first && first <= last, "{first:04X}");
            end = last;
            assert_eq!(*reasons.entry(name).or_insert(reason), reason, "{name}");
        }
        assert_eq!((SCRIPTS.len(), reasons.len()), (120, 98));
    }

    #[test]
    fn a_character_is_told_by_its_script() {
        for (c, name, reason) in [
            ('\u{5D0}', "Hebrew", RightToLeft),
            ('\u{60C}', "Arabic", Both),
            ('\u{6FF}', "Arabic", Both),
            ('\u{700}', "Syriac", Both),
            ('\u{93F}', "Devanagari", Shaping),
            ('\u{E01}', "Thai", Shaping),
            ('\u{F40}', "Tibetan", Shaping),
            ('\u{1820}', "Mongolian", Shaping),
            ('\u{FB1D}', "Hebrew", RightToLeft),
            ('\u{1EEF1}', "Arabic", Both),
        ] {
            assert_eq!(left_out(c), Some((name, reason)), "U+{:04X}", u32::from(c));
        }
        // Drawn; or without a font, Armenian, Georgian, Ethiopic, Cherokee.
        for c in [
            '\0',
            'é',
            'Ω',
            'Ж',
            '中',
            '한',
            '😀',
            'Ա',
            'ა',
            'አ',
            'Ꭰ',
            char::MAX,
        ] {
            assert_eq!(left_out(c), None, "{c}");
        }
    }
}
