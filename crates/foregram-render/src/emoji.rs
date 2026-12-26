// ForegramPM — the embedded emoji fonts: Noto Color Emoji 2.057 and Noto Emoji 3.002.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the drawing needs of the two emoji fonts: which characters of a text
//! make one emoji, the glyph of that emoji, its outline in the monochrome
//! font, its layers of colour in the other.
//!
//! An emoji is one character or a sequence of them — a keycap, a flag, a
//! skin tone, several emoji joined by U+200D. The sequence is read here by
//! the rules of Unicode Technical Standard 51; the font then says, by the
//! ligatures of its `GSUB` table, whether it has a glyph for it. One it has
//! none for is refused, never drawn in pieces.
//!
//! The colours are read from a `COLR` table, version 1: a graph of paints,
//! brought down here to the few [`Part`]s the font really uses. The files
//! are compiled in as they were released, behind the Cargo feature `emoji`;
//! without it this module holds no font, and [`Faces::embedded`] gives none.

use std::collections::BTreeMap;

use foregram_graph::Emoji;

use crate::cjk::Map;
use crate::font::{Contour, Table, contours_of, directory, i16_at, u16_at, u32_at};
use crate::picture::Color;

#[cfg(feature = "emoji")]
const FILES: Option<[&[u8]; 2]> = Some([
    include_bytes!("../fonts/Noto-COLRv1.ttf"),
    include_bytes!("../fonts/NotoEmoji[wght].ttf"),
]);
#[cfg(not(feature = "emoji"))]
const FILES: Option<[&[u8]; 2]> = None;

/// Whether the build holds the fonts.
pub(crate) const EMBEDDED: bool = FILES.is_some();

/// The characters with the Unicode property `Emoji`, version 18.0, as
/// inclusive ranges, less the digits, `#`, `*` and the letters of the
/// flags, which make an emoji only in a sequence. A build without the
/// fonts tells an emoji by it, so that no other font draws it instead.
#[rustfmt::skip]
const EMOJI: &[(u32, u32)] = &[
    (0x00A9, 0x00A9), (0x00AE, 0x00AE), (0x203C, 0x203C), (0x2049, 0x2049), (0x2122, 0x2122),
    (0x2139, 0x2139), (0x2194, 0x2199), (0x21A9, 0x21AA), (0x231A, 0x231B), (0x2328, 0x2328),
    (0x23CF, 0x23CF), (0x23E9, 0x23F3), (0x23F8, 0x23FA), (0x24C2, 0x24C2), (0x25AA, 0x25AB),
    (0x25B6, 0x25B6), (0x25C0, 0x25C0), (0x25FB, 0x25FE), (0x2600, 0x2604), (0x260E, 0x260E),
    (0x2611, 0x2611), (0x2614, 0x2615), (0x2618, 0x2618), (0x261D, 0x261D), (0x2620, 0x2620),
    (0x2622, 0x2623), (0x2626, 0x2626), (0x262A, 0x262A), (0x262E, 0x262F), (0x2638, 0x263A),
    (0x2640, 0x2640), (0x2642, 0x2642), (0x2648, 0x2653), (0x265F, 0x2660), (0x2663, 0x2663),
    (0x2665, 0x2666), (0x2668, 0x2668), (0x267B, 0x267B), (0x267E, 0x267F), (0x2692, 0x2697),
    (0x2699, 0x2699), (0x269B, 0x269C), (0x26A0, 0x26A1), (0x26A7, 0x26A7), (0x26AA, 0x26AB),
    (0x26B0, 0x26B1), (0x26BD, 0x26BE), (0x26C4, 0x26C5), (0x26C8, 0x26C8), (0x26CE, 0x26CF),
    (0x26D1, 0x26D1), (0x26D3, 0x26D4), (0x26E9, 0x26EA), (0x26F0, 0x26F5), (0x26F7, 0x26FA),
    (0x26FD, 0x26FD), (0x2702, 0x2702), (0x2705, 0x2705), (0x2708, 0x270D), (0x270F, 0x270F),
    (0x2712, 0x2712), (0x2714, 0x2714), (0x2716, 0x2716), (0x271D, 0x271D), (0x2721, 0x2721),
    (0x2728, 0x2728), (0x2733, 0x2734), (0x2744, 0x2744), (0x2747, 0x2747), (0x274C, 0x274C),
    (0x274E, 0x274E), (0x2753, 0x2755), (0x2757, 0x2757), (0x2763, 0x2764), (0x2795, 0x2797),
    (0x27A1, 0x27A1), (0x27B0, 0x27B0), (0x27BF, 0x27BF), (0x2934, 0x2935), (0x2B05, 0x2B07),
    (0x2B1B, 0x2B1C), (0x2B50, 0x2B50), (0x2B55, 0x2B55), (0x3030, 0x3030), (0x303D, 0x303D),
    (0x3297, 0x3297), (0x3299, 0x3299), (0x1F004, 0x1F004), (0x1F0CF, 0x1F0CF),
    (0x1F170, 0x1F171), (0x1F17E, 0x1F17F), (0x1F18E, 0x1F18E), (0x1F191, 0x1F19A),
    (0x1F201, 0x1F202), (0x1F21A, 0x1F21A), (0x1F22F, 0x1F22F), (0x1F232, 0x1F23A),
    (0x1F250, 0x1F251), (0x1F300, 0x1F321), (0x1F324, 0x1F393), (0x1F396, 0x1F397),
    (0x1F399, 0x1F39B), (0x1F39E, 0x1F3F0), (0x1F3F3, 0x1F3F5), (0x1F3F7, 0x1F4FD),
    (0x1F4FF, 0x1F53D), (0x1F549, 0x1F54E), (0x1F550, 0x1F567), (0x1F56F, 0x1F570),
    (0x1F573, 0x1F57A), (0x1F587, 0x1F587), (0x1F58A, 0x1F58D), (0x1F590, 0x1F590),
    (0x1F595, 0x1F596), (0x1F5A4, 0x1F5A5), (0x1F5A8, 0x1F5A8), (0x1F5B1, 0x1F5B2),
    (0x1F5BC, 0x1F5BC), (0x1F5C2, 0x1F5C4), (0x1F5D1, 0x1F5D3), (0x1F5DC, 0x1F5DE),
    (0x1F5E1, 0x1F5E1), (0x1F5E3, 0x1F5E3), (0x1F5E8, 0x1F5E8), (0x1F5EF, 0x1F5EF),
    (0x1F5F3, 0x1F5F3), (0x1F5FA, 0x1F64F), (0x1F680, 0x1F6C5), (0x1F6CB, 0x1F6D2),
    (0x1F6D5, 0x1F6D9), (0x1F6DC, 0x1F6E5), (0x1F6E9, 0x1F6E9), (0x1F6EB, 0x1F6EC),
    (0x1F6F0, 0x1F6F0), (0x1F6F3, 0x1F6FC), (0x1F7E0, 0x1F7EB), (0x1F7F0, 0x1F7F0),
    (0x1F90C, 0x1F93A), (0x1F93C, 0x1F945), (0x1F947, 0x1F9FF), (0x1FA70, 0x1FA7C),
    (0x1FA80, 0x1FAC6), (0x1FAC8, 0x1FAC8), (0x1FACC, 0x1FADD), (0x1FADF, 0x1FAEB),
    (0x1FAEF, 0x1FAFA),
];

