// ForegramPM — drawing of a laid out Merise CDM.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The look of a CDM: an entity is a box with its name in a band across
//! the top, an association a rounder, tinted box with a thin line under its
//! name, a link a plain line with its cardinality against the entity. Every line of text stands where the
//! lowering measured it: nothing is measured again.

use foregram_graph::{Diagnostic, Layout, Message, Point, Pos, Rect, Segment, extent};
use foregram_render::{Color, Layer, Mark, Paint, Picture, Shape, Stroke, Text};

use crate::lower::{Drawing, Line, Look, add, twice};

/// The largest length of a look the drawing takes, a million pixels: past
/// it, a sum of lengths could leave `i64`.
const LENGTH_MAX: i64 = 100_000_000;

/// The distance from a corner to the control point of a quarter circle of
/// radius 1, in ten-thousandths: `1 - 4 (√2 - 1) / 3`.
const CONTROL: i64 = 4477;

impl Drawing {
    /// The picture of the model as `layout` places it, in the look the
    /// model was lowered with. The view is the bounding box of the layout
    /// and the margin of the look.
    ///
    /// The layout is taken as checked against `graph` by `Layout::check`: a
    /// node or an edge it leaves unplaced is an internal error (`INT001`,
    /// `INT003`), not a drawing with a hole.
    pub fn picture(&self, layout: &Layout) -> Result<Picture, Diagnostic> {
        let look = &self.look;
        let mut links = Vec::new();
        let mut plates = Vec::new();
        let mut cardinalities = Vec::new();
        for (edge, line) in self.graph.edges.iter().zip(&self.cardinalities) {
            let Some(place) = layout.edges.iter().find(|e| e.id == edge.id) else {
                return Err(internal(Message::new("INT003").text("id", &edge.id)));
            };
            links.push(Mark {
                shape: Shape::Route(place.route.clone()),
                title: Some(edge.id.clone()),
            });
            for (label, at) in edge.labels.iter().zip(&place.labels) {
                plates.push(plain(Shape::Rect(Rect {
                    x: at.x,
                    y: at.y,
                    width: label.width,
                    height: label.height,
                })));
                cardinalities.push(text(line, *at));
            }
        }

        let mut entities = Boxes::default();
        let mut associations = Boxes::default();
        let mut bands = Vec::new();
        let mut separators = Vec::new();
        let mut underlines = Vec::new();
        let rects = layout.absolute_rects(&self.graph);
        for (node, content) in self.graph.nodes.iter().zip(&self.boxes) {
            let Some(&rect) = rects.get(node.id.as_str()) else {
                return Err(internal(Message::new("INT001").text("id", &node.id)));
            };
            let corner = Point {
                x: rect.x,
                y: rect.y,
            };
            let (boxes, radius) = if content.entity {
                let radius = radius(look.entity_radius, rect);
                // The band shares the round corners of the box at the top; at
                // the bottom too when the name is alone in it.
                let height = content.header.min(rect.height);
                let bottom = if height < rect.height { 0 } else { radius };
                let band = Rect { height, ..rect };
                bands.push(plain(rounded(band, radius.min(height), bottom)));
                (&mut entities, radius)
            } else {
                let radius = radius(look.association_radius, rect);
                if !content.properties.is_empty() {
                    separators.push(plain(separator(rect, content.header, radius)));
                }
                (&mut associations, radius)
            };
            boxes.outlines.push(Mark {
                shape: rounded(rect, radius, radius),
                title: Some(node.id.clone()),
            });
            boxes.names.push(text(&content.title, corner));
            for property in &content.properties {
                boxes.properties.push(text(property, corner));
                if property.underlined {
                    underlines.push(plain(underline(property, corner, look)));
                }
            }
        }

        let mut properties = entities.properties;
        properties.append(&mut associations.properties);
        let layers = vec![
            layer("link", line(look.link_color, look.link_width), links),
            layer("plate", fill(look.sheet), plates),
            layer("cardinality", fill(look.cardinality_color), cardinalities),
            // The inside first, the band over it, the border over both.
            layer(
                "entity",
                fill(look.entity_fill),
                untitled(&entities.outlines),
            ),
            layer("band", fill(look.entity_color), bands),
            layer(
                "entity-border",
                line(look.entity_color, look.border),
                entities.outlines,
            ),
            layer(
                "association",
                Paint {
                    fill: Some(look.association_fill),
                    ..line(look.association_color, look.border)
                },
                associations.outlines,
            ),
            layer(
                "separator",
                line(look.association_color, look.separator_width),
                separators,
            ),
            layer("entity-name", fill(look.entity_name_color), entities.names),
            layer(
                "association-name",
                fill(look.association_color),
                associations.names,
            ),
            layer("property", fill(look.property_color), properties),
            layer("identifier", fill(look.property_color), underlines),
        ];

        // fallback: an empty model draws an empty sheet, the margin alone
        let drawn = extent(&self.graph, layout).unwrap_or(Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        });
        let margin = length(look.margin);
        Ok(Picture {
            title: self.graph.name.clone(),
            view: Rect {
                x: drawn.x - margin,
                y: drawn.y - margin,
                width: add(drawn.width, twice(margin)),
                height: add(drawn.height, twice(margin)),
            },
            sheet: look.sheet,
            layers,
        })
    }
}

