// ForegramPM — outlines in the Compact Font Format, read and written here.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `CFF ` table of an OpenType font, limited to what the embedded CJK
//! font holds: a CID-keyed font, whose glyphs are Type 2 charstrings sharing
//! subroutines. A charstring is read into a [`Path`], lines and cubic arcs;
//! a subset is written back from paths, without subroutines or hints.
//!
//! Coordinates are in 65536ths of a font unit, the precision of the format,
//! and integers: some charstrings hold fractions, and none is rounded here.
//! The arithmetic and flex operators, which the font never uses, are not
//! read.

/// 1 in the 16.16 fixed point of the coordinates.
pub(crate) const ONE: i64 = 1 << 16;

/// A point, in 65536ths of a font unit, y pointing up.
pub(crate) type Dot = (i64, i64);

/// A step of an outline. Each contour starts with a move and closes back on
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Move(Dot),
    Line(Dot),
    /// A cubic arc: its two control points, its end.
    Curve(Dot, Dot, Dot),
}

/// The outline of a glyph.
pub(crate) type Path = Vec<Step>;

/// The deepest nesting of subroutines the format allows.
const DEPTH_MAX: u8 = 10;
/// The most operands a charstring holds at once.
const STACK_MAX: usize = 48;

/// A list of byte strings, as the format stores them.
#[derive(Clone, Copy, Debug)]
struct Index {
    count: usize,
    /// The size of an offset, in bytes.
    size: usize,
    /// Where the offsets start.
    offsets: usize,
    /// Where the data starts, less one: offsets count from 1.
    base: usize,
    /// The first byte past the list.
    end: usize,
}

impl Index {
    const EMPTY: Index = Index {
        count: 0,
        size: 1,
        offsets: 0,
        base: 0,
        end: 0,
    };

    fn read(data: &[u8], at: usize) -> Option<Index> {
        let count = number(data, at, 2)?;
        if count == 0 {
            return Some(Index {
                end: at + 2,
                ..Index::EMPTY
            });
        }
        let size = usize::from(*data.get(at + 2)?);
        if !(1..=4).contains(&size) {
            return None;
        }
        let offsets = at + 3;
        let base = offsets + size * (count + 1) - 1;
        let mut index = Index {
            count,
            size,
            offsets,
            base,
            end: 0,
        };
        index.end = index.offset(data, count)?;
        data.get(..index.end)?;
        Some(index)
    }

    fn offset(&self, data: &[u8], i: usize) -> Option<usize> {
        // fallback: an offset past the machine's sizes makes the index unreadable
        number(data, self.offsets + self.size * i, self.size)?.checked_add(self.base)
    }

    fn get<'a>(&self, data: &'a [u8], i: usize) -> Option<&'a [u8]> {
        if i >= self.count {
            return None;
        }
        data.get(self.offset(data, i)?..self.offset(data, i + 1)?)
    }
}

/// A big-endian number of `size` bytes, four at most.
fn number(data: &[u8], at: usize, size: usize) -> Option<usize> {
    let bytes = data.get(at..at + size)?;
    Some(bytes.iter().fold(0, |n, &b| n << 8 | usize::from(b)))
}

/// The operands of an operator of a dictionary; a real number, which no
/// operator read here takes, stands as zero.
fn operands(dict: &[u8], wanted: u16) -> Option<Vec<i64>> {
    let mut stack = Vec::new();
    let mut at = 0;
    while let Some(&b) = dict.get(at) {
        at += 1;
        match b {
            0..=21 => {
                let mut operator = u16::from(b);
                if b == 12 {
                    operator = 0x0C00 | u16::from(*dict.get(at)?);
                    at += 1;
                }
                if operator == wanted {
                    return Some(stack);
                }
                stack.clear();
            }
            28 => {
                let word = [*dict.get(at)?, *dict.get(at + 1)?];
                stack.push(i64::from(i16::from_be_bytes(word)));
                at += 2;
            }
            29 => {
                let word = dict.get(at..at + 4)?;
                // fallback: never short, the slice above holds four bytes
                let word = <[u8; 4]>::try_from(word).ok()?;
                stack.push(i64::from(i32::from_be_bytes(word)));
                at += 4;
            }
            30 => {
                // A real: nibbles, up to one that is 15.
                while dict.get(at)? & 0x0F != 0x0F {
                    at += 1;
                }
                at += 1;
                stack.push(0);
            }
            32..=254 => {
                let (value, size) = short(b, dict.get(at).copied())?;
                stack.push(value);
                at += size;
            }
            _ => return None,
        }
    }
    None
}

