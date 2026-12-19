// ForegramPM — tests of the layout engine: what it lays out, what it refuses.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop short: the product rules do not apply here.
#![allow(clippy::unwrap_used, clippy::panic)]

use foregram_graph::{
    Anchor, COORD_MAX, Catalog, Direction, Edge, Graph, Label, Layout, Metrics, Node, Point, Pos,
    Segment, Side, Size,
};
use foregram_layout::{ENGINE_NAME, ENGINE_VERSION, Options, layout};

const FEATURES: &[u8] = include_bytes!("data/features.graph.json");
const FEATURES_LAYOUT: &str = include_str!("data/features.layout.json");
const FORK: &[u8] = include_bytes!("data/fork.graph.json");
const FORK_LAYOUT: &str = include_str!("data/fork.layout.json");

/// The conceptual data models lowered by `foregram-merise`, its golden
/// graphs: what the engine is first delivered for.
const LOWERED: [(&str, &[u8]); 5] = [
    (
        "association",
        include_bytes!("../../foregram-merise/tests/lowered/association.json"),
    ),
    (
        "commande",
        include_bytes!("../../foregram-merise/tests/lowered/commande.json"),
    ),
    (
        "employe",
        include_bytes!("../../foregram-merise/tests/lowered/employe.json"),
    ),
    (
        "gestpret",
        include_bytes!("../../foregram-merise/tests/lowered/gestpret.json"),
    ),
    (
        "interpreteur_wl",
        include_bytes!("../../foregram-merise/tests/lowered/interpreteur_wl.json"),
    ),
];

const DIRECTIONS: [Direction; 4] = [
    Direction::Right,
    Direction::Down,
    Direction::Left,
    Direction::Up,
];

fn parsed(bytes: &[u8]) -> Graph {
    Graph::parse(bytes).unwrap()
}

fn node(id: &str, width: i64, height: i64) -> Node {
    Node {
        id: id.to_string(),
        size: Some(Size { width, height }),
        layer: None,
        order: None,
        padding: None,
        ports_ordered: false,
        ports: Vec::new(),
        children: Vec::new(),
        pos: Pos::NONE,
    }
}

fn edge(id: &str, source: &str, target: &str) -> Edge {
    Edge {
        id: id.to_string(),
        source: source.to_string(),
        target: target.to_string(),
        source_port: None,
        target_port: None,
        source_side: None,
        target_side: None,
        labels: Vec::new(),
        pos: Pos::NONE,
    }
}

fn graph(nodes: Vec<Node>, edges: Vec<Edge>) -> Graph {
    Graph {
        name: "g".to_string(),
        direction: None,
        nodes,
        edges,
        pos: Pos::NONE,
    }
}

/// Lays a graph out and holds the engine to its word: the layout is valid
/// on its own, passes `check` against its graph, reads back from its
/// canonical form, starts at the origin, and no two nodes overlap.
fn placed_with(graph: &Graph, options: &Options) -> (Layout, Metrics) {
    let layout = match layout(graph, options) {
        Ok(layout) => layout,
        Err(refusals) => panic!("{}: refused: {refusals:?}", graph.name),
    };
    assert_eq!(layout.validate(), [], "{}", graph.name);
    assert_eq!(layout.check(graph), [], "{}", graph.name);
    let json = layout.to_json();
    let read = Layout::parse(json.as_bytes()).unwrap();
    assert_eq!(read.to_json(), json, "{}", graph.name);
    let metrics = Metrics::measure(graph, &layout).unwrap();
    assert_eq!(metrics.node_overlaps, 0, "{}", graph.name);
    if let Some(extent) = foregram_graph::extent(graph, &layout) {
        assert_eq!((extent.x, extent.y), (0, 0), "{}", graph.name);
        assert_eq!(
            (extent.width, extent.height),
            (metrics.width, metrics.height)
        );
    }
    (layout, metrics)
}

fn placed(graph: &Graph) -> (Layout, Metrics) {
    placed_with(graph, &Options::default())
}

fn corner(layout: &Layout, id: &str) -> Point {
    let node = layout.nodes.iter().find(|n| n.id == id).unwrap();
    Point {
        x: node.x,
        y: node.y,
    }
}

