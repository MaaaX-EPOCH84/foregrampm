// ForegramPM — tests of the lowering of a CDM: the graph, the text measured, the refusals.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop short: the product rules do not apply here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[cfg(feature = "cjk")]
use foregram_graph::Lang;
use foregram_graph::{Anchor, Catalog, Diagnostic, Direction, Emoji, Graph, Point, Pos, Writing};
use foregram_merise::{Cdm, Drawing, Line, Look, TextBox};
use foregram_render::{Color, Font, Weight};
use foregram_source::Document;

const DIR: &str = env!("CARGO_MANIFEST_DIR");

fn file(path: &str) -> Vec<u8> {
    let path = format!("{DIR}/{path}");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The four conceptual data models of the in-house corpus.
const CORPUS: [&str; 4] = ["gestpret", "commande", "employe", "interpreteur_wl"];

/// A file lowered under its `@direction` and the default look.
fn lower_with(bytes: &[u8], name: &str, look: &Look) -> Result<Drawing, Vec<Diagnostic>> {
    let document = Document::parse(bytes).unwrap();
    let cdm = Cdm::read(&document).unwrap();
    cdm.lower(name, document.direction(), look)
}

/// The drawing of a text, which must lower.
fn lower(text: &str) -> Drawing {
    lower_with(text.as_bytes(), "g", &Look::default()).unwrap_or_else(|diags| {
        let lines: Vec<String> = diags.iter().map(ToString::to_string).collect();
        panic!("refused:\n{}", lines.join("\n"))
    })
}

/// A model of the corpus, lowered.
fn corpus(name: &str) -> Drawing {
    let bytes = file(&format!("../../corpus/mcd/{name}.fg"));
    lower_with(&bytes, name, &Look::default()).unwrap()
}

/// Key, line and column of each refusal of a text that must not lower.
fn places(text: &str, look: &Look) -> Vec<(&'static str, u32, u32)> {
    let Err(diags) = lower_with(text.as_bytes(), "g", look) else {
        panic!("lowered: {text}")
    };
    diags
        .iter()
        .map(|d| (d.message.key, d.pos.line, d.pos.col))
        .collect()
}

fn sizes(drawing: &Drawing) -> Vec<(&str, i64, i64)> {
    drawing
        .graph
        .nodes
        .iter()
        .map(|node| {
            let size = node.size.unwrap();
            (node.id.as_str(), size.width, size.height)
        })
        .collect()
}

fn edges(drawing: &Drawing) -> Vec<(&str, &str, &str)> {
    drawing
        .graph
        .edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge.source.as_str(), edge.target.as_str()))
        .collect()
}

const HEAD: &str = "@notation merise\n";

// ---------------------------------------------------------------- graph

#[test]
fn entities_and_associations_become_nodes_and_links_edges() {
    let drawing = corpus("gestpret");
    let graph = &drawing.graph;
    assert_eq!(graph.name, "gestpret");
    assert_eq!(graph.direction, Some(Direction::Right));
    // Sizes worked out by hand in the next test.
    assert_eq!(
        sizes(&drawing),
        [
            ("MEMBRE", 8178, 11760),
            ("MATERIEL", 7300, 11760),
            ("PRET", 10720, 7800)
        ]
    );
    // One edge per link, from the entity to the association.
    assert_eq!(
        edges(&drawing),
        [
            ("PRET.MEMBRE", "MEMBRE", "PRET"),
            ("PRET.MATERIEL", "MATERIEL", "PRET")
        ]
    );
    for node in &graph.nodes {
        assert!(node.children.is_empty() && node.ports.is_empty());
        assert_eq!((node.layer, node.order, node.padding), (None, None, None));
    }
    for edge in &graph.edges {
        assert_eq!((&edge.source_port, &edge.target_port), (&None, &None));
        assert_eq!((edge.source_side, edge.target_side), (None, None));
        // The cardinality stands against the entity, the source.
        assert_eq!(edge.labels.len(), 1);
        assert_eq!(edge.labels[0].at, Anchor::Source);
    }
    // Each node and each edge points back into the file.
    assert_eq!(graph.nodes[0].pos, Pos { line: 12, col: 1 });
    assert_eq!(graph.nodes[2].pos, Pos { line: 30, col: 1 });
    assert_eq!(graph.edges[0].pos, Pos { line: 34, col: 3 });
}

