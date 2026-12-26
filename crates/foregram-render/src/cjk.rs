// ForegramPM — the embedded CJK font: Noto Sans CJK 2.004, one face per language.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the drawing needs of an OpenType collection with `CFF ` outlines:
//! the face of a language, its character map, its advances, the outline of
//! a glyph, and a subset. The faces of a file share their glyphs: a
//! language is a character map of its own. The files are compiled in as
//! they were released, behind the Cargo feature `cjk`; without it this
//! module holds no font, and [`Face::embedded`] gives none.

use std::collections::BTreeMap;

use foregram_graph::Lang;

use crate::cff::{Cff, Path};
use crate::font::{
    Table, Weight, directory, i16_at, names, put, read_hmtx, u16_at, u16_bytes, u32_at, write_cmap,
    write_font,
};

#[cfg(feature = "cjk")]
const FILES: Option<[&[u8]; 2]> = Some([
    include_bytes!("../fonts/NotoSansCJK-Regular.ttc"),
    include_bytes!("../fonts/NotoSansCJK-Bold.ttc"),
]);
#[cfg(not(feature = "cjk"))]
const FILES: Option<[&[u8]; 2]> = None;

/// The code points of the CJK font that only shaping could place, as
/// inclusive ranges: combining marks — the enclosing keycap, the tone marks,
/// the voiced sound marks of kana — and the conjoining letters of hangul,
/// which the layout tables of the font assemble into a syllable. Refused in
/// every build: the precomposed character is the way to write them.
const COMBINING: &[(u32, u32)] = &[
    (0x1100, 0x11FF),
    (0x20DE, 0x20DE),
    (0x302A, 0x302F),
    (0x3099, 0x309A),
    (0xA960, 0xA97C),
    (0xD7B0, 0xD7C6),
    (0xD7CB, 0xD7FB),
];

/// The Unicode blocks of the CJK scripts and of their punctuation, as
/// inclusive ranges: a build without the font tells its characters from
/// those no font would draw.
const BLOCKS: &[(u32, u32)] = &[
    (0x2E80, 0x2FFF),
    (0x3000, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xAC00, 0xD7A3),
    (0xF900, 0xFAFF),
    (0xFE10, 0xFE1F),
    (0xFE30, 0xFE4F),
    (0xFF00, 0xFFEF),
    (0x1AFF0, 0x1B16F),
    (0x1F200, 0x1F2FF),
    (0x20000, 0x323AF),
];

fn within(ranges: &[(u32, u32)], c: char) -> bool {
    let code = u32::from(c);
    ranges.iter().any(|&(a, b)| (a..=b).contains(&code))
}

/// Whether a character is one only shaping could place.
pub(crate) fn combining(c: char) -> bool {
    within(COMBINING, c)
}

/// What the CJK font has to do with a character that was not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Missing {
    /// The font draws it once a language picks its form.
    Language,
    /// The font would draw it, but this build does not hold it.
    Font,
    /// The font does not draw it.
    Nothing,
}

/// Why a character that Lato does not draw was not drawn.
pub(crate) fn missing(c: char) -> Missing {
    match file(Weight::Regular) {
        None if within(BLOCKS, c) => Missing::Font,
        None => Missing::Nothing,
        // The faces and the weights cover the same characters.
        Some((_, data)) => {
            let cmap = tables(data, Lang::Ja).and_then(|tables| tables.get("cmap").copied());
            let map = cmap.and_then(|cmap| Map::read(data, cmap));
            match map.and_then(|map| map.glyph(data, c)) {
                Some(_) => Missing::Language,
                None => Missing::Nothing,
            }
        }
    }
}

/// The file name of a weight, and its bytes, when the build holds them.
fn file(weight: Weight) -> Option<(&'static str, &'static [u8])> {
    let [regular, bold] = FILES?;
    Some(match weight {
        Weight::Regular => ("NotoSansCJK-Regular.ttc", regular),
        Weight::Bold => ("NotoSansCJK-Bold.ttc", bold),
    })
}

/// The rank of a language's face in the files.
fn rank(lang: Lang) -> usize {
    match lang {
        Lang::Ja => 0,
        Lang::Ko => 1,
        Lang::ZhHans => 2,
        Lang::ZhHant => 3,
    }
}

