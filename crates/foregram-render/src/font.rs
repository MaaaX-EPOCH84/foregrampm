// ForegramPM — the embedded fonts: Lato 2.015, read and subset here, completed by the CJK and emoji fonts.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! A TrueType reader limited to what the drawing needs — `head`, `hhea`,
//! `maxp`, `hmtx`, `loca`, `glyf` and the Windows Unicode `cmap` — and a
//! writer of subsets. The fonts are compiled in, as they were released: the
//! same text gives the same widths and the same subset on every machine.
//!
//! One character is one glyph: no ligature, no kerning, no mark placed by
//! the font's layout tables. A combining mark is therefore refused, like a
//! character the font does not map. An emoji alone may take several
//! characters: see `emoji.rs`, which holds its fonts.
//!
//! Lato comes first: an emoji it has, `©` or `↔`, is its own unless a
//! selector asks for the colours. The other emoji come from their fonts, and
//! a drawing that declares a language takes from the CJK font of `cjk.rs`
//! the characters left.

use std::collections::{BTreeMap, BTreeSet};

use foregram_graph::{Arg, Diagnostic, Emoji, Lang, Message, Pos, Writing};

#[cfg(feature = "png")]
use crate::cff::Path;
use crate::cjk::{self, Face, Missing};
#[cfg(feature = "png")]
use crate::emoji::Part;
use crate::emoji::{self, Faces};
use crate::scripts::{self, Reason};

const REGULAR: &[u8] = include_bytes!("../fonts/Lato-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../fonts/Lato-Bold.ttf");

/// The code points Lato maps that are combining marks — Unicode general
/// category `Mn` or `Me` — as inclusive ranges. Placing one over its base
/// letter needs the font's layout tables, which are not used.
const COMBINING: &[(u32, u32)] = &[
    (0x0300, 0x036F),
    (0x0483, 0x0486),
    (0x0488, 0x0489),
    (0x1DC0, 0x1DCA),
    (0x1DFE, 0x1DFF),
    (0x20DD, 0x20DD),
    (0xFE20, 0xFE23),
];

/// The two weights of the embedded fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    /// Regular.
    Regular,
    /// Bold.
    Bold,
}

impl Weight {
    /// Both weights, regular first.
    pub const ALL: [Weight; 2] = [Weight::Regular, Weight::Bold];

    /// The file name of the weight, and its bytes.
    fn file(self) -> (&'static str, &'static [u8]) {
        match self {
            Weight::Regular => ("Lato-Regular.ttf", REGULAR),
            Weight::Bold => ("Lato-Bold.ttf", BOLD),
        }
    }
}

/// A character of a text that the embedded fonts do not draw: one they do
/// not map, a control character, a combining mark, or a character of the CJK
/// font without a language to pick its form; or the first character of an
/// emoji they do not have, which counts for all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uncovered {
    /// Its rank in the text, in characters, counted from 0.
    pub index: usize,
    /// The character.
    pub char: char,
    /// Whether it is a combining mark, or a conjoining letter of hangul,
    /// that a font maps but cannot place.
    pub combining: bool,
}

impl Uncovered {
    /// The refusal, at the position of the character in the caller's file:
    /// `FNT002` when only a language is missing to draw it, `FNT003` when
    /// it takes the CJK font and the build does not hold it, `FNT004` for
    /// an emoji and `FNT005` when the build does not hold its fonts,
    /// `FNT006` for a script that a font would not be enough to draw,
    /// `FNT001` otherwise. [`Font::refusal`] knows the text, and says more
    /// of an emoji.
    pub fn diagnostic(self, pos: Pos) -> Diagnostic {
        let message = if self.combining {
            Message::new("FNT001.combining")
        } else if emoji::is(self.char) {
            Message::new(if emoji::EMBEDDED { "FNT004" } else { "FNT005" })
        } else {
            match cjk::missing(self.char) {
                Missing::Language => {
                    let langs = Lang::ALL.map(|lang| format!("`{}`", lang.as_str()));
                    Message::new("FNT002").text("langs", langs.join(", "))
                }
                Missing::Font => Message::new("FNT003"),
                Missing::Nothing => match scripts::left_out(self.char) {
                    Some((script, reason)) => Message::new(match reason {
                        Reason::Shaping => "FNT006",
                        Reason::RightToLeft => "FNT006.rtl",
                        Reason::Both => "FNT006.both",
                    })
                    .text("script", script),
                    None if scripts::directs(self.char) => Message::new("FNT001.direction"),
                    None => Message::new("FNT001"),
                },
            }
        };
        Diagnostic::new(pos, message.text("char", self.code()))
    }

    /// The code point, as a message writes it.
    fn code(self) -> String {
        format!("U+{:04X}", u32::from(self.char))
    }
}

/// A byte range of a table in the font file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Table {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// The units of the em the fonts are measured in together: a multiple of
/// the em of each, 2000 for Lato, 1000 for the CJK font, 1024 and 2048 for
/// those of the emoji. A width is so summed exactly, and rounded once.
pub(crate) const EM: i64 = 256_000;

/// A glyph of one of the fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    Lato(u16),
    Cjk(u16),
    Emoji(Emoji, u16),
}

/// What draws characters of a text: one glyph, for one character or for
/// those of an emoji.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    /// The rank of its first character in the text, and how many it takes.
    pub(crate) index: usize,
    pub(crate) len: usize,
    /// Its first character.
    pub(crate) char: char,
    pub(crate) glyph: Glyph,
}

/// The outline of a glyph, and the units of the em of the font it comes
/// from.
#[cfg(feature = "png")]
pub(crate) enum Outline {
    /// Quadratic contours, as TrueType draws them.
    Quadratic(Vec<Contour>, i64),
    /// Lines and cubic arcs.
    Cubic(Path, i64),
    /// The layers of an emoji in colour.
    Layers(Vec<Part>, i64),
}

/// A weight of the embedded fonts, read: Lato, its metrics, its character
/// map and what the subset writer copies; and the CJK font behind it, when
/// a language picks its forms.
#[derive(Clone, Debug)]
pub struct Font {
    data: &'static [u8],
    units_per_em: i64,
    ascender: i64,
    descender: i64,
    /// The highest and the lowest point of the outlines of the characters
    /// the font draws, in font units from the baseline, y pointing up.
    ink_top: i64,
    ink_bottom: i64,
    /// Character to glyph, sorted by character; glyph 0 never appears.
    cmap: Vec<(char, u16)>,
    /// Advance and left side bearing of each glyph.
    metrics: Vec<(u16, i16)>,
    /// Start of each glyph in `glyf`, one more than the glyphs.
    loca: Vec<usize>,
    glyf: Table,
    head: Table,
    hhea: Table,
    maxp: Table,
    os2: Table,
    name: Table,
    post: Table,
    /// The CJK font, for the characters Lato does not have.
    cjk: Option<Face>,
    /// The emoji fonts, unless the build does not hold them.
    emoji: Option<Faces>,
    /// How an emoji without a selector is shown.
    shown: Emoji,
}

/// The fault of a font compiled in that does not read, named by its file.
fn unreadable(file: &str, table: &str) -> Diagnostic {
    let message = Message::new("INT004")
        .text("font", file)
        .text("table", table);
    Diagnostic::new(Pos::NONE, message)
}

impl Font {
    /// The weight of the embedded font, read: Lato, and the emoji in
    /// colour. Each glyph of Lato is checked as it is read, so that
    /// measuring and subsetting cannot meet a broken one. A font that does
    /// not read is a fault of the build: `INT004`.
    pub fn embedded(weight: Weight) -> Result<Font, Diagnostic> {
        Font::embedded_with(weight, Writing::default())
    }

    /// The weight of the embedded fonts for a drawing in a language: that of
    /// [`Font::embedded`], and the CJK font, in the forms of that language,
    /// for the characters left. Without a language, or in a build without
    /// the Cargo feature `cjk`, it is as [`Font::embedded`] gives it.
    /// Vertical metrics stay those of Lato.
    pub fn embedded_in(weight: Weight, lang: Option<Lang>) -> Result<Font, Diagnostic> {
        let writing = Writing {
            lang,
            ..Writing::default()
        };
        Font::embedded_with(weight, writing)
    }