/// Asks for the emoji in the ink of the text.
const TEXT_SELECTOR: char = '\u{FE0E}';
/// Asks for the emoji in its colours.
const EMOJI_SELECTOR: char = '\u{FE0F}';
const JOINER: char = '\u{200D}';
const KEYCAP: char = '\u{20E3}';
const LAST_TAG: char = '\u{E007F}';

/// Whether a character is an emoji by itself.
pub(crate) fn is(c: char) -> bool {
    let code = u32::from(c);
    EMOJI
        .binary_search_by(|&(first, last)| {
            if last < code {
                std::cmp::Ordering::Less
            } else if first > code {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// A letter of a flag, which comes by two.
fn regional(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

/// The characters of a text that make one emoji.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cluster {
    /// How many characters it takes, selectors included.
    pub(crate) len: usize,
    /// Its characters without the selectors, which the fonts leave out of
    /// their ligatures.
    pub(crate) core: Vec<char>,
    /// What the selector after its first character asks for. One further on
    /// is spelling: Unicode writes U+FE0F inside `👩‍⚕️` and not in `👩‍💻`.
    pub(crate) choice: Option<Emoji>,
}

impl Cluster {
    /// Takes the selector that comes next, if there is one.
    fn selector(&mut self, chars: &[char]) -> Option<Emoji> {
        let choice = match *chars.get(self.len)? {
            TEXT_SELECTOR => Emoji::Mono,
            EMOJI_SELECTOR => Emoji::Color,
            _ => return None,
        };
        self.len += 1;
        Some(choice)
    }

    /// Takes the next character if it is of a kind.
    fn take(&mut self, chars: &[char], kind: impl Fn(char) -> bool) -> bool {
        match chars.get(self.len) {
            Some(&c) if kind(c) => {
                self.core.push(c);
                self.len += 1;
                true
            }
            _ => false,
        }
    }

    /// Takes what may follow an emoji before a joiner: a skin tone, or the
    /// tags that name a region up to the one that ends them.
    fn suffix(&mut self, chars: &[char]) {
        self.take(chars, |c| ('\u{1F3FB}'..='\u{1F3FF}').contains(&c));
        while self.take(chars, |c| ('\u{E0020}'..='\u{E007E}').contains(&c)) {}
        if self.core.last().is_some_and(|&c| c >= '\u{E0020}') {
            self.take(chars, |c| c == LAST_TAG);
        }
    }
}

/// The emoji a text starts with, the longest one; `None` when its first
/// character does not open one. A sequence cut short, a lone letter of a
/// flag for instance, is a cluster too, that no font has.
pub(crate) fn cluster(chars: &[char]) -> Option<Cluster> {
    let first = *chars.first()?;
    let mut out = Cluster {
        len: 1,
        core: vec![first],
        choice: None,
    };
    if regional(first) {
        out.take(chars, regional);
        return Some(out);
    }
    if matches!(first, '0'..='9' | '#' | '*') {
        out.choice = out.selector(chars);
        return out.take(chars, |c| c == KEYCAP).then_some(out);
    }
    if !is(first) {
        return None;
    }
    out.choice = out.selector(chars);
    out.suffix(chars);
    while chars.get(out.len) == Some(&JOINER) && chars.get(out.len + 1).is_some_and(|&c| is(c)) {
        out.take(chars, |c| c == JOINER);
        out.take(chars, is);
        out.selector(chars);
        out.suffix(chars);
    }
    // A joiner with nothing to join: Lato would draw a mark for it.
    out.take(chars, |c| c == JOINER);
    Some(out)
}

/// 1 in 16.16 fixed point, that of the matrices.
pub(crate) const ONE: i64 = 1 << 16;
/// 1 in 2.14 fixed point, that of the opacities and of the stops.
pub(crate) const FULL: i64 = 1 << 14;

/// An affine transform, `x' = xx·x + xy·y + dx`, `y' = yx·x + yy·y + dy`, in
/// 16.16 fixed point, y pointing up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Matrix {
    pub(crate) xx: i64,
    pub(crate) yx: i64,
    pub(crate) xy: i64,
    pub(crate) yy: i64,
    pub(crate) dx: i64,
    pub(crate) dy: i64,
}

impl Matrix {
    pub(crate) const IDENTITY: Matrix = Matrix {
        xx: ONE,
        yx: 0,
        xy: 0,
        yy: ONE,
        dx: 0,
        dy: 0,
    };

    /// The transform that applies `inner`, then this one.
    fn after(&self, inner: &Matrix) -> Matrix {
        let sum = |a: i64, b: i64, c: i64, d: i64| {
            crate::scene::div_round(
                i128::from(a) * i128::from(b) + i128::from(c) * i128::from(d),
                i128::from(ONE),
            )
        };
        Matrix {
            xx: sum(self.xx, inner.xx, self.xy, inner.yx),
            yx: sum(self.yx, inner.xx, self.yy, inner.yx),
            xy: sum(self.xx, inner.xy, self.xy, inner.yy),
            yy: sum(self.yx, inner.xy, self.yy, inner.yy),
            dx: sum(self.xx, inner.dx, self.xy, inner.dy) + self.dx,
            dy: sum(self.yx, inner.dx, self.yy, inner.dy) + self.dy,
        }
    }

    /// A point times `times`, transformed, in 65536ths of its unit.
    pub(crate) fn apply(&self, x: i128, y: i128, times: i128) -> (i128, i128) {
        let row =
            |a: i64, b: i64, d: i64| i128::from(a) * x + i128::from(b) * y + i128::from(d) * times;
        (
            row(self.xx, self.xy, self.dx),
            row(self.yx, self.yy, self.dy),
        )
    }
}

/// A colour at a point of a gradient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stop {
    /// Where, from 0 to [`FULL`].
    pub(crate) offset: i64,
    pub(crate) color: Color,
    /// The opacity, from 0 to [`FULL`].
    pub(crate) alpha: i64,
}

/// A point in font units.
pub(crate) type At = (i64, i64);

/// The line or the circles a gradient runs along, in font units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    /// From the first point to the second, the colours constant along the
    /// line from the first to the third.
    Linear(At, At, At),
    /// From a circle to another, each a centre and a radius.
    Radial(At, i64, At, i64),
}

/// The colours of a shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fill {
    /// One colour, and its opacity from 0 to [`FULL`].
    Solid(Color, i64),
    /// A gradient, its first and its last colour going on past its ends.
    Gradient {
        axis: Axis,
        /// From the units of the axis to those of the glyph.
        at: Matrix,
        /// Two stops at least, in order.
        stops: Vec<Stop>,
    },
}