#[test]
fn a_box_is_sized_from_its_text_measured() {
    let regular = Font::embedded(Weight::Regular).unwrap();
    let bold = Font::embedded(Weight::Bold).unwrap();
    // The line heights, ascent plus descent of `hhea`, each rounded once:
    // at 12 px, 1184.4 and 255.6; at 11 px, 1085.7 and 234.3; at 10 px,
    // 987 and 213.
    assert_eq!((bold.ascent(1200), bold.descent(1200)), (1184, 256));
    assert_eq!((regular.ascent(1100), regular.descent(1100)), (1086, 234));
    assert_eq!((bold.ascent(1100), bold.descent(1100)), (1086, 234));
    assert_eq!((bold.ascent(1000), bold.descent(1000)), (987, 213));

    let drawing = corpus("gestpret");
    let TextBox {
        entity,
        title,
        header,
        properties,
    } = &drawing.boxes[0];
    assert!(*entity && !drawing.boxes[2].entity);
    // The identifier alone is underlined, never a name nor a cardinality.
    let underlined: Vec<bool> = properties.iter().map(|p| p.underlined).collect();
    assert_eq!(underlined, [true, false, false, false, false, false]);
    assert!(!title.underlined && drawing.cardinalities.iter().all(|c| !c.underlined));
    assert_eq!(drawing.look, Look::default());
    // The name, bold at 12 px, in a band of 6 + 14.40 + 6 px.
    assert_eq!(*header, 600 + 1440 + 600);
    assert_eq!(title.text, "MEMBRE");
    assert_eq!((title.weight, title.size), (Weight::Bold, 1200));
    assert_eq!(title.width, bold.width("MEMBRE", 1200).unwrap());
    assert_eq!(title.width, 5210);
    // The widest line is `date_adhesion`, 69.78 px: the box is 12 px wider.
    let texts: Vec<&str> = properties.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "id_membre",
            "nom",
            "prenom",
            "courriel",
            "date_adhesion",
            "actif"
        ]
    );
    assert_eq!(properties[4].width, 6978);
    assert_eq!(
        properties[4].width,
        regular.width("date_adhesion", 1100).unwrap()
    );
    let size = drawing.graph.nodes[0].size.unwrap();
    assert_eq!(size.width, 6978 + 2 * 600);
    // The band, a margin, six lines of 13.20 px, a margin.
    assert_eq!(size.height, 2640 + 600 + 6 * 1320 + 600);
    // The name is centred, its baseline an ascent under the margin.
    assert_eq!(
        title.origin,
        Point {
            x: (8178 - 5210) / 2,
            y: 600 + 1184
        }
    );
    // The identifier is measured in bold, the other properties in regular,
    // all at 11 px, from the left margin, one line under the other.
    assert_eq!(properties[0].weight, Weight::Bold);
    assert_eq!(properties[0].width, bold.width("id_membre", 1100).unwrap());
    assert_ne!(
        properties[0].width,
        regular.width("id_membre", 1100).unwrap()
    );
    for (rank, line) in properties.iter().enumerate() {
        let rank = i64::try_from(rank).unwrap();
        assert_eq!(line.size, 1100);
        assert_eq!(line.weight == Weight::Bold, rank == 0, "{}", line.text);
        assert_eq!(
            line.origin,
            Point {
                x: 600,
                y: 2640 + 600 + rank * 1320 + 1086
            },
            "{}",
            line.text
        );
    }

    // A cardinality, bold at 10 px, 2 px from each side of its label.
    let line = &drawing.cardinalities[0];
    assert_eq!(line.text, "0,n");
    assert_eq!((line.weight, line.size), (Weight::Bold, 1000));
    assert_eq!(line.width, bold.width("0,n", 1000).unwrap());
    assert_eq!(line.width, 1378);
    assert_eq!(
        line.origin,
        Point {
            x: 200,
            y: 200 + 987
        }
    );
    let label = &drawing.graph.edges[0].labels[0];
    assert_eq!((label.width, label.height), (1378 + 400, 1200 + 400));
}