fn route(layout: &Layout, id: &str) -> Vec<Point> {
    let edge = layout.edges.iter().find(|e| e.id == id).unwrap();
    edge.route.iter().map(Segment::end).collect()
}

#[test]
fn the_lowered_models_are_laid_out() {
    for (name, bytes) in LOWERED {
        let graph = parsed(bytes);
        let (layout, metrics) = placed(&graph);
        assert_eq!(layout.graph, name);
        assert_eq!(layout.nodes.len(), graph.nodes.len());
        assert_eq!(layout.edges.len(), graph.edges.len());
        // No edge runs through a node that is not one of its ends.
        assert_eq!(metrics.edge_node_overlaps, 0, "{name}");
        // Entities on one side, associations on the other: every edge goes
        // from the first layer to the second.
        for edge in &layout.edges {
            let points: Vec<Point> = edge.route.iter().map(Segment::end).collect();
            assert!(
                points[0].x < points[points.len() - 1].x,
                "{name} {}",
                edge.id
            );
        }
    }
}

#[test]
fn the_layout_names_its_graph_its_engine_and_its_options() {
    let graph = parsed(FORK);
    let (layout, _) = placed(&graph);
    assert_eq!(layout.graph, "fork");
    assert_eq!(layout.engine.name, ENGINE_NAME);
    assert_eq!(layout.engine.version, ENGINE_VERSION);
    assert_eq!(
        layout.engine.options.as_deref(),
        Some("node_gap=4000 layer_gap=8000 edge_gap=2000 label_gap=500")
    );
    assert_eq!((ENGINE_NAME, ENGINE_VERSION), ("foregram", "1"));
}

#[test]
fn the_golden_layouts_are_reproduced_to_the_byte() {
    for (bytes, expected) in [(FORK, FORK_LAYOUT), (FEATURES, FEATURES_LAYOUT)] {
        let graph = parsed(bytes);
        let (layout, _) = placed(&graph);
        assert_eq!(layout.to_json(), expected, "{}", graph.name);
        // The same graph, the same bytes: nothing but the graph decides.
        let (again, _) = placed(&graph);
        assert_eq!(again.to_json(), expected);
    }
}

#[test]
fn a_fork_is_worked_out_by_hand() {
    // `a` (60 × 40) leads to `b` and `c` (40 × 20 each).
    let graph = parsed(FORK);
    let (layout, metrics) = placed(&graph);
    // Second layer: 20 + 40 of gap + 20 = 80 across; `a`, 40 across, is
    // centred on it. Along: 60, then the gap of 80 between layers.
    assert_eq!(corner(&layout, "a"), Point { x: 0, y: 2000 });
    assert_eq!(corner(&layout, "b"), Point { x: 14000, y: 0 });
    assert_eq!(corner(&layout, "c"), Point { x: 14000, y: 6000 });
    // Two edges leave `a` by its east side, at a third and two thirds of
    // it, in the order of `b` and `c`; each reaches the middle of the west
    // side of its target.
    let ab = [Point { x: 6000, y: 3333 }, Point { x: 14000, y: 1000 }];
    let ac = [Point { x: 6000, y: 4666 }, Point { x: 14000, y: 7000 }];
    assert_eq!(route(&layout, "ab"), ab);
    assert_eq!(route(&layout, "ac"), ac);
    // The label, 20 × 10, starts a label gap after `a` and is centred on
    // the route where its middle is: x 7500, y 3333 − 2333 × 1500 / 8000.
    assert_eq!(layout.edges[0].labels, [Point { x: 6500, y: 2395 }]);
    assert!(layout.edges[1].labels.is_empty());
    assert_eq!(metrics.crossings, 0);
    assert_eq!(metrics.bends, 0);
    assert_eq!((metrics.width, metrics.height), (18000, 8000));
}