    /// The weight of the embedded fonts for what a file declares: its
    /// language, as [`Font::embedded_in`] takes it, and how it shows an
    /// emoji that no selector follows. The emoji are the same in both
    /// weights; a build without the Cargo feature `emoji` has none, and
    /// refuses them.
    pub fn embedded_with(weight: Weight, writing: Writing) -> Result<Font, Diagnostic> {
        let (file, data) = weight.file();
        let mut font = Font::open(file, data)?;
        if let Some(lang) = writing.lang {
            font.cjk = Face::embedded(weight, lang, font.units_per_em)
                .map_err(|(file, table)| unreadable(file, table))?;
        }
        font.emoji = Faces::embedded(EM).map_err(|(file, table)| unreadable(file, table))?;
        font.shown = writing.emoji;
        Ok(font)
    }

    /// Reads a font compiled in, named by its file for the fault.
    fn open(file: &str, data: &'static [u8]) -> Result<Font, Diagnostic> {
        Font::read(data).map_err(|table| unreadable(file, table))
    }

    /// Reads a TrueType file; on failure, the name of the table at fault.
    fn read(data: &'static [u8]) -> Result<Font, &'static str> {
        let tables = directory(data, 0, &[0, 1, 0, 0]).ok_or("sfnt")?;
        let table = |tag: &'static str| tables.get(tag).copied().ok_or(tag);
        let head = table("head")?;
        let hhea = table("hhea")?;
        let maxp = table("maxp")?;
        let hmtx = table("hmtx")?;
        let loca = table("loca")?;
        let glyf = table("glyf")?;
        let cmap = table("cmap")?;
        let os2 = table("OS/2")?;
        let name = table("name")?;
        let post = table("post")?;

        let units_per_em = i64::from(u16_at(data, head.start + 18).ok_or("head")?);
        let long_loca = match i16_at(data, head.start + 50).ok_or("head")? {
            0 => false,
            1 => true,
            _ => return Err("head"),
        };
        if units_per_em == 0 || EM % units_per_em != 0 || head.end - head.start < 54 {
            return Err("head");
        }
        let glyphs = usize::from(u16_at(data, maxp.start + 4).ok_or("maxp")?);
        if hhea.end - hhea.start < 36 || maxp.end - maxp.start < 6 {
            return Err("hhea");
        }
        let ascender = i64::from(i16_at(data, hhea.start + 4).ok_or("hhea")?);
        let descender = i64::from(i16_at(data, hhea.start + 6).ok_or("hhea")?);
        let long_metrics = usize::from(u16_at(data, hhea.start + 34).ok_or("hhea")?);
        if post.end - post.start < 32 || os2.end - os2.start < 68 {
            return Err("post");
        }

        let metrics = read_hmtx(data, hmtx, glyphs, long_metrics).ok_or("hmtx")?;
        let loca = read_loca(data, loca, glyphs, long_loca, glyf).ok_or("loca")?;
        let cmap = read_cmap(data, cmap, glyphs).ok_or("cmap")?;
        let mut font = Font {
            data,
            units_per_em,
            ascender,
            descender,
            ink_top: 0,
            ink_bottom: 0,
            cmap,
            metrics,
            loca,
            glyf,
            head,
            hhea,
            maxp,
            os2,
            name,
            post,
            cjk: None,
            emoji: None,
            shown: Emoji::default(),
        };
        // The lowest and the highest point of each glyph that has points.
        let mut heights: Vec<Option<(i64, i64)>> = Vec::with_capacity(glyphs);
        for glyph in 0..glyphs {
            // A glyph index always fits: `glyphs` came from a 16-bit field.
            let glyph = u16::try_from(glyph).map_err(|_| "maxp")?;
            font.outline(glyph, &BTreeMap::new(), true).ok_or("glyf")?;
            let contours = font.contours(glyph, 0).ok_or("glyf")?;
            let ys = || contours.iter().flatten().map(|&(_, y, _)| y);
            heights.push(ys().min().zip(ys().max()));
        }
        // The ink of the characters the font draws: glyphs no character
        // reaches, and those of refused characters, do not count.
        for &(c, glyph) in &font.cmap {
            if font.glyph(c).is_err() {
                continue;
            }
            if let Some(&Some((low, high))) = heights.get(usize::from(glyph)) {
                font.ink_bottom = font.ink_bottom.min(low);
                font.ink_top = font.ink_top.max(high);
            }
        }
        Ok(font)
    }

    /// The pieces of a text on one line, each with the pen position where it
    /// starts, in units of [`EM`] from the start of the text; or the first
    /// character the font does not draw. The pen moves by the advances
    /// alone, as [`Font::width`] sums them.
    pub(crate) fn pens(&self, text: &str) -> Result<Vec<(i64, Piece)>, Uncovered> {
        let mut pen: i64 = 0;
        let mut out = Vec::new();
        for piece in self.pieces(text) {
            let piece = piece?;
            out.push((pen, piece));
            // fallback: a sum past i64 would need a text of 10^13 characters
            pen = pen.saturating_add(self.advance(piece.glyph));
        }
        Ok(out)
    }

    /// The outline of a glyph of any of the fonts.
    #[cfg(feature = "png")]
    pub(crate) fn drawn(&self, glyph: Glyph) -> Outline {
        match (glyph, &self.cjk, &self.emoji) {
            (Glyph::Cjk(glyph), Some(face), _) => {
                Outline::Cubic(face.path(glyph), face.units_per_em())
            }
            (Glyph::Emoji(Emoji::Color, glyph), _, Some(faces)) => {
                Outline::Layers(faces.parts(glyph), faces.units_per_em(Emoji::Color))
            }
            (Glyph::Emoji(Emoji::Mono, glyph), _, Some(faces)) => {
                Outline::Quadratic(faces.outline(glyph), faces.units_per_em(Emoji::Mono))
            }
            (Glyph::Lato(glyph) | Glyph::Cjk(glyph) | Glyph::Emoji(_, glyph), ..) => {
                // fallback: every glyph was checked when the font was read
                let contours = self.contours(glyph, 0).unwrap_or_default();
                Outline::Quadratic(contours, self.units_per_em)
            }
        }
    }

    /// The advance of a glyph, in units of [`EM`], whichever its font.
    fn advance(&self, glyph: Glyph) -> i64 {
        match (glyph, &self.cjk, &self.emoji) {
            (Glyph::Cjk(glyph), Some(face), _) => EM / face.units_per_em() * face.advance(glyph),
            (Glyph::Emoji(emoji, glyph), _, Some(faces)) => {
                EM / faces.units_per_em(emoji) * faces.advance(emoji, glyph)
            }
            (Glyph::Lato(glyph) | Glyph::Cjk(glyph) | Glyph::Emoji(_, glyph), ..) => {
                // fallback: every glyph of the map has metrics, checked when the font was read
                let advance = self.metrics.get(usize::from(glyph)).map_or(0, |m| m.0);
                EM / self.units_per_em * i64::from(advance)
            }
        }
    }

    /// The emoji fonts, if the build holds them.
    pub(crate) fn emoji(&self) -> Option<&Faces> {
        self.emoji.as_ref()
    }

    /// The language of the CJK font behind Lato, if there is one.
    pub(crate) fn lang(&self) -> Option<Lang> {
        self.cjk.as_ref().map(|face| face.lang)
    }

    /// The contours of a glyph of Lato: see [`contours_of`]. Checked for
    /// every glyph when the font is read; `None` for a broken one.
    pub(crate) fn contours(&self, glyph: u16, depth: u8) -> Option<Vec<Contour>> {
        contours_of(&|glyph| self.glyph_data(glyph), glyph, depth)
    }

    /// The glyph of a character that is no emoji, Lato first; or whether it
    /// is refused as a combining mark.
    fn pick(&self, c: char) -> Result<Glyph, bool> {
        match self.glyph(c) {
            Ok(glyph) => Ok(Glyph::Lato(glyph)),
            Err(true) => Err(true),
            Err(false) if c.is_control() => Err(false),
            Err(false) => {
                let glyph = self.cjk.as_ref().and_then(|face| face.glyph(c));
                glyph.map(Glyph::Cjk).ok_or(false)
            }
        }
    }

    /// The glyph of an emoji: that of Lato for one of its characters, unless
    /// the colours are asked for; that of the emoji font otherwise.
    fn pick_emoji(&self, cluster: &emoji::Cluster) -> Option<Glyph> {
        if let &[c] = cluster.core.as_slice()
            && cluster.choice != Some(Emoji::Color)
            && let Ok(glyph) = self.glyph(c)
        {
            return Some(Glyph::Lato(glyph));
        }
        // fallback: without a selector, what the drawing shows is the rule
        let emoji = cluster.choice.unwrap_or(self.shown);
        let glyph = self.emoji.as_ref()?.glyph(emoji, &cluster.core)?;
        Some(Glyph::Emoji(emoji, glyph))
    }

    /// The glyph of a character in Lato, if it draws it alone.
    fn glyph(&self, c: char) -> Result<u16, bool> {
        let code = u32::from(c);
        if COMBINING.iter().any(|&(a, b)| (a..=b).contains(&code)) || cjk::combining(c) {
            return Err(true);
        }
        if c.is_control() || scripts::directs(c) {
            return Err(false);
        }
        match self.cmap.binary_search_by_key(&c, |&(c, _)| c) {
            // fallback: the index comes from the search itself
            Ok(i) => self.cmap.get(i).map(|&(_, g)| g).ok_or(false),
            Err(_) => Err(false),
        }
    }

    /// The pieces of a text, in order, each one drawn or refused.
    fn pieces(&self, text: &str) -> Vec<Result<Piece, Uncovered>> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::with_capacity(chars.len());
        let mut index = 0;
        while let Some(&char) = chars.get(index) {
            // fallback: the index is that of the character just found
            let cluster = emoji::cluster(chars.get(index..).unwrap_or_default());
            let (len, glyph) = match &cluster {
                Some(cluster) => (cluster.len, self.pick_emoji(cluster).ok_or(false)),
                None => (1, self.pick(char)),
            };
            out.push(match glyph {
                Ok(glyph) => Ok(Piece {
                    index,
                    len,
                    char,
                    glyph,
                }),
                Err(combining) => Err(Uncovered {
                    index,
                    char,
                    combining,
                }),
            });
            index += len;
        }
        out
    }