/// The family of a language's face: its own name, so that a viewer that
/// ignores an embedded font finds the installed one with the same forms.
pub(crate) fn family(lang: Lang) -> &'static str {
    match lang {
        Lang::Ja => "Noto Sans CJK JP",
        Lang::Ko => "Noto Sans CJK KR",
        Lang::ZhHans => "Noto Sans CJK SC",
        Lang::ZhHant => "Noto Sans CJK TC",
    }
}

/// The tables of a face of the collection.
fn tables(data: &[u8], lang: Lang) -> Option<BTreeMap<&'static str, Table>> {
    if data.get(..4)? != b"ttcf" {
        return None;
    }
    // fallback: an offset past the machine's sizes makes the file unreadable
    let at = usize::try_from(u32_at(data, 12 + 4 * rank(lang))?).ok()?;
    directory(data, at, b"OTTO")
}

/// The character map of a font: Unicode in full, platform 3 encoding 10,
/// format 12, whose sorted runs are searched where they stand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Map {
    runs: usize,
    count: usize,
}

impl Map {
    pub(crate) fn read(data: &[u8], cmap: Table) -> Option<Map> {
        let count = usize::from(u16_at(data, cmap.start + 2)?);
        for i in 0..count {
            let at = cmap.start + 4 + 8 * i;
            if (u16_at(data, at)?, u16_at(data, at + 2)?) != (3, 10) {
                continue;
            }
            // fallback: an offset or a count past the machine's sizes makes the table unreadable
            let sub = cmap.start + usize::try_from(u32_at(data, at + 4)?).ok()?;
            let count = usize::try_from(u32_at(data, sub + 12)?).ok()?;
            if u16_at(data, sub)? != 12 || sub + 16 + 12 * count > cmap.end {
                return None;
            }
            return Some(Map {
                runs: sub + 16,
                count,
            });
        }
        None
    }

    pub(crate) fn glyph(&self, data: &[u8], c: char) -> Option<u16> {
        let code = u32::from(c);
        let (mut low, mut high) = (0, self.count);
        while low < high {
            let middle = low + (high - low) / 2;
            let at = self.runs + 12 * middle;
            let (first, last) = (u32_at(data, at)?, u32_at(data, at + 4)?);
            if code < first {
                high = middle;
            } else if code > last {
                low = middle + 1;
            } else {
                // fallback: a glyph past the 65535 of a font is a character without one
                let glyph = u32_at(data, at + 8)?.checked_add(code - first)?;
                return u16::try_from(glyph).ok().filter(|&glyph| glyph != 0);
            }
        }
        None
    }
}

/// The face of a language in a weight of the CJK font. Its structure is
/// checked when it is read; its 65535 outlines are read one by one, as they
/// are drawn, and a test of the crate reads them all.
#[derive(Clone, Debug)]
pub(crate) struct Face {
    pub(crate) lang: Lang,
    data: &'static [u8],
    units_per_em: i64,
    /// The highest and the lowest point of the characters drawn, control
    /// points included, in font units: recorded, and held by a test.
    ink: (i64, i64),
    map: Map,
    metrics: Vec<(u16, i16)>,
    cff: Cff,
    tables: BTreeMap<&'static str, Table>,
}

impl Face {
    /// The face of a language, or none in a build without the font; on
    /// failure, the names of the file and of the table at fault. `em` is the
    /// em of the font it completes, a multiple of its own.
    #[allow(clippy::type_complexity)]
    pub(crate) fn embedded(
        weight: Weight,
        lang: Lang,
        em: i64,
    ) -> Result<Option<Face>, (&'static str, &'static str)> {
        // fallback: a build without the font has no face, and its callers refuse the characters
        let Some((name, data)) = file(weight) else {
            return Ok(None);
        };
        let ink = match weight {
            Weight::Regular => (1323, -549),
            Weight::Bold => (1331, -551),
        };
        match Face::read(data, lang, ink) {
            Ok(face) if em % face.units_per_em != 0 => Err((name, "head")),
            Ok(face) => Ok(Some(face)),
            Err(table) => Err((name, table)),
        }
    }