#[test]
fn every_feature_is_laid_out_in_every_direction() {
    for direction in DIRECTIONS {
        let mut graph = parsed(FEATURES);
        graph.direction = Some(direction);
        let (layout, metrics) = placed(&graph);
        assert_eq!(metrics.edge_node_overlaps, 0, "{direction:?}");
        // The layers follow the direction: `start`, `check`, `work`, `done`.
        let along = |id: &str| {
            let p = corner(&layout, id);
            match direction {
                Direction::Right => p.x,
                Direction::Left => -p.x,
                Direction::Down => p.y,
                Direction::Up => -p.y,
            }
        };
        assert!(along("start") < along("check"), "{direction:?}");
        assert!(along("check") < along("work"), "{direction:?}");
        assert!(along("work") < along("done"), "{direction:?}");
        // `retry` closes a cycle: it stands after `work`, and its edge
        // back to `check` is drawn from `retry` to `check` all the same.
        assert!(along("work") < along("retry"), "{direction:?}");
        let back = route(&layout, "e6");
        let rects = layout.absolute_rects(&graph);
        assert!(rects["retry"].border_has(back[0]), "{direction:?}");
        assert!(
            rects["check"].border_has(back[back.len() - 1]),
            "{direction:?}"
        );
        // The sides the graph imposes are those of the drawing, whatever
        // the direction.
        let imposed = route(&layout, "e8");
        assert!(rects["check"].side_has(Side::South, imposed[0]));
        assert!(rects["done"].side_has(Side::South, imposed[imposed.len() - 1]));
        // Every label is placed.
        for (edge, placed) in graph.edges.iter().zip(&layout.edges) {
            assert_eq!(edge.labels.len(), placed.labels.len());
        }
    }
}

/// The graph mirrored along the direction: what `left` is to `right`.
fn transposed(graph: &Graph) -> Graph {
    let mut out = graph.clone();
    for node in &mut out.nodes {
        if let Some(size) = &mut node.size {
            std::mem::swap(&mut size.width, &mut size.height);
        }
    }
    for edge in &mut out.edges {
        for label in &mut edge.labels {
            std::mem::swap(&mut label.width, &mut label.height);
        }
    }
    out
}

#[test]
fn the_directions_are_the_same_layout_turned() {
    // Without an imposed side, the direction only turns the drawing.
    let mut base = parsed(FEATURES);
    for edge in &mut base.edges {
        edge.source_side = None;
        edge.target_side = None;
    }
    let at = |direction| {
        let mut graph = base.clone();
        graph.direction = Some(direction);
        graph
    };
    let (right, metrics) = placed(&at(Direction::Right));
    let (left, _) = placed(&at(Direction::Left));
    let (width, height) = (metrics.width, metrics.height);

    // `left` is `right` seen in a mirror: x becomes width − x.
    let mirror = |p: Point| Point {
        x: width - p.x,
        y: p.y,
    };
    for (node, (a, b)) in base.nodes.iter().zip(right.nodes.iter().zip(&left.nodes)) {
        let node_width = node.size.unwrap().width;
        assert_eq!(b.x, width - a.x - node_width, "{}", node.id);
        assert_eq!(b.y, a.y, "{}", node.id);
    }
    for (edge, (a, b)) in base.edges.iter().zip(right.edges.iter().zip(&left.edges)) {
        let a: Vec<Point> = a.route.iter().map(|s| mirror(s.end())).collect();
        let b: Vec<Point> = b.route.iter().map(Segment::end).collect();
        assert_eq!(a, b, "{}", edge.id);
    }
    for (edge, (a, b)) in base.edges.iter().zip(right.edges.iter().zip(&left.edges)) {
        for (label, (a, b)) in edge.labels.iter().zip(a.labels.iter().zip(&b.labels)) {
            assert_eq!(b.x, width - a.x - label.width, "{}", edge.id);
            assert_eq!(b.y, a.y, "{}", edge.id);
        }
    }

    // `down` is `right` with x and y exchanged, sizes included.
    let mut turned = transposed(&base);
    turned.direction = Some(Direction::Down);
    let (down, turned_metrics) = placed(&turned);
    assert_eq!(
        (turned_metrics.width, turned_metrics.height),
        (height, width)
    );
    let turn = |p: Point| Point { x: p.y, y: p.x };
    for (a, b) in right.nodes.iter().zip(&down.nodes) {
        assert_eq!((b.x, b.y), (a.y, a.x), "{}", a.id);
    }
    for (a, b) in right.edges.iter().zip(&down.edges) {
        let a: Vec<Point> = a.route.iter().map(|s| turn(s.end())).collect();
        let b: Vec<Point> = b.route.iter().map(Segment::end).collect();
        assert_eq!(a, b);
    }
    for (a, b) in right.edges.iter().zip(&down.edges) {
        let a: Vec<Point> = a.labels.iter().map(|&p| turn(p)).collect();
        assert_eq!(a, b.labels);
    }

    // And `up` is `down` in a mirror.
    let mut graph = turned.clone();
    graph.direction = Some(Direction::Up);
    let (up, _) = placed(&graph);
    for (node, (a, b)) in turned.nodes.iter().zip(down.nodes.iter().zip(&up.nodes)) {
        let node_height = node.size.unwrap().height;
        assert_eq!((b.x, b.y), (a.x, width - a.y - node_height), "{}", node.id);
    }
}