/// An integer in one or two bytes, common to dictionaries and charstrings:
/// its value, and the bytes taken after the first.
fn short(first: u8, next: Option<u8>) -> Option<(i64, usize)> {
    let b = i64::from(first);
    match first {
        32..=246 => Some((b - 139, 0)),
        247..=250 => Some(((b - 247) * 256 + i64::from(next?) + 108, 1)),
        251..=254 => Some((-(b - 251) * 256 - i64::from(next?) - 108, 1)),
        _ => None,
    }
}

const CHAR_STRINGS: u16 = 17;
const PRIVATE: u16 = 18;
const LOCAL_SUBRS: u16 = 19;
const ROS: u16 = 0x0C1E;
const FD_ARRAY: u16 = 0x0C24;
const FD_SELECT: u16 = 0x0C25;

/// A CID-keyed font of the format, its structure read; a charstring is read
/// when it is asked for.
#[derive(Clone, Debug)]
pub(crate) struct Cff {
    data: &'static [u8],
    name: &'static [u8],
    glyphs: Index,
    global: Index,
    /// The local subroutines of each font dictionary.
    local: Vec<Index>,
    /// The first glyph of each run, and its font dictionary.
    select: Vec<(usize, usize)>,
}

impl Cff {
    /// Reads the structure of a `CFF ` table.
    pub(crate) fn read(data: &'static [u8]) -> Option<Cff> {
        let names = Index::read(data, usize::from(*data.get(2)?))?;
        let tops = Index::read(data, names.end)?;
        let strings = Index::read(data, tops.end)?;
        let global = Index::read(data, strings.end)?;
        let top = tops.get(data, 0)?;
        operands(top, ROS)?;
        let place = |operator| -> Option<usize> {
            // fallback: a negative offset makes the table unreadable
            usize::try_from(*operands(top, operator)?.first()?).ok()
        };
        let glyphs = Index::read(data, place(CHAR_STRINGS)?)?;
        let fonts = Index::read(data, place(FD_ARRAY)?)?;
        let mut local = Vec::with_capacity(fonts.count);
        for i in 0..fonts.count {
            let private = operands(fonts.get(data, i)?, PRIVATE)?;
            // fallback: another count of operands or a negative one makes the table unreadable
            let &[size, start] = private.as_slice() else {
                return None;
            };
            let (size, start) = (usize::try_from(size).ok()?, usize::try_from(start).ok()?);
            let dict = data.get(start..start.checked_add(size)?)?;
            local.push(match operands(dict, LOCAL_SUBRS) {
                Some(at) => Index::read(data, start + usize::try_from(*at.first()?).ok()?)?,
                None => Index::EMPTY,
            });
        }
        let select = read_select(data, place(FD_SELECT)?, glyphs.count, local.len())?;
        Some(Cff {
            data,
            name: names.get(data, 0)?,
            glyphs,
            global,
            local,
            select,
        })
    }

    /// How many glyphs the font holds.
    pub(crate) fn len(&self) -> usize {
        self.glyphs.count
    }

    /// The outline of a glyph; `None` for a glyph that does not read.
    pub(crate) fn path(&self, glyph: u16) -> Option<Path> {
        let glyph = usize::from(glyph);
        let run = self.select.partition_point(|&(first, _)| first <= glyph);
        // fallback: a glyph before the first range has no outline
        let (_, font) = self.select.get(run.checked_sub(1)?)?;
        let mut pen = Pen::default();
        let code = self.glyphs.get(self.data, glyph)?;
        // A charstring ends by `endchar`, wherever the subroutines led.
        match self.run(code, self.local.get(*font)?, &mut pen, 0)? {
            End::Glyph => Some(pen.path),
            End::Subroutine => None,
        }
    }

