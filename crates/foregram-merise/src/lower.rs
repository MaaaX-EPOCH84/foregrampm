// ForegramPM — lowering of a Merise CDM to a graph to lay out.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! A CDM becomes a graph of the exchange format: one node per entity and
//! per association, sized from its text measured with the embedded font,
//! and one edge per link, its cardinality a sized label against the entity.
//! The graph carries no text; the lines measured are returned beside it,
//! each where the drawing will write it, so that nothing is measured twice.

use foregram_graph::{
    Anchor, Diagnostic, Direction, Edge, Graph, Label, Lang, Node, Point, Pos, Size, Writing,
};
use foregram_render::{Color, Font, Weight};

use crate::model::{Cdm, Property};

/// The look of a CDM: the sizes its text is measured and drawn with, then
/// what only the drawing takes, colours and lines. Lengths are in
/// hundredths of a pixel. Every value of the drawing is here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Size of the name of an entity or an association, written in bold.
    pub title_size: i64,
    /// Size of a property; one that is part of the identifier is in bold.
    pub property_size: i64,
    /// Size of a cardinality, written in bold.
    pub cardinality_size: i64,
    /// Margin between the text and the border of its box, on each side,
    /// and around the name above the properties.
    pub padding: i64,
    /// Margin around a cardinality, on each side.
    pub cardinality_margin: i64,
    /// Margin between the drawing and the edge of the sheet.
    pub margin: i64,
    /// The background of the sheet, and of a cardinality over its link.
    pub sheet: Color,
    /// Width of the border of the boxes.
    pub border: i64,
    /// Radius of the corners of an entity; at most half its smaller side.
    pub entity_radius: i64,
    /// The border of an entity and the band of its name.
    pub entity_color: Color,
    /// The inside of an entity, under its name.
    pub entity_fill: Color,
    /// The name of an entity, on its band.
    pub entity_name_color: Color,
    /// Radius of the corners of an association; at most half its smaller
    /// side.
    pub association_radius: i64,
    /// The border of an association and its name.
    pub association_color: Color,
    /// The inside of an association.
    pub association_fill: Color,
    /// Width of the line between the name of an association and its
    /// properties, of the colour of its border.
    pub separator_width: i64,
    /// The properties, and the line under those of the identifier.
    pub property_color: Color,
    /// Distance from the baseline of a property of the identifier down to
    /// the top of the line under it.
    pub underline_offset: i64,
    /// Thickness of the line under a property of the identifier.
    pub underline_width: i64,
    /// The links.
    pub link_color: Color,
    /// Width of a link.
    pub link_width: i64,
    /// The cardinalities.
    pub cardinality_color: Color,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            title_size: 1200,
            property_size: 1100,
            cardinality_size: 1000,
            padding: 600,
            cardinality_margin: 200,
            margin: 1000,
            sheet: Color::hex(0xffffff),
            border: 100,
            entity_radius: 500,
            entity_color: Color::hex(0x3b6ea5),
            entity_fill: Color::hex(0xffffff),
            entity_name_color: Color::hex(0xffffff),
            association_radius: 1200,
            association_color: Color::hex(0xc2410c),
            association_fill: Color::hex(0xfff7ed),
            separator_width: 50,
            property_color: Color::hex(0x1f2933),
            underline_offset: 200,
            underline_width: 60,
            link_color: Color::hex(0x9aa5b1),
            link_width: 140,
            cardinality_color: Color::hex(0x3e4c59),
        }
    }
}

/// One line of text of a drawing, measured: what to write and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The characters.
    pub text: String,
    /// The weight of the font.
    pub weight: Weight,
    /// The size of the font.
    pub size: i64,
    /// The start of the baseline, from the top left corner of the box the
    /// line belongs to: its node, or its label for a cardinality.
    pub origin: Point,
    /// The width of the text, as the font measures it.
    pub width: i64,
    /// Whether the drawing underlines it: a property of the identifier.
    pub underlined: bool,
}

/// The text of a node: the name, then the properties under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextBox {
    /// Whether the node is an entity; an association otherwise.
    pub entity: bool,
    /// The name: the label of the element, its identifier without one;
    /// centred.
    pub title: Line,
    /// The height of the band the name stands in, from the top of the node:
    /// the properties start under it.
    pub header: i64,
    /// The properties, in the author's order, without the `#`; aligned on
    /// the left.
    pub properties: Vec<Line>,
}

/// A CDM lowered: the graph to lay out, and the text that sized it.
#[derive(Clone, Debug)]
pub struct Drawing {
    /// The graph: valid under the exchange format, without any text.
    pub graph: Graph,
    /// The text of each node, in the order of `graph.nodes`.
    pub boxes: Vec<TextBox>,
    /// The cardinality of each edge, in the order of `graph.edges`, placed
    /// in the one label of its edge.
    pub cardinalities: Vec<Line>,
    /// The look the text was measured with, which the drawing goes on with.
    pub look: Look,
}

