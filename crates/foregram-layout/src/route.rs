// ForegramPM — layout engine: coordinates along the layers, routes, labels.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use foregram_graph::{Anchor, Direction, Edge, Graph, Point, Side, Size};

use crate::Options;
use crate::layers::{Chain, Layered};

/// A point of the engine's own frame: `m` runs along the direction of the
/// layers, `c` across them, whatever the direction of the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct P {
    pub m: i64,
    pub c: i64,
}

/// A side of a node in the frame, clockwise when `m` runs to the right
/// and `c` down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Face {
    /// Across, where `c` is least.
    Before,
    /// Towards the next layer.
    Far,
    /// Across, where `c` is greatest.
    After,
    /// Towards the layer before.
    Near,
}

impl Face {
    const ALL: [Face; 4] = [Face::Before, Face::Far, Face::After, Face::Near];

    fn rank(self) -> usize {
        match self {
            Face::Before => 0,
            Face::Far => 1,
            Face::After => 2,
            Face::Near => 3,
        }
    }
}

/// The frame of a drawing: how its direction maps the layers to x and y.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    direction: Direction,
}

impl Frame {
    /// The frame of a graph; one that gives no direction goes right.
    pub fn new(direction: Option<Direction>) -> Frame {
        Frame {
            // fallback: the exchange format reads no direction as `right`
            direction: direction.unwrap_or(Direction::Right),
        }
    }

    fn sideways(self) -> bool {
        matches!(self.direction, Direction::Right | Direction::Left)
    }

    fn mirrored(self) -> bool {
        matches!(self.direction, Direction::Left | Direction::Up)
    }

    /// A size as (along, across).
    pub fn sizes(self, size: Size) -> (i64, i64) {
        if self.sideways() {
            (size.width, size.height)
        } else {
            (size.height, size.width)
        }
    }

    /// The face a side of the drawing is in the frame.
    pub fn face(self, side: Side) -> Face {
        let (near, far, before, after) = match self.direction {
            Direction::Right => (Side::West, Side::East, Side::North, Side::South),
            Direction::Left => (Side::East, Side::West, Side::North, Side::South),
            Direction::Down => (Side::North, Side::South, Side::West, Side::East),
            Direction::Up => (Side::South, Side::North, Side::West, Side::East),
        };
        if side == near {
            Face::Near
        } else if side == far {
            Face::Far
        } else if side == before {
            Face::Before
        } else {
            debug_assert!(side == after);
            Face::After
        }
    }

    /// A point of the frame in the drawing.
    pub fn point(self, p: P) -> Point {
        let m = if self.mirrored() { -p.m } else { p.m };
        if self.sideways() {
            Point { x: m, y: p.c }
        } else {
            Point { x: p.c, y: m }
        }
    }

    /// The top left corner, in the drawing, of a box that starts at `p` in
    /// the frame and is `along` long.
    pub fn corner(self, p: P, along: i64) -> Point {
        let m = if self.mirrored() { p.m + along } else { p.m };
        self.point(P { m, c: p.c })
    }
}

/// Which end of an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    Source,
    Target,
}

/// An end of an edge waiting for its place on a face of its node.
#[derive(Clone, Copy, Debug)]
struct Slot {
    /// What the ends of a face are sorted by: where the other end stands.
    key: (i64, i64),
    edge: usize,
    end: End,
}

/// What the engine drew, in the frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct Drawn {
    /// Where each node starts.
    pub nodes: Vec<P>,
    /// The route of each edge, from its source to its target.
    pub routes: Vec<Vec<P>>,
    /// Where each label of each edge starts, and its length along.
    pub labels: Vec<Vec<(P, i64)>>,
}

/// The loops of a node, in graph order.
pub(crate) fn loops(nodes: usize, ends: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut loops = vec![Vec::new(); nodes];
    for (edge, &(source, target)) in ends.iter().enumerate() {
        if source == target {
            loops[source].push(edge);
        }
    }
    loops
}