/// A layer of an emoji in colour, over those before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// An outline, placed and filled.
    Shape {
        contours: Vec<Contour>,
        at: Matrix,
        fill: Fill,
    },
    /// Layers drawn apart, then laid with an opacity from 0 to [`FULL`].
    Faded(Vec<Part>, i64),
    /// Layers drawn apart, then lit where they are by a gradient, in the
    /// blend mode soft light: the folds of a flag.
    Lit(Vec<Part>, Fill),
}

/// One of the two emoji fonts, a TrueType file whose glyphs are read as they
/// are drawn; a test of the crate reads them all.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    data: &'static [u8],
    units_per_em: i64,
    glyphs: usize,
    map: Map,
    /// The metrics written in full, and the start of their table.
    long: usize,
    hmtx: usize,
    loca: usize,
    glyf: Table,
    /// The subtable of the ligatures.
    ligatures: usize,
}

/// The tables of the colours.
#[derive(Clone, Copy, Debug)]
struct Paints {
    colr: usize,
    cpal: usize,
}

/// Both emoji fonts, read.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Faces {
    color: Face,
    mono: Face,
    paints: Paints,
}

/// The highest and the lowest point of the emoji drawn, control points
/// included, in font units: recorded, and held by a test.
const COLOR_INK: (i64, i64) = (952, -250);
const MONO_INK: (i64, i64) = (1815, -415);