    /// Every character of a text that the font does not draw, in order; an
    /// emoji it does not have counts once, by its first character.
    pub fn uncovered(&self, text: &str) -> Vec<Uncovered> {
        let pieces = self.pieces(text).into_iter();
        pieces.filter_map(Result::err).collect()
    }

    /// The refusal of a character of a text, which [`Font::uncovered`]
    /// found, at its position in the caller's file: that of
    /// [`Uncovered::diagnostic`], and for an emoji what it is missing from —
    /// the monochrome font, which has fewer, or both —, and how many
    /// characters make it.
    pub fn refusal(&self, text: &str, uncovered: Uncovered, pos: Pos) -> Diagnostic {
        let chars: Vec<char> = text.chars().skip(uncovered.index).collect();
        // fallback: a character that opens no emoji is told by itself
        let Some(cluster) = emoji::cluster(&chars).filter(|_| !uncovered.combining) else {
            return uncovered.diagnostic(pos);
        };
        // fallback: without a selector, what the drawing shows is the rule
        let shown = cluster.choice.unwrap_or(self.shown);
        let message = match (&self.emoji, shown, cluster.core.len()) {
            (None, ..) => Message::new("FNT005"),
            (_, Emoji::Color, 1) => Message::new("FNT004"),
            (_, Emoji::Mono, 1) => Message::new("FNT004.mono"),
            (_, Emoji::Color, n) => Message::new("FNT004.sequence").text("n", n),
            (_, Emoji::Mono, n) => Message::new("FNT004.sequence-mono").text("n", n),
        };
        Diagnostic::new(pos, message.text("char", uncovered.code()))
    }