#[test]
fn a_graph_without_a_direction_goes_right() {
    let graph = parsed(FEATURES);
    let mut right = graph.clone();
    right.direction = Some(Direction::Right);
    assert_eq!(placed(&graph).0.to_json(), placed(&right).0.to_json());
}

#[test]
fn edges_attach_in_the_order_of_their_other_end() {
    // A hub with five targets, declared in an order that is not theirs
    // across the layer: the edges leave the hub without crossing.
    let ids = ["t3", "t0", "t4", "t1", "t2"];
    let mut nodes = vec![node("hub", 4000, 12000)];
    nodes.extend(ids.iter().map(|id| node(id, 4000, 2000)));
    let edges = ids
        .iter()
        .map(|id| edge(&format!("to-{id}"), "hub", id))
        .collect();
    let graph = graph(nodes, edges);
    let (layout, metrics) = placed(&graph);
    assert_eq!(metrics.crossings, 0);
    let mut ends: Vec<(i64, i64)> = layout
        .edges
        .iter()
        .map(|edge| {
            let points: Vec<Point> = edge.route.iter().map(Segment::end).collect();
            (points[0].y, points[points.len() - 1].y)
        })
        .collect();
    ends.sort_unstable();
    // Five edges on a side of 120: every 20, and never two at one point.
    let starts: Vec<i64> = ends.iter().map(|end| end.0 - ends[0].0).collect();
    assert_eq!(starts, [0, 2000, 4000, 6000, 8000]);
    assert!(
        ends.windows(2).all(|pair| pair[0].1 < pair[1].1),
        "{ends:?}"
    );

    // The same the other way round: five sources, one target.
    let mut nodes: Vec<Node> = ids.iter().map(|id| node(id, 4000, 2000)).collect();
    nodes.push(node("hub", 4000, 12000));
    let edges = ids
        .iter()
        .map(|id| edge(&format!("from-{id}"), id, "hub"))
        .collect();
    let (_, metrics) = placed(&self::graph(nodes, edges));
    assert_eq!(metrics.crossings, 0);
}

#[test]
fn the_sweeps_undo_the_crossings_of_the_declaration() {
    // Two rows of four, joined crosswise in the order declared.
    let mut nodes = Vec::new();
    for i in 0..4 {
        nodes.push(node(&format!("a{i}"), 3000, 3000));
        nodes.push(node(&format!("b{i}"), 3000, 3000));
    }
    let edges = (0..4)
        .map(|i| edge(&format!("e{i}"), &format!("a{i}"), &format!("b{}", 3 - i)))
        .collect();
    let (_, metrics) = placed(&graph(nodes, edges));
    assert_eq!(metrics.crossings, 0);
    // Four straight edges, each node facing its neighbour.
    assert_eq!(metrics.bends, 0);
    assert_eq!(metrics.edge_length, 4 * 8000);
}

#[test]
fn a_long_edge_crosses_the_layers_between_its_ends() {
    // a → b → c → d and a → d: the long edge passes beside `b` and `c`.
    let nodes = ["a", "b", "c", "d"]
        .iter()
        .map(|id| node(id, 4000, 3000))
        .collect();
    let edges = vec![
        edge("ab", "a", "b"),
        edge("bc", "b", "c"),
        edge("cd", "c", "d"),
        edge("ad", "a", "d"),
    ];
    let graph = graph(nodes, edges);
    let (layout, metrics) = placed(&graph);
    assert_eq!(metrics.crossings, 0);
    assert_eq!(metrics.edge_node_overlaps, 0);
    let long = route(&layout, "ad");
    // It keeps clear of `b` and `c` by the gap between edges at least.
    let rects = layout.absolute_rects(&graph);
    for id in ["b", "c"] {
        let rect = rects[id];
        for pair in long.windows(2) {
            let inside = |p: Point| p.x >= rect.x && p.x <= rect.x + rect.width;
            for p in pair.iter().filter(|p| inside(**p)) {
                let clear = p.y >= rect.y + rect.height + 2000 || p.y <= rect.y - 2000;
                assert!(clear, "{id}: {p:?} too close to {rect:?}");
            }
        }
    }
    // Within a layer it runs straight along the direction.
    let level: Vec<&[Point]> = long
        .windows(2)
        .filter(|pair| pair[0].y == pair[1].y)
        .collect();
    assert!(!level.is_empty(), "{long:?}");
}