    fn read(data: &'static [u8], lang: Lang, ink: (i64, i64)) -> Result<Face, &'static str> {
        let tables = tables(data, lang).ok_or("ttcf")?;
        let table = |tag: &'static str| tables.get(tag).copied().ok_or(tag);
        let (head, hhea, maxp) = (table("head")?, table("hhea")?, table("maxp")?);
        let (os2, post) = (table("OS/2")?, table("post")?);
        table("name")?;
        let units_per_em = i64::from(u16_at(data, head.start + 18).ok_or("head")?);
        if units_per_em == 0 || head.end - head.start < 54 {
            return Err("head");
        }
        if hhea.end - hhea.start < 36 {
            return Err("hhea");
        }
        if post.end - post.start < 32 || os2.end - os2.start < 68 {
            return Err("post");
        }
        let glyphs = usize::from(u16_at(data, maxp.start + 4).ok_or("maxp")?);
        let long = usize::from(u16_at(data, hhea.start + 34).ok_or("hhea")?);
        let metrics = read_hmtx(data, table("hmtx")?, glyphs, long).ok_or("hmtx")?;
        let map = Map::read(data, table("cmap")?).ok_or("cmap")?;
        let outlines = table("CFF ")?;
        let cff = data
            .get(outlines.start..outlines.end)
            .and_then(Cff::read)
            .filter(|cff| cff.len() == glyphs)
            .ok_or("CFF ")?;
        Ok(Face {
            lang,
            data,
            units_per_em,
            ink,
            map,
            metrics,
            cff,
            tables,
        })
    }

    pub(crate) fn units_per_em(&self) -> i64 {
        self.units_per_em
    }

    /// The highest and the lowest point of the characters drawn.
    pub(crate) fn ink(&self) -> (i64, i64) {
        self.ink
    }

    /// The glyph of a character, if the font maps it.
    pub(crate) fn glyph(&self, c: char) -> Option<u16> {
        self.map
            .glyph(self.data, c)
            .filter(|&glyph| usize::from(glyph) < self.metrics.len())
    }

    /// The advance and the left side bearing of a glyph.
    fn metric(&self, glyph: u16) -> (u16, i16) {
        // fallback: `glyph` gives only glyphs that have metrics
        let metric = self.metrics.get(usize::from(glyph)).copied();
        metric.unwrap_or((0, 0))
    }

    /// The advance of a glyph, in units of this font.
    pub(crate) fn advance(&self, glyph: u16) -> i64 {
        i64::from(self.metric(glyph).0)
    }

    /// The outline of a glyph.
    pub(crate) fn path(&self, glyph: u16) -> Path {
        // fallback: the file is compiled in, and a test reads every glyph of it
        self.cff.path(glyph).unwrap_or_default()
    }

    /// An OpenType font holding the glyphs of the given characters only,
    /// `.notdef` first, then in the order of the original font. Neither
    /// hints nor layout tables; the names, the copyright and the licence
    /// are kept.
    pub(crate) fn subset(&self, map: &BTreeMap<char, u16>) -> Vec<u8> {
        let mut renumber: BTreeMap<u16, u16> = BTreeMap::from([(0, 0)]);
        renumber.extend(map.values().map(|&glyph| (glyph, 0)));
        for (new, number) in renumber.values_mut().zip(0..) {
            *new = number;
        }
        let mut hmtx = Vec::new();
        let mut glyphs = Vec::new();
        for &glyph in renumber.keys() {
            let (advance, lsb) = self.metric(glyph);
            hmtx.extend(advance.to_be_bytes());
            hmtx.extend(lsb.to_be_bytes());
            glyphs.push((advance, self.path(glyph)));
        }
        let chars: Vec<(char, u16)> = map
            .iter()
            .map(|(&c, glyph)| {
                // fallback: every glyph of the map was numbered just above
                (c, renumber.get(glyph).copied().unwrap_or(0))
            })
            .collect();

        let count = u16_bytes(renumber.len());
        let mut head = self.bytes("head").to_vec();
        put(&mut head, 8, &[0; 4]);
        let bbox = [36, 38, 40, 42].map(|at| {
            // fallback: `head` was checked to hold its 54 bytes when the font was read
            i16_at(&head, at).unwrap_or(0)
        });
        let mut hhea = self.bytes("hhea").to_vec();
        put(&mut hhea, 34, &count);
        let mut maxp = vec![0, 0, 0x50, 0];
        maxp.extend(count);
        let mut os2 = self.bytes("OS/2").to_vec();
        // The first and the last character, 0xFFFF for one past 16 bits.
        let bound = |c: Option<&(char, u16)>| u16_bytes(c.map_or(0, |&(c, _)| c as usize));
        put(&mut os2, 64, &bound(chars.first()));
        put(&mut os2, 66, &bound(chars.last()));
        // fallback: `post` was checked to hold its 32-byte header when the font was read
        let mut post = self.bytes("post").get(..32).unwrap_or_default().to_vec();
        put(&mut post, 0, &0x0003_0000u32.to_be_bytes());
        write_font(
            b"OTTO",
            &[
                (b"CFF ", self.cff.write(bbox, &glyphs)),
                (b"OS/2", os2),
                (b"cmap", write_cmap(&chars)),
                (b"head", head),
                (b"hhea", hhea),
                (b"hmtx", hmtx),
                (b"maxp", maxp),
                (b"name", names(self.bytes("name"))),
                (b"post", post),
            ],
        )
    }

    fn bytes(&self, tag: &str) -> &'static [u8] {
        // fallback: the tables were found, inside the file, when the font was read
        let table = self.tables.get(tag);
        let range = table.and_then(|t| self.data.get(t.start..t.end));
        range.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocks_hold_no_character_the_font_could_place_by_shaping() {
        // What a build without the font answers for: every character of the
        // blocks is a CJK one, and a mark is told before them.
        for c in ['中', 'あ', '한', '、', '！', '𠮟', '㈱'] {
            assert!(within(BLOCKS, c) && !combining(c), "{c}");
        }
        for c in ['é', '✓', '😀', '\u{1100}', '\u{11A8}'] {
            assert!(!within(BLOCKS, c), "{c:?}");
        }
        assert!(combining('\u{3099}') && combining('\u{1100}'));
    }

    /// The font itself, read whole.
    #[cfg(feature = "cjk")]
    mod font {
        use std::collections::BTreeSet;

        use super::super::*;
        use crate::cff::{ONE, Step};

        /// The characters a face maps, with their glyphs, run after run of its
        /// character map.
        fn mapped(face: &Face) -> BTreeMap<char, u16> {
            let mut out = BTreeMap::new();
            for run in 0..face.map.count {
                let at = face.map.runs + 12 * run;
                let first = u32_at(face.data, at).unwrap();
                for code in first..=u32_at(face.data, at + 4).unwrap() {
                    let c = char::from_u32(code).unwrap();
                    out.insert(c, face.glyph(c).unwrap());
                }
            }
            out
        }

        /// The highest and the lowest point of the glyphs of a range that are
        /// drawn, in 65536ths of a unit; every glyph of it reads.
        fn ink(face: &Face, glyphs: std::ops::Range<u16>, drawn: &BTreeSet<u16>) -> (i64, i64) {
            let (mut top, mut bottom) = (0, 0);
            for glyph in glyphs {
                let path = face.cff.path(glyph);
                let path = path.unwrap_or_else(|| panic!("glyph {glyph} does not read"));
                let start = path.first();
                assert!(start.is_none_or(|step| matches!(step, Step::Move(_))));
                if !drawn.contains(&glyph) {
                    continue;
                }
                for step in path {
                    let dots = match step {
                        Step::Move(dot) | Step::Line(dot) => [dot; 3],
                        Step::Curve(one, two, end) => [one, two, end],
                    };
                    for (_, y) in dots {
                        top = top.max(y);
                        bottom = bottom.min(y);
                    }
                }
            }
            (top, bottom)
        }

        /// Every outline of a weight reads, and the ink recorded is that of the
        /// characters drawn, all languages together. The faces cover the same
        /// characters.
        fn every_outline_of(weight: Weight) {
            let faces = Lang::ALL.map(|lang| Face::embedded(weight, lang, 2000).unwrap().unwrap());
            let mut drawn = BTreeSet::new();
            let [face, ..] = &faces;
            let covered: Vec<char> = mapped(face).into_keys().collect();
            assert_eq!(covered.len(), 44810);
            for face in &faces {
                let map = mapped(face);
                assert!(map.keys().eq(&covered), "{:?}", face.lang);
                let kept = map.iter().filter(|(c, _)| !combining(**c));
                drawn.extend(kept.map(|(_, &glyph)| glyph));
            }
            assert_eq!(face.cff.len(), 65535);
            // In four parts at once: the reading is the long part of the test.
            let parts = [0..16384, 16384..32768, 32768..49152, 49152..65535];
            let inks = std::thread::scope(|scope| {
                let drawn = &drawn;
                let runs = parts.map(|part| scope.spawn(move || ink(face, part, drawn)));
                runs.map(|run| run.join().unwrap())
            });
            let top = inks.iter().map(|ink| ink.0).max().unwrap();
            let bottom = inks.iter().map(|ink| ink.1).min().unwrap();
            // Whole units, rounded away from the baseline.
            let ink = ((top + ONE - 1).div_euclid(ONE), bottom.div_euclid(ONE));
            assert_eq!(face.ink(), ink);
        }

        #[test]
        fn every_outline_of_the_regular_reads_within_the_ink_recorded() {
            every_outline_of(Weight::Regular);
        }

        #[test]
        fn every_outline_of_the_bold_reads_within_the_ink_recorded() {
            every_outline_of(Weight::Bold);
        }

        #[test]
        fn a_language_is_the_face_of_its_family() {
            for (lang, letters) in Lang::ALL.into_iter().zip(["JP", "SC", "TC", "KR"]) {
                let face = Face::embedded(Weight::Bold, lang, 2000).unwrap().unwrap();
                assert_eq!(family(lang), format!("Noto Sans CJK {letters}"));
                // The name the face gives itself, in UTF-16.
                let own: Vec<u8> = family(lang).bytes().flat_map(|b| [0, b]).collect();
                let names = face.bytes("name");
                assert!(names.windows(own.len()).any(|w| w == own), "{lang:?}");
            }
        }

        #[test]
        fn a_face_that_does_not_read_names_its_table() {
            let (_, data) = file(Weight::Regular).unwrap();
            let fault = |data| Face::read(data, Lang::Ja, (0, 0)).unwrap_err();
            assert_eq!(fault(b"not a font"), "ttcf");
            let map = |tag: &str| tables(data, Lang::Ja).unwrap()[tag];
            let broken = |tag: &str, at: usize, bytes: &[u8]| -> &'static [u8] {
                let mut copy = data.to_vec();
                put(&mut copy, map(tag).start + at, bytes);
                Box::leak(copy.into_boxed_slice())
            };
            assert_eq!(fault(broken("head", 18, &[0, 0])), "head");
            assert_eq!(fault(broken("maxp", 4, &[0, 1])), "hmtx");
            assert_eq!(fault(broken("cmap", 2, &[0, 0])), "cmap");
            assert_eq!(fault(broken("CFF ", 0, &[0, 0, 0, 0])), "CFF ");
        }

        #[test]
        fn a_subset_reads_back_with_the_outlines_of_its_font() {
            // Past 16 bits, `𠮟` takes the second character map.
            let text = "直骨、한ア𠮟㈱";
            for lang in Lang::ALL {
                let face = Face::embedded(Weight::Regular, lang, 2000)
                    .unwrap()
                    .unwrap();
                let map: BTreeMap<char, u16> =
                    text.chars().map(|c| (c, face.glyph(c).unwrap())).collect();
                let bytes: &'static [u8] = Box::leak(face.subset(&map).into_boxed_slice());
                let tables = directory(bytes, 0, b"OTTO").unwrap();
                let table = tables["CFF "];
                let cff = Cff::read(&bytes[table.start..table.end]).unwrap();
                assert_eq!(cff.len(), 8);
                assert_eq!(cff.path(0), face.cff.path(0));
                let glyphs: BTreeSet<u16> = map.values().copied().collect();
                let hmtx = read_hmtx(bytes, tables["hmtx"], 8, 8).unwrap();
                for (new, &old) in (1..).zip(&glyphs) {
                    assert_eq!(cff.path(new), face.cff.path(old), "{lang:?} {old}");
                    assert_eq!(hmtx[usize::from(new)], face.metric(old));
                }
            }
        }
    }
}
