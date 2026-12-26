// ForegramPM — the picture: a drawing in colour, made by a notation.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use foregram_graph::{Diagnostic, Lang, Rect, Writing};

use crate::scene::{Shape, Text, read_fonts};

/// An opaque colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    /// The red, from 0 to 255.
    pub red: u8,
    /// The green, from 0 to 255.
    pub green: u8,
    /// The blue, from 0 to 255.
    pub blue: u8,
}

impl Color {
    /// The colour written `0xRRGGBB`; what goes past the three bytes is
    /// left out.
    pub const fn hex(rgb: u32) -> Color {
        let [_, red, green, blue] = rgb.to_be_bytes();
        Color { red, green, blue }
    }
}

/// A line drawn along a shape, centred on its outline, its joints round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stroke {
    /// The colour of the line.
    pub color: Color,
    /// The width of the line, in hundredths of a pixel; nothing is drawn at
    /// zero or less.
    pub width: i64,
}

/// How the shapes of a layer are drawn: the inside first, then the outline.
/// A text takes the fill and never the stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    /// The colour of the inside, none leaving what is under it.
    pub fill: Option<Color>,
    /// The line along the outline.
    pub stroke: Option<Stroke>,
}

impl Paint {
    /// The stroke, when it shows anything.
    pub(crate) fn line(&self) -> Option<Stroke> {
        self.stroke.filter(|stroke| stroke.width > 0)
    }
}

/// A shape of a picture. A route is an open line when its layer has no
/// fill; with one, it is the outline of a closed shape, which ends where it
/// starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    /// The geometry.
    pub shape: Shape,
    /// The identifier shown as a tooltip and found by a search.
    pub title: Option<String>,
}

/// Shapes drawn alike, one after the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// The name of the layer in the SVG, a class a page can restyle.
    pub class: &'static str,
    /// How its shapes are drawn.
    pub paint: Paint,
    /// The shapes, in drawing order. A layer without any is not written.
    pub marks: Vec<Mark>,
}

/// A drawing in colour. Where a [`Scene`](crate::Scene) gives every layout
/// one neutral look, a picture carries its own: a notation builds it, layer
/// by layer, each one a class, a paint and shapes. Both outputs draw it
/// from the same geometry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// The title of the drawing.
    pub title: String,
    /// The view, in absolute hundredths of a pixel.
    pub view: Rect,
    /// The background, over the whole view.
    pub sheet: Color,
    /// The layers, from the bottom to the top.
    pub layers: Vec<Layer>,
}

impl Picture {
    /// The SVG of the picture: a group per layer, which carries its class
    /// and its paint, so that a rule of the page on the class wins over
    /// them; the texts kept as `<text>`, their font embedded, as in the SVG
    /// of a scene. A character the font does not draw is refused, family
    /// `FNT`, without a position.
    pub fn svg(&self) -> Result<String, Diagnostic> {
        self.svg_in(None)
    }

    /// The SVG of a picture whose texts are in a language, as
    /// `Scene::svg_in` takes it.
    pub fn svg_in(&self, lang: Option<Lang>) -> Result<String, Diagnostic> {
        self.svg_with(Writing {
            lang,
            ..Writing::default()
        })
    }

    /// The SVG of a picture whose texts are written as a file declares, as
    /// `Scene::svg_with` takes it.
    pub fn svg_with(&self, writing: Writing) -> Result<String, Diagnostic> {
        crate::svg::write_picture(self, &read_fonts(self.texts(), writing)?)
    }

    /// The PNG of the picture, in colour, RGB on 8 bits, at `scale` pixels
    /// per pixel of the drawing. Refuses what `Scene::png` refuses: a scale
    /// outside 1 to `SCALE_MAX` (DRW001), an image of more than
    /// `PIXELS_MAX` pixels (DRW002), a character the font does not draw
    /// (family `FNT`, without a position).
    #[cfg(feature = "png")]
    pub fn png(&self, scale: i64) -> Result<Vec<u8>, Diagnostic> {
        self.png_in(scale, None)
    }

    /// The PNG of a picture whose texts are in a language, as
    /// `Scene::svg_in` takes it.
    #[cfg(feature = "png")]
    pub fn png_in(&self, scale: i64, lang: Option<Lang>) -> Result<Vec<u8>, Diagnostic> {
        let writing = Writing {
            lang,
            ..Writing::default()
        };
        self.png_with(scale, writing)
    }

    /// The PNG of a picture whose texts are written as a file declares, as
    /// `Scene::svg_with` takes it.
    #[cfg(feature = "png")]
    pub fn png_with(&self, scale: i64, writing: Writing) -> Result<Vec<u8>, Diagnostic> {
        crate::raster::render_picture(self, scale, &read_fonts(self.texts(), writing)?)
    }

    /// The texts the picture draws, in drawing order.
    pub(crate) fn texts(&self) -> impl Iterator<Item = &Text> {
        let marks = self.layers.iter().flat_map(|layer| &layer.marks);
        marks.filter_map(|mark| match &mark.shape {
            Shape::Text(text) if text.drawn() => Some(text),
            _ => None,
        })
    }
}