    /// Of the refusals of a file, in order, keeps the first of those that
    /// have one answer for all: a language to declare (`FNT002`), another
    /// build (`FNT003`, `FNT005`), a script that is not drawn (`FNT006`,
    /// the first of each script). The others stay as they are.
    pub fn first_refusals(diags: &mut Vec<Diagnostic>) {
        let mut seen: Vec<(&'static str, Option<Arg>)> = Vec::new();
        diags.retain(|diag| {
            let script = match diag.code {
                "FNT002" | "FNT003" | "FNT005" => None,
                "FNT006" => {
                    let mut args = diag.message.args.iter();
                    args.find(|(name, _)| *name == "script")
                        .map(|(_, script)| script.clone())
                }
                _ => return true,
            };
            let cause = (diag.code, script);
            let first = !seen.contains(&cause);
            if first {
                seen.push(cause);
            }
            first
        });
    }

    /// The width of a text on one line at `size`, both in hundredths of a
    /// pixel: the advances of its glyphs, in font units, summed, then scaled
    /// and rounded once, to the nearest, a half up. No kerning. Refuses the
    /// first character the font does not draw.
    pub fn width(&self, text: &str, size: i64) -> Result<i64, Uncovered> {
        let mut units: i64 = 0;
        for piece in self.pieces(text) {
            // fallback: a sum past i64 would need a text of 10^13 characters
            units = units.saturating_add(self.advance(piece?.glyph));
        }
        Ok(scale(units, EM, size))
    }

    /// The ascent above the baseline at `size`, in hundredths of a pixel:
    /// `ascender` of `hhea`, scaled.
    pub fn ascent(&self, size: i64) -> i64 {
        scale(self.ascender, self.units_per_em, size)
    }

    /// The descent below the baseline at `size`, in hundredths of a pixel, a
    /// positive number: `descender` of `hhea`, scaled.
    pub fn descent(&self, size: i64) -> i64 {
        scale(-self.descender, self.units_per_em, size)
    }

    /// How high the ink of a text can rise above the baseline at `size`, in
    /// hundredths of a pixel: the highest point of the outlines of the
    /// characters the font draws, control points included. More than
    /// [`Font::ascent`]: a capital under two stacked marks, `Ǻ`, rises
    /// above the ascent of `hhea`. A box sized from the ascent needs a
    /// margin of the difference at least.
    pub fn ink_ascent(&self, size: i64) -> i64 {
        scale(self.ink().0, EM, size)
    }

    /// How low the ink of a text can go below the baseline at `size`, in
    /// hundredths of a pixel, a positive number: the lowest point of the
    /// outlines of the characters the font draws, control points included.
    pub fn ink_descent(&self, size: i64) -> i64 {
        scale(-self.ink().1, EM, size)
    }

    /// The highest and the lowest point of all the fonts, in units of
    /// [`EM`].
    fn ink(&self) -> (i64, i64) {
        let mut inks = vec![(self.units_per_em, (self.ink_top, self.ink_bottom))];
        inks.extend(self.cjk.as_ref().map(|f| (f.units_per_em(), f.ink())));
        if let Some(faces) = &self.emoji {
            inks.extend(Emoji::ALL.map(|e| (faces.units_per_em(e), faces.ink(e))));
        }
        inks.into_iter()
            .fold((0, 0), |(top, bottom), (em, (high, low))| {
                (top.max(EM / em * high), bottom.min(EM / em * low))
            })
    }

    /// A TrueType font holding the glyphs of the characters of `text` only,
    /// to embed in a drawing. Glyph 0, `.notdef`, comes first, then the
    /// glyphs used, components of composite glyphs included, in the order
    /// of the original font. Hinting and layout tables are dropped; the
    /// copyright, the licence and the names are kept. Refuses the first
    /// character the fonts do not draw. The characters the CJK font draws
    /// are left to [`Font::cjk_subset`]; the emoji are in no subset, a
    /// drawing holding their shapes.
    pub fn subset(&self, text: &str) -> Result<Vec<u8>, Uncovered> {
        let (map, _) = self.split(text)?;
        let mut keep: BTreeSet<u16> = map.values().copied().collect();
        keep.insert(0);
        let mut todo: Vec<u16> = keep.iter().copied().collect();
        while let Some(glyph) = todo.pop() {
            for part in self.components(glyph) {
                if keep.insert(part) {
                    todo.push(part);
                }
            }
        }
        let old: Vec<u16> = keep.into_iter().collect();
        let renumber: BTreeMap<u16, u16> = old
            .iter()
            .zip(0u16..)
            .map(|(&from, to)| (from, to))
            .collect();

        let mut glyf = Vec::new();
        let mut loca = Vec::new();
        let mut hmtx = Vec::new();
        for &glyph in &old {
            loca.extend(u32_bytes(glyf.len()));
            // fallback: every glyph was read when the font was, and its components are renumbered
            glyf.extend(self.outline(glyph, &renumber, false).unwrap_or_default());
            while glyf.len() % 4 != 0 {
                glyf.push(0);
            }
            // fallback: every glyph has metrics, checked when the font was read
            let (advance, lsb) = self
                .metrics
                .get(usize::from(glyph))
                .copied()
                .unwrap_or((0, 0));
            hmtx.extend(advance.to_be_bytes());
            hmtx.extend(lsb.to_be_bytes());
        }
        loca.extend(u32_bytes(glyf.len()));

        let count = u16_bytes(old.len());
        let chars: Vec<(char, u16)> = map
            .iter()
            .map(|(&c, g)| {
                // fallback: every glyph of the map is kept, hence renumbered
                (c, renumber.get(g).copied().unwrap_or(0))
            })
            .collect();

        let mut head = self.bytes(self.head).to_vec();
        put(&mut head, 8, &[0; 4]);
        put(&mut head, 50, &1u16.to_be_bytes());
        let mut hhea = self.bytes(self.hhea).to_vec();
        put(&mut hhea, 34, &count);
        let mut maxp = self.bytes(self.maxp).to_vec();
        put(&mut maxp, 4, &count);
        // Version 1.0: no function, instruction definition or instruction
        // left, since the hinting goes.
        if maxp.len() >= 32 {
            put(&mut maxp, 20, &[0; 4]);
            put(&mut maxp, 26, &[0; 2]);
        }
        let mut os2 = self.bytes(self.os2).to_vec();
        let first = chars.first().map_or(0, |&(c, _)| u32::from(c));
        let last = chars.last().map_or(0, |&(c, _)| u32::from(c));
        put(&mut os2, 64, &u16_bytes(first as usize));
        put(&mut os2, 66, &u16_bytes(last as usize));
        // fallback: `post` was checked to hold its 32-byte header when the font was read
        let mut post = self.bytes(self.post).get(..32).unwrap_or_default().to_vec();
        put(&mut post, 0, &0x0003_0000u32.to_be_bytes());

        let tables: [(&[u8; 4], Vec<u8>); 10] = [
            (b"OS/2", os2),
            (b"cmap", write_cmap(&chars)),
            (b"glyf", glyf),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (b"loca", loca),
            (b"maxp", maxp),
            (b"name", names(self.bytes(self.name))),
            (b"post", post),
        ];
        Ok(write_font(&[0, 1, 0, 0], &tables))
    }

    /// An OpenType font holding the glyphs of the characters of `text` that
    /// the CJK font draws, to embed beside [`Font::subset`]; `None` when
    /// there is none. Its outlines are those of the release, exactly,
    /// without their hints; the layout tables are dropped, the copyright,
    /// the licence and the names kept. Refuses the first character the
    /// fonts do not draw.
    pub fn cjk_subset(&self, text: &str) -> Result<Option<Vec<u8>>, Uncovered> {
        let (_, map) = self.split(text)?;
        let face = self.cjk.as_ref().filter(|_| !map.is_empty());
        Ok(face.map(|face| face.subset(&map)))
    }

    /// The characters of a text with their glyphs, those of Lato and those
    /// of the CJK font apart.
    #[allow(clippy::type_complexity)]
    pub(crate) fn split(
        &self,
        text: &str,
    ) -> Result<(BTreeMap<char, u16>, BTreeMap<char, u16>), Uncovered> {
        let mut lato = BTreeMap::new();
        let mut cjk = BTreeMap::new();
        for piece in self.pieces(text) {
            let piece = piece?;
            match piece.glyph {
                Glyph::Lato(glyph) => lato.insert(piece.char, glyph),
                Glyph::Cjk(glyph) => cjk.insert(piece.char, glyph),
                // An emoji is drawn, never set in a font of the drawing.
                Glyph::Emoji(..) => None,
            };
        }
        Ok((lato, cjk))
    }

    fn bytes(&self, table: Table) -> &'static [u8] {
        // fallback: table ranges were checked against the file when it was read
        self.data.get(table.start..table.end).unwrap_or_default()
    }

    /// The bytes of a glyph in `glyf`.
    fn glyph_data(&self, glyph: u16) -> Option<&'static [u8]> {
        let i = usize::from(glyph);
        let start = *self.loca.get(i)?;
        let end = *self.loca.get(i + 1)?;
        self.data
            .get(self.glyf.start + start..self.glyf.start + end)
    }

    /// The glyphs a composite glyph is made of; none for a simple one.
    fn components(&self, glyph: u16) -> Vec<u16> {
        let mut parts = Vec::new();
        // fallback: every glyph was read when the font was
        let Some(data) = self.glyph_data(glyph) else {
            return parts;
        };
        if data.len() < 10 || i16_at(data, 0).is_some_and(|n| n >= 0) {
            return parts;
        }
        let mut at = 10;
        while let (Some(flags), Some(part)) = (u16_at(data, at), u16_at(data, at + 2)) {
            parts.push(part);
            at += 4 + component_args(flags);
            if flags & MORE_COMPONENTS == 0 {
                break;
            }
        }
        parts
    }

    /// A glyph rewritten for a subset: instructions removed, components
    /// renumbered. With `check`, only checks that the glyph reads, every
    /// component an existing glyph. `None` for a broken glyph.
    fn outline(&self, glyph: u16, renumber: &BTreeMap<u16, u16>, check: bool) -> Option<Vec<u8>> {
        let data = self.glyph_data(glyph)?;
        if data.is_empty() {
            return Some(Vec::new());
        }
        let contours = i16_at(data, 0)?;
        let header = data.get(..10)?;
        let mut out = header.to_vec();
        if contours >= 0 {
            // Simple: end points, instructions, then flags and coordinates.
            let ends = 10 + 2 * usize::from(contours.unsigned_abs());
            let length = usize::from(u16_at(data, ends)?);
            let start = ends + 2 + length;
            let points = match contours {
                0 => 0,
                _ => usize::from(u16_at(data, ends - 2)?) + 1,
            };
            let end = start + simple_length(data.get(start..)?, points)?;
            out.extend(data.get(10..ends)?);
            out.extend([0, 0]);
            out.extend(data.get(start..end)?);
            return Some(out);
        }
        // Composite: each component, renumbered, without instructions.
        let mut at = 10;
        loop {
            let flags = u16_at(data, at)?;
            let part = u16_at(data, at + 2)?;
            let size = 4 + component_args(flags);
            let record = data.get(at..at + size)?;
            if usize::from(part) >= self.metrics.len() {
                return None;
            }
            let mut record = record.to_vec();
            put(&mut record, 0, &(flags & !HAVE_INSTRUCTIONS).to_be_bytes());
            if !check {
                put(&mut record, 2, &renumber.get(&part)?.to_be_bytes());
            }
            out.extend(record);
            at += size;
            if flags & MORE_COMPONENTS == 0 {
                return Some(out);
            }
        }
    }
}

/// `units × size / em`, rounded to the nearest, a half up.
fn scale(units: i64, em: i64, size: i64) -> i64 {
    let em = i128::from(em);
    // fallback: the product of two i64 fits an i128; only a sum of 10^13 advances times a huge size overflows
    let twice = i128::from(units)
        .checked_mul(i128::from(size))
        .and_then(|p| p.checked_mul(2))
        .and_then(|p| p.checked_add(em))
        .unwrap_or(i128::MAX);
    // fallback: a width past i64 saturates
    i64::try_from(twice.div_euclid(2 * em)).unwrap_or(i64::MAX)
}