/// The face each end of an edge leaves its node by: the side the graph
/// imposes, else the face towards the other end — for a loop, the face
/// after its node.
pub(crate) fn faces(frame: Frame, edge: &Edge, chain: Option<&Chain>) -> [Face; 2] {
    let natural = |end: End| match chain {
        None => Face::After,
        Some(chain) => {
            let lowest = (end == End::Source) != chain.flipped;
            if lowest { Face::Far } else { Face::Near }
        }
    };
    [
        edge.source_side
            .map_or(natural(End::Source), |side| frame.face(side)),
        edge.target_side
            .map_or(natural(End::Target), |side| frame.face(side)),
    ]
}

/// The geometry the routes are drawn in.
struct Scene<'a> {
    graph: &'a Graph,
    frame: Frame,
    options: &'a Options,
    layered: &'a Layered,
    /// Where each item starts across its layer.
    at: &'a [i64],
    /// The size of each node, along and across.
    sizes: Vec<(i64, i64)>,
    /// Where each layer starts and ends along the direction.
    bands: Vec<(i64, i64)>,
    /// Where each node starts along the direction.
    along: Vec<i64>,
    /// The face of each end of each edge.
    faces: Vec<[Face; 2]>,
}

impl Scene<'_> {
    /// Twice the middle of an item across its layer.
    fn middle(&self, item: usize) -> i64 {
        // fallback: a dummy has no size
        let size = self.sizes.get(item).map_or(0, |size| size.1);
        2 * self.at[item] + size
    }

    /// The point of a face of a node at `offset` from its start.
    fn on_face(&self, node: usize, face: Face, offset: i64) -> P {
        let (m, c) = (self.along[node], self.at[node]);
        let (along, across) = self.sizes[node];
        match face {
            Face::Before => P { m: m + offset, c },
            Face::After => P {
                m: m + offset,
                c: c + across,
            },
            Face::Near => P { m, c: c + offset },
            Face::Far => P {
                m: m + along,
                c: c + offset,
            },
        }
    }

    /// Where each end of each edge touches its node. On a face, the ends
    /// are spread evenly, in the order of what stands at their other end,
    /// so that edges leaving a node side by side do not cross at once; the
    /// loops come last, each inside the one before.
    fn attach(&self, loops: &[Vec<usize>]) -> Vec<[P; 2]> {
        let nodes = self.layered.nodes;
        let mut slots: Vec<[Vec<Slot>; 4]> = vec![Default::default(); nodes];
        for (edge, chain) in self.layered.chains.iter().enumerate() {
            // fallback: a loop has no chain, its ends are placed below, after the others
            let Some(chain) = chain else {
                continue;
            };
            let count = chain.items.len();
            let lowest = (chain.items[0], chain.items[1]);
            let highest = (chain.items[count - 1], chain.items[count - 2]);
            let (source, target) = if chain.flipped {
                (highest, lowest)
            } else {
                (lowest, highest)
            };
            for (end, (node, other)) in [(End::Source, source), (End::Target, target)] {
                let face = self.faces[edge][end as usize];
                let key = match face {
                    Face::Near | Face::Far => (self.middle(other), 0),
                    Face::Before | Face::After => {
                        let layer = self.layered.layer[other];
                        (self.bands[layer].0, self.middle(other))
                    }
                };
                slots[node][face.rank()].push(Slot { key, edge, end });
            }
        }
        for faces in &mut slots {
            for face in faces {
                face.sort_by_key(|slot| (slot.key, slot.edge, slot.end));
            }
        }
        for (node, loops) in loops.iter().enumerate() {
            let mut closing: [Vec<Slot>; 4] = Default::default();
            for &edge in loops {
                let [from, to] = self.faces[edge];
                let key = (0, 0);
                let (source, target) = (End::Source, End::Target);
                slots[node][from.rank()].push(Slot {
                    key,
                    edge,
                    end: source,
                });
                closing[to.rank()].push(Slot {
                    key,
                    edge,
                    end: target,
                });
            }
            for (face, closing) in closing.into_iter().enumerate() {
                slots[node][face].extend(closing.into_iter().rev());
            }
        }

        let nowhere = P { m: 0, c: 0 };
        let mut attach = vec![[nowhere; 2]; self.layered.chains.len()];
        for (node, faces) in slots.iter().enumerate() {
            for face in Face::ALL {
                let on = &faces[face.rank()];
                let length = match face {
                    Face::Near | Face::Far => self.sizes[node].1,
                    Face::Before | Face::After => self.sizes[node].0,
                };
                let shares = on.len() as i64 + 1;
                for (place, slot) in on.iter().enumerate() {
                    let offset = length * (place as i64 + 1) / shares;
                    attach[slot.edge][slot.end as usize] = self.on_face(node, face, offset);
                }
            }
        }
        attach
    }

    /// The route of an edge between two nodes, from its lowest layer to
    /// its highest: out of the node straight to the end of its layer,
    /// across each layer in between straight along the direction, and
    /// straight into the node from the start of its layer. Only between
    /// two layers does it slant, where no node stands. An end on a face
    /// the graph imposes, which does not look at the other end, first
    /// steps out of its node by the gap between edges.
    fn chain_route(&self, edge: usize, chain: &Chain, attach: &[[P; 2]]) -> Vec<P> {
        let (lowest, highest) = if chain.flipped {
            (End::Target, End::Source)
        } else {
            (End::Source, End::Target)
        };
        let layer = |item: usize| self.layered.layer[item];
        let count = chain.items.len();
        let mut points = Vec::new();

        let from = attach[edge][lowest as usize];
        points.push(from);
        match self.faces[edge][lowest as usize] {
            Face::Far => points.push(P {
                m: self.bands[layer(chain.items[0])].1,
                c: from.c,
            }),
            face => points.push(out(from, face, self.options.edge_gap)),
        }
        for &dummy in &chain.items[1..count - 1] {
            let (start, end) = self.bands[layer(dummy)];
            let c = self.at[dummy];
            points.push(P { m: start, c });
            points.push(P { m: end, c });
        }
        let to = attach[edge][highest as usize];
        match self.faces[edge][highest as usize] {
            Face::Near => points.push(P {
                m: self.bands[layer(chain.items[count - 1])].0,
                c: to.c,
            }),
            face => points.push(out(to, face, self.options.edge_gap)),
        }
        points.push(to);
        points
    }

    /// The route of a loop: out of its node by `reach`, round the node
    /// clockwise or the other way, whichever passes fewer corners, and
    /// back in.
    fn loop_route(&self, edge: usize, node: usize, reach: i64, attach: &[[P; 2]]) -> Vec<P> {
        let [from, to] = self.faces[edge];
        let [start, end] = attach[edge];
        let (m0, c0) = (self.along[node] - reach, self.at[node] - reach);
        let (m1, c1) = (
            self.along[node] + self.sizes[node].0 + reach,
            self.at[node] + self.sizes[node].1 + reach,
        );
        // The corner after each face, clockwise.
        let corners = [
            P { m: m1, c: c0 },
            P { m: m1, c: c1 },
            P { m: m0, c: c1 },
            P { m: m0, c: c0 },
        ];
        let turns = (to.rank() + 4 - from.rank()) % 4;
        let mut points = vec![start, out(start, from, reach)];
        if turns <= 2 {
            for turn in 0..turns {
                points.push(corners[(from.rank() + turn) % 4]);
            }
        } else {
            for turn in 0..4 - turns {
                points.push(corners[(from.rank() + 3 - turn) % 4]);
            }
        }
        points.push(out(end, to, reach));
        points.push(end);
        points
    }
}

