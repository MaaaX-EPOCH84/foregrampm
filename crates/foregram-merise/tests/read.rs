// ForegramPM — tests of the Merise reader: the model, the refusals, their positions.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop short: the product rules do not apply here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use foregram_graph::{Catalog, Diagnostic, Pos};
use foregram_merise::{Cardinality, Cdm};
use foregram_source::Document;

fn corpus(name: &str) -> Vec<u8> {
    let path = format!("{}/../../corpus/mcd/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The model of a text, which must be accepted.
fn cdm(text: &str) -> Cdm {
    let document = Document::parse(text.as_bytes()).unwrap();
    Cdm::read(&document).unwrap_or_else(|diags| {
        let lines: Vec<String> = diags.iter().map(ToString::to_string).collect();
        panic!("refused:\n{}", lines.join("\n"))
    })
}

/// The refusals of a well-formed text, which must be refused.
fn refusals(text: &str) -> Vec<Diagnostic> {
    let document = Document::parse(text.as_bytes()).unwrap();
    let Err(diags) = Cdm::read(&document) else {
        panic!("accepted: {text}")
    };
    diags
}

/// Key, line and column of each refusal.
fn places(text: &str) -> Vec<(&'static str, u32, u32)> {
    refusals(text)
        .iter()
        .map(|d| (d.message.key, d.pos.line, d.pos.col))
        .collect()
}

/// The codes alone.
fn codes(text: &str) -> Vec<&'static str> {
    refusals(text).iter().map(|d| d.code).collect()
}

const AB: &str = "entity A { #id }\nentity B { #id }\n";

// --------------------------------------------------------------- corpus

#[test]
fn the_four_models_of_the_corpus_are_accepted() {
    // Entities, associations and links counted by hand in the sources.
    for (name, entities, associations, links) in [
        ("gestpret.fg", 2, 1, 2),
        ("commande.fg", 10, 9, 18),
        ("employe.fg", 2, 4, 8),
        ("interpreteur_wl.fg", 11, 4, 8),
    ] {
        let document = Document::parse(&corpus(name)).unwrap();
        assert_eq!(document.notation(), Some("merise"), "{name}");
        let cdm = Cdm::read(&document).unwrap_or_else(|d| panic!("{name}: {d:?}"));
        assert_eq!(cdm.entities.len(), entities, "{name}");
        assert_eq!(cdm.associations.len(), associations, "{name}");
        let found: usize = cdm.associations.iter().map(|a| a.links.len()).sum();
        assert_eq!(found, links, "{name}");
        // Every entity has its identifier.
        for entity in &cdm.entities {
            assert!(
                entity.properties.iter().any(|p| p.identifier),
                "{name}: {}",
                entity.id
            );
        }
    }
}

#[test]
fn interpreteur_wl_has_one_identifier_per_entity_and_no_foreign_key() {
    let document = Document::parse(&corpus("interpreteur_wl.fg")).unwrap();
    let cdm = Cdm::read(&document).unwrap();
    for entity in &cdm.entities {
        let identifier: Vec<&str> = entity
            .properties
            .iter()
            .filter(|p| p.identifier)
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(identifier.len(), 1, "{}: {identifier:?}", entity.id);
        assert!(identifier[0].starts_with("UID"), "{}", entity.id);
    }
    let table1 = cdm
        .entities
        .iter()
        .find(|e| e.id == "HFClassicTable1")
        .unwrap();
    assert!(
        table1
            .properties
            .iter()
            .all(|p| !p.name.starts_with("IDTable")),
        "{table1:?}"
    );
}

#[test]
fn the_model_of_gestpret_is_read_whole() {
    let document = Document::parse(&corpus("gestpret.fg")).unwrap();
    let cdm = Cdm::read(&document).unwrap();
    let entities: Vec<(&str, Vec<(&str, bool)>)> = cdm
        .entities
        .iter()
        .map(|e| {
            let properties = e
                .properties
                .iter()
                .map(|p| (p.name.as_str(), p.identifier))
                .collect();
            (e.id.as_str(), properties)
        })
        .collect();
    assert_eq!(entities[0].0, "MEMBRE");
    assert_eq!(entities[0].1[0], ("id_membre", true));
    assert_eq!(entities[1].0, "MATERIEL");
    let pret = &cdm.associations[0];
    assert_eq!(pret.id, "PRET");
    let links: Vec<(&str, Cardinality)> = pret
        .links
        .iter()
        .map(|l| (l.entity.as_str(), l.cardinality))
        .collect();
    assert_eq!(
        links,
        [
            ("MEMBRE", Cardinality::ZeroMany),
            ("MATERIEL", Cardinality::ZeroMany)
        ]
    );
    assert!(!pret.properties.is_empty());
    assert!(pret.properties.iter().all(|p| !p.identifier));
}

// ---------------------------------------------------------------- model

#[test]
fn the_model_keeps_order_labels_and_positions() {
    let cdm = cdm(
        "association R \"relie\" {\n  date\n  B 1,n\n  A 0,1\n  heure\n}\nentity A \"Un A\" {\n  nom\n  #id\n}\nentity B { #id }\n",
    );
    let r = &cdm.associations[0];
    assert_eq!(r.label.as_deref(), Some("relie"));
    assert_eq!(
        (r.pos, r.id_pos),
        (Pos { line: 1, col: 1 }, Pos { line: 1, col: 13 })
    );
    let names: Vec<&str> = r.properties.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["date", "heure"]);
    let link = &r.links[0];
    assert_eq!(
        (link.entity.as_str(), link.cardinality),
        ("B", Cardinality::OneMany)
    );
    assert_eq!(link.pos, Pos { line: 3, col: 3 });
    assert_eq!(link.cardinality_pos, Pos { line: 3, col: 5 });
    assert_eq!(r.links[1].entity, "A");
    // A link may come before the entity it names; properties stand in any order.
    let a = &cdm.entities[0];
    assert_eq!(a.label.as_deref(), Some("Un A"));
    assert_eq!(a.properties[1].name, "id");
    assert_eq!(a.properties[1].pos, Pos { line: 9, col: 3 });
    assert!(cdm.entities[1].label.is_none());
}

