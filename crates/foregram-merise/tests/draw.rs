// ForegramPM — tests of the drawing of a CDM: golden SVG and PNG, the shapes, the look.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop short: the product rules do not apply here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use foregram_graph::{Layout, Point, Rect, Segment};
use foregram_merise::{Cdm, Drawing, Look};
use foregram_render::{Color, Layer, Picture, Shape};
use foregram_source::Document;

const DIR: &str = env!("CARGO_MANIFEST_DIR");

fn file(path: &str) -> Vec<u8> {
    let path = format!("{DIR}/{path}");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A model of a text, lowered in a look.
fn lower(bytes: &[u8], name: &str, look: &Look) -> Drawing {
    let document = Document::parse(bytes).unwrap();
    let cdm = Cdm::read(&document).unwrap();
    cdm.lower(name, document.direction(), look).unwrap()
}

/// `gestpret` of the corpus and its recorded layout: recorded, so that
/// these files change with the look and not with the engine.
fn gestpret(look: &Look) -> (Drawing, Layout) {
    let drawing = lower(&file("../../corpus/mcd/gestpret.fg"), "gestpret", look);
    let layout = Layout::parse(&file("tests/drawn/gestpret.layout.json")).unwrap();
    assert!(layout.check(&drawing.graph).is_empty());
    (drawing, layout)
}

fn picture() -> Picture {
    let (drawing, layout) = gestpret(&Look::default());
    drawing.picture(&layout).unwrap()
}

fn layer<'a>(picture: &'a Picture, class: &str) -> &'a Layer {
    let mut found = picture.layers.iter().filter(|l| l.class == class);
    let layer = found.next().unwrap_or_else(|| panic!("no layer {class}"));
    assert!(found.next().is_none(), "{class} twice");
    layer
}