#[test]
fn a_loop_goes_out_of_its_node_and_comes_back() {
    let mut first = edge("first", "a", "a");
    first.labels.push(Label {
        width: 3000,
        height: 1000,
        at: Anchor::Center,
    });
    let second = edge("second", "a", "a");
    let nodes = vec![node("a", 6000, 4000), node("b", 6000, 4000)];
    let graph = graph(nodes, vec![first, second, edge("ab", "a", "b")]);
    let (layout, metrics) = placed(&graph);
    assert_eq!(metrics.crossings, 0);
    assert_eq!(metrics.edge_node_overlaps, 0);
    let rect = layout.absolute_rects(&graph)["a"];
    let bottom = rect.y + rect.height;
    // Both leave and come back by the south side, the second inside the
    // first: out by 40 and by 20, the gap between edges for each.
    let (outer, inner) = (route(&layout, "first"), route(&layout, "second"));
    for (points, reach) in [(&outer, 4000), (&inner, 2000)] {
        assert_eq!(points.len(), 4, "{points:?}");
        assert_eq!((points[0].y, points[3].y), (bottom, bottom));
        assert_eq!((points[1].y, points[2].y), (bottom + reach, bottom + reach));
        assert_eq!((points[0].x, points[2].x), (points[1].x, points[3].x));
    }
    assert!(outer[0].x < inner[0].x && inner[3].x < outer[3].x);
    // The label is centred on the middle of the loop.
    let label = layout.edges[0].labels[0];
    assert_eq!(2 * label.x + 3000, outer[1].x + outer[2].x);
    assert_eq!(label.y + 500, bottom + 4000);

    // A node below keeps clear of the loops and of their label.
    let mut stacked = graph.clone();
    stacked.nodes.push(node("c", 6000, 4000));
    stacked.edges.push(edge("cb", "c", "b"));
    let (layout, metrics) = placed(&stacked);
    assert_eq!(metrics.edge_node_overlaps, 0);
    assert_eq!(metrics.label_overlaps, 0);
    let rects = layout.absolute_rects(&stacked);
    assert!(rects["c"].y >= rects["a"].y + 4000 + 4000 + 1000 + 4000);
}

#[test]
fn an_imposed_side_is_honoured_on_a_loop_too() {
    for (from, to) in [
        (Side::North, Side::North),
        (Side::North, Side::South),
        (Side::East, Side::West),
        (Side::West, Side::North),
        (Side::South, Side::East),
    ] {
        let mut looped = edge("loop", "a", "a");
        looped.source_side = Some(from);
        looped.target_side = Some(to);
        let nodes = vec![node("a", 6000, 4000), node("b", 6000, 4000)];
        let graph = graph(nodes, vec![looped, edge("ab", "a", "b")]);
        let (layout, metrics) = placed(&graph);
        let points = route(&layout, "loop");
        let rect = layout.absolute_rects(&graph)["a"];
        assert!(rect.side_has(from, points[0]), "{from:?} {to:?}");
        assert!(
            rect.side_has(to, points[points.len() - 1]),
            "{from:?} {to:?}"
        );
        // It goes round its node, never through it.
        for p in &points[1..points.len() - 1] {
            let outside = p.x < rect.x
                || p.x > rect.x + rect.width
                || p.y < rect.y
                || p.y > rect.y + rect.height;
            assert!(outside, "{from:?} {to:?}: {points:?}");
        }
        assert_eq!(metrics.edge_node_overlaps, 0, "{from:?} {to:?}");
    }
}

