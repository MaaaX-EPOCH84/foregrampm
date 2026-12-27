// ForegramPM — neutral rendering of a layout.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a layout for its graph from the coordinates alone: the same look
//! whatever the engine, to compare the layout and not the style.
//!
//! The drawing goes through a [`Scene`]: classified rectangles, routes and
//! polygons, which the SVG and the PNG each render their own way. Both
//! outputs therefore show the same thing. The PNG is rasterised here, in
//! integers; only its encoding comes from the `png` crate, behind the
//! feature of the same name.
//!
//! A layout has no text: the exchange format carries none. Identifiers go
//! into the `<title>` elements of the SVG, where they can be searched and
//! show on hover.
//!
//! The text a diagram shows is measured and drawn with the embedded fonts,
//! compiled in as they were released (`fonts/`, under the SIL Open Font
//! License): Lato 2.015 in two weights and, behind the feature `cjk`, Noto
//! Sans CJK 2.004 for the Chinese, Japanese and Korean characters Lato does
//! not have, in the forms of the language the drawing declares. A [`Font`]
//! gives the width of a text, refuses a character it does not draw
//! ([`Uncovered`], family `FNT`), and writes the subsets of itself that a
//! drawing embeds. A [`Text`] of a scene
//! is kept as `<text>` in the SVG, its font embedded, and drawn from the
//! glyph outlines in the PNG, at the same place.
//!
//! Behind the feature `emoji`, Noto Color Emoji 2.057 and Noto Emoji 3.002
//! draw the emoji, in their colours or in the ink of the text. Both outputs
//! hold them as shapes, over the characters, which the SVG keeps.
//!
//! A notation has a look of its own, in colour: it builds a [`Picture`],
//! layers of shapes each with its paint, drawn by the same two outputs. The
//! neutral look stays grey, and its PNG greyscale.
//!
//! Like the graph library, this code touches no file, clock or environment,
//! and uses integers only: the same input gives the same bytes on every
//! machine.
//!
//! # Public surface
//!
//! This is the contract frozen for the callers of the library, from version
//! 0.1.0 on. It is held by `tests/api.rs`, which lists every exported name:
//! adding one means adding it there.
//!
//! - **Drawing**: [`svg`], and `png` with the feature of the same name, bounded by
//!   [`SCALE_MAX`] and [`PIXELS_MAX`]; [`Style`] for the look.
//! - **Font**: [`Font`], read from one [`Weight`] by `Font::embedded`, for
//!   a language by `Font::embedded_in`, or for all that a file declares, a
//!   `Writing` of `foregram-graph`, by `Font::embedded_with`;
//!   `Font::width`, `Font::ascent` and `Font::descent` in hundredths of a
//!   pixel, `Font::ink_ascent` and `Font::ink_descent` for the ink that
//!   goes past them, `Font::uncovered` and [`Uncovered`] for the characters it does
//!   not draw, `Font::refusal` for what a file is told of one and
//!   `Font::first_refusals` for what it is told once, `Font::subset` and `Font::cjk_subset` for the fonts a
//!   drawing embeds.
//! - **Language**: `Scene::svg_in`, `Scene::png_in`, `Picture::svg_in` and
//!   `Picture::png_in` draw as the methods without the suffix do, for texts
//!   in a `Lang` of `foregram-graph`; without a language, or without the
//!   feature `cjk`, a CJK character is refused. `Scene::svg_with`,
//!   `Scene::png_with`, `Picture::svg_with` and `Picture::png_with` take a
//!   `Writing`: the language, and how an emoji without a selector is shown;
//!   without the feature `emoji`, an emoji is refused.
//! - **Scene**: [`Scene`], [`Item`], [`Shape`], [`Class`], [`Text`] — what
//!   the two outputs draw, exposed so that a caller can render it another
//!   way (a canvas, for instance) and still show the same thing, or build
//!   one with texts and draw it by `Scene::svg` and `Scene::png`.
//! - **Picture**: [`Picture`], a drawing in colour that a notation builds
//!   and draws by `Picture::svg` and `Picture::png`: [`Layer`]s of
//!   [`Mark`]s, each layer with its [`Paint`] — a [`Color`] inside, a
//!   [`Stroke`] along the outline.
//!
//! The layout given to [`svg`], `png` and [`Scene::build`] is taken as
//! checked by `Layout::check`. One that is not may come back as an internal
//! error, family `INT`, which the command line reports with exit code 3: the
//! caller checks first and never draws with a hole.

#![deny(missing_docs)]

mod cff;
mod cjk;
mod emoji;
mod font;
mod picture;
mod scene;
mod scripts;
mod shapes;
mod svg;

#[cfg(feature = "png")]
mod raster;
#[cfg(feature = "png")]
mod tile;

pub use font::{Font, Uncovered, Weight};
pub use picture::{Color, Layer, Mark, Paint, Picture, Stroke};
pub use scene::{Class, Item, Scene, Shape, Style, Text};

use foregram_graph::{Diagnostic, Graph, Layout};

/// The SVG of a layout, hundredths of a pixel converted to pixels. The layout
/// is taken as checked: see [`Scene::build`] for the internal errors.
pub fn svg(graph: &Graph, layout: &Layout, style: &Style) -> Result<String, Diagnostic> {
    Scene::build(graph, layout, style)?.svg(style)
}

/// The PNG of a layout, in greyscale, at `scale` pixels per pixel of the
/// drawing. Refuses a scale outside 1 to [`SCALE_MAX`] (DRW001), an image of
/// more than [`PIXELS_MAX`] pixels (DRW002); the layout is taken as checked,
/// see [`Scene::build`] for the internal errors.
#[cfg(feature = "png")]
pub fn png(
    graph: &Graph,
    layout: &Layout,
    style: &Style,
    scale: i64,
) -> Result<Vec<u8>, Diagnostic> {
    Scene::build(graph, layout, style)?.png(style, scale)
}

/// The largest scale of a PNG, in pixels per pixel of the drawing.
pub const SCALE_MAX: i64 = 8;

/// The largest number of pixels of a PNG.
pub const PIXELS_MAX: i64 = 50_000_000;