/// The point `reach` out of a face, straight from a point of it.
fn out(p: P, face: Face, reach: i64) -> P {
    match face {
        Face::Before => P {
            m: p.m,
            c: p.c - reach,
        },
        Face::After => P {
            m: p.m,
            c: p.c + reach,
        },
        Face::Near => P {
            m: p.m - reach,
            c: p.c,
        },
        Face::Far => P {
            m: p.m + reach,
            c: p.c,
        },
    }
}

/// Where the labels of an edge between two nodes go, along its chain: at
/// its lowest end, in the middle, at its highest end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Lowest,
    Middle,
    Highest,
}

/// The part of the chain a label stands in, and the gap between layers,
/// counted from the lowest end, that holds this part.
fn part(anchor: Anchor, chain: &Chain) -> (Part, usize) {
    let gaps = chain.items.len() - 1;
    let part = match (anchor, chain.flipped) {
        (Anchor::Center, _) => Part::Middle,
        (Anchor::Source, false) | (Anchor::Target, true) => Part::Lowest,
        (Anchor::Source, true) | (Anchor::Target, false) => Part::Highest,
    };
    let gap = match part {
        Part::Lowest => 0,
        Part::Middle => (gaps - 1) / 2,
        Part::Highest => gaps - 1,
    };
    (part, gap)
}

