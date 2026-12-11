// ForegramPM — tests of the example files of the notation: one accepted file per construct, one refused file per code.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop short: the product rules do not apply here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;

use foregram_graph::{Catalog, Diagnostic};
use foregram_merise::Cdm;
use foregram_source::Document;

/// One accepted file per construct of the notation.
const ACCEPTED: [&str; 6] = [
    "entity.fg",
    "association.fg",
    "ternary.fg",
    "reflexive.fg",
    "string.fg",
    "layout.fg",
];

/// One refused file per code the notation produces, `SRC015` of the
/// format's lookup included, with the one refusal it gets: key, line,
/// column.
const REFUSED: [(&str, &str, u32, u32); 13] = [
    ("refuse-MER001.fg", "MER001", 3, 1),
    ("refuse-MER002.fg", "MER002", 6, 3),
    ("refuse-MER003.fg", "MER003", 5, 3),
    ("refuse-MER004.fg", "MER004", 5, 3),
    ("refuse-MER005.fg", "MER005", 12, 5),
    ("refuse-MER006.fg", "MER006", 18, 3),
    ("refuse-MER007.fg", "MER007", 7, 13),
    ("refuse-MER008.fg", "MER008", 12, 3),
    ("refuse-MER009.fg", "MER009", 3, 8),
    ("refuse-MER010.fg", "MER010", 12, 3),
    ("refuse-MER011.fg", "MER011", 6, 3),
    ("refuse-MER012.fg", "MER012", 5, 3),
    ("refuse-SRC015.fg", "SRC015", 9, 3),
];

/// The refused file of the section on `check`, where refusals add up.
const CHECK: &str = "check.fg";

fn data_dir() -> String {
    format!("{}/tests/data", env!("CARGO_MANIFEST_DIR"))
}

fn text(name: &str) -> String {
    let path = format!("{}/{name}", data_dir());
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn doc() -> String {
    let path = format!("{}/../../docs/merise.md", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The file read by the format, which must accept it in canonical form and
/// see the notation declared, then by the notation.
fn read(name: &str) -> Result<Cdm, Vec<Diagnostic>> {
    let text = text(name);
    let document = Document::parse(text.as_bytes())
        .unwrap_or_else(|diags| panic!("{name} refused by the format: {diags:?}"));
    assert_eq!(document.to_text(), text, "{name} not in canonical form");
    assert_eq!(document.notation(), Some("merise"), "{name}");
    Cdm::read(&document)
}

#[test]
fn the_directory_holds_the_listed_files_and_no_other() {
    let listed: BTreeSet<String> = ACCEPTED
        .iter()
        .copied()
        .chain(REFUSED.iter().map(|r| r.0))
        .chain([CHECK])
        .map(String::from)
        .collect();
    assert_eq!(listed.len(), ACCEPTED.len() + REFUSED.len() + 1);
    let found: BTreeSet<String> = std::fs::read_dir(data_dir())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(found, listed);
}

#[test]
fn every_accepted_file_is_a_valid_cdm() {
    for name in ACCEPTED {
        if let Err(diags) = read(name) {
            let lines: Vec<String> = diags.iter().map(ToString::to_string).collect();
            panic!("{name} refused:\n{}", lines.join("\n"));
        }
    }
}

#[test]
fn every_refused_file_gets_its_code_alone() {
    for (name, key, line, col) in REFUSED {
        let Err(diags) = read(name) else {
            panic!("{name} accepted")
        };
        let found: Vec<(&str, u32, u32)> = diags
            .iter()
            .map(|d| (d.message.key, d.pos.line, d.pos.col))
            .collect();
        assert_eq!(found, [(key, line, col)], "{name}");
        assert!(name.contains(diags[0].code), "{name}");
    }
    let Err(diags) = read(CHECK) else {
        panic!("{CHECK} accepted")
    };
    let codes: Vec<&str> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["MER009", "MER007", "MER010"]);
}

#[test]
fn every_code_of_the_notation_has_its_file() {
    let catalogue: BTreeSet<&str> = Catalog::english()
        .keys()
        .filter(|k| k.starts_with("MER"))
        .map(|k| &k[..6])
        .chain(["SRC015"])
        .collect();
    let files: BTreeSet<&str> = REFUSED.iter().map(|r| r.1).collect();
    assert_eq!(files, catalogue);
}

#[test]
fn the_documentation_shows_every_file_as_it_is() {
    let doc = doc();
    let section = doc.split("\n## Example files\n").nth(1).unwrap();
    for name in ACCEPTED.iter().chain(REFUSED.iter().map(|r| &r.0)) {
        let after = section
            .split(&format!("`{name}`"))
            .nth(1)
            .unwrap_or_else(|| panic!("{name} not named"));
        let first = after.split("```\n").nth(1).unwrap_or_default();
        assert_eq!(first, text(name), "{name} not shown as it is");
    }
    // The file of the section on `check` is shown there.
    assert!(doc.contains(&format!("```\n{}```", text(CHECK))));
}

#[test]
fn the_documentation_lists_the_seed_refusals_and_the_corpus() {
    // The four files of the in-house corpus are named in the section on examples.
    let doc = doc();
    for name in [
        "gestpret.fg",
        "commande.fg",
        "employe.fg",
        "interpreteur_wl.fg",
    ] {
        assert!(doc.contains(&format!("| `{name}` |")), "{name}");
    }
    // Each refusal of the seed has its row.
    for code in 1..=8 {
        assert!(doc.contains(&format!("| MCD00{code} |")), "MCD00{code}");
    }
}