/// The `name` table of a subset: the records of the copyright, the
/// names, the version, the trademark and the licence, in their order.
pub(crate) fn names(table: &[u8]) -> Vec<u8> {
    const KEPT: [u16; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 13, 14];
    // fallback: a name table too short to read gives no record
    let count = usize::from(u16_at(table, 2).unwrap_or(0));
    let strings = usize::from(u16_at(table, 4).unwrap_or(0));
    let mut records = Vec::new();
    for i in 0..count {
        let at = 6 + 12 * i;
        // fallback: a record cut short ends the table
        let (Some(record), Some(id), Some(length), Some(offset)) = (
            table.get(at..at + 8),
            u16_at(table, at + 6),
            u16_at(table, at + 8),
            u16_at(table, at + 10),
        ) else {
            break;
        };
        let start = strings + usize::from(offset);
        // fallback: a string outside the table is left out
        let Some(text) = table.get(start..start + usize::from(length)) else {
            continue;
        };
        if KEPT.contains(&id) {
            records.push((record, text));
        }
    }
    let mut out = Vec::new();
    out.extend([0, 0]);
    out.extend(u16_bytes(records.len()));
    out.extend(u16_bytes(6 + 12 * records.len()));
    let mut text: Vec<u8> = Vec::new();
    for (record, string) in &records {
        out.extend(*record);
        out.extend(u16_bytes(string.len()));
        out.extend(u16_bytes(text.len()));
        text.extend(*string);
    }
    out.extend(text);
    out
}

/// A contour of a glyph: points in font units, y up, on or off the curve.
pub(crate) type Contour = Vec<(i64, i64, bool)>;

/// The contours of a glyph, in font units with y pointing up, each a
/// list of points on (`true`) or off the curve, quadratic as TrueType
/// draws them; the components of a composite glyph placed. `data_of` gives
/// the bytes of a glyph in the `glyf` table of the font; `None` for a glyph
/// that does not read.
pub(crate) fn contours_of(
    data_of: &dyn Fn(u16) -> Option<&'static [u8]>,
    glyph: u16,
    depth: u8,
) -> Option<Vec<Contour>> {
    // A composite nests composites; a loop in the font would never end.
    if depth > 8 {
        return None;
    }
    let data = data_of(glyph)?;
    if data.is_empty() {
        return Some(Vec::new());
    }
    let contours = i16_at(data, 0)?;
    if contours >= 0 {
        return simple_contours(data, usize::from(contours.unsigned_abs()));
    }
    let mut out = Vec::new();
    let mut at = 10;
    loop {
        let flags = u16_at(data, at)?;
        let part = u16_at(data, at + 2)?;
        at += 4;
        if flags & ARGS_ARE_XY_VALUES == 0 {
            return None;
        }
        let (dx, dy) = if flags & ARGS_ARE_WORDS != 0 {
            let d = (i16_at(data, at)?, i16_at(data, at + 2)?);
            at += 4;
            (i64::from(d.0), i64::from(d.1))
        } else {
            let d = (
                i8::from_be_bytes([*data.get(at)?]),
                i8::from_be_bytes([*data.get(at + 1)?]),
            );
            at += 2;
            (i64::from(d.0), i64::from(d.1))
        };
        // Point matching, a single scale, a full matrix or an offset
        // transformed with the component: these fonts never use them, and they
        // are not read. A scale per axis Lato uses, in 2.14 fixed point.
        if flags & (HAVE_SCALE | HAVE_TWO_BY_TWO | SCALED_COMPONENT_OFFSET) != 0 {
            return None;
        }
        let (sx, sy) = if flags & HAVE_X_AND_Y_SCALE != 0 {
            let scale = (i16_at(data, at)?, i16_at(data, at + 2)?);
            at += 4;
            (i64::from(scale.0), i64::from(scale.1))
        } else {
            (ONE, ONE)
        };
        let transform = |x: i64, y: i64| (fixed_round(sx * x), fixed_round(sy * y));
        for contour in contours_of(data_of, part, depth + 1)? {
            out.push(
                contour
                    .into_iter()
                    .map(|(x, y, on)| {
                        let (x, y) = transform(x, y);
                        (x + dx, y + dy, on)
                    })
                    .collect(),
            );
        }
        if flags & MORE_COMPONENTS == 0 {
            return Some(out);
        }
    }
}

/// Flags of a component of a composite glyph.
const ARGS_ARE_WORDS: u16 = 0x0001;
const ARGS_ARE_XY_VALUES: u16 = 0x0002;
const HAVE_SCALE: u16 = 0x0008;
const MORE_COMPONENTS: u16 = 0x0020;
const HAVE_X_AND_Y_SCALE: u16 = 0x0040;
const HAVE_TWO_BY_TWO: u16 = 0x0080;
const HAVE_INSTRUCTIONS: u16 = 0x0100;
const SCALED_COMPONENT_OFFSET: u16 = 0x0800;

/// 1 in the 2.14 fixed point of a component's transform.
const ONE: i64 = 1 << 14;

/// A value in 2.14 fixed point brought back to units, to the nearest, a half
/// up.
fn fixed_round(value: i64) -> i64 {
    (2 * value + ONE).div_euclid(2 * ONE)
}

/// The contours of a simple glyph: end points, instructions skipped, then
/// flags and coordinates, each a delta from the previous point.
fn simple_contours(data: &[u8], contours: usize) -> Option<Vec<Contour>> {
    const ON_CURVE: u8 = 0x01;
    const X_SHORT: u8 = 0x02;
    const Y_SHORT: u8 = 0x04;
    const REPEAT: u8 = 0x08;
    const X_SAME: u8 = 0x10;
    const Y_SAME: u8 = 0x20;
    let ends_at = 10;
    let mut ends = Vec::with_capacity(contours);
    for i in 0..contours {
        ends.push(usize::from(u16_at(data, ends_at + 2 * i)?));
    }
    let points = match ends.last() {
        Some(&last) => last + 1,
        None => return Some(Vec::new()),
    };
    let instructions = ends_at + 2 * contours;
    let mut at = instructions + 2 + usize::from(u16_at(data, instructions)?);
    let mut flags = Vec::with_capacity(points);
    while flags.len() < points {
        let flag = *data.get(at)?;
        at += 1;
        let times = if flag & REPEAT != 0 {
            at += 1;
            usize::from(*data.get(at - 1)?) + 1
        } else {
            1
        };
        flags.extend(std::iter::repeat_n(flag, times));
    }
    if flags.len() != points {
        return None;
    }
    let mut read = |short: u8, same: u8| -> Option<Vec<i64>> {
        let mut value: i64 = 0;
        let mut out = Vec::with_capacity(points);
        for &flag in &flags {
            let delta = if flag & short != 0 {
                let byte = i64::from(*data.get(at)?);
                at += 1;
                if flag & same != 0 { byte } else { -byte }
            } else if flag & same != 0 {
                0
            } else {
                let word = i64::from(i16_at(data, at)?);
                at += 2;
                word
            };
            value += delta;
            out.push(value);
        }
        Some(out)
    };
    let xs = read(X_SHORT, X_SAME)?;
    let ys = read(Y_SHORT, Y_SAME)?;
    let mut out = Vec::with_capacity(contours);
    let mut start = 0;
    for end in ends {
        if end < start || end >= points {
            return None;
        }
        out.push(
            (start..=end)
                .map(|i| Some((*xs.get(i)?, *ys.get(i)?, flags.get(i)? & ON_CURVE != 0)))
                .collect::<Option<Contour>>()?,
        );
        start = end + 1;
    }
    Some(out)
}