#[test]
fn an_element_without_a_property_is_its_name_alone() {
    let text = format!("{HEAD}entity A {{ #id }}\nassociation LIER {{ A 0,n; A 0,n }}\n");
    let drawing = lower(&text);
    let bold = Font::embedded(Weight::Bold).unwrap();
    let width = bold.width("LIER", 1200).unwrap();
    assert_eq!(sizes(&drawing)[1], ("LIER", width + 1200, 2640));
    assert!(drawing.boxes[1].properties.is_empty());
    assert_eq!(drawing.boxes[1].title.origin.x, 600);
}

#[test]
fn the_name_is_the_label_and_the_node_the_identifier() {
    let text = format!(
        "{HEAD}entity MAT \"Matériel prêté\" {{\n  #id\n}}\nentity B \"\" {{ #id }}\n\
         association R \"concerne\" {{ MAT 0,n; B 1,1 }}\n"
    );
    let drawing = lower(&text);
    let ids: Vec<&str> = drawing.graph.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids, ["MAT", "B", "R"]);
    let names: Vec<&str> = drawing
        .boxes
        .iter()
        .map(|b| b.title.text.as_str())
        .collect();
    assert_eq!(names, ["Matériel prêté", "", "concerne"]);
    // A long label widens its box past its properties.
    let bold = Font::embedded(Weight::Bold).unwrap();
    let width = bold.width("Matériel prêté", 1200).unwrap();
    assert_eq!(drawing.graph.nodes[0].size.unwrap().width, width + 1200);
    assert_eq!(drawing.boxes[0].title.origin.x, 600);
    // An empty label is an empty name: the box keeps its band.
    assert_eq!(drawing.boxes[1].title.width, 0);
    // The edges name identifiers, never labels.
    assert_eq!(edges(&drawing), [("R.MAT", "MAT", "R"), ("R.B", "B", "R")]);
}

#[test]
fn the_marked_property_is_written_without_its_mark() {
    let text = format!("{HEAD}entity A {{\n  nom\n  \"#numéro de série\"\n}}\n");
    let drawing = lower(&text);
    let lines = &drawing.boxes[0].properties;
    assert_eq!(lines[0].text, "nom");
    assert_eq!(lines[0].weight, Weight::Regular);
    assert_eq!(lines[1].text, "numéro de série");
    assert_eq!(lines[1].weight, Weight::Bold);
}

#[test]
fn nodes_and_edges_follow_the_order_of_the_file() {
    let text = format!(
        "{HEAD}association R {{ A 0,n; B 1,1 }}\nentity B {{ #id }}\n\
         association S {{ B 0,1; A 1,n }}\nentity A {{ #id }}\n"
    );
    let drawing = lower(&text);
    let ids: Vec<&str> = drawing.graph.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids, ["R", "B", "S", "A"]);
    let names: Vec<&str> = drawing
        .boxes
        .iter()
        .map(|b| b.title.text.as_str())
        .collect();
    assert_eq!(names, ["R", "B", "S", "A"]);
    assert_eq!(
        edges(&drawing),
        [
            ("R.A", "A", "R"),
            ("R.B", "B", "R"),
            ("S.B", "B", "S"),
            ("S.A", "A", "S")
        ]
    );
    let cardinalities: Vec<&str> = drawing
        .cardinalities
        .iter()
        .map(|line| line.text.as_str())
        .collect();
    assert_eq!(cardinalities, ["0,n", "1,1", "0,1", "1,n"]);
}

