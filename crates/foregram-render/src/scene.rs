// ForegramPM — the scene: what is drawn, before choosing SVG or PNG.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use foregram_graph::{
    Diagnostic, Graph, Lang, Layout, Message, Point, Pos, Rect, Segment, Writing, extent, polyline,
};

use crate::font::{Font, Weight};

/// The neutral look: greys and thicknesses, the same for all engines. Greys
/// run from 0 (black) to 255 (white); lengths are in hundredths of a pixel.
/// [`Style::default`] is the look of the bench.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// Margin between the drawing and the edge of the sheet.
    pub margin: i64,
    /// Background of the sheet.
    pub sheet: u8,
    /// Fill of a leaf of the graph (a node without children).
    pub leaf_fill: u8,
    /// Ink of solid strokes: border of leaves and ports, edges, arrowheads.
    pub ink: u8,
    /// Ink of a container, lighter so that the content stays readable.
    pub container_ink: u8,
    /// Width of thick strokes: border of leaves, edges.
    pub thick: i64,
    /// Width of thin strokes: containers, labels, ports.
    pub thin: i64,
    /// Length of the arrowhead.
    pub arrow_length: i64,
    /// Width of the base of the arrowhead.
    pub arrow_width: i64,
    /// Side of the square of a port without a box.
    pub port_size: i64,
    /// Length of a dash in the outline of a label.
    pub dash: i64,
    /// Length of the gap between two dashes in the outline of a label.
    pub gap: i64,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            margin: 1000,
            sheet: 255,
            leaf_fill: 224,
            ink: 51,
            container_ink: 153,
            thick: 100,
            thin: 50,
            arrow_length: 800,
            arrow_width: 500,
            port_size: 400,
            dash: 300,
            gap: 200,
        }
    }
}

/// What an element is, hence how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// The background sheet, which covers the view.
    Sheet,
    /// A node without children: fill and border.
    Leaf,
    /// A container: thin border only.
    Container,
    /// The route of an edge.
    Edge,
    /// The head of an edge, a filled triangle.
    Arrow,
    /// A label: a dashed rectangle, empty.
    Label,
    /// A port: a hollow square, or its box, filled with the sheet color.
    Port,
    /// A text, in the ink, in the embedded font.
    Text,
}

impl Class {
    /// The name of the class in the SVG.
    pub fn name(self) -> &'static str {
        match self {
            Class::Sheet => "sheet",
            Class::Leaf => "leaf",
            Class::Container => "container",
            Class::Edge => "edge",
            Class::Arrow => "arrow",
            Class::Label => "label",
            Class::Port => "port",
            Class::Text => "text",
        }
    }
}

/// A shape, in absolute hundredths of a pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A rectangle.
    Rect(Rect),
    /// A route as the layout gives it, curves included.
    Route(Vec<Segment>),
    /// A filled polygon.
    Polygon(Vec<Point>),
    /// A text on one line.
    Text(Text),
}

/// A text on one line, in the embedded font, set from the start of its
/// baseline towards the right; to centre it, the caller measures it first
/// with `Font::width`, so that no output depends on the viewer's measure.
/// One character is one glyph, or the characters of an emoji, the pen moving
/// by the advances alone: the text ends exactly where `Font::width` says. An
/// emoji keeps its own colours, unless it is shown in the ink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    /// The start of the baseline, in absolute hundredths of a pixel.
    pub origin: Point,
    /// The size of the font, the em, in hundredths of a pixel. A text of size
    /// zero or less, or empty, is not drawn.
    pub size: i64,
    /// The weight of the font.
    pub weight: Weight,
    /// The characters, every one drawn by the embedded fonts.
    pub text: String,
}

impl Text {
    /// Whether the text shows anything.
    pub(crate) fn drawn(&self) -> bool {
        self.size > 0 && !self.text.is_empty()
    }
}

/// A drawn element, with the identifier it has in the graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// What the item is, hence how it is drawn.
    pub class: Class,
    /// The geometry of the item.
    pub shape: Shape,
    /// Identifier in the graph, shown as a tooltip; `None` for the sheet,
    /// arrowheads, labels and texts.
    pub title: Option<String>,
}

/// Everything that is drawn, in drawing order: the sheet, the nodes from the
/// top of the nesting down, the edges and their arrowheads, the labels, the
/// ports on top of everything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    /// The graph name and the engine, for the title of the drawing.
    pub title: String,
    /// The view: the bounding box of the drawing, plus the margin.
    pub view: Rect,
    /// The items, in drawing order.
    pub items: Vec<Item>,
}