/// An element of the model, whichever its kind.
struct Element<'a> {
    entity: bool,
    id: &'a str,
    label: Option<&'a str>,
    properties: &'a [Property],
    pos: Pos,
}

/// Both weights of the embedded fonts, and the refusals of the texts
/// measured so far.
struct Measure {
    regular: Font,
    bold: Font,
    diags: Vec<Diagnostic>,
}

impl Measure {
    fn font(&self, weight: Weight) -> &Font {
        match weight {
            Weight::Regular => &self.regular,
            Weight::Bold => &self.bold,
        }
    }

    /// The height of a line: the ascent and the descent of the font.
    fn height(&self, weight: Weight, size: i64) -> i64 {
        let font = self.font(weight);
        add(font.ascent(size), font.descent(size))
    }

    /// A line measured, its baseline starting at `(x, top + ascent)`. Each
    /// character the font does not draw is refused at `pos`, the place of
    /// the text in the file, and the line is then of no width.
    fn line(&mut self, text: &str, weight: Weight, size: i64, at: Point, pos: Pos) -> Line {
        let font = self.font(weight);
        let ascent = font.ascent(size);
        let width = match font.width(text, size) {
            Ok(width) => width,
            Err(_) => {
                let refused = font.uncovered(text).into_iter();
                let refused: Vec<Diagnostic> = refused
                    .map(|uncovered| font.refusal(text, uncovered, pos))
                    .collect();
                self.diags.extend(refused);
                0
            }
        };
        Line {
            text: text.to_string(),
            weight,
            size,
            origin: Point {
                x: at.x,
                y: add(at.y, ascent),
            },
            width,
            underlined: false,
        }
    }
}

/// A sum of lengths. No text of a real file comes near the end of `i64`;
/// a length that did would be refused by the exchange format, whose
/// coordinates stop far below.
pub(crate) fn add(a: i64, b: i64) -> i64 {
    // fallback: a length past i64 saturates, and the graph is then refused for its size
    a.saturating_add(b)
}

/// Twice a length, a margin on both sides.
pub(crate) fn twice(a: i64) -> i64 {
    add(a, a)
}

impl Cdm {
    /// Lowers the model to a graph of the exchange format named `name`,
    /// its text measured with the embedded font at the sizes of `look`.
    ///
    /// One node per entity and per association, in file order, under the
    /// identifier of the element; one edge per link, in file order, from
    /// the entity to the association, named `ASSOCIATION.ENTITY` — then
    /// `ASSOCIATION.ENTITY.2`, and so on, when the association links the
    /// same entity again —, with the cardinality as a label at its source,
    /// against the entity. `direction` is the one the file declares, as
    /// `Document::direction` of the source format reads it.
    ///
    /// Returns the drawing, or every refusal found, sorted by position: a
    /// character the font does not draw (family `FNT`, at the element or the
    /// property that holds it — `foregram check` gives the column), or a
    /// graph the exchange format refuses, an identifier too long or a box
    /// too large for it (`SCH`, at the element or the link). A model read
    /// from a checked file meets the first never, the second only at those
    /// limits.
    pub fn lower(
        &self,
        name: &str,
        direction: Option<Direction>,
        look: &Look,
    ) -> Result<Drawing, Vec<Diagnostic>> {
        self.lower_in(name, direction, None, look)
    }

    /// Lowers a model whose texts are in a language, as [`Cdm::lower`] does
    /// one without: the characters Lato does not have are measured with the
    /// CJK font, in the forms of that language. `lang` is the one the file
    /// declares, as `Document::lang` of the source format reads it; the
    /// picture is then written by `Picture::svg_in` or `Picture::png_in`,
    /// with the same. A character that needs a language, or a font the
    /// build does not hold, is refused once, at the first (`FNT002`,
    /// `FNT003`).
    pub fn lower_in(
        &self,
        name: &str,
        direction: Option<Direction>,
        lang: Option<Lang>,
        look: &Look,
    ) -> Result<Drawing, Vec<Diagnostic>> {
        let writing = Writing {
            lang,
            ..Writing::default()
        };
        self.lower_with(name, direction, writing, look)
    }