#[test]
fn an_entity_linked_again_gives_edges_told_apart_by_rank() {
    // Reflexive: both links kept, as two edges between the same nodes.
    let drawing = lower(&String::from_utf8(file("tests/data/reflexive.fg")).unwrap());
    assert_eq!(
        edges(&drawing),
        [
            ("ENCADRER.EMPLOYE", "EMPLOYE", "ENCADRER"),
            ("ENCADRER.EMPLOYE.2", "EMPLOYE", "ENCADRER")
        ]
    );
    let cardinalities: Vec<&str> = drawing
        .cardinalities
        .iter()
        .map(|line| line.text.as_str())
        .collect();
    assert_eq!(cardinalities, ["0,n", "0,1"]);

    // Three times, around another entity; and two associations between the
    // same two entities, parallel links that stay apart.
    let text = format!(
        "{HEAD}entity A {{ #id }}\nentity B {{ #id }}\n\
         association R {{ A 0,n; B 1,1; A 0,1; A 1,n }}\nassociation S {{ A 0,n; B 0,n }}\n"
    );
    let drawing = lower(&text);
    assert_eq!(
        edges(&drawing),
        [
            ("R.A", "A", "R"),
            ("R.B", "B", "R"),
            ("R.A.2", "A", "R"),
            ("R.A.3", "A", "R"),
            ("S.A", "A", "S"),
            ("S.B", "B", "S")
        ]
    );
    assert!(drawing.graph.validate().is_empty());
}

#[test]
fn the_direction_of_the_file_is_carried() {
    for (word, direction) in [
        ("right", Direction::Right),
        ("down", Direction::Down),
        ("left", Direction::Left),
        ("up", Direction::Up),
    ] {
        let text = format!("{HEAD}@direction {word}\nentity A {{ #id }}\n");
        assert_eq!(lower(&text).graph.direction, Some(direction));
    }
    // Without the directive the graph says nothing, and the layout goes
    // right.
    let drawing = lower(&format!("{HEAD}entity A {{ #id }}\n"));
    assert_eq!(drawing.graph.direction, None);
    assert!(!drawing.graph.to_json().contains("direction"));
}

#[test]
fn the_attributes_of_an_element_pin_nothing_yet() {
    let drawing = lower(&String::from_utf8(file("tests/data/layout.fg")).unwrap());
    assert_eq!(drawing.graph.direction, Some(Direction::Right));
    for node in &drawing.graph.nodes {
        assert_eq!((node.layer, node.order), (None, None), "{}", node.id);
    }
}

#[test]
fn an_empty_model_is_an_empty_graph() {
    let drawing = lower(HEAD);
    assert!(drawing.graph.nodes.is_empty() && drawing.graph.edges.is_empty());
    assert!(drawing.boxes.is_empty() && drawing.cardinalities.is_empty());
}

// --------------------------------------------------------------- corpus

#[test]
fn the_corpus_lowers_to_its_graphs_byte_for_byte() {
    for name in CORPUS {
        let drawing = corpus(name);
        let expected = file(&format!("tests/lowered/{name}.json"));
        assert_eq!(
            drawing.graph.to_json().as_bytes(),
            expected,
            "{name}: the graph is not the recorded one"
        );
        // The recorded file is a graph of the exchange format, in
        // canonical form.
        let read = Graph::parse(&expected)
            .unwrap_or_else(|diags| panic!("{name} refused by the exchange format: {diags:?}"));
        assert_eq!(read.to_json().as_bytes(), expected, "{name}");
        // Lowered again, it is the same graph and the same text.
        let again = corpus(name);
        assert_eq!(again.graph.to_json(), drawing.graph.to_json(), "{name}");
        assert_eq!(again.boxes, drawing.boxes, "{name}");
        assert_eq!(again.cardinalities, drawing.cardinalities, "{name}");
    }
}