impl Scene {
    /// Builds the scene of a layout. The layout is taken as checked by
    /// `Layout::check`: a node, a port or an edge it leaves unplaced is an
    /// internal error (`INT001` to `INT003`), not a drawing with a hole.
    pub fn build(graph: &Graph, layout: &Layout, style: &Style) -> Result<Scene, Diagnostic> {
        // fallback: an empty layout draws an empty sheet, plus the margin
        let drawn = extent(graph, layout).unwrap_or(Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        });
        let view = Rect {
            x: drawn.x - style.margin,
            y: drawn.y - style.margin,
            width: drawn.width + 2 * style.margin,
            height: drawn.height + 2 * style.margin,
        };
        let mut items = vec![Item {
            class: Class::Sheet,
            shape: Shape::Rect(view),
            title: None,
        }];
        let rects = layout.absolute_rects(graph);
        let mut ports = Vec::new();
        for (node, _) in graph.all_nodes() {
            let Some(rect) = rects.get(node.id.as_str()) else {
                return Err(internal(Message::new("INT001").text("id", &node.id)));
            };
            let class = if node.is_container() {
                Class::Container
            } else {
                Class::Leaf
            };
            items.push(Item {
                class,
                shape: Shape::Rect(*rect),
                title: Some(node.id.clone()),
            });
            let Some(place) = layout.nodes.iter().find(|n| n.id == node.id) else {
                return Err(internal(Message::new("INT001").text("id", &node.id)));
            };
            for port in &node.ports {
                let Some(at) = place.ports.iter().find(|p| p.id == port.id) else {
                    let message = Message::new("INT002")
                        .text("id", &port.id)
                        .text("node", &node.id);
                    return Err(internal(message));
                };
                let (width, height) = match port.size {
                    Some(size) => (size.width, size.height),
                    None => (style.port_size, style.port_size),
                };
                ports.push(Item {
                    class: Class::Port,
                    shape: Shape::Rect(Rect {
                        x: rect.x + at.x - width / 2,
                        y: rect.y + at.y - height / 2,
                        width,
                        height,
                    }),
                    title: Some(port.id.clone()),
                });
            }
        }
        let mut labels = Vec::new();
        for edge in &graph.edges {
            let Some(place) = layout.edges.iter().find(|e| e.id == edge.id) else {
                return Err(internal(Message::new("INT003").text("id", &edge.id)));
            };
            items.push(Item {
                class: Class::Edge,
                shape: Shape::Route(place.route.clone()),
                title: Some(edge.id.clone()),
            });
            if let Some(head) = arrow(&polyline(&place.route), style) {
                items.push(Item {
                    class: Class::Arrow,
                    shape: Shape::Polygon(head),
                    title: None,
                });
            }
            for (label, at) in edge.labels.iter().zip(&place.labels) {
                labels.push(Item {
                    class: Class::Label,
                    shape: Shape::Rect(Rect {
                        x: at.x,
                        y: at.y,
                        width: label.width,
                        height: label.height,
                    }),
                    title: None,
                });
            }
        }
        items.extend(labels);
        items.extend(ports);
        Ok(Scene {
            title: format!(
                "{} · {} {}",
                graph.name, layout.engine.name, layout.engine.version
            ),
            view,
            items,
        })
    }

    /// The SVG of the scene, hundredths of a pixel converted to pixels. Its
    /// texts are kept as `<text>`, which a search finds, with the subset of
    /// each weight they use embedded. A character the font does not draw is
    /// refused, family `FNT`, without a position: the scene has none to give.
    pub fn svg(&self, style: &Style) -> Result<String, Diagnostic> {
        self.svg_in(style, None)
    }

    /// The SVG of a scene whose texts are in a language: the CJK font, in
    /// the forms of that language, draws the characters Lato does not have,
    /// and its subsets are embedded beside those of Lato.
    pub fn svg_in(&self, style: &Style, lang: Option<Lang>) -> Result<String, Diagnostic> {
        let writing = Writing {
            lang,
            ..Writing::default()
        };
        self.svg_with(style, writing)
    }

    /// The SVG of a scene whose texts are written as a file declares: in a
    /// language, as [`Scene::svg_in`] takes it, and with the emoji that no
    /// selector follows shown in colour or in the ink. An emoji is drawn by
    /// shapes, over its characters, which stay in the text, transparent.
    pub fn svg_with(&self, style: &Style, writing: Writing) -> Result<String, Diagnostic> {
        crate::svg::write(self, style, &read_fonts(self.texts(), writing)?)
    }

    /// The PNG of the scene, in greyscale, at `scale` pixels per pixel of
    /// the drawing, its texts drawn from the outlines of the font. Refuses
    /// a scale outside 1 to `SCALE_MAX` (DRW001), an image of more than
    /// `PIXELS_MAX` pixels (DRW002), and a character the font does not draw
    /// (family `FNT`, without a position).
    #[cfg(feature = "png")]
    pub fn png(&self, style: &Style, scale: i64) -> Result<Vec<u8>, Diagnostic> {
        self.png_in(style, scale, None)
    }

    /// The PNG of a scene whose texts are in a language, as
    /// [`Scene::svg_in`] takes it.
    #[cfg(feature = "png")]
    pub fn png_in(
        &self,
        style: &Style,
        scale: i64,
        lang: Option<Lang>,
    ) -> Result<Vec<u8>, Diagnostic> {
        let writing = Writing {
            lang,
            ..Writing::default()
        };
        self.png_with(style, scale, writing)
    }

    /// The PNG of a scene whose texts are written as a file declares, as
    /// [`Scene::svg_with`] takes it. An emoji in colour comes in greys, like
    /// the rest.
    #[cfg(feature = "png")]
    pub fn png_with(
        &self,
        style: &Style,
        scale: i64,
        writing: Writing,
    ) -> Result<Vec<u8>, Diagnostic> {
        crate::raster::render(self, style, scale, &read_fonts(self.texts(), writing)?)
    }

    /// The texts the scene draws, in drawing order.
    pub(crate) fn texts(&self) -> impl Iterator<Item = &Text> {
        self.items.iter().filter_map(|item| match &item.shape {
            Shape::Text(text) if text.drawn() => Some(text),
            _ => None,
        })
    }
}