    /// Runs a charstring or a subroutine.
    fn run(&self, code: &[u8], local: &Index, pen: &mut Pen, depth: u8) -> Option<End> {
        if depth > DEPTH_MAX {
            return None;
        }
        let mut at = 0;
        while let Some(&b) = code.get(at) {
            at += 1;
            if b >= 32 || b == 28 {
                let (value, size) = match b {
                    28 => {
                        let word = [*code.get(at)?, *code.get(at + 1)?];
                        (i64::from(i16::from_be_bytes(word)) * ONE, 2)
                    }
                    255 => {
                        // fallback: never short, the slice holds four bytes
                        let word = <[u8; 4]>::try_from(code.get(at..at + 4)?).ok()?;
                        (i64::from(i32::from_be_bytes(word)), 4)
                    }
                    _ => {
                        let (value, size) = short(b, code.get(at).copied())?;
                        (value * ONE, size)
                    }
                };
                at += size;
                if pen.stack.len() == STACK_MAX {
                    return None;
                }
                pen.stack.push(value);
                continue;
            }
            match b {
                10 | 29 => {
                    let subrs = if b == 10 { local } else { &self.global };
                    let n = pen.stack.pop()?.div_euclid(ONE) + bias(subrs.count);
                    // fallback: a subroutine before the first makes the glyph unreadable
                    let code = subrs.get(self.data, usize::try_from(n).ok()?)?;
                    if let End::Glyph = self.run(code, local, pen, depth + 1)? {
                        return Some(End::Glyph);
                    }
                }
                11 => return Some(End::Subroutine),
                14 => return Some(End::Glyph),
                19 | 20 => {
                    // The operands before a mask are stems left unnamed.
                    pen.stems();
                    at += pen.stems.div_ceil(8);
                }
                _ => pen.draw(b)?,
            }
        }
        None
    }

    /// A font of the same kind holding the given glyphs, numbered from 0 in
    /// their order, `.notdef` first: each one its advance, in font units,
    /// and its outline. One font dictionary, no subroutine, no hint.
    pub(crate) fn write(&self, bbox: [i16; 4], glyphs: &[(u16, Path)]) -> Vec<u8> {
        let count = glyphs.len();
        let strings: Vec<Vec<u8>> = glyphs.iter().map(|(a, p)| charstring(*a, p)).collect();
        // Every offset is written on five bytes, so that the size of the
        // dictionary does not depend on them.
        let top = |offsets: [usize; 4]| {
            let mut out = Vec::new();
            // ROS: the two strings below, supplement 0. It comes first.
            for sid in [391, 392, 0] {
                word(&mut out, sid);
            }
            out.extend([12, 30]);
            for side in bbox {
                out.push(28);
                out.extend(side.to_be_bytes());
            }
            out.push(5);
            long(&mut out, count);
            out.extend([12, 34]);
            for (offset, operator) in offsets.into_iter().zip([
                &[15][..], // charset
                &[12, 37], // FDSelect
                &[17],     // CharStrings
                &[12, 36], // FDArray
            ]) {
                long(&mut out, offset);
                out.extend(operator);
            }
            out
        };
        let mut head = vec![1, 0, 4, 4];
        head.extend(write_index(&[self.name.to_vec()]));
        let mut tail = write_index(&[b"Adobe".to_vec(), b"Identity".to_vec()]);
        tail.extend(write_index(&[]));

        // A glyph's identifier is its number.
        let mut charset = vec![0];
        if count > 1 {
            charset = vec![2, 0, 1];
            charset.extend(two(count - 2));
        }
        // Every glyph in the one font dictionary.
        let mut select = vec![3, 0, 1, 0, 0, 0];
        select.extend(two(count));
        let strings = write_index(&strings);
        // Both widths at zero: each charstring gives its own.
        let private = [139, 20, 139, 21];

        let start = head.len() + write_index(&[top([0; 4])]).len() + tail.len();
        let selected = start + charset.len();
        let drawn = selected + select.len();
        let private_at = drawn + strings.len();
        let fonts_at = private_at + private.len();
        let mut font = Vec::new();
        long(&mut font, private.len());
        long(&mut font, private_at);
        font.push(18);

        let mut out = head;
        out.extend(write_index(&[top([start, selected, drawn, fonts_at])]));
        out.extend(tail);
        out.extend(charset);
        out.extend(select);
        out.extend(strings);
        out.extend(private);
        out.extend(write_index(&[font]));
        out
    }
}