/// An offset of the font as an index.
fn index(value: u32) -> Option<usize> {
    // fallback: a 32-bit offset fits the index of every target, wasm32 included
    usize::try_from(value).ok()
}

/// An offset on 24 bits.
fn u24_at(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at + 3)?;
    Some(bytes.iter().fold(0, |sum, &b| sum << 8 | usize::from(b)))
}

/// A value in 16.16 fixed point.
fn fixed_at(data: &[u8], at: usize) -> Option<i64> {
    Some(i64::from(i32::from_be_bytes(
        u32_at(data, at)?.to_be_bytes(),
    )))
}

/// A signed value on 16 bits.
fn short_at(data: &[u8], at: usize) -> Option<i64> {
    i16_at(data, at).map(i64::from)
}

impl Face {
    /// Reads a file; on failure, the name of the table at fault.
    fn read(data: &'static [u8]) -> Result<(Face, BTreeMap<&'static str, Table>), &'static str> {
        let tables = directory(data, 0, &[0, 1, 0, 0]).ok_or("sfnt")?;
        let table = |tag: &'static str| tables.get(tag).copied().ok_or(tag);
        let (head, hhea, maxp) = (table("head")?, table("hhea")?, table("maxp")?);
        let (hmtx, loca, glyf) = (table("hmtx")?, table("loca")?, table("glyf")?);
        let units_per_em = i64::from(u16_at(data, head.start + 18).ok_or("head")?);
        // The offsets of the glyphs are on 32 bits in both files.
        if units_per_em == 0 || i16_at(data, head.start + 50) != Some(1) {
            return Err("head");
        }
        let glyphs = usize::from(u16_at(data, maxp.start + 4).ok_or("maxp")?);
        let long = usize::from(u16_at(data, hhea.start + 34).ok_or("hhea")?);
        if long == 0 || long > glyphs || hmtx.start + 2 * (long + glyphs) > hmtx.end {
            return Err("hmtx");
        }
        if loca.start + 4 * (glyphs + 1) > loca.end {
            return Err("loca");
        }
        let face = Face {
            data,
            units_per_em,
            glyphs,
            map: Map::read(data, table("cmap")?).ok_or("cmap")?,
            long,
            hmtx: hmtx.start,
            loca: loca.start,
            glyf,
            ligatures: ligatures(data, table("GSUB")?.start).ok_or("GSUB")?,
        };
        Ok((face, tables))
    }

    /// The glyph of the characters of a cluster, if the font has one for
    /// them all.
    fn glyph(&self, core: &[char]) -> Option<u16> {
        let glyphs: Vec<u16> = core
            .iter()
            .map(|&c| self.map.glyph(self.data, c))
            .collect::<Option<_>>()?;
        let glyph = match glyphs.as_slice() {
            // A letter of a flag has a glyph, for a viewer to show it alone.
            [_] if core.iter().any(|&c| regional(c)) => None,
            [glyph] => Some(*glyph),
            [first, rest @ ..] => ligature(self.data, self.ligatures, *first, rest),
            [] => None,
        };
        glyph.filter(|&glyph| usize::from(glyph) < self.glyphs)
    }

    /// The advance of a glyph, in units of the font.
    fn advance(&self, glyph: u16) -> i64 {
        // A glyph past the metrics written in full has the last of them.
        let rank = usize::from(glyph).min(self.long - 1);
        // fallback: the table was checked to hold its metrics when the font was read
        i64::from(u16_at(self.data, self.hmtx + 4 * rank).unwrap_or(0))
    }

    /// The bytes of a glyph.
    fn glyph_data(&self, glyph: u16) -> Option<&'static [u8]> {
        let at = self.loca + 4 * usize::from(glyph);
        let start = self.glyf.start + index(u32_at(self.data, at)?)?;
        let end = self.glyf.start + index(u32_at(self.data, at + 4)?)?;
        self.data.get(start..end.min(self.glyf.end))
    }

    fn contours(&self, glyph: u16) -> Option<Vec<Contour>> {
        contours_of(&|glyph| self.glyph_data(glyph), glyph, 0)
    }
}

/// The subtable of the first lookup of the feature `ccmp` that forms
/// ligatures: the one that holds the sequences. Those after it only choose
/// what to show for a flag nobody knows, which is refused here.
fn ligatures(data: &[u8], gsub: usize) -> Option<usize> {
    let offset = |at: usize| Some(usize::from(u16_at(data, at)?));
    let features = gsub + offset(gsub + 6)?;
    let lookups = gsub + offset(gsub + 8)?;
    for i in 0..offset(features)? {
        let record = features + 2 + 6 * i;
        if data.get(record..record + 4)? != b"ccmp" {
            continue;
        }
        let feature = features + offset(record + 4)?;
        for j in 0..offset(feature + 2)? {
            let rank = offset(feature + 4 + 2 * j)?;
            let lookup = lookups + offset(lookups + 2 + 2 * rank)?;
            // Type 4, ligatures, in one subtable, of format 1.
            if (u16_at(data, lookup)?, u16_at(data, lookup + 4)?) == (4, 1) {
                let subtable = lookup + offset(lookup + 6)?;
                return (u16_at(data, subtable)? == 1).then_some(subtable);
            }
        }
    }
    None
}