#[test]
fn a_composite_identifier_a_ternary_and_a_reflexive_association_are_read() {
    let cdm = cdm(&format!(
        "{AB}entity C {{ #r; x; #n }}\nassociation T {{ A 0,n; B 1,n; C 0,1 }}\nassociation S {{ A 0,n; A 0,1 }}\n"
    ));
    let c = &cdm.entities[2];
    let marked: Vec<&str> = c
        .properties
        .iter()
        .filter(|p| p.identifier)
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(marked, ["r", "n"]);
    assert_eq!(cdm.associations[0].links.len(), 3);
    let reflexive: Vec<(&str, &str)> = cdm.associations[1]
        .links
        .iter()
        .map(|l| (l.entity.as_str(), l.cardinality.as_str()))
        .collect();
    assert_eq!(reflexive, [("A", "0,n"), ("A", "0,1")]);
}

#[test]
fn strings_name_properties_and_entities_alike() {
    let cdm = cdm(&format!(
        "{AB}entity C {{ \"#numéro de série\"; \"date d'achat\" }}\nassociation R {{ \"A\"; \"A\" 0,n; B 0,n }}\n"
    ));
    let c = &cdm.entities[2];
    assert_eq!(c.properties[0].name, "numéro de série");
    assert!(c.properties[0].identifier);
    assert_eq!(c.properties[1].name, "date d'achat");
    let r = &cdm.associations[0];
    // `"A"` alone is a property; `"A" 0,n` is a link.
    assert_eq!(r.properties[0].name, "A");
    assert_eq!(r.links[0].entity, "A");
}