#[test]
fn the_labels_of_an_edge_follow_one_another() {
    let label = |at| Label {
        width: 2000,
        height: 1000,
        at,
    };
    let mut ab = edge("ab", "a", "b");
    ab.labels = vec![
        label(Anchor::Target),
        label(Anchor::Source),
        label(Anchor::Center),
        label(Anchor::Source),
        label(Anchor::Center),
        label(Anchor::Target),
    ];
    let nodes = vec![node("a", 4000, 4000), node("b", 4000, 4000)];
    let graph = graph(nodes, vec![ab]);
    let (layout, metrics) = placed(&graph);
    assert_eq!(metrics.label_overlaps, 0);
    // Six labels of 20 and seven gaps of 5 need 155: more than the gap of
    // 80 between layers, which widens for them.
    assert_eq!(corner(&layout, "b").x, 4000 + 6 * 2000 + 7 * 500);
    let x: Vec<i64> = layout.edges[0].labels.iter().map(|p| p.x).collect();
    // Source labels from the source, target labels up to the target, the
    // centre ones between them, each kind in the order of the graph.
    assert_eq!(x, [14500, 4500, 9500, 7000, 12000, 17000]);
    assert!(layout.edges[0].labels.iter().all(|p| p.y == 1500));

    // Against the direction, the source is on the other side: the edge
    // closes a cycle, and is laid from `b` back to `a`.
    let mut back = graph.clone();
    back.edges[0].source = "b".to_string();
    back.edges[0].target = "a".to_string();
    back.edges.insert(0, edge("first", "a", "b"));
    let (layout, _) = placed(&back);
    let x: Vec<i64> = layout.edges[1].labels.iter().map(|p| p.x).collect();
    assert_eq!(x, [7000, 17000, 12000, 14500, 9500, 4500]);
}

#[test]
fn the_imposed_layers_and_orders_are_measured_not_honoured() {
    let mut nodes = vec![node("a", 4000, 3000), node("b", 4000, 3000)];
    nodes[0].layer = Some(1);
    nodes[1].layer = Some(0);
    let graph = graph(nodes, vec![edge("ab", "a", "b")]);
    let (_, metrics) = placed(&graph);
    assert_eq!(metrics.layer_violations, 1);
}

#[test]
fn the_gaps_are_those_of_the_options() {
    assert_eq!(
        Options::default(),
        Options {
            node_gap: 4000,
            layer_gap: 8000,
            edge_gap: 2000,
            label_gap: 500,
        }
    );
    let graph = parsed(FORK);
    let options = Options {
        node_gap: 1000,
        layer_gap: 3000,
        ..Options::default()
    };
    let (layout, metrics) = placed_with(&graph, &options);
    assert_eq!((metrics.width, metrics.height), (6000 + 3000 + 4000, 5000));
    assert_eq!(
        layout.engine.options.as_deref(),
        Some("node_gap=1000 layer_gap=3000 edge_gap=2000 label_gap=500")
    );
    // A gap below zero is read as zero, one past the format as its end.
    let odd = Options {
        node_gap: -5,
        layer_gap: i64::MIN,
        edge_gap: i64::MAX,
        label_gap: 0,
    };
    assert_eq!(
        odd.describe(),
        format!("node_gap=0 layer_gap=0 edge_gap={COORD_MAX} label_gap=0")
    );
    let (layout, metrics) = placed_with(&graph, &odd);
    assert_eq!(layout.engine.options, Some(odd.describe()));
    // `b` and `c` touch, the label alone keeps the layers apart.
    assert_eq!((metrics.width, metrics.height), (6000 + 2000 + 4000, 4000));
}

#[test]
fn an_empty_graph_and_a_node_alone_are_laid_out() {
    let (layout, _) = placed(&graph(Vec::new(), Vec::new()));
    assert!(layout.nodes.is_empty() && layout.edges.is_empty());
    let (layout, metrics) = placed(&graph(vec![node("a", 4000, 3000)], Vec::new()));
    assert_eq!(corner(&layout, "a"), Point { x: 0, y: 0 });
    assert_eq!((metrics.width, metrics.height), (4000, 3000));
}