/// The glyph a subtable of ligatures gives to a run of glyphs, exactly.
fn ligature(data: &[u8], subtable: usize, first: u16, rest: &[u16]) -> Option<u16> {
    let offset = |at: usize| Some(usize::from(u16_at(data, at)?));
    let coverage = subtable + offset(subtable + 2)?;
    let rank = covered(data, coverage, first)?;
    let set = subtable + offset(subtable + 6 + 2 * rank)?;
    for i in 0..offset(set)? {
        let entry = set + offset(set + 2 + 2 * i)?;
        if offset(entry + 2)? != rest.len() + 1 {
            continue;
        }
        let same = |(rank, &glyph)| u16_at(data, entry + 4 + 2 * rank) == Some(glyph);
        if rest.iter().enumerate().all(same) {
            return u16_at(data, entry);
        }
    }
    None
}

/// The rank of a glyph in a coverage table, in either of its formats.
fn covered(data: &[u8], coverage: usize, glyph: u16) -> Option<usize> {
    let count = usize::from(u16_at(data, coverage + 2)?);
    match u16_at(data, coverage)? {
        1 => (0..count).find(|i| u16_at(data, coverage + 4 + 2 * i) == Some(glyph)),
        2 => {
            for i in 0..count {
                let at = coverage + 4 + 6 * i;
                let (first, last) = (u16_at(data, at)?, u16_at(data, at + 2)?);
                if (first..=last).contains(&glyph) {
                    let rank = u16_at(data, at + 4)?;
                    return Some(usize::from(rank) + usize::from(glyph - first));
                }
            }
            None
        }
        _ => None,
    }
}

impl Faces {
    /// Both fonts, or none in a build without them; on failure, the names of
    /// the file and of the table at fault. `em` is a multiple of the em of
    /// each.
    #[allow(clippy::type_complexity)]
    pub(crate) fn embedded(em: i64) -> Result<Option<Faces>, (&'static str, &'static str)> {
        // fallback: a build without the fonts has no face, and its callers refuse the emoji
        let Some([color, mono]) = FILES else {
            return Ok(None);
        };
        let read = |name, data| match Face::read(data) {
            Ok((face, _)) if em % face.units_per_em != 0 => Err((name, "head")),
            Ok(read) => Ok(read),
            Err(table) => Err((name, table)),
        };
        let name = "Noto-COLRv1.ttf";
        let (color, tables) = read(name, color)?;
        let table = |tag: &'static str| tables.get(tag).map(|t| t.start).ok_or((name, tag));
        let paints = Paints {
            colr: table("COLR")?,
            cpal: table("CPAL")?,
        };
        if u16_at(color.data, paints.colr) != Some(1) {
            return Err((name, "COLR"));
        }
        let (mono, _) = read("NotoEmoji[wght].ttf", mono)?;
        Ok(Some(Faces {
            color,
            mono,
            paints,
        }))
    }

    fn face(&self, emoji: Emoji) -> &Face {
        match emoji {
            Emoji::Color => &self.color,
            Emoji::Mono => &self.mono,
        }
    }

    /// The glyph of a cluster in the font of a choice.
    pub(crate) fn glyph(&self, emoji: Emoji, core: &[char]) -> Option<u16> {
        self.face(emoji).glyph(core)
    }

    pub(crate) fn units_per_em(&self, emoji: Emoji) -> i64 {
        self.face(emoji).units_per_em
    }

    pub(crate) fn advance(&self, emoji: Emoji, glyph: u16) -> i64 {
        self.face(emoji).advance(glyph)
    }

    /// The highest and the lowest point of the emoji of a font.
    pub(crate) fn ink(&self, emoji: Emoji) -> (i64, i64) {
        match emoji {
            Emoji::Color => COLOR_INK,
            Emoji::Mono => MONO_INK,
        }
    }

    /// The outline of a glyph of the monochrome font.
    pub(crate) fn outline(&self, glyph: u16) -> Vec<Contour> {
        // fallback: the file is compiled in, and a test reads every glyph of it
        self.mono.contours(glyph).unwrap_or_default()
    }

    /// The layers of a glyph of the font in colour, from the bottom up.
    pub(crate) fn parts(&self, glyph: u16) -> Vec<Part> {
        // fallback: the file is compiled in, and a test reads every glyph of it
        self.read_parts(glyph).unwrap_or_default()
    }