/// The right end of a line.
fn right(line: &Line) -> i64 {
    line.origin.x + line.width
}

#[test]
fn every_line_of_the_corpus_stands_inside_its_box() {
    let look = Look::default();
    let regular = Font::embedded(Weight::Regular).unwrap();
    let bold = Font::embedded(Weight::Bold).unwrap();
    let font = |weight| match weight {
        Weight::Regular => &regular,
        Weight::Bold => &bold,
    };
    let mut lines = 0;
    for name in CORPUS {
        let drawing = corpus(name);
        let graph = &drawing.graph;
        assert_eq!(drawing.boxes.len(), graph.nodes.len(), "{name}");
        assert_eq!(drawing.cardinalities.len(), graph.edges.len(), "{name}");
        for (node, text) in graph.nodes.iter().zip(&drawing.boxes) {
            let size = node.size.unwrap();
            let who = format!("{name} {}", node.id);
            // The name: in its band, a margin above and below, centred.
            let title = &text.title;
            let f = font(title.weight);
            assert_eq!(title.width, f.width(&title.text, title.size).unwrap());
            assert_eq!(title.origin.y - f.ascent(title.size), look.padding, "{who}");
            assert_eq!(
                title.origin.y + f.descent(title.size) + look.padding,
                text.header,
                "{who}"
            );
            assert!(title.origin.x >= look.padding, "{who}");
            let slack = size.width - right(title) - title.origin.x;
            assert!(
                (0..=1).contains(&slack),
                "{who}: name off centre by {slack}"
            );
            // The properties: under the band, each line under the last,
            // the last a margin above the bottom, none past the right
            // margin, and one as wide as the box allows unless the name is.
            let mut top = text.header + look.padding;
            let mut widest = title.width;
            for line in &text.properties {
                let f = font(line.weight);
                assert_eq!(line.width, f.width(&line.text, line.size).unwrap());
                assert_eq!(line.origin.x, look.padding, "{who}");
                assert_eq!(line.origin.y - f.ascent(line.size), top, "{who}");
                top = line.origin.y + f.descent(line.size);
                assert!(right(line) + look.padding <= size.width, "{who}");
                widest = widest.max(line.width);
                lines += 1;
            }
            let bottom = if text.properties.is_empty() {
                text.header
            } else {
                top + look.padding
            };
            assert_eq!(bottom, size.height, "{who}");
            assert_eq!(widest + 2 * look.padding, size.width, "{who}");
        }
        for (edge, line) in graph.edges.iter().zip(&drawing.cardinalities) {
            let label = &edge.labels[0];
            let margin = look.cardinality_margin;
            assert_eq!(line.origin.x, margin, "{name} {}", edge.id);
            assert_eq!(right(line) + margin, label.width, "{name} {}", edge.id);
            assert_eq!(
                line.origin.y + bold.descent(line.size) + margin,
                label.height,
                "{name} {}",
                edge.id
            );
        }
    }
    // The corpus has properties to judge: 2 + 3 + 6 lines in `gestpret`
    // alone would not do.
    assert!(lines > 50, "{lines} property lines only");
}

#[test]
fn the_margins_take_the_ink_that_goes_past_the_line() {
    // A capital under two marks rises above the ascent of `hhea`, some
    // letters go below its descent: the margin around each text is wider
    // than the highest and the lowest ink of the font, so no box cuts a
    // glyph.
    let look = Look::default();
    for weight in Weight::ALL {
        let font = Font::embedded(weight).unwrap();
        for (size, margin) in [
            (look.title_size, look.padding),
            (look.property_size, look.padding),
            (look.cardinality_size, look.cardinality_margin),
        ] {
            let above = font.ink_ascent(size) - font.ascent(size);
            let below = font.ink_descent(size) - font.descent(size);
            assert!(above > 0 && below > 0, "{weight:?} at {size}");
            assert!(above <= margin, "{weight:?} at {size}: {above} above");
            assert!(below <= margin, "{weight:?} at {size}: {below} below");
        }
    }
    // The worst case of the default look: the bold name at 12 px, whose
    // ink rises (2156 − 1974) × 12 / 2000 = 1.09 px above its line.
    let bold = Font::embedded(Weight::Bold).unwrap();
    assert_eq!(bold.ink_ascent(1200) - bold.ascent(1200), 1294 - 1184);
}