/// The bytes the flags and coordinates of a simple glyph take, from its
/// first flag, for `points` points; the padding after them is not counted.
fn simple_length(data: &[u8], points: usize) -> Option<usize> {
    const X_SHORT: u8 = 0x02;
    const Y_SHORT: u8 = 0x04;
    const REPEAT: u8 = 0x08;
    const X_SAME: u8 = 0x10;
    const Y_SAME: u8 = 0x20;
    let mut at = 0;
    let mut seen = 0;
    let (mut xs, mut ys) = (0, 0);
    while seen < points {
        let flags = *data.get(at)?;
        at += 1;
        let times = if flags & REPEAT != 0 {
            at += 1;
            usize::from(*data.get(at - 1)?) + 1
        } else {
            1
        };
        let x = match (flags & X_SHORT != 0, flags & X_SAME != 0) {
            (true, _) => 1,
            (false, true) => 0,
            (false, false) => 2,
        };
        let y = match (flags & Y_SHORT != 0, flags & Y_SAME != 0) {
            (true, _) => 1,
            (false, true) => 0,
            (false, false) => 2,
        };
        xs += x * times;
        ys += y * times;
        seen += times;
    }
    if seen != points {
        return None;
    }
    let end = at + xs + ys;
    data.get(..end)?;
    Some(end)
}

/// The bytes of a component after its flags and glyph index.
fn component_args(flags: u16) -> usize {
    let args = if flags & ARGS_ARE_WORDS != 0 { 4 } else { 2 };
    let scale = if flags & HAVE_SCALE != 0 {
        2
    } else if flags & HAVE_X_AND_Y_SCALE != 0 {
        4
    } else if flags & HAVE_TWO_BY_TWO != 0 {
        8
    } else {
        0
    };
    args + scale
}

/// A 32-bit offset as an index.
fn index(value: u32) -> Option<usize> {
    // fallback: a 32-bit offset fits the index of every target, wasm32 included
    usize::try_from(value).ok()
}

pub(crate) fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_be_bytes([*bytes.first()?, *bytes.get(1)?]))
}

pub(crate) fn i16_at(data: &[u8], at: usize) -> Option<i16> {
    u16_at(data, at).map(|v| i16::from_be_bytes(v.to_be_bytes()))
}

pub(crate) fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let high = u16_at(data, at)?;
    let low = u16_at(data, at + 2)?;
    Some(u32::from(high) << 16 | u32::from(low))
}

/// The tables of the font whose directory starts at `at`, by tag, each
/// range inside the file; `kind` is the tag of its outlines, which opens it.
pub(crate) fn directory(
    data: &[u8],
    at: usize,
    kind: &[u8; 4],
) -> Option<BTreeMap<&'static str, Table>> {
    if data.get(at..at + 4)? != kind {
        return None;
    }
    let count = usize::from(u16_at(data, at + 4)?);
    let records = at + 12;
    let mut tables = BTreeMap::new();
    for i in 0..count {
        let at = records + 16 * i;
        let tag = data.get(at..at + 4)?;
        let start = index(u32_at(data, at + 8)?)?;
        let length = index(u32_at(data, at + 12)?)?;
        // fallback: a table past the address space is no table, refused by the `?`
        let end = start.checked_add(length)?;
        data.get(start..end)?;
        let known = [
            "CFF ", "COLR", "CPAL", "GSUB", "OS/2", "cmap", "glyf", "head", "hhea", "hmtx", "loca",
            "maxp", "name", "post",
        ];
        if let Some(name) = known.iter().find(|n| n.as_bytes() == tag) {
            tables.insert(*name, Table { start, end });
        }
    }
    Some(tables)
}

pub(crate) fn read_hmtx(
    data: &[u8],
    hmtx: Table,
    glyphs: usize,
    long: usize,
) -> Option<Vec<(u16, i16)>> {
    if long == 0 || long > glyphs {
        return None;
    }
    let mut metrics = Vec::with_capacity(glyphs);
    let mut advance = 0;
    for i in 0..glyphs {
        let lsb = if i < long {
            advance = u16_at(data, hmtx.start + 4 * i)?;
            i16_at(data, hmtx.start + 4 * i + 2)?
        } else {
            i16_at(data, hmtx.start + 4 * long + 2 * (i - long))?
        };
        if hmtx.start + 4 * long + 2 * (glyphs - long) > hmtx.end {
            return None;
        }
        metrics.push((advance, lsb));
    }
    Some(metrics)
}

fn read_loca(
    data: &[u8],
    loca: Table,
    glyphs: usize,
    long: bool,
    glyf: Table,
) -> Option<Vec<usize>> {
    let mut starts = Vec::with_capacity(glyphs + 1);
    for i in 0..=glyphs {
        let start = if long {
            index(u32_at(data, loca.start + 4 * i)?)?
        } else {
            2 * usize::from(u16_at(data, loca.start + 2 * i)?)
        };
        if starts.last().is_some_and(|&last| start < last) || glyf.start + start > glyf.end {
            return None;
        }
        starts.push(start);
    }
    if loca.start + if long { 4 } else { 2 } * (glyphs + 1) > loca.end {
        return None;
    }
    Some(starts)
}

/// The Windows Unicode map, platform 3 encoding 1, format 4: the basic
/// multilingual plane, which is all Lato covers.
fn read_cmap(data: &[u8], cmap: Table, glyphs: usize) -> Option<Vec<(char, u16)>> {
    let count = usize::from(u16_at(data, cmap.start + 2)?);
    let mut sub = None;
    for i in 0..count {
        let at = cmap.start + 4 + 8 * i;
        if (u16_at(data, at)?, u16_at(data, at + 2)?) == (3, 1) {
            sub = Some(cmap.start + index(u32_at(data, at + 4)?)?);
        }
    }
    let sub = sub?;
    if u16_at(data, sub)? != 4 {
        return None;
    }
    let length = usize::from(u16_at(data, sub + 2)?);
    let table = data.get(sub..(sub + length).min(cmap.end))?;
    let segments = usize::from(u16_at(table, 6)?) / 2;
    let ends = 14;
    let starts = ends + 2 * segments + 2;
    let deltas = starts + 2 * segments;
    let offsets = deltas + 2 * segments;
    let mut map = Vec::new();
    for s in 0..segments {
        let end = u16_at(table, ends + 2 * s)?;
        let start = u16_at(table, starts + 2 * s)?;
        let delta = u16_at(table, deltas + 2 * s)?;
        let offset = usize::from(u16_at(table, offsets + 2 * s)?);
        for code in start..=end {
            if code == 0xFFFF {
                break;
            }
            let glyph = if offset == 0 {
                // fallback: idDelta is added modulo 65536, as the format says
                code.wrapping_add(delta)
            } else {
                let at = offsets + 2 * s + offset + 2 * usize::from(code - start);
                match u16_at(table, at)? {
                    0 => 0,
                    // fallback: idDelta is added modulo 65536, as the format says
                    g => g.wrapping_add(delta),
                }
            };
            if glyph == 0 {
                continue;
            }
            if usize::from(glyph) >= glyphs {
                return None;
            }
            map.push((char::from_u32(u32::from(code))?, glyph));
        }
    }
    map.sort_unstable();
    map.dedup_by_key(|&mut (c, _)| c);
    Some(map)
}

