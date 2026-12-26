// ForegramPM — layout engine: a flat graph laid out in layers.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lays out a [`Graph`] of the exchange format and returns its [`Layout`],
//! the one `Layout::check` accepts for that graph.
//!
//! This is the first, simple engine. The nodes are cut into layers along
//! the direction of the graph, an edge that closes a cycle turned round
//! for the time of the cut; each layer is ordered by the barycentres of
//! its neighbours, over a few sweeps; each node is then moved towards the
//! middle of its neighbours as far as the others of its layer allow. A
//! route is a polyline: an edge leaves its node straight, slants only
//! between two layers, and crosses a layer it skips at a point kept free
//! for it. On a side of a node, the edges attach in the order of what
//! stands at their other end. A side the graph imposes on an end is
//! honoured; the `layer` and `order` it imposes on a node are not, and
//! the metrics count what that costs.
//!
//! The engine lays out flat graphs: a node that contains others, or that
//! has ports, is refused with a code of the family `ENG`.
//!
//! Everything is computed in integers, in hundredths of a pixel, with no
//! clock, environment or random number: the same graph and the same
//! [`Options`] give the same layout on every machine. Like the rest of
//! the product library, this crate takes values and returns values.
//!
//! # Public surface
//!
//! This is the contract frozen for the callers of the library, from version
//! 0.1.0 on. It is held by `tests/api.rs`, which lists every exported name:
//! adding one means adding it there.
//! The layouts themselves are not frozen: a better algorithm changes them,
//! and [`ENGINE_VERSION`] with them.
//!
//! - **Layout**: [`layout`], which returns the layout or every refusal.
//! - **Options**: [`Options`], the gaps of the drawing, whose default is
//!   the documented one. Its fields are public, so that a caller sets the
//!   gaps it wants; adding a field is therefore a change of the contract.
//! - **Identity**: [`ENGINE_NAME`] and [`ENGINE_VERSION`], written in
//!   every layout.
//! - **Refusals**: the `Diagnostic`, `Pos` and catalogues of
//!   `foregram-graph`, family `ENG`, and the refusals of the exchange
//!   format for a graph that is not valid.

#![deny(missing_docs)]

mod cross;
mod layers;
mod options;
mod order;
mod route;

pub use options::Options;

use std::collections::BTreeMap;

use foregram_graph::{
    COORD_MAX, Diagnostic, EdgePlace, Engine, Graph, Layout, Message, NodePlace, Point, Pos,
    Segment, Size,
};

use cross::Room;
use route::{Face, Frame};

/// The name of this engine, as a layout gives it.
pub const ENGINE_NAME: &str = "foregram";

/// The version of the algorithm, as a layout gives it. It changes
/// whenever a graph may get another layout than before.
pub const ENGINE_VERSION: &str = "1";