#[test]
fn attributes_and_other_directives_are_left_alone() {
    let cdm = cdm(
        "@notation merise\n@direction right\n@title \"T\"\nentity A {\n  @layer 1\n  #id\n}\nentity B { @order 2; #id }\nassociation R { @layer 1; A 0,n; B 0,n }\n",
    );
    assert_eq!(cdm.entities[0].properties.len(), 1);
    assert_eq!(cdm.associations[0].links.len(), 2);
}

#[test]
fn the_reader_reads_any_document_as_merise() {
    // Choosing the notation is the caller's business.
    let document = Document::parse(b"entity A { #id }\n").unwrap();
    assert_eq!(document.notation(), None);
    assert_eq!(Cdm::read(&document).unwrap().entities.len(), 1);
    // The empty file is an empty model.
    assert_eq!(cdm(""), Cdm::default());
}

#[test]
fn the_four_cardinalities_and_no_other() {
    for cardinality in Cardinality::ALL {
        assert_eq!(
            Cardinality::from_word(cardinality.as_str()),
            Some(cardinality)
        );
    }
    for word in ["1,N", "(0,n)", "0..n", "0,*", "n,n", "0, n", ""] {
        assert_eq!(Cardinality::from_word(word), None, "{word}");
    }
}

// ------------------------------------------------------------- refusals

#[test]
fn each_code_is_positioned_where_the_documentation_says() {
    // The table of `docs/merise.md`, one line each.
    let cases: [(&str, (&str, u32, u32)); 13] = [
        ("table CLIENT { #id }", ("MER001", 1, 1)),
        ("entity A { #id; entity B { #id } }", ("MER002", 1, 17)),
        ("entity A { #id; nom : texte }", ("MER003", 1, 17)),
        (
            "entity A { #id; B 0,n }\nentity B { #id }",
            ("MER004", 1, 17),
        ),
        (
            &format!("{AB}association R {{ A 0,N; B 0,n }}"),
            ("MER005", 3, 19),
        ),
        (
            &format!("{AB}association S {{ A 0,n; B 0,n }}\nassociation R {{ A 0,n; S 0,n }}"),
            ("MER006", 4, 24),
        ),
        (
            "entity A { #id }\nassociation R { A 0,n }",
            ("MER007", 2, 13),
        ),
        (
            &format!("{AB}association R {{ A; B 0,n }}"),
            ("MER008", 3, 17),
        ),
        ("entity A { nom }", ("MER009", 1, 8)),
        (
            &format!("{AB}association R {{ #date; A 0,n; B 0,n }}"),
            ("MER010", 3, 17),
        ),
        ("entity A { #id; nom; nom }", ("MER011", 1, 22)),
        ("entity A { #id; \"\" }", ("MER012", 1, 17)),
        (
            "entity A { #id }\nassociation R { A 0,n; Z 0,n }",
            ("SRC015", 2, 24),
        ),
    ];
    for (text, place) in cases {
        assert_eq!(places(text), [place], "{text}");
    }
}

#[test]
fn every_refusal_reads_in_both_languages() {
    let text = format!("{AB}association R {{ A 0,n }}\nentity C {{ nom; nom }}\n");
    let diags = refusals(&text);
    assert_eq!(
        diags[0].text(),
        "association `R` has 1 link: it needs two at least"
    );
    assert_eq!(
        diags[1].text_in(Catalog::french()),
        "l'entité `C` n'a pas d'identifiant\u{a0}: une propriété au moins commence par `#`"
    );
    assert_eq!(
        diags[2].text_in(Catalog::french()),
        "propriété `nom` déjà donnée en 4:12"
    );
    // The number of links reads in the plural from two on, and for none.
    let none = refusals("association R {}");
    assert_eq!(
        none[0].text(),
        "association `R` has 0 links: it needs two at least"
    );
    assert_eq!(
        none[0].text_in(Catalog::french()),
        "l'association `R` a 0 lien\u{a0}: il en faut deux au moins"
    );
}