/// The room the labels of the graph need between each layer and the next:
/// those of one edge that stand in the same gap follow one another along
/// it, a `label_gap` between them and at both ends.
fn label_room(graph: &Graph, frame: Frame, layered: &Layered, label_gap: i64) -> Vec<i64> {
    let mut room = vec![0i64; layered.layers.len()];
    for (edge, chain) in graph.edges.iter().zip(&layered.chains) {
        // fallback: a loop has no chain, its labels stand round its node, in no gap
        let Some(chain) = chain else {
            continue;
        };
        let mut needs = vec![0i64; chain.items.len() - 1];
        for label in &edge.labels {
            let (_, gap) = part(label.at, chain);
            let (along, _) = frame.sizes(Size {
                width: label.width,
                height: label.height,
            });
            if needs[gap] == 0 {
                needs[gap] = label_gap;
            }
            needs[gap] += along + label_gap;
        }
        for (gap, need) in needs.into_iter().enumerate() {
            let layer = layered.layer[chain.items[gap]];
            room[layer] = room[layer].max(need);
        }
    }
    room
}

/// Draws the graph in the frame, from the layers, their order and the
/// coordinates across them.
pub(crate) fn draw(
    graph: &Graph,
    frame: Frame,
    options: &Options,
    layered: &Layered,
    ends: &[(usize, usize)],
    at: &[i64],
) -> Drawn {
    let nodes = layered.nodes;
    let sizes: Vec<(i64, i64)> = graph
        .nodes
        .iter()
        .map(|node| {
            // fallback: a node without children has a size, the graph was validated
            frame.sizes(node.size.unwrap_or(Size {
                width: 0,
                height: 0,
            }))
        })
        .collect();

    // Along the direction: each layer as long as its longest node, the
    // nodes centred in it, the layers a gap apart, wider where labels
    // need it.
    let room = label_room(graph, frame, layered, options.label_gap);
    let mut bands = Vec::with_capacity(layered.layers.len());
    let mut cursor = 0;
    for (l, layer) in layered.layers.iter().enumerate() {
        let longest = layer
            .iter()
            .filter(|&&item| layered.is_node(item))
            .map(|&item| sizes[item].0)
            .max();
        // fallback: a layer that only edges cross has no length
        let longest = longest.unwrap_or(0);
        bands.push((cursor, cursor + longest));
        cursor += longest + options.layer_gap.max(room[l]);
    }
    let along: Vec<i64> = (0..nodes)
        .map(|node| {
            let (start, end) = bands[layered.layer[node]];
            start + (end - start - sizes[node].0).div_euclid(2)
        })
        .collect();

    let faces: Vec<[Face; 2]> = graph
        .edges
        .iter()
        .zip(&layered.chains)
        .map(|(edge, chain)| faces(frame, edge, chain.as_ref()))
        .collect();
    let scene = Scene {
        graph,
        frame,
        options,
        layered,
        at,
        sizes,
        bands,
        along,
        faces,
    };
    let loops = loops(nodes, ends);
    let attach = scene.attach(&loops);

    let mut drawn = Drawn {
        nodes: (0..nodes)
            .map(|node| P {
                m: scene.along[node],
                c: at[node],
            })
            .collect(),
        routes: vec![Vec::new(); graph.edges.len()],
        labels: vec![Vec::new(); graph.edges.len()],
    };
    for (edge, chain) in layered.chains.iter().enumerate() {
        if let Some(chain) = chain {
            let points = scene.chain_route(edge, chain, &attach);
            drawn.labels[edge] = scene.chain_labels(edge, chain, &points);
            let mut points = simplified(points);
            if chain.flipped {
                points.reverse();
            }
            drawn.routes[edge] = points;
        }
    }
    for (node, loops) in loops.iter().enumerate() {
        for (rank, &edge) in loops.iter().enumerate() {
            // The first loop goes furthest out, the others inside it.
            let reach = (loops.len() - rank) as i64 * options.edge_gap;
            let points = scene.loop_route(edge, node, reach, &attach);
            drawn.labels[edge] = scene.loop_labels(edge, &points);
            drawn.routes[edge] = simplified(points);
        }
    }
    drawn
}