#[test]
fn the_default_look_is_that_of_the_genesis() {
    assert_eq!(
        Look::default(),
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
    );
}

#[test]
fn another_look_gives_other_sizes() {
    let text = format!("{HEAD}entity A {{ #id; nom }}\nassociation R {{ A 0,n; A 0,1 }}\n");
    let look = Look {
        title_size: 2000,
        property_size: 1000,
        cardinality_size: 2000,
        padding: 100,
        cardinality_margin: 0,
        ..Look::default()
    };
    let drawing = lower_with(text.as_bytes(), "g", &look).unwrap();
    let regular = Font::embedded(Weight::Regular).unwrap();
    let bold = Font::embedded(Weight::Bold).unwrap();
    // At 20 px a line is 19.74 + 4.26 px high; at 10 px, 9.87 + 2.13.
    let widest = bold
        .width("A", 2000)
        .unwrap()
        .max(bold.width("id", 1000).unwrap())
        .max(regular.width("nom", 1000).unwrap());
    assert_eq!(
        sizes(&drawing)[0],
        ("A", widest + 200, 100 + 2400 + 100 + 100 + 2 * 1200 + 100)
    );
    let label = &drawing.graph.edges[0].labels[0];
    assert_eq!(
        (label.width, label.height),
        (bold.width("0,n", 2000).unwrap(), 2400)
    );
    assert_eq!(drawing.cardinalities[0].origin, Point { x: 0, y: 1974 });
}

// ------------------------------------------------------------- refusals

#[test]
fn a_character_the_font_does_not_draw_is_refused_where_its_text_is() {
    // `check` refuses these at their column; the lowering, which no longer
    // has the file, at the element for a name and at the property. A script
    // that is not drawn is told once, at its first character.
    let text = format!(
        "{HEAD}entity A \"ab Ա ب ج\" {{\n  #id\n  \"cafe\\u{{301}}\"\n}}\nentity B {{ #id }}\n\
         association R \"ب\" {{ A 0,n; B 0,n }}\n"
    );
    assert_eq!(
        places(&text, &Look::default()),
        [
            ("FNT001", 2, 1),
            ("FNT006.both", 2, 1),
            ("FNT001.combining", 4, 3)
        ]
    );
    let Err(diags) = lower_with(text.as_bytes(), "g", &Look::default()) else {
        panic!("lowered")
    };
    assert_eq!(
        diags[0].text(),
        "character U+0531 is not in the embedded fonts"
    );
    assert!(
        diags[2]
            .text_in(Catalog::french())
            .starts_with("la marque combinante U+0301")
    );
}

#[test]
fn a_model_without_its_language_is_refused_once() {
    // One directive answers for every character: the first says so, beside
    // the refusals of another kind.
    let text = format!("{HEAD}entity A \"客户\" {{\n  #id\n  日本\n  ب\n}}\n");
    let missing = if cfg!(feature = "cjk") {
        "FNT002"
    } else {
        "FNT003"
    };
    assert_eq!(
        places(&text, &Look::default()),
        [(missing, 2, 1), ("FNT006.both", 5, 3)]
    );
}