    fn read_parts(&self, glyph: u16) -> Option<Vec<Part>> {
        let data = self.color.data;
        let list = self.paints.colr + index(u32_at(data, self.paints.colr + 14)?)?;
        let (mut low, mut high) = (0, index(u32_at(data, list)?)?);
        while low < high {
            let middle = low + (high - low) / 2;
            let record = list + 4 + 6 * middle;
            match u16_at(data, record)?.cmp(&glyph) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
                std::cmp::Ordering::Equal => {
                    let at = list + index(u32_at(data, record + 2)?)?;
                    return self.paint(at, &Matrix::IDENTITY, 0);
                }
            }
        }
        None
    }

    /// The parts of a paint; `None` for one the font is not known to use.
    fn paint(&self, at: usize, outer: &Matrix, depth: u8) -> Option<Vec<Part>> {
        // A loop in the graph would never end.
        if depth > 32 {
            return None;
        }
        let data = self.color.data;
        match data.get(at)? {
            // PaintColrLayers: a run of the list of layers.
            1 => {
                let list = self.paints.colr + index(u32_at(data, self.paints.colr + 18)?)?;
                let first = index(u32_at(data, at + 2)?)?;
                let mut out = Vec::new();
                for i in first..first + usize::from(*data.get(at + 1)?) {
                    let layer = list + index(u32_at(data, list + 4 + 4 * i)?)?;
                    out.extend(self.paint(layer, outer, depth + 1)?);
                }
                Some(out)
            }
            // PaintGlyph: an outline, filled.
            10 => {
                let glyph = u16_at(data, at + 4)?;
                Some(vec![Part::Shape {
                    contours: self.color.contours(glyph)?,
                    at: *outer,
                    fill: self.fill(at + u24_at(data, at + 1)?, outer)?,
                }])
            }
            // PaintComposite: a source, a mode and a backdrop.
            32 => {
                let source = at + u24_at(data, at + 1)?;
                let backdrop = at + u24_at(data, at + 5)?;
                match (*data.get(at + 4)?, *data.get(source)?) {
                    // Source in, over one colour: only its opacity counts.
                    (5, _) => {
                        // fallback: a mask that is no plain colour is a paint this reader does not know
                        let Fill::Solid(_, alpha) = self.fill(backdrop, outer)? else {
                            return None;
                        };
                        let parts = self.paint(source, outer, depth + 1)?;
                        Some(vec![Part::Faded(parts, alpha)])
                    }
                    // Soft light: a gradient cut to the backdrop it lights.
                    (20, 32) if *data.get(source + 4)? == 5 => {
                        let parts = self.paint(backdrop, outer, depth + 1)?;
                        let mask = source + u24_at(data, source + 5)?;
                        if self.paint(mask, outer, depth + 1)? != parts {
                            return None;
                        }
                        let light = self.fill(source + u24_at(data, source + 1)?, outer)?;
                        Some(vec![Part::Lit(parts, light)])
                    }
                    _ => None,
                }
            }
            // A transform of the paint it holds.
            _ => {
                let (inner, child) = self.transform(at)?;
                self.paint(child, &outer.after(&inner), depth + 1)
            }
        }
    }

    /// The colours of a paint that fills, under the transforms around it.
    fn fill(&self, mut at: usize, outer: &Matrix) -> Option<Fill> {
        let data = self.color.data;
        let mut matrix = *outer;
        for _ in 0..8 {
            let axis = match data.get(at)? {
                // PaintSolid.
                2 => {
                    let color = self.color(u16_at(data, at + 1)?)?;
                    return Some(Fill::Solid(color, opacity(data, at + 3)?));
                }
                // PaintLinearGradient.
                4 => {
                    let dot = |i: usize| {
                        Some((
                            short_at(data, at + 4 + 4 * i)?,
                            short_at(data, at + 6 + 4 * i)?,
                        ))
                    };
                    Axis::Linear(dot(0)?, dot(1)?, dot(2)?)
                }
                // PaintRadialGradient.
                6 => {
                    let circle = |i: usize| {
                        let at = at + 4 + 6 * i;
                        let center = (short_at(data, at)?, short_at(data, at + 2)?);
                        Some((center, i64::from(u16_at(data, at + 4)?)))
                    };
                    let ((from, small), (to, large)) = (circle(0)?, circle(1)?);
                    Axis::Radial(from, small, to, large)
                }
                _ => {
                    let (inner, child) = self.transform(at)?;
                    matrix = matrix.after(&inner);
                    at = child;
                    continue;
                }
            };
            return Some(Fill::Gradient {
                axis,
                at: matrix,
                stops: self.stops(at + u24_at(data, at + 1)?)?,
            });
        }
        None
    }

    /// The transform of a paint that is one, and the paint it holds.
    fn transform(&self, at: usize) -> Option<(Matrix, usize)> {
        let data = self.color.data;
        let child = at + u24_at(data, at + 1)?;
        // A scale in 2.14 fixed point, and a length, brought to 16.16.
        let scale = |i: usize| Some(4 * short_at(data, at + 4 + 2 * i)?);
        let length = |i: usize| Some(ONE * short_at(data, at + 4 + 2 * i)?);
        let mut matrix = Matrix::IDENTITY;
        match data.get(at)? {
            // PaintTransform.
            12 => {
                let affine = at + u24_at(data, at + 4)?;
                let value = |i: usize| fixed_at(data, affine + 4 * i);
                matrix = Matrix {
                    xx: value(0)?,
                    yx: value(1)?,
                    xy: value(2)?,
                    yy: value(3)?,
                    dx: value(4)?,
                    dy: value(5)?,
                };
            }
            // PaintTranslate.
            14 => (matrix.dx, matrix.dy) = (length(0)?, length(1)?),
            // PaintScale.
            16 => (matrix.xx, matrix.yy) = (scale(0)?, scale(1)?),
            // PaintScaleAroundCenter.
            18 => {
                (matrix.xx, matrix.yy) = (scale(0)?, scale(1)?);
                let center = (short_at(data, at + 8)?, short_at(data, at + 10)?);
                matrix.dx = (ONE - matrix.xx) * center.0;
                matrix.dy = (ONE - matrix.yy) * center.1;
            }
            _ => return None,
        }
        Some((matrix, child))
    }

    /// The stops of a colour line whose ends go on.
    fn stops(&self, at: usize) -> Option<Vec<Stop>> {
        let data = self.color.data;
        let count = usize::from(u16_at(data, at + 1)?);
        if *data.get(at)? != 0 || count < 2 {
            return None;
        }
        let mut stops: Vec<Stop> = Vec::with_capacity(count);
        for i in 0..count {
            let at = at + 3 + 6 * i;
            let offset = short_at(data, at)?;
            // fallback: the first stop follows none, and starts the line
            let last = stops.last().map_or(0, |stop| stop.offset);
            if !(last..=FULL).contains(&offset) {
                return None;
            }
            stops.push(Stop {
                offset,
                color: self.color(u16_at(data, at + 2)?)?,
                alpha: opacity(data, at + 4)?,
            });
        }
        Some(stops)
    }

    /// A colour of the first palette, which is opaque.
    fn color(&self, rank: u16) -> Option<Color> {
        let (data, cpal) = (self.color.data, self.paints.cpal);
        if rank >= u16_at(data, cpal + 2)? {
            return None;
        }
        let first = usize::from(u16_at(data, cpal + 12)?);
        let at = cpal + index(u32_at(data, cpal + 8)?)? + 4 * (first + usize::from(rank));
        match data.get(at..at + 4)? {
            &[blue, green, red, 255] => Some(Color { red, green, blue }),
            _ => None,
        }
    }
}