impl Scene<'_> {
    /// A label as (along, across).
    fn label_sizes(&self, edge: usize, label: usize) -> (i64, i64) {
        let label = &self.graph.edges[edge].labels[label];
        self.frame.sizes(Size {
            width: label.width,
            height: label.height,
        })
    }

    /// The labels of an edge between two nodes, each centred on the route
    /// in the gap between two layers that its anchor names: those of the
    /// lowest end from the start of the first gap, those of the highest
    /// end up to the end of the last, those of the middle centred in what
    /// the others leave of the middle gap. Those of one anchor follow one
    /// another from the source to the target in the order of the graph. `points` is the route
    /// before it is simplified, from the lowest layer.
    fn chain_labels(&self, edge: usize, chain: &Chain, points: &[P]) -> Vec<(P, i64)> {
        let labels = &self.graph.edges[edge].labels;
        let gap = self.options.label_gap;
        let parts: Vec<(Part, usize)> = labels.iter().map(|l| part(l.at, chain)).collect();
        let mut placed = vec![(P { m: 0, c: 0 }, 0); labels.len()];
        for index in 0..chain.items.len() - 1 {
            let layer = self.layered.layer[chain.items[index]];
            let (start, end) = (self.bands[layer].1, self.bands[layer + 1].0);
            // The labels of a part, in the order they are met along the
            // layers: that of the graph from the source to the target.
            let here = |wanted: Part| {
                let mut found: Vec<usize> = (0..labels.len())
                    .filter(|&label| parts[label] == (wanted, index))
                    .collect();
                if chain.flipped {
                    found.reverse();
                }
                found
            };
            // Along the gap: from its start, back from its end, and the
            // middle ones centred in between.
            let mut free = (start + gap, end - gap);
            for label in here(Part::Lowest) {
                let (along, _) = self.label_sizes(edge, label);
                placed[label] = (P { m: free.0, c: 0 }, along);
                free.0 += along + gap;
            }
            for label in here(Part::Highest).into_iter().rev() {
                let (along, _) = self.label_sizes(edge, label);
                free.1 -= along;
                placed[label] = (P { m: free.1, c: 0 }, along);
                free.1 -= gap;
            }
            let middle: i64 = here(Part::Middle)
                .into_iter()
                .map(|label| self.label_sizes(edge, label).0 + gap)
                .sum();
            let mut cursor = free.0 + (free.1 - free.0 - (middle - gap)).div_euclid(2);
            for label in here(Part::Middle) {
                let (along, _) = self.label_sizes(edge, label);
                placed[label] = (P { m: cursor, c: 0 }, along);
                cursor += along + gap;
            }
            // Across: centred on the route where the middle of the label
            // meets it.
            let before = points.iter().rev().find(|p| p.m <= start);
            let after = points.iter().find(|p| p.m >= end);
            for label in 0..labels.len() {
                if parts[label].1 != index {
                    continue;
                }
                let (along, across) = self.label_sizes(edge, label);
                let middle = placed[label].0.m + along.div_euclid(2);
                let on_route = match (before, after) {
                    (Some(a), Some(b)) if b.m > a.m => {
                        let rise = i128::from(b.c - a.c) * i128::from(middle - a.m);
                        a.c + narrow(rise.div_euclid(i128::from(b.m - a.m)))
                    }
                    (Some(a), _) => a.c,
                    (None, Some(b)) => b.c,
                    (None, None) => 0,
                };
                placed[label].0.c = on_route - across.div_euclid(2);
            }
        }
        placed
    }

    /// The labels of a loop, each centred on a point of its route: where
    /// it has left its node, the middle of its middle segment, where it
    /// comes back.
    fn loop_labels(&self, edge: usize, points: &[P]) -> Vec<(P, i64)> {
        let labels = &self.graph.edges[edge].labels;
        let middle = {
            let index = (points.len() - 1) / 2;
            let (a, b) = (points[index], points[(index + 1).min(points.len() - 1)]);
            P {
                m: (a.m + b.m).div_euclid(2),
                c: (a.c + b.c).div_euclid(2),
            }
        };
        (0..labels.len())
            .map(|label| {
                let on = match labels[label].at {
                    Anchor::Source => points[1],
                    Anchor::Center => middle,
                    Anchor::Target => points[points.len() - 2],
                };
                let (along, across) = self.label_sizes(edge, label);
                let start = P {
                    m: on.m - along.div_euclid(2),
                    c: on.c - across.div_euclid(2),
                };
                (start, along)
            })
            .collect()
    }
}