#[test]
fn a_container_and_a_port_are_refused_with_their_node() {
    let bytes = include_bytes!("../../foregram-graph/tests/data/components.graph.json");
    let graph = parsed(bytes);
    let refusals = layout(&graph, &Options::default()).unwrap_err();
    let lines: Vec<String> = refusals.iter().map(ToString::to_string).collect();
    let containers = refusals.iter().filter(|r| r.code == "ENG001").count();
    let ports = refusals.iter().filter(|r| r.code == "ENG002").count();
    assert_eq!(containers + ports, refusals.len(), "{lines:?}");
    assert!(containers > 0 && ports > 0, "{lines:?}");
    // One refusal per top-level node, at its line, in file order.
    assert!(refusals.iter().all(|r| !r.pos.is_none()), "{lines:?}");
    assert!(
        refusals
            .windows(2)
            .all(|pair| pair[0].pos.line < pair[1].pos.line),
        "{lines:?}"
    );
    let top: Vec<&Node> = graph
        .nodes
        .iter()
        .filter(|n| n.is_container() || !n.ports.is_empty())
        .collect();
    assert_eq!(refusals.len(), top.len());

    let mut holder = node("box", 1, 1);
    holder.size = None;
    holder.children.push(node("inside", 4000, 3000));
    let refusals = layout(&self::graph(vec![holder], Vec::new()), &Options::default()).unwrap_err();
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].code, "ENG001");
    assert_eq!(
        refusals[0].render(Catalog::english()),
        "error[ENG001]: node \"box\" contains other nodes, which this engine does not lay out yet"
    );
    assert_eq!(
        refusals[0].render(Catalog::french()),
        "erreur[ENG001]\u{a0}: le nœud «\u{a0}box\u{a0}» contient d'autres nœuds, que ce moteur ne place pas encore"
    );

    let mut ported = node("chip", 4000, 3000);
    ported.ports.push(foregram_graph::Port {
        id: "pin".to_string(),
        side: None,
        position: None,
        size: None,
        pos: Pos::NONE,
    });
    let refusals = layout(&self::graph(vec![ported], Vec::new()), &Options::default()).unwrap_err();
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].code, "ENG002");
    assert_eq!(
        refusals[0].render(Catalog::english()),
        "error[ENG002]: node \"chip\" has ports, which this engine does not lay out yet"
    );
    assert_eq!(
        refusals[0].render(Catalog::french()),
        "erreur[ENG002]\u{a0}: le nœud «\u{a0}chip\u{a0}» a des ports, que ce moteur ne place pas encore"
    );
}

#[test]
fn a_graph_that_is_not_valid_is_refused_by_the_format() {
    // An edge to a node that does not exist: the refusal of the exchange
    // format, and no refusal of the engine on top.
    let graph = graph(vec![node("a", 4000, 3000)], vec![edge("e", "a", "nowhere")]);
    let refusals = layout(&graph, &Options::default()).unwrap_err();
    let codes: Vec<&str> = refusals.iter().map(|r| r.code).collect();
    assert_eq!(codes, ["GPH003"]);
    assert_eq!(graph.validate().len(), 1);
}

#[test]
fn a_drawing_past_the_coordinates_of_the_format_is_refused() {
    // Two nodes as large as the format allows, side by side.
    let nodes = vec![node("a", COORD_MAX, 1000), node("b", COORD_MAX, 1000)];
    let mut graph = graph(nodes, vec![edge("ab", "a", "b")]);
    graph.name = "wide".to_string();
    let refusals = layout(&graph, &Options::default()).unwrap_err();
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].code, "ENG003");
    assert!(refusals[0].pos.is_none());
    assert_eq!(
        refusals[0].render(Catalog::english()),
        "error[ENG003]: the layout of graph \"wide\" goes beyond coordinate 1000000000, the last of the format"
    );
    assert_eq!(
        refusals[0].render(Catalog::french()),
        "erreur[ENG003]\u{a0}: le placement du graphe «\u{a0}wide\u{a0}» dépasse la coordonnée 1000000000, la dernière du format"
    );
    // One alone fits exactly.
    graph.nodes.pop();
    graph.edges.clear();
    let (_, metrics) = placed(&graph);
    assert_eq!(metrics.width, COORD_MAX);
    // And the least thing past the last coordinate is too much: a loop
    // that goes 20 pixels out of a node as high as the format.
    let tall = vec![node("a", 1000, COORD_MAX)];
    let mut graph = self::graph(tall, vec![edge("loop", "a", "a")]);
    let refusals = layout(&graph, &Options::default()).unwrap_err();
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].code, "ENG003");
    graph.edges.clear();
    let (_, metrics) = placed(&graph);
    assert_eq!(metrics.height, COORD_MAX);
}