/// An opacity, from 0 to [`FULL`].
fn opacity(data: &[u8], at: usize) -> Option<i64> {
    short_at(data, at).filter(|alpha| (0..=FULL).contains(alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<(usize, String, Option<Emoji>)> {
        let chars: Vec<char> = text.chars().collect();
        cluster(&chars).map(|c| (c.len, c.core.into_iter().collect(), c.choice))
    }

    #[test]
    fn a_cluster_takes_the_characters_of_one_emoji() {
        for (text, len) in [
            ("🚀🚀", 1),
            ("🚀\u{FE0F}x", 2),
            ("👍🏽 ok", 2),
            // Two flags in a row, then a letter alone.
            ("🇫🇷🇩🇪", 2),
            ("🇫", 1),
            ("1\u{FE0F}\u{20E3}", 3),
            ("#\u{20E3}", 2),
            // A family, and a joiner inside of a skin tone and a selector.
            ("👨‍👩‍👧‍👦🚀", 7),
            ("👩🏽‍⚕️", 5),
            ("❤️‍🔥", 4),
            // Scotland: a flag, its tags, the one that ends them.
            (
                "🏴\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}!",
                7,
            ),
            // Nothing is joined after the joiner: a sequence cut short.
            ("🚀\u{200D}x", 2),
        ] {
            assert_eq!(read(text).unwrap().0, len, "{text}");
        }
        for text in [
            "",
            "a",
            "1",
            "1\u{FE0F}",
            "*x",
            "中",
            "\u{FE0F}",
            "\u{200D}",
        ] {
            assert_eq!(read(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_first_selector_decides_and_none_is_kept() {
        let of = |text| read(text).unwrap();
        assert_eq!(of("⚠\u{FE0E}"), (2, "⚠".to_string(), Some(Emoji::Mono)));
        assert_eq!(of("⚠\u{FE0F}"), (2, "⚠".to_string(), Some(Emoji::Color)));
        assert_eq!(of("⚠").2, None);
        assert_eq!(of("👩\u{200D}⚕\u{FE0F}").2, None);
        assert_eq!(of("👩\u{200D}⚕\u{FE0F}").1, "👩\u{200D}⚕");
        assert_eq!(
            of("1\u{FE0E}\u{20E3}"),
            (3, "1\u{20E3}".into(), Some(Emoji::Mono))
        );
    }

    #[test]
    fn the_ranges_are_in_order_and_apart() {
        for pair in EMOJI.windows(2) {
            assert!(
                pair[0].0 <= pair[0].1 && pair[0].1 + 1 < pair[1].0,
                "{pair:x?}"
            );
        }
        assert!(is('🚀') && is('©') && !is('1') && !is('🇫') && !is('é'));
    }

    #[cfg(feature = "emoji")]
    mod fonts {
        use super::*;
        use crate::font::EM;

        fn faces() -> Faces {
            Faces::embedded(EM).unwrap().unwrap()
        }

        /// The highest and the lowest point of contours, transformed.
        fn bounds(ink: &mut (i64, i64), contours: &[Contour], at: &Matrix) {
            for &(x, y, _) in contours.iter().flatten() {
                let y = at.apply(i128::from(x), i128::from(y), 1).1;
                let one = i128::from(ONE);
                // Away from the baseline, to the next whole unit.
                ink.0 = ink
                    .0
                    .max(i64::try_from((y + one - 1).div_euclid(one)).unwrap());
                ink.1 = ink.1.min(i64::try_from(y.div_euclid(one)).unwrap());
            }
        }

        fn walk(parts: &[Part], see: &mut impl FnMut(&Part)) {
            for part in parts {
                see(part);
                if let Part::Faded(parts, _) | Part::Lit(parts, _) = part {
                    walk(parts, see);
                }
            }
        }

        #[test]
        fn every_glyph_reads_within_the_recorded_ink() {
            let faces = faces();
            let mut ink = (0, 0);
            let mut painted = 0;
            for glyph in 0..u16::try_from(faces.color.glyphs).unwrap() {
                // Most glyphs are the outline of a layer, and have no paint.
                let Some(parts) = faces.read_parts(glyph) else {
                    continue;
                };
                painted += 1;
                walk(&parts, &mut |part| match part {
                    Part::Shape { contours, at, .. } => bounds(&mut ink, contours, at),
                    Part::Faded(..) => {}
                    Part::Lit(parts, _) => {
                        // The light falls where a layer is opaque: one that
                        // is not stands within the height of those that are,
                        // so that the clip of the SVG cuts it as the PNG.
                        let (mut opaque, mut all) = ((0, 0), (0, 0));
                        for part in parts {
                            if let Part::Shape { contours, at, fill } = part
                                && match fill {
                                    Fill::Solid(_, alpha) => *alpha == FULL,
                                    Fill::Gradient { stops, .. } => {
                                        stops.iter().all(|s| s.alpha == FULL)
                                    }
                                }
                            {
                                bounds(&mut opaque, contours, at);
                            }
                        }
                        walk(parts, &mut |part| {
                            if let Part::Shape { contours, at, .. } = part {
                                bounds(&mut all, contours, at);
                            }
                        });
                        assert!(all.0 <= opaque.0 + 1 && all.1 >= opaque.1 - 1);
                    }
                });
            }
            // As many as the table lists: none is left out as unknown.
            assert_eq!(painted, 4012);
            assert_eq!(ink, COLOR_INK);

            let mut ink = (0, 0);
            for glyph in 0..u16::try_from(faces.mono.glyphs).unwrap() {
                let contours = faces.mono.contours(glyph).unwrap();
                bounds(&mut ink, &contours, &Matrix::IDENTITY);
            }
            assert_eq!(ink, MONO_INK);
        }

        #[test]
        fn the_ranges_are_the_characters_of_the_colour_font() {
            let faces = faces();
            // What it maps besides: the parts of the sequences, a space, and
            // glyphs of its own in the private use planes.
            let component = |c: char| {
                matches!(c, ' ' | '#' | '*' | '0'..='9' | JOINER | KEYCAP)
                    || matches!(c, TEXT_SELECTOR | EMOJI_SELECTOR | '\u{E0020}'..=LAST_TAG)
                    || regional(c)
                    || c >= '\u{F0000}'
            };
            for c in ('\0'..=char::MAX).filter(|&c| !component(c)) {
                assert_eq!(faces.color.glyph(&[c]).is_some(), is(c), "{c:?}");
            }
        }

        #[test]
        fn a_sequence_has_its_own_glyph_or_none() {
            let faces = faces();
            let core = |text: &str| -> Vec<char> { text.chars().collect() };
            // In one ink a skin tone does not show: it has the plain glyph.
            let (tone, plain) = (core("👍🏽"), core("👍"));
            assert_ne!(
                faces.glyph(Emoji::Color, &tone),
                faces.glyph(Emoji::Color, &plain)
            );
            assert_eq!(
                faces.glyph(Emoji::Mono, &tone),
                faces.glyph(Emoji::Mono, &plain)
            );
            for text in ["1\u{20E3}", "🇫🇷", "👩\u{200D}💻", "❤\u{200D}🔥"] {
                for emoji in Emoji::ALL {
                    let glyph = faces.glyph(emoji, &core(text)).unwrap();
                    let first = faces
                        .face(emoji)
                        .map
                        .glyph(faces.face(emoji).data, core(text)[0]);
                    assert_ne!(Some(glyph), first, "{text}");
                }
            }
            for text in ["🇫", "🇦🇦", "🚀🏽", "🚀\u{200D}🚀", "👩\u{200D}💻\u{200D}💻"]
            {
                for emoji in Emoji::ALL {
                    assert_eq!(faces.glyph(emoji, &core(text)), None, "{text}");
                }
            }
        }
    }
}