/// A coordinate computed in a wider type, back in its own.
fn narrow(value: i128) -> i64 {
    // fallback: a point between two points of the route is a coordinate like theirs
    i64::try_from(value).unwrap_or(0)
}

/// A route without the points that add nothing: one equal to the point
/// before it, one on the straight line between its neighbours.
fn simplified(points: Vec<P>) -> Vec<P> {
    let mut out: Vec<P> = Vec::with_capacity(points.len());
    for p in points {
        if out.last() == Some(&p) {
            continue;
        }
        while out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let (u, v) = ((b.m - a.m, b.c - a.c), (p.m - b.m, p.c - b.c));
            let straight = i128::from(u.0) * i128::from(v.1) == i128::from(u.1) * i128::from(v.0);
            let onward = i128::from(u.0) * i128::from(v.0) + i128::from(u.1) * i128::from(v.1) > 0;
            if straight && onward {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(m: i64, c: i64) -> P {
        P { m, c }
    }

    #[test]
    fn a_route_keeps_only_its_bends() {
        // A doubled point, a point on the way, a bend, a way back.
        let route = vec![p(0, 0), p(0, 0), p(5, 0), p(10, 0), p(10, 7), p(10, 3)];
        assert_eq!(simplified(route), [p(0, 0), p(10, 0), p(10, 7), p(10, 3)]);
        assert_eq!(simplified(vec![p(1, 1), p(1, 1)]), [p(1, 1)]);
        // Slanted and straight: 2 for 1, twice.
        assert_eq!(
            simplified(vec![p(0, 0), p(2, 1), p(4, 2), p(6, 3)]),
            [p(0, 0), p(6, 3)]
        );
    }

    #[test]
    fn each_direction_maps_the_frame_to_the_drawing() {
        let size = Size {
            width: 30,
            height: 10,
        };
        let right = Frame::new(None);
        assert_eq!(right.sizes(size), (30, 10));
        assert_eq!(right.point(p(3, 4)), Point { x: 3, y: 4 });
        assert_eq!(right.corner(p(3, 4), 30), Point { x: 3, y: 4 });
        assert_eq!(right.face(Side::East), Face::Far);
        assert_eq!(right.face(Side::North), Face::Before);

        let left = Frame::new(Some(Direction::Left));
        assert_eq!(left.sizes(size), (30, 10));
        assert_eq!(left.point(p(3, 4)), Point { x: -3, y: 4 });
        // The box runs from 3 to 33 along: its left side is at -33.
        assert_eq!(left.corner(p(3, 4), 30), Point { x: -33, y: 4 });
        assert_eq!(left.face(Side::East), Face::Near);
        assert_eq!(left.face(Side::South), Face::After);

        let down = Frame::new(Some(Direction::Down));
        assert_eq!(down.sizes(size), (10, 30));
        assert_eq!(down.point(p(3, 4)), Point { x: 4, y: 3 });
        assert_eq!(down.face(Side::South), Face::Far);
        assert_eq!(down.face(Side::West), Face::Before);

        let up = Frame::new(Some(Direction::Up));
        assert_eq!(up.point(p(3, 4)), Point { x: 4, y: -3 });
        assert_eq!(up.corner(p(3, 4), 10), Point { x: 4, y: -13 });
        assert_eq!(up.face(Side::North), Face::Far);
        assert_eq!(up.face(Side::East), Face::After);
    }
}