#[cfg(feature = "cjk")]
#[test]
fn a_model_in_a_language_is_measured_with_its_font() {
    let look = Look::default();
    let text = format!("{HEAD}entity A \"顧客\" {{\n  #番号\n  \"nom 名\"\n}}\n");
    let document = Document::parse(text.as_bytes()).unwrap();
    let cdm = Cdm::read(&document).unwrap();
    let lower_in = |lang| cdm.lower_in("g", None, lang, &look);
    let drawing = lower_in(Some(Lang::Ja)).unwrap();
    // An ideograph is as wide as the size; the lines are as high as ever.
    assert_eq!(drawing.boxes[0].title.width, 2 * look.title_size);
    assert_eq!(drawing.boxes[0].properties[0].width, 2 * look.property_size);
    let font = Font::embedded_in(Weight::Regular, Some(Lang::Ja)).unwrap();
    let mixed = font.width("nom 名", look.property_size).unwrap();
    assert_eq!(drawing.boxes[0].properties[1].width, mixed);
    let latin = format!("{HEAD}entity A \"ab\" {{\n  #id\n  nom\n}}\n");
    let latin = lower(&latin);
    assert_eq!(sizes(&drawing)[0].2, sizes(&latin)[0].2);
    // The margins take the ink of the CJK font that goes past the line.
    for weight in Weight::ALL {
        for lang in Lang::ALL {
            let font = Font::embedded_in(weight, Some(lang)).unwrap();
            for size in [look.title_size, look.property_size] {
                let above = font.ink_ascent(size) - font.ascent(size);
                let below = font.ink_descent(size) - font.descent(size);
                assert!(above > 0 && above <= look.padding, "{above} above");
                assert!(below > 0 && below <= look.padding, "{below} below");
            }
        }
    }
    // The four languages measure the same here; without one, a refusal.
    for lang in Lang::ALL {
        assert_eq!(sizes(&lower_in(Some(lang)).unwrap()), sizes(&drawing));
    }
    assert_eq!(lower_in(None).unwrap_err()[0].code, "FNT002");
}

#[test]
fn a_model_with_emoji_is_measured_as_it_shows_them() {
    let look = Look::default();
    let text = format!("{HEAD}entity A \"Vol 🚀\" {{\n  #id\n  \"état 🫩\"\n  \"à 🇫🇷\"\n}}\n");
    let document = Document::parse(text.as_bytes()).unwrap();
    let cdm = Cdm::read(&document).unwrap();
    let lower_with = |emoji| {
        let writing = Writing { lang: None, emoji };
        cdm.lower_with("g", None, writing, &look)
    };
    if !cfg!(feature = "emoji") {
        // A build without the fonts says so once, at the first.
        for emoji in Emoji::ALL {
            let diags = lower_with(emoji).unwrap_err();
            let places: Vec<_> = diags.iter().map(|d| (d.code, d.pos.line)).collect();
            assert_eq!(places, [("FNT005", 2)]);
        }
        return;
    }
    let drawing = lower_with(Emoji::Color).unwrap();
    let bold = Font::embedded(Weight::Bold).unwrap();
    let title = bold.width("Vol 🚀", look.title_size).unwrap();
    assert_eq!(drawing.boxes[0].title.width, title);
    assert_eq!(sizes(&drawing), sizes(&lower(&text)));
    // One of them has no form in the ink: refused at its property.
    let diags = lower_with(Emoji::Mono).unwrap_err();
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].code, diags[0].pos.line), ("FNT004", 4));
    assert!(diags[0].text().starts_with("the monochrome emoji font "));
}