/// A `cmap` with a Windows Unicode subtable in format 4: a segment per
/// run of consecutive characters on consecutive glyphs. Characters past
/// U+FFFF, which it cannot hold, add a second one in format 12, with all of
/// them.
pub(crate) fn write_cmap(chars: &[(char, u16)]) -> Vec<u8> {
    let mut segments: Vec<(u16, u16, u16)> = Vec::new();
    for &(c, glyph) in chars {
        // fallback: a character past 16 bits is left to the second subtable
        let Ok(code) = u16::try_from(u32::from(c)) else {
            continue;
        };
        // fallback: idDelta is taken modulo 65536, as the format says
        let delta = glyph.wrapping_sub(code);
        match segments.last_mut() {
            Some((_, end, d)) if u32::from(*end) + 1 == u32::from(code) && *d == delta => {
                *end = code;
            }
            _ => segments.push((code, code, delta)),
        }
    }
    segments.push((0xFFFF, 0xFFFF, 1));
    let count = segments.len();
    let (range, selector) = search(count, 2);
    let mut sub = Vec::new();
    sub.extend(4u16.to_be_bytes());
    sub.extend(u16_bytes(16 + 8 * count));
    sub.extend([0, 0]);
    sub.extend(u16_bytes(2 * count));
    sub.extend(u16_bytes(range));
    sub.extend(u16_bytes(selector));
    sub.extend(u16_bytes(2 * count - range));
    for &(_, end, _) in &segments {
        sub.extend(end.to_be_bytes());
    }
    sub.extend([0, 0]);
    for &(start, _, _) in &segments {
        sub.extend(start.to_be_bytes());
    }
    for &(_, _, delta) in &segments {
        sub.extend(delta.to_be_bytes());
    }
    for _ in &segments {
        sub.extend([0, 0]);
    }
    let mut out = Vec::new();
    if chars.iter().all(|&(c, _)| u32::from(c) <= 0xFFFF) {
        out.extend([0, 0, 0, 1, 0, 3, 0, 1]);
        out.extend(u32_bytes(12));
        out.extend(sub);
        return out;
    }
    let mut runs: Vec<(u32, u32, u32)> = Vec::new();
    for &(c, glyph) in chars {
        let (code, glyph) = (u32::from(c), u32::from(glyph));
        match runs.last_mut() {
            Some((first, last, start)) if *last + 1 == code && *start + code - *first == glyph => {
                *last = code;
            }
            _ => runs.push((code, code, glyph)),
        }
    }
    out.extend([0, 0, 0, 2, 0, 3, 0, 1]);
    out.extend(u32_bytes(20));
    out.extend([0, 3, 0, 10]);
    out.extend(u32_bytes(20 + sub.len()));
    out.extend(sub);
    out.extend([0, 12, 0, 0]);
    out.extend(u32_bytes(16 + 12 * runs.len()));
    out.extend([0; 4]);
    out.extend(u32_bytes(runs.len()));
    for (first, last, glyph) in runs {
        out.extend(first.to_be_bytes());
        out.extend(last.to_be_bytes());
        out.extend(glyph.to_be_bytes());
    }
    out
}

/// A font file from its tables, given sorted by tag: the tag of its
/// outlines, the directory, then each table aligned on four bytes, and the
/// checksum adjustment of `head`.
pub(crate) fn write_font(kind: &[u8; 4], tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let (range, selector) = search(tables.len(), 16);
    let mut out = Vec::new();
    out.extend(kind);
    out.extend(u16_bytes(tables.len()));
    out.extend(u16_bytes(range));
    out.extend(u16_bytes(selector));
    out.extend(u16_bytes(16 * tables.len() - range));
    let mut offset = 12 + 16 * tables.len();
    let mut head = None;
    for (tag, data) in tables {
        out.extend(*tag);
        out.extend(checksum(data).to_be_bytes());
        out.extend(u32_bytes(offset));
        out.extend(u32_bytes(data.len()));
        if *tag == b"head" {
            head = Some(offset);
        }
        offset += data.len().div_ceil(4) * 4;
    }
    for (_, data) in tables {
        out.extend(data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    if let Some(head) = head {
        // fallback: the adjustment is defined modulo 2^32, as the format says
        let adjustment = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out));
        put(&mut out, head + 8, &adjustment.to_be_bytes());
    }
    out
}

/// The sum of a table's big-endian 32-bit words, zero-padded, modulo 2^32.
fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, word| {
        let mut bytes = [0; 4];
        for (b, w) in bytes.iter_mut().zip(word) {
            *b = *w;
        }
        // fallback: the checksum is defined modulo 2^32, as the format says
        sum.wrapping_add(u32::from_be_bytes(bytes))
    })
}

/// The search range and entry selector of a binary search over `count`
/// entries of `size` bytes: the largest power of two not above `count`,
/// times `size`, and its logarithm.
fn search(count: usize, size: usize) -> (usize, usize) {
    let mut power = 1;
    let mut log = 0;
    while power * 2 <= count {
        power *= 2;
        log += 1;
    }
    (power * size, log)
}

/// Overwrites bytes at an offset; nothing past the end.
pub(crate) fn put(data: &mut [u8], at: usize, bytes: &[u8]) {
    for (d, b) in data.iter_mut().skip(at).zip(bytes) {
        *d = *b;
    }
}

/// A count written on 16 bits; the tables of a subset stay far below.
pub(crate) fn u16_bytes(n: usize) -> [u8; 2] {
    // fallback: a subset of a 16-bit font has fewer than 65536 glyphs and tables far below 64 KiB where 16 bits are asked
    u16::try_from(n).unwrap_or(u16::MAX).to_be_bytes()
}