/// A small generator, the same on every machine.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

#[test]
fn random_graphs_are_laid_out_and_pass_check() {
    const SIDES: [Side; 4] = [Side::North, Side::South, Side::East, Side::West];
    const ANCHORS: [Anchor; 3] = [Anchor::Source, Anchor::Center, Anchor::Target];
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for round in 0..400 {
        let count = 1 + random.below(12) as usize;
        let nodes: Vec<Node> = (0..count)
            .map(|i| {
                let width = 1 + random.below(9000) as i64;
                let height = 1 + random.below(6000) as i64;
                node(&format!("n{i}"), width, height)
            })
            .collect();
        let edges: Vec<Edge> = (0..random.below(20) as usize)
            .map(|i| {
                let source = random.below(count as u64);
                let target = random.below(count as u64);
                let mut edge = edge(
                    &format!("e{i}"),
                    &format!("n{source}"),
                    &format!("n{target}"),
                );
                if random.below(5) == 0 {
                    edge.source_side = Some(SIDES[random.below(4) as usize]);
                }
                if random.below(5) == 0 {
                    edge.target_side = Some(SIDES[random.below(4) as usize]);
                }
                for _ in 0..random.below(3) {
                    edge.labels.push(Label {
                        width: 1 + random.below(4000) as i64,
                        height: 1 + random.below(2000) as i64,
                        at: ANCHORS[random.below(3) as usize],
                    });
                }
                edge
            })
            .collect();
        let mut graph = graph(nodes, edges);
        graph.name = format!("random-{round}");
        graph.direction = match random.below(5) {
            4 => None,
            n => Some(DIRECTIONS[n as usize]),
        };
        let (layout, _) = placed(&graph);
        // Every route is a polyline of two points at least, every bend a
        // real one: no point twice, none on the line of its neighbours.
        for edge in &layout.edges {
            let points: Vec<Point> = edge.route.iter().map(Segment::end).collect();
            assert!(points.len() >= 2, "{}: {}", graph.name, edge.id);
            assert!(
                points.windows(2).all(|pair| pair[0] != pair[1]),
                "{}: {} {points:?}",
                graph.name,
                edge.id
            );
        }
    }
}

fn doc() -> String {
    let path = format!(
        "{}/../../docs/exchange-format.md",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn the_documentation_shows_the_example_and_the_options_as_they_are() {
    let doc = doc();
    let start = doc.find("\n## Layout engine\n").unwrap();
    let section = &doc[start..];
    let section = &section[..section.find("\n## Metrics\n").unwrap()];
    // The graph and its layout, to the byte.
    for text in [std::str::from_utf8(FORK).unwrap(), FORK_LAYOUT] {
        assert!(section.contains(&format!("```json\n{text}```\n")), "{text}");
    }
    // The table of the options: the defaults, and no other option.
    let options = Options::default();
    let rows: Vec<&str> = section
        .lines()
        .filter(|line| line.starts_with("| `") && line.contains("_gap` |"))
        .collect();
    let expected = [
        ("node_gap", options.node_gap),
        ("layer_gap", options.layer_gap),
        ("edge_gap", options.edge_gap),
        ("label_gap", options.label_gap),
    ];
    assert_eq!(rows.len(), expected.len(), "{rows:?}");
    for (row, (name, value)) in rows.iter().zip(expected) {
        assert!(
            row.starts_with(&format!("| `{name}` | {value} | ")),
            "{row}"
        );
    }
    // The names the options are described by are those of the table.
    let described: Vec<String> = expected
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    assert_eq!(options.describe(), described.join(" "));
    // The name and the version the layout carries.
    assert!(section.contains(&format!("records the name, `{ENGINE_NAME}`")));
    let engine =
        format!("\"engine\": {{\"name\": \"{ENGINE_NAME}\", \"version\": \"{ENGINE_VERSION}\"");
    assert!(section.contains(&engine));
    // The sweeps the documentation counts are those the engine makes.
    assert!(section.contains("eight\n   times at most"));
}