/// The font dictionary of each glyph, in runs (format 3).
fn read_select(data: &[u8], at: usize, glyphs: usize, fonts: usize) -> Option<Vec<(usize, usize)>> {
    if *data.get(at)? != 3 {
        return None;
    }
    let runs = number(data, at + 1, 2)?;
    let mut select = Vec::with_capacity(runs);
    for i in 0..runs {
        let first = number(data, at + 3 + 3 * i, 2)?;
        let font = number(data, at + 5 + 3 * i, 1)?;
        // Runs in order, from glyph 0.
        let expected = match select.last() {
            None => first == 0,
            Some(&(last, _)) => first > last,
        };
        if !expected || font >= fonts {
            return None;
        }
        select.push((first, font));
    }
    (number(data, at + 3 + 3 * runs, 2)? == glyphs).then_some(select)
}

/// What the number of a subroutine is counted from.
fn bias(count: usize) -> i64 {
    match count {
        0..1240 => 107,
        1240..33900 => 1131,
        _ => 32768,
    }
}

/// What ended a charstring.
enum End {
    Glyph,
    Subroutine,
}

/// The state of a glyph being drawn.
#[derive(Default)]
struct Pen {
    stack: Vec<i64>,
    at: Dot,
    stems: usize,
    path: Path,
}

impl Pen {
    /// Declares the stems on the stack, two operands each; an odd operand
    /// is the width of the glyph, which `hmtx` gives.
    fn stems(&mut self) {
        self.stems += self.stack.len() / 2;
        self.stack.clear();
    }

    fn by(&mut self, dx: i64, dy: i64) -> Dot {
        self.at = (self.at.0 + dx, self.at.1 + dy);
        self.at
    }

    /// Starts a contour. Its operands are the last of the stack, the width
    /// of the glyph coming before the first move.
    fn start(&mut self, dx: i64, dy: i64) {
        let to = self.by(dx, dy);
        self.path.push(Step::Move(to));
    }

    fn line(&mut self, dx: i64, dy: i64) -> Option<()> {
        self.path.last()?;
        let to = self.by(dx, dy);
        self.path.push(Step::Line(to));
        Some(())
    }

    fn curve(&mut self, a: Dot, b: Dot, c: Dot) -> Option<()> {
        self.path.last()?;
        let one = self.by(a.0, a.1);
        let two = self.by(b.0, b.1);
        let end = self.by(c.0, c.1);
        self.path.push(Step::Curve(one, two, end));
        Some(())
    }