/// An offset or a length written on 32 bits.
fn u32_bytes(n: usize) -> [u8; 4] {
    // fallback: a subset is smaller than the 4 GiB a 32-bit offset reaches
    u32::try_from(n).unwrap_or(u32::MAX).to_be_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use foregram_graph::Catalog;

    #[test]
    fn a_font_that_does_not_read_is_an_internal_error() {
        let fault = |data: &'static [u8]| Font::open("Lato-Regular.ttf", data).unwrap_err();
        let diag = fault(b"not a font");
        assert_eq!(diag.code, "INT004");
        assert!(diag.pos.is_none());
        assert_eq!(
            diag.render(Catalog::english()),
            "error[INT004]: internal error, please report it: the embedded font Lato-Regular.ttf cannot be read (table `sfnt`)"
        );
        // The release cut short loses its tables.
        let cut: &'static [u8] = REGULAR.get(..4096).unwrap();
        assert_eq!(fault(cut).code, "INT004");
        // A glyph broken in the middle of the font is found when it is read.
        let mut broken = REGULAR.to_vec();
        let font = Font::read(REGULAR).unwrap();
        let glyph = font.cmap.iter().find(|&&(c, _)| c == 'A').unwrap().1;
        let start = font.glyf.start + font.loca[usize::from(glyph)];
        broken[start..start + 2].copy_from_slice(&1000i16.to_be_bytes());
        let broken: &'static [u8] = Box::leak(broken.into_boxed_slice());
        let diag = fault(broken);
        assert_eq!(
            diag.render(Catalog::french()),
            "erreur[INT004]\u{a0}: erreur interne, à signaler\u{a0}: la police embarquée Lato-Regular.ttf est illisible (table `glyf`)"
        );
        // A component placed by point matching, a form the outlines do not
        // read, is found as well: the glyph copies, but cannot be drawn.
        let mut matched = REGULAR.to_vec();
        let glyph = font.cmap.iter().find(|&&(c, _)| c == 'é').unwrap().1;
        let start = font.glyf.start + font.loca[usize::from(glyph)] + 10;
        let flags = u16::from_be_bytes([matched[start], matched[start + 1]]);
        matched[start..start + 2].copy_from_slice(&(flags & !ARGS_ARE_XY_VALUES).to_be_bytes());
        let matched: &'static [u8] = Box::leak(matched.into_boxed_slice());
        assert_eq!(fault(matched).text(), fault(broken).text());
    }

    #[test]
    fn a_subset_reads_back_with_the_glyphs_and_metrics_of_its_font() {
        // `ǺŒ;é` holds composite glyphs, whose components come along.
        let text = "MEMBRE ǺŒ;é «»";
        for weight in Weight::ALL {
            let font = Font::embedded(weight).unwrap();
            let bytes: &'static [u8] = Box::leak(font.subset(text).unwrap().into_boxed_slice());
            let subset = Font::read(bytes).unwrap();
            assert_eq!(subset.units_per_em, font.units_per_em);
            assert_eq!(
                (subset.ascender, subset.descender),
                (font.ascender, font.descender)
            );
            // The characters of the text, and no other.
            let chars: BTreeSet<char> = text.chars().collect();
            let mapped: Vec<char> = subset.cmap.iter().map(|&(c, _)| c).collect();
            assert_eq!(mapped, chars.iter().copied().collect::<Vec<_>>());
            assert_eq!(subset.width(text, 1300), font.width(text, 1300));
            // Every glyph is the original one without its instructions,
            // components renumbered, followed by at most three zero bytes.
            let mut old: BTreeSet<u16> = BTreeSet::from([0]);
            for c in text.chars() {
                old.insert(font.glyph(c).unwrap());
            }
            let mut todo: Vec<u16> = old.iter().copied().collect();
            while let Some(g) = todo.pop() {
                for part in font.components(g) {
                    if old.insert(part) {
                        todo.push(part);
                    }
                }
            }
            assert!(old.len() > chars.len() + 1, "no component came along");
            assert_eq!(subset.metrics.len(), old.len());
            let renumber: BTreeMap<u16, u16> = old.iter().copied().zip(0u16..).collect();
            for (&from, &to) in &renumber {
                let expected = font.outline(from, &renumber, false).unwrap();
                let written = subset.glyph_data(to).unwrap();
                assert_eq!(&written[..expected.len()], &expected[..], "glyph {from}");
                // No hinting left: no instruction in a simple glyph, no
                // flag announcing some after the last component.
                match i16_at(written, 0) {
                    None => assert!(written.is_empty()),
                    Some(n) if n >= 0 => {
                        let ends = 10 + 2 * usize::from(n.unsigned_abs());
                        assert_eq!(u16_at(written, ends), Some(0), "glyph {from}");
                        // Its coordinates end the glyph: the release's own
                        // padding is not copied.
                        let points = match n {
                            0 => 0,
                            _ => usize::from(u16_at(written, ends - 2).unwrap()) + 1,
                        };
                        let length = simple_length(&written[ends + 2..], points).unwrap();
                        assert_eq!(ends + 2 + length, expected.len(), "glyph {from}");
                    }
                    Some(_) => {
                        let parts = font.components(from).len();
                        assert!(parts > 0);
                        let mut at = 10;
                        for _ in 0..parts {
                            let flags = u16_at(written, at).unwrap();
                            assert_eq!(flags & HAVE_INSTRUCTIONS, 0, "glyph {from}");
                            at += 4 + component_args(flags);
                        }
                    }
                }
                let padding = &written[expected.len()..];
                assert!(padding.len() < 4 && padding.iter().all(|&b| b == 0));
                assert_eq!(
                    subset.metrics[usize::from(to)],
                    font.metrics[usize::from(from)]
                );
            }
        }
    }

    #[test]
    fn a_composite_glyph_is_made_of_its_components_placed() {
        let font = Font::embedded(Weight::Regular).unwrap();
        let glyph = |c: char| font.glyph(c).unwrap();
        let e = font.contours(glyph('e'), 0).unwrap();
        let acute = font.contours(glyph('\u{B4}'), 0).unwrap();
        let eacute = font.contours(glyph('é'), 0).unwrap();
        assert_eq!(font.components(glyph('é')).len(), 2);
        assert_eq!(eacute.len(), e.len() + acute.len());
        // The `e` comes as it is, its points in the same order: only its
        // offset, if any, moves it.
        let (dx, dy) = (eacute[0][0].0 - e[0][0].0, eacute[0][0].1 - e[0][0].1);
        for (placed, own) in eacute.iter().zip(&e) {
            let moved: Contour = own.iter().map(|&(x, y, on)| (x + dx, y + dy, on)).collect();
            assert_eq!(placed, &moved);
        }
        // A simple glyph: `I` is one rectangle of four points on the curve.
        let i = font.contours(glyph('I'), 0).unwrap();
        assert_eq!(i.len(), 1);
        assert_eq!(i[0].len(), 4);
        assert!(i[0].iter().all(|p| p.2));
        // A space has no contour.
        assert!(font.contours(glyph(' '), 0).unwrap().is_empty());
    }

    #[test]
    fn a_component_scaled_per_axis_has_its_points_scaled() {
        // U+034B, a combining mark (refused in a text, but read with the
        // font), is the one glyph of the map whose components carry a scale
        // per axis; its first component comes with no offset.
        let font = Font::embedded(Weight::Regular).unwrap();
        let mark = font.cmap.iter().find(|&&(c, _)| c == '\u{34B}').unwrap().1;
        let data = font.glyph_data(mark).unwrap();
        let flags = u16_at(data, 10).unwrap();
        assert_ne!(flags & HAVE_X_AND_Y_SCALE, 0);
        let part = u16_at(data, 12).unwrap();
        let args = if flags & ARGS_ARE_WORDS != 0 { 4 } else { 2 };
        let (dx, dy) = if args == 4 {
            (
                i64::from(i16_at(data, 14).unwrap()),
                i64::from(i16_at(data, 16).unwrap()),
            )
        } else {
            (
                i64::from(i8::from_be_bytes([data[14]])),
                i64::from(i8::from_be_bytes([data[15]])),
            )
        };
        let sx = i64::from(i16_at(data, 14 + args).unwrap());
        let sy = i64::from(i16_at(data, 16 + args).unwrap());
        assert!(sx != ONE && sy != ONE && sx != sy);
        let own = font.contours(part, 0).unwrap();
        let placed = font.contours(mark, 0).unwrap();
        for (p, o) in placed.iter().zip(&own) {
            let scaled: Contour = o
                .iter()
                .map(|&(x, y, on)| (fixed_round(sx * x) + dx, fixed_round(sy * y) + dy, on))
                .collect();
            assert_eq!(p, &scaled);
        }
    }

    #[test]
    fn a_fixed_point_value_rounds_to_the_nearest_unit() {
        assert_eq!(fixed_round(ONE * 3), 3);
        assert_eq!(fixed_round(ONE / 2), 1);
        assert_eq!(fixed_round(ONE / 2 - 1), 0);
        assert_eq!(fixed_round(-ONE / 2), 0);
        assert_eq!(fixed_round(-ONE / 2 - 1), -1);
    }

    #[test]
    fn a_simple_glyph_ends_with_its_last_coordinate() {
        // Three points: a repeated flag of short x and y (1 byte each), then
        // one flag of long x, same y.
        let data = [0x0F, 1, 0x20, 5, 6, 7, 8, 0, 9, 0xAA, 0xAA];
        assert_eq!(simple_length(&data, 3), Some(9));
        assert_eq!(simple_length(&data[..8], 3), None);
        assert_eq!(simple_length(&[], 0), Some(0));
    }

    #[test]
    fn the_search_fields_follow_the_format() {
        assert_eq!(search(10, 16), (128, 3));
        assert_eq!(search(1, 2), (2, 0));
        assert_eq!(search(5, 2), (8, 2));
    }

    #[test]
    fn the_checksum_pads_with_zeros() {
        assert_eq!(checksum(&[0, 0, 0, 1, 0, 0, 0, 2]), 3);
        assert_eq!(checksum(&[1]), 0x0100_0000);
        assert_eq!(checksum(&[0xFF; 8]), 0xFFFF_FFFE);
    }

    #[test]
    fn a_component_takes_the_bytes_its_flags_say() {
        assert_eq!(component_args(0), 2);
        assert_eq!(component_args(ARGS_ARE_WORDS), 4);
        assert_eq!(component_args(ARGS_ARE_WORDS | HAVE_SCALE), 6);
        assert_eq!(component_args(HAVE_X_AND_Y_SCALE), 6);
        assert_eq!(component_args(ARGS_ARE_WORDS | HAVE_TWO_BY_TWO), 12);
    }

    #[test]
    fn a_cmap_cuts_a_segment_where_the_run_breaks() {
        let cmap = write_cmap(&[('A', 5), ('B', 6), ('C', 9), ('E', 10)]);
        // Three runs and the closing segment.
        assert_eq!(u16_at(&cmap, 12 + 6), Some(8));
        let table: &'static [u8] = Box::leak(cmap.into_boxed_slice());
        let read = read_cmap(
            table,
            Table {
                start: 0,
                end: table.len(),
            },
            11,
        );
        assert_eq!(read, Some(vec![('A', 5), ('B', 6), ('C', 9), ('E', 10)]));
        // A character past 16 bits adds a map of them all, in runs.
        let cmap = write_cmap(&[('A', 5), ('B', 6), ('\u{20000}', 7), ('\u{20001}', 8)]);
        assert_eq!(u16_at(&cmap, 2), Some(2));
        let full = u32_at(&cmap, 16).unwrap() as usize;
        assert_eq!(u16_at(&cmap, full), Some(12));
        let words: Vec<u32> = (0..9)
            .map(|i| u32_at(&cmap, full + 4 + 4 * i).unwrap())
            .collect();
        assert_eq!(words, [40, 0, 2, 0x41, 0x42, 5, 0x20000, 0x20001, 7]);
        assert_eq!(cmap.len(), full + 40);
    }
}