/// The marks of the elements of one kind, layer by layer.
#[derive(Default)]
struct Boxes {
    outlines: Vec<Mark>,
    names: Vec<Mark>,
    properties: Vec<Mark>,
}

/// An internal error: an invariant of a checked layout broke. It has no
/// position, the file being possibly right.
fn internal(message: Message) -> Diagnostic {
    Diagnostic::new(Pos::NONE, message)
}

fn layer(class: &'static str, paint: Paint, marks: Vec<Mark>) -> Layer {
    Layer {
        class,
        paint,
        marks,
    }
}

/// The paint of a shape filled, without a line.
fn fill(color: Color) -> Paint {
    Paint {
        fill: Some(color),
        stroke: None,
    }
}

/// The paint of a line alone.
fn line(color: Color, width: i64) -> Paint {
    Paint {
        fill: None,
        stroke: Some(Stroke {
            color,
            width: length(width),
        }),
    }
}

/// A mark without a tooltip.
fn plain(shape: Shape) -> Mark {
    Mark { shape, title: None }
}

/// The same shapes without their tooltip, which only one layer carries.
fn untitled(marks: &[Mark]) -> Vec<Mark> {
    marks.iter().map(|m| plain(m.shape.clone())).collect()
}

/// A length of the look brought between zero and [`LENGTH_MAX`].
fn length(value: i64) -> i64 {
    value.clamp(0, LENGTH_MAX)
}

/// The radius of the corners of a box: that of the look, at most half the
/// smaller side.
fn radius(wanted: i64, rect: Rect) -> i64 {
    length(wanted).min(rect.width.min(rect.height) / 2)
}

/// A line measured by the lowering, written in the box at `corner`.
fn text(line: &Line, corner: Point) -> Mark {
    plain(Shape::Text(Text {
        origin: Point {
            x: corner.x + line.origin.x,
            y: corner.y + line.origin.y,
        },
        size: line.size,
        weight: line.weight,
        text: line.text.clone(),
    }))
}

/// The line under a property of the identifier, as wide as its text. A
/// filled rectangle, so that both outputs draw the same: the underlining of
/// the SVG is the viewer's.
fn underline(line: &Line, corner: Point, look: &Look) -> Shape {
    Shape::Rect(Rect {
        x: corner.x + line.origin.x,
        y: corner.y + line.origin.y + length(look.underline_offset),
        width: line.width,
        height: length(look.underline_width),
    })
}

/// The line across a box, `header` under its top, from side to side: where
/// it crosses the round corners, of radius `radius`, it stops at the curve.
fn separator(rect: Rect, header: i64, radius: i64) -> Shape {
    let depth = header.clamp(0, rect.height);
    // How far the line runs from the end of the straight side, inside a
    // corner; the half chord of the circle there gives the inset.
    let inside = (radius - depth.min(rect.height - depth)).max(0);
    let inset = radius - (radius * radius - inside * inside).isqrt();
    let y = rect.y + depth;
    let end = |x: i64| Segment::Line(Point { x, y });
    Shape::Route(vec![end(rect.x + inset), end(rect.x + rect.width - inset)])
}

/// The outline of a rectangle, clockwise, the corners at the top and those
/// at the bottom rounded with their own radius, zero for a square corner. It
/// starts and ends in the middle of the top side, where a line closes
/// without a joint.
fn rounded(rect: Rect, top: i64, bottom: i64) -> Shape {
    let (left, up) = (rect.x, rect.y);
    let (right, down) = (rect.x + rect.width, rect.y + rect.height);
    let start = Point {
        x: rect.x + rect.width / 2,
        y: up,
    };
    // Each corner: its place, its radius, the direction the outline comes
    // in, the one it leaves by.
    let corners = [
        (right, up, top, (1, 0), (0, 1)),
        (right, down, bottom, (0, 1), (-1, 0)),
        (left, down, bottom, (-1, 0), (0, -1)),
        (left, up, top, (0, -1), (1, 0)),
    ];
    let mut route = vec![Segment::Line(start)];
    for (x, y, radius, (ix, iy), (ox, oy)) in corners {
        let before = |d: i64| Point {
            x: x - ix * d,
            y: y - iy * d,
        };
        let after = |d: i64| Point {
            x: x + ox * d,
            y: y + oy * d,
        };
        route.push(Segment::Line(before(radius)));
        if radius > 0 {
            let control = radius * CONTROL / 10_000;
            route.push(Segment::Cubic {
                c1: before(control),
                c2: after(control),
                end: after(radius),
            });
        }
    }
    route.push(Segment::Line(start));
    Shape::Route(route)
}