    /// An operator that draws or declares stems; it empties the stack.
    /// `None` for one the font does not use, or for a count of operands the
    /// operator does not take.
    fn draw(&mut self, operator: u8) -> Option<()> {
        let args = std::mem::take(&mut self.stack);
        let n = args.len();
        match operator {
            // hstem, vstem, hstemhm, vstemhm
            1 | 3 | 18 | 23 => {
                self.stack = args;
                self.stems();
            }
            // rmoveto, hmoveto, vmoveto
            21 => match args.as_slice() {
                &[dx, dy] | &[_, dx, dy] => self.start(dx, dy),
                _ => return None,
            },
            22 => match args.as_slice() {
                &[dx] | &[_, dx] => self.start(dx, 0),
                _ => return None,
            },
            4 => match args.as_slice() {
                &[dy] | &[_, dy] => self.start(0, dy),
                _ => return None,
            },
            // rlineto
            5 if n > 0 && n.is_multiple_of(2) => self.lines(&args)?,
            // hlineto, vlineto: one line each, across then up, or the reverse
            6 | 7 if n > 0 => {
                let mut across = operator == 6;
                for &d in &args {
                    if across {
                        self.line(d, 0)?;
                    } else {
                        self.line(0, d)?;
                    }
                    across = !across;
                }
            }
            // rrcurveto
            8 if n > 0 && n.is_multiple_of(6) => self.curves(&args)?,
            // rcurveline
            24 if n >= 8 && (n - 2).is_multiple_of(6) => {
                self.curves(args.get(..n - 2)?)?;
                self.lines(args.get(n - 2..)?)?;
            }
            // rlinecurve
            25 if n >= 8 && (n - 6).is_multiple_of(2) => {
                self.lines(args.get(..n - 6)?)?;
                self.curves(args.get(n - 6..)?)?;
            }
            // vvcurveto, hhcurveto: tangents both vertical or both
            // horizontal; a first odd operand tilts the first one
            26 | 27 if n >= 4 && n % 4 <= 1 => {
                let odd = n % 4;
                let mut tilt = if odd == 1 { *args.first()? } else { 0 };
                for arc in args.get(odd..)?.chunks_exact(4) {
                    let &[a, bx, by, c] = arc else { return None };
                    if operator == 26 {
                        self.curve((tilt, a), (bx, by), (0, c))?;
                    } else {
                        self.curve((a, tilt), (bx, by), (c, 0))?;
                    }
                    tilt = 0;
                }
            }
            // vhcurveto, hvcurveto: tangents in turn vertical and
            // horizontal; a last odd operand tilts the last one
            30 | 31 if n >= 4 && n % 4 <= 1 => {
                let arcs = n / 4;
                let mut across = operator == 31;
                for (i, arc) in args.chunks_exact(4).enumerate() {
                    let &[a, bx, by, c] = arc else { return None };
                    let tilt = if n % 4 == 1 && i + 1 == arcs {
                        *args.last()?
                    } else {
                        0
                    };
                    if across {
                        self.curve((a, 0), (bx, by), (tilt, c))?;
                    } else {
                        self.curve((0, a), (bx, by), (c, tilt))?;
                    }
                    across = !across;
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn lines(&mut self, args: &[i64]) -> Option<()> {
        for step in args.chunks_exact(2) {
            let &[dx, dy] = step else { return None };
            self.line(dx, dy)?;
        }
        Some(())
    }

    fn curves(&mut self, args: &[i64]) -> Option<()> {
        for arc in args.chunks_exact(6) {
            // fallback: never, the chunks hold six numbers
            let &[ax, ay, bx, by, cx, cy] = arc else {
                return None;
            };
            self.curve((ax, ay), (bx, by), (cx, cy))?;
        }
        Some(())
    }
}

/// The charstring of an outline: the advance, then one operator a step.
fn charstring(advance: u16, path: &Path) -> Vec<u8> {
    let mut out = Vec::new();
    fixed(&mut out, i64::from(advance) * ONE);
    let mut at = (0, 0);
    let mut to = |out: &mut Vec<u8>, dot: Dot| {
        fixed(out, dot.0 - at.0);
        fixed(out, dot.1 - at.1);
        at = dot;
    };
    for step in path {
        match *step {
            Step::Move(dot) => {
                to(&mut out, dot);
                out.push(21);
            }
            Step::Line(dot) => {
                to(&mut out, dot);
                out.push(5);
            }
            Step::Curve(one, two, end) => {
                for dot in [one, two, end] {
                    to(&mut out, dot);
                }
                out.push(8);
            }
        }
    }
    out.push(14);
    out
}

/// A number of a charstring, given in 65536ths: an integer in its shortest
/// form, a fraction on five bytes.
fn fixed(out: &mut Vec<u8>, value: i64) {
    if value % ONE == 0 {
        word(out, value / ONE);
    } else {
        out.push(255);
        // fallback: a step inside a glyph is far below the 32768 units the format holds
        out.extend(i32::try_from(value).unwrap_or(0).to_be_bytes());
    }
}

/// An integer in its shortest form, common to dictionaries and charstrings.
fn word(out: &mut Vec<u8>, value: i64) {
    let near = value.unsigned_abs();
    // fallback: below 108 the value takes the one-byte form, which reads neither
    let [.., high, low] = near.wrapping_sub(108).to_be_bytes();
    match value {
        -107..=107 => {
            let [.., b] = (value + 139).to_be_bytes();
            out.push(b);
        }
        108..=1131 => out.extend([247 + high, low]),
        -1131..=-108 => out.extend([251 + high, low]),
        _ => {
            out.push(28);
            // fallback: a step inside a glyph and an advance are far below the 32768 units the format holds
            out.extend(i16::try_from(value).unwrap_or(0).to_be_bytes());
        }
    }
}

/// An integer of a dictionary on five bytes.
fn long(out: &mut Vec<u8>, value: usize) {
    out.push(29);
    // fallback: a subset is far smaller than the 2 GiB an offset reaches
    out.extend(i32::try_from(value).unwrap_or(0).to_be_bytes());
}

/// A count on two bytes.
fn two(value: usize) -> [u8; 2] {
    // fallback: a subset has fewer glyphs than its font, whose count fits 16 bits
    u16::try_from(value).unwrap_or(u16::MAX).to_be_bytes()
}

/// A list of byte strings, its offsets on four bytes.
fn write_index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = two(items.len()).to_vec();
    if items.is_empty() {
        return out;
    }
    out.push(4);
    let mut offset: u32 = 1;
    out.extend(offset.to_be_bytes());
    for item in items {
        // fallback: a subset is far smaller than the 4 GiB an offset reaches
        offset = offset.saturating_add(u32::try_from(item.len()).unwrap_or(u32::MAX));
        out.extend(offset.to_be_bytes());
    }
    for item in items {
        out.extend(item);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a charstring that calls no subroutine.
    fn drawn(code: &[u8]) -> Option<Path> {
        let cff = Cff {
            data: &[],
            name: &[],
            glyphs: Index::EMPTY,
            global: Index::EMPTY,
            local: Vec::new(),
            select: Vec::new(),
        };
        let mut pen = Pen::default();
        match cff.run(code, &Index::EMPTY, &mut pen, 0)? {
            End::Glyph => Some(pen.path),
            End::Subroutine => None,
        }
    }

    /// A charstring from small integers and operators.
    fn code(parts: &[(&[i64], u8)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (args, operator) in parts {
            for &arg in *args {
                word(&mut out, arg);
            }
            out.push(*operator);
        }
        out.push(14);
        out
    }

    fn at(x: i64, y: i64) -> Dot {
        (x * ONE, y * ONE)
    }

    #[test]
    fn every_number_reads_back() {
        for value in (-1300..1300).chain([-32768, 32767]) {
            let mut out = Vec::new();
            word(&mut out, value);
            out.push(12);
            out.push(99);
            assert_eq!(operands(&out, 0x0C63), Some(vec![value]), "{value}");
        }
        let mut out = Vec::new();
        long(&mut out, 1 << 20);
        out.push(17);
        assert_eq!(operands(&out, CHAR_STRINGS), Some(vec![1 << 20]));
        // A real is skipped whole.
        assert_eq!(
            operands(&[30, 0x0A, 0x14, 0xFF, 140, 17], 17),
            Some(vec![0, 1])
        );
    }

    #[test]
    fn each_line_operator_follows_the_format() {
        // The odd operand before the first move is the width.
        let path = drawn(&code(&[
            (&[500, 10, 20], 21),
            (&[1, 2, 3, 4], 5),
            (&[5, 6, 7], 6),
            (&[5, 6], 7),
            (&[9], 22),
            (&[1], 6),
            (&[8], 4),
        ]));
        assert_eq!(
            path.unwrap(),
            [
                Step::Move(at(10, 20)),
                Step::Line(at(11, 22)),
                Step::Line(at(14, 26)),
                Step::Line(at(19, 26)),
                Step::Line(at(19, 32)),
                Step::Line(at(26, 32)),
                Step::Line(at(26, 37)),
                Step::Line(at(32, 37)),
                Step::Move(at(41, 37)),
                Step::Line(at(42, 37)),
                Step::Move(at(42, 45)),
            ]
        );
    }

    #[test]
    fn each_curve_operator_follows_the_format() {
        let origin: (&[i64], u8) = (&[0], 22);
        let one = |args: &[i64], operator| drawn(&code(&[origin, (args, operator)])).unwrap();
        let curve = |a, b, c| Step::Curve(a, b, c);
        let start = Step::Move(at(0, 0));
        assert_eq!(
            one(&[1, 2, 3, 4, 5, 6], 8),
            [start, curve(at(1, 2), at(4, 6), at(9, 12))]
        );
        assert_eq!(
            one(&[1, 2, 3, 4, 5, 6, 7, 8], 24),
            [
                start,
                curve(at(1, 2), at(4, 6), at(9, 12)),
                Step::Line(at(16, 20))
            ]
        );
        assert_eq!(
            one(&[7, 8, 1, 2, 3, 4, 5, 6], 25),
            [
                start,
                Step::Line(at(7, 8)),
                curve(at(8, 10), at(11, 14), at(16, 20))
            ]
        );
        // vvcurveto and hhcurveto, the first tangent tilted, then not.
        assert_eq!(
            one(&[9, 1, 2, 3, 4, 1, 2, 3, 4], 26),
            [
                start,
                curve(at(9, 1), at(11, 4), at(11, 8)),
                curve(at(11, 9), at(13, 12), at(13, 16))
            ]
        );
        assert_eq!(
            one(&[9, 1, 2, 3, 4], 27),
            [start, curve(at(1, 9), at(3, 12), at(7, 12))]
        );
        // hvcurveto and vhcurveto, the last tangent tilted.
        assert_eq!(
            one(&[1, 2, 3, 4, 1, 2, 3, 4, 9], 31),
            [
                start,
                curve(at(1, 0), at(3, 3), at(3, 7)),
                curve(at(3, 8), at(5, 11), at(9, 20))
            ]
        );
        assert_eq!(
            one(&[1, 2, 3, 4, 9], 30),
            [start, curve(at(0, 1), at(2, 4), at(6, 13))]
        );
    }

    #[test]
    fn stems_are_counted_to_skip_their_masks() {
        // Two stems, one of them left unnamed before the mask, whose byte
        // would otherwise read as an operator.
        let mut out = code(&[(&[500, 1, 2], 18)]);
        out.pop();
        out.extend([140, 141, 19, 14, 140, 141, 21, 14]);
        assert_eq!(drawn(&out).unwrap(), [Step::Move(at(1, 2))]);
    }

    #[test]
    fn a_charstring_out_of_the_format_is_refused() {
        // A line before any move, a wrong count, an operator not read, a
        // missing end, too many operands, a missing subroutine.
        assert_eq!(drawn(&code(&[(&[1, 2], 5)])), None);
        assert_eq!(drawn(&code(&[(&[0], 22), (&[1, 2, 3], 5)])), None);
        assert_eq!(drawn(&code(&[(&[0], 22), (&[1, 2, 3, 4, 5], 8)])), None);
        assert_eq!(drawn(&code(&[(&[1], 12)])), None);
        assert_eq!(drawn(&[139, 22]), None);
        assert_eq!(drawn(&code(&[(&[0; 49], 5)])), None);
        assert_eq!(drawn(&code(&[(&[0], 10)])), None);
    }

    #[test]
    fn an_outline_written_reads_back_exactly() {
        let path = vec![
            Step::Move((10 * ONE + 1, -3 * ONE)),
            Step::Line(at(900, 0)),
            Step::Curve(at(1, 1), (ONE / 3, -ONE / 7), at(-1200, 2000)),
        ];
        assert_eq!(drawn(&charstring(1000, &path)), Some(path));
        assert_eq!(drawn(&charstring(0, &Vec::new())), Some(Vec::new()));
    }
}