/// The texts of a layer and the start of their baselines.
fn texts(layer: &Layer) -> Vec<(&str, i64, i64)> {
    let marks = layer.marks.iter();
    marks
        .map(|mark| match &mark.shape {
            Shape::Text(t) => (t.text.as_str(), t.origin.x, t.origin.y),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn titles(layer: &Layer) -> Vec<&str> {
    let marks = layer.marks.iter();
    marks.map(|m| m.title.as_deref().unwrap()).collect()
}

/// Decodes a PNG: dimensions and RGB pixels.
fn decode(bytes: &[u8]) -> (u32, u32, Vec<[u8; 3]>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgb);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    buffer.truncate(info.buffer_size());
    let (pixels, rest) = buffer.as_chunks::<3>();
    assert!(rest.is_empty());
    (info.width, info.height, pixels.to_vec())
}

#[test]
fn a_model_draws_to_the_golden_svg_and_png() {
    let picture = picture();
    let svg = picture.svg().unwrap();
    assert_eq!(svg.as_bytes(), file("tests/drawn/gestpret.svg"));
    assert_eq!(svg, self::picture().svg().unwrap());
    // The PNG is compared by its pixels: the bytes of the encoding are the
    // `png` crate's business.
    let bytes = picture.png(2).unwrap();
    assert_eq!(decode(&bytes), decode(&file("tests/drawn/gestpret.png")));
    assert_eq!(bytes, self::picture().png(2).unwrap());
}

#[test]
fn the_layers_stand_in_the_documented_order() {
    let classes: Vec<&str> = picture().layers.iter().map(|l| l.class).collect();
    let expected = [
        "link",
        "plate",
        "cardinality",
        "entity",
        "band",
        "entity-border",
        "association",
        "separator",
        "entity-name",
        "association-name",
        "property",
        "identifier",
    ];
    assert_eq!(classes, expected);
    let doc = String::from_utf8(file("../../docs/merise.md")).unwrap();
    let doc = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    let list: Vec<String> = expected.iter().map(|c| format!("`{c}`")).collect();
    assert!(doc.contains(&list.join(", ")));
}

#[test]
fn every_text_stands_where_the_lowering_measured_it() {
    let (drawing, layout) = gestpret(&Look::default());
    let picture = drawing.picture(&layout).unwrap();
    let rects = layout.absolute_rects(&drawing.graph);
    let (mut names, mut properties) = (Vec::new(), Vec::new());
    for (node, text) in drawing.graph.nodes.iter().zip(&drawing.boxes) {
        let rect = rects[node.id.as_str()];
        let at = |line: &foregram_merise::Line| {
            let origin = line.origin;
            (line.text.clone(), rect.x + origin.x, rect.y + origin.y)
        };
        names.push(at(&text.title));
        properties.extend(text.properties.iter().map(at));
    }
    let mut drawn = texts(layer(&picture, "entity-name"));
    drawn.extend(texts(layer(&picture, "association-name")));
    let drawn: Vec<_> = drawn
        .iter()
        .map(|(t, x, y)| (t.to_string(), *x, *y))
        .collect();
    assert_eq!(drawn, names);
    let drawn: Vec<_> = texts(layer(&picture, "property"))
        .iter()
        .map(|(t, x, y)| (t.to_string(), *x, *y))
        .collect();
    assert_eq!(drawn, properties);

    // A cardinality stands in its label, on a plate that covers the label.
    let plates: Vec<&Shape> = layer(&picture, "plate")
        .marks
        .iter()
        .map(|m| &m.shape)
        .collect();
    for (i, (text, x, y)) in texts(layer(&picture, "cardinality")).iter().enumerate() {
        let edge = &drawing.graph.edges[i];
        let place = layout.edges.iter().find(|e| e.id == edge.id).unwrap();
        let (label, at) = (&edge.labels[0], place.labels[0]);
        let line = &drawing.cardinalities[i];
        assert_eq!(*text, "0,n");
        assert_eq!((*x, *y), (at.x + line.origin.x, at.y + line.origin.y));
        assert_eq!(
            plates[i],
            &Shape::Rect(Rect {
                x: at.x,
                y: at.y,
                width: label.width,
                height: label.height,
            })
        );
    }
    assert_eq!(plates.len(), 2);
}

#[test]
fn only_the_properties_of_the_identifier_are_underlined() {
    let (drawing, layout) = gestpret(&Look::default());
    let picture = drawing.picture(&layout).unwrap();
    let lines: Vec<Rect> = layer(&picture, "identifier")
        .marks
        .iter()
        .map(|m| match m.shape {
            Shape::Rect(rect) => rect,
            _ => panic!("{m:?}"),
        })
        .collect();
    let properties = texts(layer(&picture, "property"));
    let widths = [
        &drawing.boxes[0].properties[0],
        &drawing.boxes[1].properties[0],
        &drawing.boxes[1].properties[1],
    ];
    assert_eq!(lines.len(), 3);
    for ((line, name), measured) in lines
        .iter()
        .zip(["id_membre", "id_materiel", "reference"])
        .zip(widths)
    {
        let (_, x, y) = properties.iter().find(|(t, _, _)| *t == name).unwrap();
        // 2 px under the baseline, 0.6 px thick, as wide as the text.
        assert_eq!((line.x, line.y), (*x, y + 200));
        assert_eq!((line.width, line.height), (measured.width, 60));
    }
}

/// The corners a route rounds, by the end of their curve, and its straight
/// points.
fn curves(shape: &Shape) -> (usize, Vec<Point>) {
    let Shape::Route(route) = shape else {
        panic!("{shape:?}")
    };
    assert_eq!(route.first().unwrap().end(), route.last().unwrap().end());
    let is_curve = |s: &&Segment| matches!(s, Segment::Cubic { .. });
    let count = route.iter().filter(is_curve).count();
    (count, route.iter().map(Segment::end).collect())
}

#[test]
fn a_band_is_round_at_the_top_only_and_a_box_everywhere() {
    let picture = picture();
    let band = &layer(&picture, "band").marks[0].shape;
    let (count, points) = curves(band);
    assert_eq!(count, 2);
    // Its two bottom corners are square, on the straight end of the band.
    for corner in [(8178, 2640), (0, 2640)] {
        assert!(points.iter().any(|p| (p.x, p.y) == corner), "{corner:?}");
    }
    for class in ["entity", "entity-border", "association"] {
        for mark in &layer(&picture, class).marks {
            assert_eq!(curves(&mark.shape).0, 4, "{class}");
        }
    }
    // The band and the box share their round corners.
    let (_, outline) = curves(&layer(&picture, "entity").marks[0].shape);
    assert_eq!(points[..3], outline[..3]);

    // The name alone in its box: the band is the box. Merise refuses such an
    // entity, a drawing built by hand may hold one.
    let (mut drawing, layout) = gestpret(&Look::default());
    drawing.boxes[0].header = 1_000_000;
    let picture = drawing.picture(&layout).unwrap();
    assert_eq!(
        layer(&picture, "band").marks[0].shape,
        layer(&picture, "entity").marks[0].shape
    );
}

#[test]
fn a_corner_stops_at_half_the_smaller_side() {
    let look = Look {
        entity_radius: 1_000_000,
        association_radius: 1_000_000,
        ..Look::default()
    };
    let (drawing, layout) = gestpret(&look);
    let picture = drawing.picture(&layout).unwrap();
    // `PRET` is 107.20 × 78 px: its corners are of 39 px.
    let (_, points) = curves(&layer(&picture, "association").marks[0].shape);
    let rect = layout.absolute_rects(&drawing.graph)["PRET"];
    assert_eq!((rect.width, rect.height), (10720, 7800));
    assert!(points.contains(&Point {
        x: rect.x + rect.width - 3900,
        y: rect.y
    }));
    assert!(points.contains(&Point {
        x: rect.x + rect.width,
        y: rect.y + 3900
    }));
    // The band of an entity is lower than that: it stays inside itself.
    let (_, points) = curves(&layer(&picture, "band").marks[0].shape);
    assert!(points.iter().all(|p| (0..=2640).contains(&p.y)));
}

/// The two ends of each separator of a picture.
fn separators(picture: &Picture) -> Vec<(Point, Point)> {
    let marks = layer(picture, "separator").marks.iter();
    marks
        .map(|mark| match &mark.shape {
            Shape::Route(route) => {
                assert_eq!(route.len(), 2);
                (route[0].end(), route[1].end())
            }
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_line_parts_the_name_of_an_association_from_its_properties() {
    let (drawing, layout) = gestpret(&Look::default());
    let picture = drawing.picture(&layout).unwrap();
    let rect = layout.absolute_rects(&drawing.graph)["PRET"];
    // From side to side, where the band of an entity would end.
    let y = rect.y + 2640;
    let ends = |inset: i64, y: i64| {
        let (left, right) = (rect.x + inset, rect.x + rect.width - inset);
        (Point { x: left, y }, Point { x: right, y })
    };
    assert_eq!(separators(&picture), [ends(0, y)]);
    let paint = layer(&picture, "separator").paint;
    let stroke = paint.stroke.unwrap();
    let look = Look::default();
    assert_eq!((stroke.color, stroke.width), (look.association_color, 50));
    assert_eq!(paint.fill, None);

    // Rounder corners: the line stops at their curve. `PRET` is 78 px high,
    // its corners of 39 px: 12.60 px above their end, on a circle, the line
    // is short of the side by 39 - √(39² - 12.6²) = 2.09 px, rounded up.
    let round = Look {
        association_radius: 1_000_000,
        ..look
    };
    let (drawing, layout) = gestpret(&round);
    let picture = drawing.picture(&layout).unwrap();
    assert_eq!(separators(&picture), [ends(210, y)]);

    // An association without a property has its name alone, and no line.
    let (mut drawing, layout) = gestpret(&look);
    let association = drawing.boxes.iter_mut().find(|b| !b.entity).unwrap();
    association.properties.clear();
    assert_eq!(separators(&drawing.picture(&layout).unwrap()), []);
}

#[test]
fn a_link_is_a_line_without_an_arrow_and_carries_its_identifier() {
    let (drawing, layout) = gestpret(&Look::default());
    let picture = drawing.picture(&layout).unwrap();
    let links = layer(&picture, "link");
    assert_eq!(titles(links), ["PRET.MEMBRE", "PRET.MATERIEL"]);
    assert_eq!(links.paint.fill, None);
    for (mark, place) in links.marks.iter().zip(&layout.edges) {
        assert_eq!(mark.shape, Shape::Route(place.route.clone()));
    }
    assert_eq!(
        titles(layer(&picture, "entity-border")),
        ["MEMBRE", "MATERIEL"]
    );
    assert_eq!(titles(layer(&picture, "association")), ["PRET"]);
    // One tooltip a thing: nothing else carries one.
    let count = picture.layers.iter().flat_map(|l| &l.marks);
    assert_eq!(count.filter(|m| m.title.is_some()).count(), 5);
    // No shape but these: no arrowhead anywhere.
    let polygon = |m: &foregram_render::Mark| matches!(m.shape, Shape::Polygon(_));
    assert!(!picture.layers.iter().any(|l| l.marks.iter().any(polygon)));
}

#[test]
fn the_image_shows_the_colours_of_the_look() {
    let look = Look::default();
    let (width, height, pixels) = decode(&picture().png(1).unwrap());
    // 268.98 × 275.20 px and a margin of 10 on each side.
    assert_eq!((width, height), (289, 295));
    let at = |x: u32, y: u32| {
        let [red, green, blue] = pixels[usize::try_from(y * width + x).unwrap()];
        Color { red, green, blue }
    };
    // The origin of the drawing is the pixel (10, 10).
    assert_eq!(at(2, 2), look.sheet);
    assert_eq!(at(15, 25), look.entity_color, "the band");
    assert_eq!(at(85, 100), look.entity_fill, "under the band");
    assert_eq!(at(176, 170), look.association_fill);
    assert_eq!(at(10, 10), look.sheet, "outside the round corner");
    // The band ends straight: its colour goes to the very side.
    assert_eq!(at(11, 35), look.entity_color);
    assert_eq!(at(90, 35), look.entity_color);
}

/// A change of one value of the look.
type Change = fn(&mut Look, Color);

#[test]
fn every_value_of_the_look_reaches_the_drawing() {
    let base = picture();
    let base_svg = base.svg().unwrap();
    let other = Color::hex(0x123456);
    let changes: [(&str, Change); 17] = [
        ("margin", |l, _| l.margin += 100),
        ("sheet", |l, c| l.sheet = c),
        ("border", |l, _| l.border += 100),
        ("entity_radius", |l, _| l.entity_radius += 100),
        ("entity_color", |l, c| l.entity_color = c),
        ("entity_fill", |l, c| l.entity_fill = c),
        ("entity_name_color", |l, c| l.entity_name_color = c),
        ("association_radius", |l, _| l.association_radius += 100),
        ("association_color", |l, c| l.association_color = c),
        ("association_fill", |l, c| l.association_fill = c),
        ("separator_width", |l, _| l.separator_width += 100),
        ("property_color", |l, c| l.property_color = c),
        ("underline_offset", |l, _| l.underline_offset += 100),
        ("underline_width", |l, _| l.underline_width += 100),
        ("link_color", |l, c| l.link_color = c),
        ("link_width", |l, _| l.link_width += 100),
        ("cardinality_color", |l, c| l.cardinality_color = c),
    ];
    for (name, change) in changes {
        let mut look = Look::default();
        change(&mut look, other);
        let (drawing, layout) = gestpret(&look);
        let picture = drawing.picture(&layout).unwrap();
        assert_ne!(picture, base, "{name}");
        assert_ne!(picture.svg().unwrap(), base_svg, "{name}");
    }
}

#[test]
fn a_length_out_of_bounds_is_brought_back() {
    for extreme in [i64::MIN, -1, i64::MAX] {
        let look = Look {
            margin: extreme,
            border: extreme,
            entity_radius: extreme,
            association_radius: extreme,
            separator_width: extreme,
            underline_offset: extreme,
            underline_width: extreme,
            link_width: extreme,
            ..Look::default()
        };
        let (drawing, layout) = gestpret(&look);
        let picture = drawing.picture(&layout).unwrap();
        assert!(picture.svg().is_ok());
        if extreme < 0 {
            // No margin, no line, square corners.
            assert_eq!((picture.view.x, picture.view.width), (0, 26898));
            assert!(picture.png(1).is_ok());
        } else {
            assert_eq!(picture.png(1).unwrap_err().code, "DRW002");
        }
    }
}

#[test]
fn an_empty_model_draws_an_empty_sheet() {
    let drawing = lower(b"@notation merise\n", "void", &Look::default());
    let layout = Layout::parse(
        br#"{"format": "foregram-layout", "version": 2, "graph": "void",
            "engine": {"name": "none", "version": "0"}, "nodes": [], "edges": []}"#,
    )
    .unwrap();
    let picture = drawing.picture(&layout).unwrap();
    let svg = picture.svg().unwrap();
    assert!(svg.contains("viewBox=\"-10 -10 20 20\""));
    assert!(!svg.contains("<g ") && !svg.contains("<style>"));
    let (width, height, pixels) = decode(&picture.png(1).unwrap());
    assert_eq!((width, height), (20, 20));
    assert!(pixels.iter().all(|p| *p == [255; 3]));
}

#[test]
fn a_layout_that_leaves_something_unplaced_is_an_internal_error() {
    let (drawing, layout) = gestpret(&Look::default());
    let mut no_node = layout.clone();
    no_node.nodes.pop();
    let fault = drawing.picture(&no_node).unwrap_err();
    assert_eq!(fault.code, "INT001");
    assert!(fault.pos.is_none());
    let mut no_edge = layout.clone();
    no_edge.edges.pop();
    let fault = drawing.picture(&no_edge).unwrap_err();
    assert_eq!(fault.code, "INT003");
    assert!(fault.pos.is_none());
}

#[test]
fn the_documentation_gives_the_default_look() {
    let doc = String::from_utf8(file("../../docs/merise.md")).unwrap();
    let section = doc.split("\n## Drawing\n").nth(1).unwrap();
    let section = section.split("\n## ").next().unwrap();
    let rows: Vec<&str> = section
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Of the drawing"))
        .collect();
    let look = Look::default();
    let color = |c: Color| format!("`#{:02x}{:02x}{:02x}`", c.red, c.green, c.blue);
    let px = |v: i64| match (v / 100, v % 100) {
        (whole, 0) => format!("{whole} px"),
        (whole, rest) => format!("{whole}.{} px", rest / 10),
    };
    let expected = [
        ("margin around the drawing", px(look.margin)),
        ("sheet, and plate of a cardinality", color(look.sheet)),
        ("border of a box", px(look.border)),
        ("corner of an entity", px(look.entity_radius)),
        ("border and band of an entity", color(look.entity_color)),
        ("inside of an entity", color(look.entity_fill)),
        ("name of an entity", color(look.entity_name_color)),
        ("corner of an association", px(look.association_radius)),
        (
            "border and name of an association",
            color(look.association_color),
        ),
        ("inside of an association", color(look.association_fill)),
        (
            "line under the name of an association",
            px(look.separator_width),
        ),
        (
            "properties, and line under the identifier",
            color(look.property_color),
        ),
        (
            "from the baseline to the line under it",
            px(look.underline_offset),
        ),
        ("line under the identifier", px(look.underline_width)),
        ("link", color(look.link_color)),
        ("width of a link", px(look.link_width)),
        ("cardinality", color(look.cardinality_color)),
    ];
    let expected: Vec<String> = expected
        .iter()
        .map(|(what, value)| format!("| {what} | {value} |"))
        .collect();
    assert_eq!(rows, expected);
}