/// The weights of the fonts the drawn texts use, read for what a file declares, every
/// character checked: the first one the fonts do not draw, in drawing order, is
/// refused.
pub(crate) fn read_fonts<'a>(
    texts: impl Iterator<Item = &'a Text>,
    writing: Writing,
) -> Result<BTreeMap<Weight, Font>, Diagnostic> {
    let mut fonts: BTreeMap<Weight, Font> = BTreeMap::new();
    for text in texts {
        if let Entry::Vacant(entry) = fonts.entry(text.weight) {
            entry.insert(Font::embedded_with(text.weight, writing)?);
        }
        if let Some(font) = fonts.get(&text.weight)
            && let Some(&uncovered) = font.uncovered(&text.text).first()
        {
            return Err(font.refusal(&text.text, uncovered, Pos::NONE));
        }
    }
    Ok(fonts)
}

/// An internal error: an invariant of a checked layout broke. It has no
/// position, the file being possibly right.
fn internal(message: Message) -> Diagnostic {
    Diagnostic::new(Pos::NONE, message)
}

/// The triangle that ends a route: the tip at the end, the base set back in
/// the direction of the last segment of the polyline. None if the route has
/// no direction.
fn arrow(points: &[Point], style: &Style) -> Option<Vec<Point>> {
    let tip = *points.last()?;
    let from = *points.iter().rev().find(|p| **p != tip)?;
    let (dx, dy) = (tip.x - from.x, tip.y - from.y);
    let len = isqrt(i128::from(dx) * i128::from(dx) + i128::from(dy) * i128::from(dy));
    if len == 0 {
        return None;
    }
    // A vector of length `l` in the direction (dx, dy), rounded.
    let along = |l: i64| {
        (
            div_round(i128::from(dx) * i128::from(l), len),
            div_round(i128::from(dy) * i128::from(l), len),
        )
    };
    let (bx, by) = along(style.arrow_length);
    let (px, py) = along(style.arrow_width / 2);
    let base = Point {
        x: tip.x - bx,
        y: tip.y - by,
    };
    Some(vec![
        tip,
        Point {
            x: base.x - py,
            y: base.y + px,
        },
        Point {
            x: base.x + py,
            y: base.y - px,
        },
    ])
}

/// Integer square root, rounded to nearest.
pub(crate) fn isqrt(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    let mut x = n.isqrt();
    // `isqrt` truncates; we round to nearest.
    if (x + 1) * (x + 1) - n < n - x * x {
        x += 1;
    }
    x
}

/// Quotient rounded to nearest, the divisor being positive.
pub(crate) fn div_round(a: i128, b: i128) -> i64 {
    let q = (2 * a + b).div_euclid(2 * b);
    // fallback: a quotient beyond i64 is brought back to i64::MAX
    i64::try_from(q).unwrap_or(i64::MAX)
}