    /// Lowers a model whose texts are written as a file declares: in a
    /// language, as [`Cdm::lower_in`] takes it, and with the emoji that no
    /// selector follows measured in colour or in the ink. `writing` is what
    /// `Document::writing` of the source format reads; the picture is then
    /// written by `Picture::svg_with` or `Picture::png_with`, with the same.
    /// An emoji the fonts do not have is refused (`FNT004`), and once, at
    /// the first, in a build that does not hold them (`FNT005`).
    pub fn lower_with(
        &self,
        name: &str,
        direction: Option<Direction>,
        writing: Writing,
        look: &Look,
    ) -> Result<Drawing, Vec<Diagnostic>> {
        let mut measure = Measure {
            regular: Font::embedded_with(Weight::Regular, writing).map_err(|d| vec![d])?,
            bold: Font::embedded_with(Weight::Bold, writing).map_err(|d| vec![d])?,
            diags: Vec::new(),
        };

        // The model keeps entities and associations apart: the file order
        // is found again by position, entities first where positions tie.
        let entities = self.entities.iter().map(|e| Element {
            entity: true,
            id: &e.id,
            label: e.label.as_deref(),
            properties: &e.properties,
            pos: e.pos,
        });
        let associations = self.associations.iter().map(|a| Element {
            entity: false,
            id: &a.id,
            label: a.label.as_deref(),
            properties: &a.properties,
            pos: a.pos,
        });
        let mut elements: Vec<Element> = entities.chain(associations).collect();
        elements.sort_by_key(|element| element.pos);

        let mut nodes = Vec::new();
        let mut boxes = Vec::new();
        for element in &elements {
            let (size, text) = text_box(element, look, &mut measure);
            nodes.push(Node {
                id: element.id.to_string(),
                size: Some(size),
                layer: None,
                order: None,
                padding: None,
                ports_ordered: false,
                ports: Vec::new(),
                children: Vec::new(),
                pos: element.pos,
            });
            boxes.push(text);
        }

        let mut edges = Vec::new();
        let mut cardinalities = Vec::new();
        let margin = look.cardinality_margin;
        for association in &self.associations {
            for (index, link) in association.links.iter().enumerate() {
                // An association may link the same entity several times:
                // from the second on, the edge takes the rank as a suffix.
                let rank = association
                    .links
                    .iter()
                    .take(index + 1)
                    .filter(|other| other.entity == link.entity)
                    .count();
                let id = if rank == 1 {
                    format!("{}.{}", association.id, link.entity)
                } else {
                    format!("{}.{}.{rank}", association.id, link.entity)
                };
                let size = look.cardinality_size;
                let line = measure.line(
                    link.cardinality.as_str(),
                    Weight::Bold,
                    size,
                    Point {
                        x: margin,
                        y: margin,
                    },
                    link.cardinality_pos,
                );
                edges.push(Edge {
                    id,
                    source: link.entity.clone(),
                    target: association.id.clone(),
                    source_port: None,
                    target_port: None,
                    source_side: None,
                    target_side: None,
                    labels: vec![Label {
                        width: add(line.width, twice(margin)),
                        height: add(measure.height(Weight::Bold, size), twice(margin)),
                        at: Anchor::Source,
                    }],
                    pos: link.pos,
                });
                cardinalities.push(line);
            }
        }

        let graph = Graph {
            name: name.to_string(),
            direction,
            nodes,
            edges,
            pos: Pos { line: 1, col: 1 },
        };
        let mut diags = measure.diags;
        if diags.is_empty() {
            diags = graph.validate();
        }
        if diags.is_empty() {
            Ok(Drawing {
                graph,
                boxes,
                cardinalities,
                look: *look,
            })
        } else {
            diags.sort_by(|a, b| (a.pos, a.code).cmp(&(b.pos, b.code)));
            first_of_the_file(&mut diags);
            Err(diags)
        }
    }
}

/// Keeps the first refusal of a character that needs a language, and the
/// first that needs a font the build does not hold: one directive, or one
/// other build, answers for all of them.
fn first_of_the_file(diags: &mut Vec<Diagnostic>) {
    let mut seen = Vec::new();
    diags.retain(|diag| {
        let once = matches!(diag.code, "FNT002" | "FNT003" | "FNT005");
        let kept = !once || !seen.contains(&diag.code);
        seen.push(diag.code);
        kept
    });
}

/// The box of an element and its text: the name in a band of its own, a
/// margin above and below it, then the properties one under the other
/// between two margins; as wide as the widest line and a margin on each
/// side. An element without a property is its band alone.
fn text_box(element: &Element, look: &Look, measure: &mut Measure) -> (Size, TextBox) {
    let padding = look.padding;
    // fallback: the rule of the notation, an element without a label is named by its identifier
    let name = element.label.unwrap_or(element.id);
    let top = Point { x: 0, y: padding };
    let mut title = measure.line(name, Weight::Bold, look.title_size, top, element.pos);
    let header = add(
        twice(padding),
        measure.height(Weight::Bold, look.title_size),
    );

    let mut widest = title.width;
    let mut y = add(header, padding);
    let mut properties = Vec::new();
    for property in element.properties {
        let weight = if property.identifier {
            Weight::Bold
        } else {
            Weight::Regular
        };
        let at = Point { x: padding, y };
        let size = look.property_size;
        let mut line = measure.line(&property.name, weight, size, at, property.pos);
        line.underlined = property.identifier;
        widest = widest.max(line.width);
        y = add(y, measure.height(weight, size));
        properties.push(line);
    }

    let width = add(widest, twice(padding));
    let height = if properties.is_empty() {
        header
    } else {
        add(y, padding)
    };
    // The name is centred, to the hundredth below when the gap is odd.
    // fallback: a width past i64 has saturated, and the graph is then refused for its size
    title.origin.x = width.saturating_sub(title.width).div_euclid(2);
    (
        Size { width, height },
        TextBox {
            entity: element.entity,
            title,
            header,
            properties,
        },
    )
}