#[test]
fn a_graph_the_exchange_format_refuses_is_refused() {
    // An identifier of the source format has no length limit; one of the
    // exchange format stops at 255 code points.
    let long = "A".repeat(256);
    let text = format!("{HEAD}entity {long} {{ #id }}\n");
    assert_eq!(places(&text, &Look::default()), [("SCH007.long", 2, 1)]);
    // The identifier of an edge joins two of them.
    let (a, r) = ("A".repeat(130), "R".repeat(130));
    let text =
        format!("{HEAD}entity {a} {{ #id }}\nassociation {r} {{\n  {a} 0,n\n  {a} 0,n\n}}\n");
    assert_eq!(
        places(&text, &Look::default()),
        [("SCH007.long", 4, 3), ("SCH007.long", 5, 3)]
    );

    // The refusals come sorted by position, whatever the order the graph
    // is judged in: here the edges stand before the node in the file.
    let text = format!(
        "{HEAD}association R {{\n  {long} 0,n\n  {long} 0,1\n}}\nentity {long} {{ #id }}\n"
    );
    assert_eq!(
        places(&text, &Look::default()),
        [
            ("SCH007.long", 3, 3),
            ("SCH007.long", 4, 3),
            ("SCH007.long", 6, 1)
        ]
    );

    // A box past the largest coordinate of the exchange format, here by a
    // size no drawing has.
    let text = format!("{HEAD}entity A {{ #id }}\n");
    let look = Look {
        property_size: 2_000_000_000_000,
        ..Look::default()
    };
    let found = places(&text, &look);
    assert_eq!(found, [("SCH008", 2, 1), ("SCH008", 2, 1)]);
}

#[test]
fn sizes_past_every_bound_saturate_without_a_fault() {
    let text = format!("{HEAD}entity A {{ #id; nom }}\nassociation R {{ A 0,n; A 0,1 }}\n");
    for extreme in [i64::MAX, i64::MIN, -1, 0] {
        let look = Look {
            title_size: extreme,
            property_size: extreme,
            cardinality_size: extreme,
            padding: extreme,
            cardinality_margin: extreme,
            ..Look::default()
        };
        let diags = lower_with(text.as_bytes(), "g", &look).unwrap_err();
        assert!(diags.iter().all(|d| d.code == "SCH008"), "{diags:?}");
    }
}

#[test]
fn a_model_built_by_hand_is_judged_like_any_graph() {
    // A link to an entity the model does not have: the reader refuses it
    // (`SRC015`), a model written in code reaches the exchange format.
    let text = format!("{HEAD}entity A {{ #id }}\nassociation R {{ A 0,n; A 0,1 }}\n");
    let document = Document::parse(text.as_bytes()).unwrap();
    let mut cdm = Cdm::read(&document).unwrap();
    cdm.associations[0].links[1].entity = "GHOST".to_string();
    let diags = cdm.lower("g", None, &Look::default()).unwrap_err();
    let codes: Vec<&str> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["GPH003"]);
    assert_eq!(diags[0].pos, Pos { line: 3, col: 24 });
}

// -------------------------------------------------------- documentation

fn doc() -> String {
    String::from_utf8(file("../../docs/merise.md")).unwrap()
}

#[test]
fn the_documentation_shows_a_file_and_its_graph_as_they_are() {
    let doc = doc();
    let section = doc.split("\n## Lowering to a graph\n").nth(1).unwrap();
    let section = section.split("\n## ").next().unwrap();
    let source = String::from_utf8(file("tests/data/association.fg")).unwrap();
    assert!(section.contains(&format!("```\n{source}```")), "{source}");
    let drawing = lower_with(source.as_bytes(), "association", &Look::default()).unwrap();
    let graph = drawing.graph.to_json();
    assert!(section.contains(&format!("```json\n{graph}```")), "{graph}");
    assert_eq!(
        graph.as_bytes(),
        file("tests/lowered/association.json"),
        "the recorded graph"
    );
}

#[test]
fn the_documentation_gives_the_sizes_of_the_default_look() {
    let doc = doc();
    let look = Look::default();
    let px = |hundredths: i64| {
        assert_eq!(hundredths % 100, 0);
        hundredths / 100
    };
    for (what, value) in [
        ("name", look.title_size),
        ("property", look.property_size),
        ("cardinality", look.cardinality_size),
        ("margin of a box", look.padding),
        ("margin of a cardinality", look.cardinality_margin),
    ] {
        let row = format!("| {what} | {} px |", px(value));
        assert!(doc.contains(&row), "{row}");
    }
}