/// Lays out a graph.
///
/// The graph must be valid and flat. Returned otherwise, sorted by
/// position: the refusals of `Graph::validate`; or `ENG001` for each node
/// that contains others and `ENG002` for each node that has ports; or
/// `ENG003` when the drawing does not fit in the coordinates of the
/// format.
///
/// The layout places its top left corner at the origin: no coordinate is
/// below zero.
pub fn layout(graph: &Graph, options: &Options) -> Result<Layout, Vec<Diagnostic>> {
    let options = options.read();
    let mut refusals = graph.validate();
    if refusals.is_empty() {
        for node in &graph.nodes {
            if node.is_container() {
                let message = Message::new("ENG001").text("id", &node.id);
                refusals.push(Diagnostic::new(node.pos, message));
            } else if !node.ports.is_empty() {
                let message = Message::new("ENG002").text("id", &node.id);
                refusals.push(Diagnostic::new(node.pos, message));
            }
        }
    }
    if !refusals.is_empty() {
        refusals.sort_by_key(|refusal| (refusal.pos.line, refusal.pos.col, refusal.code));
        return Err(refusals);
    }

    let index: BTreeMap<&str, usize> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(rank, node)| (node.id.as_str(), rank))
        .collect();
    let end = |id: &str| {
        // fallback: the graph was validated, every end of an edge is a node
        index.get(id).copied().unwrap_or(0)
    };
    let ends: Vec<(usize, usize)> = graph
        .edges
        .iter()
        .map(|edge| (end(&edge.source), end(&edge.target)))
        .collect();
    let frame = Frame::new(graph.direction);

    let mut layered = layers::layered(graph.nodes.len(), &ends);
    order::order(&mut layered);
    let rooms = rooms(graph, frame, &options, &layered, &ends);
    let at = cross::place(&layered, &rooms, options.node_gap, options.edge_gap);
    let drawn = route::draw(graph, frame, &options, &layered, &ends, &at);

    // From the frame of the engine to the drawing, its top left corner
    // brought to the origin.
    let mut nodes: Vec<(Point, Size)> = Vec::with_capacity(graph.nodes.len());
    for (node, start) in graph.nodes.iter().zip(&drawn.nodes) {
        // fallback: a node without children has a size, the graph was validated
        let size = node.size.unwrap_or(Size {
            width: 0,
            height: 0,
        });
        let (along, _) = frame.sizes(size);
        nodes.push((frame.corner(*start, along), size));
    }
    let routes: Vec<Vec<Point>> = drawn
        .routes
        .iter()
        .map(|route| route.iter().map(|&p| frame.point(p)).collect())
        .collect();
    let mut labels: Vec<Vec<(Point, Size)>> = Vec::with_capacity(graph.edges.len());
    for (edge, placed) in graph.edges.iter().zip(&drawn.labels) {
        let boxes = edge
            .labels
            .iter()
            .zip(placed)
            .map(|(label, &(start, along))| {
                let size = Size {
                    width: label.width,
                    height: label.height,
                };
                (frame.corner(start, along), size)
            });
        labels.push(boxes.collect());
    }

    let boxes = nodes.iter().chain(labels.iter().flatten());
    let corners = boxes.flat_map(|&(corner, size)| {
        let opposite = Point {
            x: corner.x + size.width,
            y: corner.y + size.height,
        };
        [corner, opposite]
    });
    let points: Vec<Point> = corners.chain(routes.iter().flatten().copied()).collect();
    // fallback: a graph without a node draws nothing, its corner is the origin
    let left = points.iter().map(|p| p.x).min().unwrap_or(0);
    // fallback: as above
    let top = points.iter().map(|p| p.y).min().unwrap_or(0);
    let moved = |p: Point| Point {
        x: p.x - left,
        y: p.y - top,
    };
    if points.iter().any(|&p| {
        let p = moved(p);
        p.x > COORD_MAX || p.y > COORD_MAX
    }) {
        let message = Message::new("ENG003")
            .text("graph", &graph.name)
            .text("max", COORD_MAX);
        return Err(vec![Diagnostic::new(graph.pos, message)]);
    }

    Ok(Layout {
        graph: graph.name.clone(),
        engine: Engine {
            name: ENGINE_NAME.to_string(),
            version: ENGINE_VERSION.to_string(),
            options: Some(options.describe()),
        },
        nodes: graph
            .nodes
            .iter()
            .zip(&nodes)
            .map(|(node, &(corner, _))| {
                let corner = moved(corner);
                NodePlace {
                    id: node.id.clone(),
                    x: corner.x,
                    y: corner.y,
                    size: None,
                    ports: Vec::new(),
                    pos: Pos::NONE,
                }
            })
            .collect(),
        edges: graph
            .edges
            .iter()
            .zip(routes.iter().zip(&labels))
            .map(|(edge, (route, labels))| EdgePlace {
                id: edge.id.clone(),
                route: route.iter().map(|&p| Segment::Line(moved(p))).collect(),
                labels: labels.iter().map(|&(corner, _)| moved(corner)).collect(),
                pos: Pos::NONE,
            })
            .collect(),
        pos: Pos::NONE,
    })
}

/// What each item takes across its layer: a node its size, with room
/// beside it for its loops and their labels; the crossing of a layer by
/// an edge, nothing.
fn rooms(
    graph: &Graph,
    frame: Frame,
    options: &Options,
    layered: &layers::Layered,
    ends: &[(usize, usize)],
) -> Vec<Room> {
    let mut rooms = vec![Room::default(); layered.layer.len()];
    for (node, room) in graph.nodes.iter().zip(&mut rooms) {
        if let Some(size) = node.size {
            room.size = frame.sizes(size).1;
        }
    }
    let loops = route::loops(graph.nodes.len(), ends);
    for (node, loops) in loops.iter().enumerate() {
        if loops.is_empty() {
            continue;
        }
        let reach = loops.len() as i64 * options.edge_gap;
        // A label of a loop is centred on a point of its route.
        let label = loops
            .iter()
            .flat_map(|&edge| &graph.edges[edge].labels)
            .map(|label| {
                let size = Size {
                    width: label.width,
                    height: label.height,
                };
                frame.sizes(size).1
            })
            .max();
        // fallback: loops without a label need no room for one
        let room = reach + label.unwrap_or(0);
        // A loop that leaves and comes back by the face after its node
        // stays there; any other may go round the node.
        let round = loops.iter().any(|&edge| {
            route::faces(frame, &graph.edges[edge], None) != [Face::After, Face::After]
        });
        rooms[node].after = room;
        if round {
            rooms[node].before = room;
        }
    }
    rooms
}