#[test]
fn every_refusal_of_a_file_is_reported_sorted() {
    let text =
        "association R { A 0,n }\ntable T {}\nentity A { nom; B 0,1 }\nentity B { #id; x; x }\n";
    assert_eq!(
        places(text),
        [
            ("MER007", 1, 13),
            ("MER001", 2, 1),
            ("MER009", 3, 8),
            ("MER004", 3, 17),
            ("MER011", 4, 20),
        ]
    );
}

#[test]
fn a_property_is_judged_by_the_first_rule_that_applies() {
    // MER012 before MER010: `#` alone in an association.
    assert_eq!(
        codes(&format!("{AB}association R {{ #; A 0,n; B 0,n }}")),
        ["MER012"]
    );
    // MER010 before MER008: `#A` names an entity, marked.
    assert_eq!(
        codes(&format!("{AB}association R {{ #A; A 0,n; B 0,n }}")),
        ["MER010"]
    );
    // MER008 before MER011: the second `A` is a link, not a duplicate.
    assert_eq!(
        codes(&format!("{AB}association R {{ \"A\"; A; B 0,n }}")),
        ["MER008"]
    );
    // `#nom` and `nom` are the same name.
    assert_eq!(codes("entity A { #nom; nom }"), ["MER011"]);
    // Names are compared as written: case and accents count.
    cdm("entity A { #nom; Nom; nóm }");
    // A `#` in a string is read the same; an empty string has no name.
    assert_eq!(codes("entity A { \"#\" }"), ["MER012"]);
    // In an entity, a word that names an entity is a plain property.
    cdm(&format!("{AB}entity C {{ #id; A }}"));
}

#[test]
fn a_line_that_is_not_a_link_is_judged_by_its_shape() {
    // Three values, or none ending in a cardinality: MER003.
    assert_eq!(
        codes(&format!("{AB}association R {{ A 0,n x; A 0,n; B 0,n }}")),
        ["MER003"]
    );
    assert_eq!(
        codes(&format!("{AB}association R {{ x y; A 0,n; B 0,n }}")),
        ["MER003"]
    );
    // A wrong cardinality in an entity is MER003, not MER005.
    assert_eq!(codes(&format!("{AB}entity C {{ #id; A 0,N }}")), ["MER003"]);
    // The cardinality is a word: as a string it is not one.
    assert_eq!(
        places(&format!("{AB}association R {{ A \"0,n\"; B 0,n }}")),
        [("MER005", 3, 19)]
    );
    // An unknown entity before a wrong cardinality is no link: MER003.
    assert_eq!(
        codes(&format!("{AB}association R {{ Z 0,N; A 0,n; B 0,n }}")),
        ["MER003"]
    );
}

#[test]
fn one_mistake_is_refused_once() {
    // An element refused for its kind or its nesting is not read further, and a
    // link to it is not refused again.
    assert_eq!(
        codes("entity A { #id }\ntable T { x y z }\nassociation R { A 0,n; T 0,n }"),
        ["MER001"]
    );
    assert_eq!(
        codes(
            "entity A { #id; entity B { #id; group C {} } }\nassociation R { A 0,n; B 0,n; C 1,1 }"
        ),
        ["MER002"]
    );
    // A faulty link still counts as a link: no MER007 after it.
    assert_eq!(
        codes(&format!("{AB}association R {{ A 0,N; B 0,n }}")),
        ["MER005"]
    );
    assert_eq!(
        codes(&format!("{AB}association R {{ A 0,n; Z 0,n }}")),
        ["SRC015"]
    );
    assert_eq!(
        codes(&format!(
            "{AB}association S {{ A 0,n; B 0,n }}\nassociation R {{ A 0,n; S 0,n }}"
        )),
        ["MER006"]
    );
    // A refused `#` property still counts for the identifier: no MER009.
    assert_eq!(codes("entity A { # }"), ["MER012"]);
    assert_eq!(codes("entity A { #x; #x }"), ["MER011"]);
    // An association may name itself: it is not an entity.
    assert_eq!(
        codes("entity A { #id }\nassociation R { A 0,n; R 0,n }"),
        ["MER006"]
    );
}
