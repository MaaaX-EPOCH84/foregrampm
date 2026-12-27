// ForegramPM — tests of the product's command line.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

// A failing test must stop dead: the product's rules do not apply here.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use foregram_graph::json::{self, Kind, Value};
use foregram_graph::{Graph, Layout, Metrics};

fn data(name: &str) -> String {
    format!(
        "{}/../foregram-graph/tests/data/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn golden(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../foregram-render/tests/data/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
}

/// Runs `foregram`, standard input filled with `stdin`.
fn run_with(args: &[&str], stdin: &[u8]) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_foregram"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = child.wait_with_output().unwrap();
    (
        status.code().unwrap(),
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

fn run(args: &[&str]) -> (i32, String, String) {
    run_with(args, b"")
}

/// A fresh directory under the build target, emptied if it existed.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ---------------------------------------------------------------- validate

#[test]
fn a_valid_graph_and_its_layout_exit_zero() {
    let graph = data("gestpret.graph.json");
    let layout = data("gestpret.layout.json");
    let (code, out, err) = run(&["validate", &graph, &layout]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        format!(
            "{graph}: valid graph (3 nodes, 2 edges)\n\
             {layout}: valid layout of graph \"gestpret\" (engine main 1)\n"
        )
    );
    assert_eq!(err, "");
}

#[test]
fn a_refused_graph_exits_one_and_says_where() {
    let graph = data("refuse-lien-orphelin.graph.json");
    let (code, out, err) = run(&["validate", &graph]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        format!(
            "{graph}:7:5: error[GPH001]: node identifier \"A\" already used (line 6)\n\
             {graph}:7:5: error[SCH008]: node \"A\": `height`: 0 outside the range 1 to 1000000000\n\
             {graph}:10:5: error[GPH003]: edge \"e1\": `target` refers to node \"B\", which does not exist\n\
             {graph}: refused (3 errors)\n"
        )
    );
}

#[test]
fn a_refused_layout_exits_one_while_its_graph_passes() {
    let graph = data("gestpret.graph.json");
    let layout = data("refuse-hors-bord.layout.json");
    let (code, out, err) = run(&["validate", &graph, &layout]);
    assert_eq!(code, 1);
    assert_eq!(out, format!("{graph}: valid graph (3 nodes, 2 edges)\n"));
    assert!(
        err.contains(&format!("{layout}:12:5: error[LYT009]:")),
        "{err}"
    );
    assert!(
        err.ends_with(&format!("{layout}: refused (5 errors)\n")),
        "{err}"
    );
}

#[test]
fn every_file_is_read_even_after_a_refusal() {
    let bad = data("refuse-lien-orphelin.graph.json");
    let layout = data("gestpret.layout.json");
    let (code, out, err) = run(&["validate", &bad, &layout, &layout]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_eq!(
        err.matches("not checked against the graph").count(),
        2,
        "{err}"
    );
}

#[test]
fn an_unreadable_file_exits_two() {
    let missing = data("absent.graph.json");
    let (code, out, err) = run(&["validate", &missing]);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(
        err.starts_with(&format!("{missing}: cannot read: ")),
        "{err}"
    );

    // Unreadable wins over refused: the code reports the graver case.
    let bad = data("refuse-lien-orphelin.graph.json");
    let (code, _, _) = run(&["validate", &bad, &missing]);
    assert_eq!(code, 2);
}

// ------------------------------------------------------------------- canon

#[test]
fn a_canonical_file_comes_out_unchanged() {
    for name in ["gestpret.graph.json", "components.layout.json"] {
        let path = data(name);
        let (code, out, err) = run(&["canon", &path]);
        assert_eq!(code, 0, "{name} : {err}");
        assert_eq!(out.as_bytes(), std::fs::read(&path).unwrap(), "{name}");
        assert_eq!(err, "");
    }
}

#[test]
fn a_version_one_graph_comes_out_in_version_two_with_keys_in_order() {
    let text = b"{\"edges\": [], \"nodes\": [{\"height\": 2, \"id\": \"A\", \"width\": 1}], \
                 \"name\": \"g\", \"version\": 1, \"format\": \"foregram-graph\"}";
    let (code, out, err) = run_with(&["canon", "-"], text);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "{\n  \"format\": \"foregram-graph\",\n  \"version\": 2,\n  \"name\": \"g\",\n  \
         \"nodes\": [\n    {\"id\": \"A\", \"width\": 1, \"height\": 2}\n  ],\n  \
         \"edges\": []\n}\n"
    );
    // Rewriting the canonical form does not change it.
    let (code, again, _) = run_with(&["canon", "-"], out.as_bytes());
    assert_eq!(code, 0);
    assert_eq!(again, out);
}

#[test]
fn a_source_file_is_rewritten_in_its_canonical_form() {
    // A canonical source file comes out unchanged; the file is told from
    // the exchange format by its first character.
    let path = format!(
        "{}/../../corpus/mcd/gestpret.fg",
        env!("CARGO_MANIFEST_DIR")
    );
    let (code, out, err) = run(&["canon", &path]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.as_bytes(), std::fs::read(&path).unwrap());
    assert_eq!(err, "");

    // Folded on the standard input, unfolded on the output.
    let folded = b"// g\n@notation merise\nentity A \"A\" { #a; b } // c\n";
    let (code, out, err) = run_with(&["canon", "-"], folded);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "// g\n\n@notation merise\n\nentity A {\n  #a\n  b\n} // c\n"
    );
    let (code, again, _) = run_with(&["canon", "-"], out.as_bytes());
    assert_eq!((code, again), (0, out));

    // Under --json, one object on one line, the text as a string.
    let (code, out, err) = run_with(&["--json", "canon", "-"], folded);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "{\"kind\": \"canonical\", \"file\": \"<stdin>\", \"document\": \
         \"// g\\n\\n@notation merise\\n\\nentity A {\\n  #a\\n  b\\n} // c\\n\"}\n"
    );
    assert_eq!(out.lines().count(), 1);
    let parsed = objects(&out);
    assert_eq!(string(&parsed[0], "kind"), "canonical");

    // A refused source file is not rewritten; its refusals carry an `SRC` code.
    let (code, out, err) = run_with(&["canon", "-"], b"// g\nentity 1a {\n");
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(err.starts_with("<stdin>:2:8: error[SRC009]"), "{err}");
    assert!(err.ends_with("<stdin>: refused (2 errors)\n"), "{err}");
    let (code, out, _) = run_with(&["--json", "--lang", "fr", "canon", "-"], b"entity 1a {\n");
    assert_eq!(code, 1);
    let parsed = objects(&out);
    assert_eq!(parsed.len(), 2);
    assert_eq!(string(&parsed[0], "kind"), "diagnostic");
    assert_eq!(string(&parsed[0], "code"), "SRC009");

    // Blanks and a byte order mark before `{` still mean the exchange format.
    let (code, _, err) = run_with(&["canon", "-"], b"\xef\xbb\xbf \n {\"format\": 1}");
    assert_eq!(code, 1);
    assert!(err.starts_with("<stdin>:"), "{err}");
    assert!(!err.contains("error[SRC"), "{err}");
    let (code, _, err) = run_with(&["canon", "-"], b"[1]");
    assert_eq!(code, 1);
    assert!(!err.contains("error[SRC"), "{err}");
    // The empty file is a source file, and its canonical form is empty.
    let (code, out, err) = run_with(&["canon", "-"], b"");
    assert_eq!((code, out.as_str(), err.as_str()), (0, "", ""));
}

#[test]
fn a_refused_file_is_not_rewritten() {
    let graph = data("refuse-lien-orphelin.graph.json");
    let (code, out, err) = run(&["canon", &graph]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(
        err.ends_with(&format!("{graph}: refused (3 errors)\n")),
        "{err}"
    );

    // A placement is recognised by its `format` key: this one is valid alone,
    // it is refused only when checked against its graph.
    let layout = data("refuse-hors-bord.layout.json");
    let (code, _, err) = run(&["canon", &layout]);
    assert_eq!(code, 0, "{err}");

    // Neither graph nor placement: read as a graph, which says what is missing.
    let (code, out, err) = run_with(&["canon", "-"], b"[1, 2]");
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(err.starts_with("<stdin>:1:1: error["), "{err}");
}

// ------------------------------------------------------------------- check

fn corpus(name: &str) -> String {
    format!("{}/../../corpus/mcd/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// The refused file of the documentation of `check`.
const REFUSED_SOURCE: &[u8] = include_bytes!("../../foregram-source/tests/data/check.fg");

/// An example file of the source format, by name.
fn source_example(name: &str) -> String {
    format!(
        "{}/../foregram-source/tests/data/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn a_well_formed_source_file_exits_zero_with_its_counts() {
    // Elements are counted at every depth, directives in the header only;
    // the singular holds for one.
    let nested = b"@direction right\ngroup G {\n  @layer 1\n  entity A {}\n}\n";
    let (code, out, _) = run_with(&["check", "-"], nested);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "<stdin>: well-formed source (2 elements, 1 directive)\n"
    );
    // The empty file is well formed.
    let (code, out, _) = run_with(&["check", "-"], b"");
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "<stdin>: well-formed source (0 elements, 0 directives)\n"
    );
}

#[test]
fn a_refused_source_file_exits_one_and_says_where() {
    let (code, out, err) = run_with(&["check", "-"], REFUSED_SOURCE);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "<stdin>:4:8: error[SRC009]: identifier `1b`: only ASCII letters, digits and `_`, \
         not starting with a digit\n\
         <stdin>:4:11: error[SRC007]: block not closed before the end of the file\n\
         <stdin>: refused (2 errors)\n"
    );

    // A file of the exchange format is not a source file: no guessing.
    let graph = data("gestpret.graph.json");
    let (code, out, err) = run(&["check", &graph]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert!(err.starts_with(&format!("{graph}:1:1: error[SRC")), "{err}");
}

#[test]
fn every_source_file_is_checked_even_after_a_refusal() {
    let dir = scratch("check-many");
    let bad = dir.join("g.fg").display().to_string();
    std::fs::write(&bad, REFUSED_SOURCE).unwrap();
    let good = corpus("gestpret.fg");
    let (code, out, err) = run(&["check", &bad, &good]);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        format!("{good}: valid Merise CDM (2 entities, 1 association)\n")
    );
    assert!(
        err.ends_with(&format!("{bad}: refused (2 errors)\n")),
        "{err}"
    );

    // An unreadable file weighs more than a refusal, and stops nothing.
    let (code, out, err) = run(&["check", &bad, "absent.fg", &good]);
    assert_eq!(code, 2);
    assert!(out.ends_with("(2 entities, 1 association)\n"), "{out}");
    assert!(err.contains("absent.fg: cannot read: "), "{err}");
}

#[test]
fn check_speaks_french_and_json_with_the_same_codes() {
    let (code, _, err) = run_with(&["--lang", "fr", "check", "-"], REFUSED_SOURCE);
    assert_eq!(code, 1);
    let nb = '\u{a0}';
    assert_eq!(
        err,
        format!(
            "<stdin>:4:8: erreur[SRC009]{nb}: identifiant `1b`{nb}: lettres ASCII, chiffres et `_` \
             seulement, sans chiffre en tête\n\
             <stdin>:4:11: erreur[SRC007]{nb}: bloc non fermé avant la fin du fichier\n\
             <stdin>: refusé (2 erreurs)\n"
        )
    );
    let (_, out, _) = run_with(&["--lang", "fr", "check", "-"], b"entity A {}\n");
    assert_eq!(
        out,
        "<stdin>: source bien formée (1 élément, 0 directive)\n"
    );

    // Under --json: one `valid` object per well-formed file, one `diagnostic`
    // per refusal, one `error` per unreadable file, the same in every
    // language but `text`.
    let dir = scratch("check-json");
    let bad = dir.join("g.fg").display().to_string();
    std::fs::write(&bad, REFUSED_SOURCE).unwrap();
    let call = ["check", &corpus("gestpret.fg"), &bad, "absent.fg"];
    let (en_code, en, en_err) = run(&[&["--json"][..], &call].concat());
    let (fr_code, fr, _) = run(&[&["--json", "--lang", "fr"][..], &call].concat());
    assert_eq!((en_code, fr_code), (2, 2));
    assert_eq!(en_err, "");
    let all = objects(&en);
    let kinds: Vec<String> = all.iter().map(|o| string(o, "kind")).collect();
    assert_eq!(kinds, ["valid", "diagnostic", "diagnostic", "error"]);
    assert_eq!(string(&all[0], "key"), "cli.valid-merise");
    assert_eq!(string(&all[1], "code"), "SRC009");
    let strip = |stream: &str| -> Vec<String> {
        stream
            .lines()
            .map(|line| line.split(", \"text\": ").next().unwrap().to_string())
            .collect()
    };
    assert_eq!(strip(&en), strip(&fr));
    assert_ne!(en, fr);
}

#[test]
fn the_documentation_shows_check_as_it_is() {
    let doc = std::fs::read_to_string(format!(
        "{}/../../docs/source-format.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let source = std::str::from_utf8(REFUSED_SOURCE).unwrap();
    assert!(doc.contains(&format!("```\n{source}```")), "{source}");

    let good = source_example("container.fg");
    let (_, out, _) = run(&["check", &good]);
    let out = out.replace(&good, "container.fg");
    assert!(doc.contains(&format!("```\n{out}```")), "{out}");

    let bad = source_example("check.fg");
    let (_, _, err) = run(&["check", &bad]);
    let err = err.replace(&bad, "check.fg");
    assert!(doc.contains(&format!("```\n{err}```")), "{err}");

    let (_, out, _) = run_with(&["--json", "check", "-"], REFUSED_SOURCE);
    assert!(doc.contains(&format!("```json\n{out}```")), "{out}");

    // Each refused example file, with what `check` says of it, under the
    // file itself; the tests of the reader hold the list of these files.
    let section = doc.split("\n## Example files\n").nth(1).unwrap();
    let dir = format!(
        "{}/../foregram-source/tests/data",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("refuse-"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 18);
    for name in names {
        let path = source_example(&name);
        let (code, out, err) = run(&["check", &path]);
        assert_eq!((code, out.as_str()), (1, ""), "{name}");
        let err = err.replace(&path, &name);
        let after = section.split(&format!("`{name}`")).nth(1).unwrap();
        assert_eq!(after.split("```\n").nth(3), Some(err.as_str()), "{name}");
    }
}

// ------------------------------------------------------------- notation

/// The refused file of the section on `check` of the Merise notation.
const REFUSED_CDM: &[u8] = include_bytes!("../../foregram-merise/tests/data/check.fg");

/// An example file of the Merise notation, by name.
fn merise_example(name: &str) -> String {
    format!(
        "{}/../foregram-merise/tests/data/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn every_notation_the_format_knows_is_read_by_check() {
    // `check` reads `merise`; a notation added to the format needs its
    // reader here, or its files would pass as merely well formed.
    assert_eq!(foregram_source::NOTATIONS, ["merise"]);
}

#[test]
fn a_file_that_declares_merise_is_read_by_the_notation() {
    let names = [
        "commande.fg",
        "employe.fg",
        "gestpret.fg",
        "interpreteur_wl.fg",
    ];
    let paths: Vec<String> = names.iter().map(|n| corpus(n)).collect();
    let args: Vec<&str> = ["check"]
        .into_iter()
        .chain(paths.iter().map(String::as_str))
        .collect();
    let (code, out, err) = run(&args);
    assert_eq!(code, 0, "{err}");
    assert_eq!(err, "");
    let counts = [
        "10 entities, 9 associations",
        "2 entities, 4 associations",
        "2 entities, 1 association",
        "11 entities, 4 associations",
    ];
    let expected: String = paths
        .iter()
        .zip(counts)
        .map(|(p, c)| format!("{p}: valid Merise CDM ({c})\n"))
        .collect();
    assert_eq!(out, expected);

    // The singular holds for one, and for none in French.
    let one = b"@notation merise\nentity A { #id }\n";
    let (_, out, _) = run_with(&["check", "-"], one);
    assert_eq!(
        out,
        "<stdin>: valid Merise CDM (1 entity, 0 associations)\n"
    );
    let (_, out, _) = run_with(&["--lang", "fr", "check", "-"], one);
    assert_eq!(
        out,
        "<stdin>: MCD Merise valide (1 entité, 0 association)\n"
    );

    // Without `@notation`, the same file is only well formed.
    let (code, out, _) = run_with(&["check", "-"], b"entity A { nom }\n");
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "<stdin>: well-formed source (1 element, 0 directives)\n"
    );
}

#[test]
fn a_refused_cdm_exits_one_with_every_refusal() {
    let (code, out, err) = run_with(&["check", "-"], REFUSED_CDM);
    assert_eq!((code, out.as_str()), (1, ""));
    let codes: Vec<&str> = err
        .lines()
        .filter_map(|l| l.split("error[").nth(1))
        .map(|rest| &rest[..6])
        .collect();
    assert_eq!(codes, ["MER009", "MER007", "MER010"]);
    assert!(err.ends_with("<stdin>: refused (3 errors)\n"), "{err}");

    // A file refused by the format is not read by the notation.
    let (code, _, err) = run_with(&["check", "-"], b"@notation merise\nentity 1A { nom }\n");
    assert_eq!(code, 1);
    assert!(
        err.contains("error[SRC009]") && !err.contains("MER"),
        "{err}"
    );

    // An unknown notation is refused by the format.
    let (code, _, err) = run_with(&["check", "-"], b"@notation merisse\nentity A {}\n");
    assert_eq!(code, 1);
    assert!(err.starts_with("<stdin>:1:11: error[SRC016]: "), "{err}");

    // So is an unknown direction, under any notation or none.
    let (code, _, err) = run_with(&["check", "-"], b"@direction sideways\nentity A {}\n");
    assert_eq!(code, 1);
    assert!(err.starts_with("<stdin>:1:12: error[SRC017]: "), "{err}");

    // Under --json and in French: same codes, same positions.
    let (_, en, _) = run_with(&["--json", "check", "-"], REFUSED_CDM);
    let (_, fr, _) = run_with(&["--json", "--lang", "fr", "check", "-"], REFUSED_CDM);
    let strip = |stream: &str| -> Vec<String> {
        stream
            .lines()
            .map(|line| line.split(", \"text\": ").next().unwrap().to_string())
            .collect()
    };
    assert_eq!(strip(&en), strip(&fr));
    assert_ne!(en, fr);
    let (_, out, _) = run_with(
        &["--json", "check", "-"],
        b"@notation merise\nentity A { #id }\n",
    );
    let all = objects(&out);
    assert_eq!(string(&all[0], "kind"), "valid");
    assert_eq!(string(&all[0], "key"), "cli.valid-merise");
}

#[test]
fn the_merise_documentation_shows_check_as_it_is() {
    let doc = std::fs::read_to_string(format!(
        "{}/../../docs/merise.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let good = corpus("gestpret.fg");
    let (_, out, _) = run(&["check", &good]);
    let out = out.replace(&good, "gestpret.fg");
    assert!(doc.contains(&format!("```\n{out}```")), "{out}");

    let bad = merise_example("check.fg");
    let (_, _, err) = run(&["check", &bad]);
    let err = err.replace(&bad, "check.fg");
    assert!(doc.contains(&format!("```\n{err}```")), "{err}");

    let (_, out, _) = run_with(&["--json", "check", "-"], REFUSED_CDM);
    assert!(doc.contains(&format!("```json\n{out}```")), "{out}");

    // Each refused example file, with what `check` says of it; the tests of
    // the notation hold the list of these files.
    let section = doc.split("\n## Example files\n").nth(1).unwrap();
    let dir = format!(
        "{}/../foregram-merise/tests/data",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("refuse-"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 13);
    for name in names {
        let path = merise_example(&name);
        let (code, out, err) = run(&["check", &path]);
        assert_eq!((code, out.as_str()), (1, ""), "{name}");
        let err = err.replace(&path, &name);
        let after = section.split(&format!("`{name}`")).nth(1).unwrap();
        assert_eq!(after.split("```\n").nth(3), Some(err.as_str()), "{name}");
    }
}

/// Whether this build holds the CJK font.
const CJK: bool = cfg!(feature = "cjk");
/// The refusal of a CJK character in a file that declares no language.
const MISSING: &str = if CJK { "FNT002" } else { "FNT003" };

/// The file of the section on `check` of the Merise notation that shows the
/// embedded fonts at work.
const FONT_CDM: &str =
    "@notation merise\n\nentity CLIENT \"Client 客户 ก\" {\n  #numéro\n  \"pre\\u{301}nom\"\n}\n";

#[test]
fn a_character_the_font_does_not_draw_is_refused_where_it_stands() {
    let doc = std::fs::read_to_string(format!(
        "{}/../../docs/merise.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert!(doc.contains(&format!("```\n{FONT_CDM}```")));
    let dir = scratch("font");
    let path = dir.join("font.fg");
    std::fs::write(&path, FONT_CDM).unwrap();
    let path = path.to_str().unwrap();
    let (code, out, err) = run(&["check", path]);
    assert_eq!((code, out.as_str()), (1, ""));
    let err = err.replace(path, "font.fg");
    if CJK {
        assert!(doc.contains(&format!("```\n{err}```")), "{err}");
    }

    // In French and as JSON: the same codes at the same places.
    let (_, _, fr) = run_with(&["--lang", "fr", "check", "-"], FONT_CDM.as_bytes());
    assert!(
        fr.starts_with(&format!(
            "<stdin>:3:23: erreur[{MISSING}]\u{a0}: le caractère U+5BA2 demande la police CJK, "
        )),
        "{fr}"
    );
    let (_, out, _) = run_with(&["--json", "check", "-"], FONT_CDM.as_bytes());
    let places: Vec<(String, String)> = objects(&out)
        .iter()
        .map(|o| {
            (
                string(o, "key"),
                format!("{:?}", (field(o, "line"), field(o, "col"))),
            )
        })
        .collect();
    assert_eq!(places.len(), 3);
    assert_eq!(places[0].0, MISSING);
    assert_eq!(places[1].0, "FNT006");
    assert_eq!(places[2].0, "FNT001.combining");

    // They come with the refusals of the notation, in the order of the file.
    let mixed = "@notation merise\nassociation X \"ب\" { A 0,n }\nentity A \"日\" { #id }\n";
    let (code, _, err) = run_with(&["check", "-"], mixed.as_bytes());
    assert_eq!(code, 1);
    let codes: Vec<&str> = err
        .lines()
        .filter_map(|l| l.split("error[").nth(1))
        .map(|rest| &rest[..6])
        .collect();
    assert_eq!(codes, ["MER007", "FNT006", MISSING], "{err}");
    assert!(
        err.contains(
            "<stdin>:2:16: error[FNT006]: the Arabic script is not drawn, first at character U+0628: "
        ),
        "{err}"
    );

    // A script that is not drawn is told once in the file, whatever the
    // number of its characters and of the texts that hold some.
    let scripts = "@notation merise\nentity A \"مرحبا\" {\n  #שלום\n  \"ab नमस्ते\"\n  ไทย\n  \"سلام, שלום\"\n}\n";
    let (code, _, err) = run_with(&["check", "-"], scripts.as_bytes());
    assert_eq!(code, 1);
    let told: Vec<&str> = err
        .lines()
        .filter_map(|line| line.split_once(" script is not drawn"))
        .filter_map(|(head, _)| head.strip_prefix("<stdin>:"))
        .collect();
    assert_eq!(
        told,
        [
            "2:11: error[FNT006]: the Arabic",
            "3:4: error[FNT006]: the Hebrew",
            "4:7: error[FNT006]: the Devanagari",
            "5:3: error[FNT006]: the Thai",
        ],
        "{err}"
    );

    // Only the texts the drawing shows are checked: a link target is an
    // identifier, refused by the format if unknown, not once more here; an
    // attribute is not drawn; a file without notation is not drawn at all.
    let (code, _, err) = run_with(
        &["check", "-"],
        "@notation merise\nentity A { #id; @note \"日\" }\nassociation R { A 0,n; \"日\" 1,1 }\n"
            .as_bytes(),
    );
    assert_eq!(code, 1);
    assert!(!err.contains("FNT"), "{err}");
    assert!(err.contains("error[SRC015]"), "{err}");
    let (code, _, _) = run_with(&["check", "-"], "entity A \"日\" { 本 }\n".as_bytes());
    assert_eq!(code, 0);
}

// ----------------------------------------------------------------- metrics

#[test]
fn metrics_are_written_one_line_per_measure() {
    let graph = data("components.graph.json");
    let layout = data("components.layout.json");
    let (code, out, err) = run(&["metrics", &graph, &layout]);
    assert_eq!(code, 0, "{err}");
    let mut lines = out.lines();
    assert_eq!(
        lines.next(),
        Some(format!("{layout}: metrics of graph \"components\" (engine hand 1)").as_str())
    );
    assert_eq!(lines.next(), Some("  crossings: 0"));
    assert!(out.contains("\n  bends: 2\n"), "{out}");
    assert!(lines.all(|line| line.starts_with("  ")), "{out}");
}

#[test]
fn a_layout_that_does_not_fit_its_graph_is_not_measured() {
    let graph = data("gestpret.graph.json");
    let good = data("gestpret.layout.json");
    let bad = data("refuse-hors-bord.layout.json");
    let (code, out, err) = run(&["metrics", &graph, &bad, &good]);
    assert_eq!(code, 1);
    assert!(!out.contains(&bad), "{out}");
    assert!(out.starts_with(&format!("{good}: metrics of")), "{out}");
    assert!(
        err.ends_with(&format!("{bad}: refused (5 errors)\n")),
        "{err}"
    );
}

// ------------------------------------------------------------------ render

#[test]
fn an_svg_is_the_one_of_the_renderer() {
    let dir = scratch("render-svg");
    let graph = data("components.graph.json");
    let layout = data("components.layout.json");
    let out_path = dir.join("components.svg");
    let out_file = out_path.display().to_string();
    let (code, out, err) = run(&["render", &graph, &layout, &out_file]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        format!("{layout}: rendered into {out_file}, graph \"components\" (engine hand 1)\n")
    );
    assert_eq!(std::fs::read(&out_path).unwrap(), golden("components.svg"));
}

#[test]
fn a_png_is_written_at_the_scale_asked() {
    let dir = scratch("render-png");
    let graph = data("gestpret.graph.json");
    let layout = data("gestpret.layout.json");
    let mut sizes = Vec::new();
    for scale in ["1", "2"] {
        let out_path = dir.join(format!("gestpret-{scale}.png"));
        let out_file = out_path.display().to_string();
        let (code, _, err) = run(&["render", &graph, &layout, &out_file, "--scale", scale]);
        assert_eq!(code, 0, "{err}");
        let png = std::fs::read(&out_path).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // Width from the IHDR header, big-endian.
        sizes.push(u32::from_be_bytes(png[16..20].try_into().unwrap()));
    }
    assert_eq!(sizes[1], 2 * sizes[0]);

    // An out-of-range scale is a refusal of the rendering, nothing is written.
    let out_path = dir.join("trop.png");
    let out_file = out_path.display().to_string();
    let (code, _, err) = run(&["render", &graph, &layout, &out_file, "--scale", "9"]);
    assert_eq!(code, 1);
    assert!(err.contains("error[DRW001]"), "{err}");
    assert!(!out_path.exists());
}

#[test]
fn a_refused_layout_is_not_drawn() {
    let dir = scratch("render-refused");
    let out_path = dir.join("x.svg");
    let out_file = out_path.display().to_string();
    let graph = data("gestpret.graph.json");
    let layout = data("refuse-hors-bord.layout.json");
    let (code, _, _) = run(&["render", &graph, &layout, &out_file]);
    assert_eq!(code, 1);
    assert!(!out_path.exists());
}

// -------------------------------------------------------------------- draw

/// The models of the corpus, with what `draw` counts in them.
const DRAWN: [(&str, &str); 4] = [
    ("commande", "10 entities, 9 associations"),
    ("employe", "2 entities, 4 associations"),
    ("gestpret", "2 entities, 1 association"),
    ("interpreteur_wl", "11 entities, 4 associations"),
];

/// The golden image of a model: it changes with the look and with the
/// engine, and is then read back at the image before it is recorded again.
fn drawn(name: &str) -> Vec<u8> {
    let dir = env!("CARGO_MANIFEST_DIR");
    std::fs::read(format!("{dir}/tests/drawn/{name}.svg")).unwrap()
}

/// The width and the height a PNG declares, big-endian in its IHDR.
fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let at = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
    (at(16), at(20))
}

#[test]
fn the_models_of_the_corpus_are_drawn_as_recorded() {
    let dir = scratch("draw-svg");
    for (name, counts) in DRAWN {
        let file = corpus(&format!("{name}.fg"));
        let image = dir.join(format!("{name}.svg"));
        let path = image.display().to_string();
        let (code, out, err) = run(&["draw", &file, &path]);
        assert_eq!((code, err.as_str()), (0, ""), "{name}");
        assert_eq!(out, format!("{file}: drawn into {path} ({counts})\n"));
        // Compared without the texts, which an `assert_eq!` would pour out.
        assert!(std::fs::read(&image).unwrap() == drawn(name), "{name}");
    }
    let golden = format!("{}/tests/drawn", env!("CARGO_MANIFEST_DIR"));
    // The model in Japanese and the one with emoji, each its file and its
    // image, have a test of their own.
    assert_eq!(std::fs::read_dir(golden).unwrap().count(), DRAWN.len() + 4);
}

#[test]
fn a_png_is_drawn_at_the_scale_asked() {
    let dir = scratch("draw-png");
    let file = corpus("gestpret.fg");
    let draw = |name: &str, scale: &[&str]| {
        let image = dir.join(name);
        let path = image.display().to_string();
        let (code, _, err) = run(&[&["draw", &file, &path], scale].concat());
        (code, err, std::fs::read(&image).ok())
    };
    // The view of the SVG, 288.98 × 295.20 px, to the nearest pixel; 1 by default.
    let (code, _, one) = draw("one.png", &[]);
    assert_eq!((code, png_size(&one.unwrap())), (0, (289, 295)));
    let (code, _, three) = draw("three.png", &["--scale", "3"]);
    assert_eq!((code, png_size(&three.unwrap())), (0, (867, 886)));

    // Out of range, it is a refusal of the rendering, under the name of the
    // image: nothing is written, and an image already there is left.
    std::fs::write(dir.join("kept.png"), "before").unwrap();
    for (name, left) in [("none.png", None), ("kept.png", Some(b"before".to_vec()))] {
        let (code, err, image) = draw(name, &["--scale", "9"]);
        assert_eq!((code, image), (1, left), "{name}");
        assert!(err.contains(&format!("{name}: error[DRW001]: ")), "{err}");
    }
    // An SVG has no pixels of its own: the scale changes nothing to it.
    let (code, _, svg) = draw("g.svg", &["--scale", "3"]);
    assert_eq!(code, 0);
    assert!(svg.unwrap() == drawn("gestpret"));
}

#[test]
fn a_refused_file_is_not_drawn_and_says_what_check_says() {
    let dir = scratch("draw-refused");
    let image = dir.join("x.svg");
    let path = image.display().to_string();
    let unknown = b"@notation merisse\n";
    let sources = [REFUSED_SOURCE, REFUSED_CDM, FONT_CDM.as_bytes(), unknown];
    for source in sources {
        for mode in [&[][..], &["--json"]] {
            let checked = run_with(&[mode, &["check", "-"]].concat(), source);
            let refused = run_with(&[mode, &["draw", "-", &path]].concat(), source);
            assert_eq!(refused, checked);
            assert_eq!(refused.0, 1);
        }
        assert!(!image.exists());
    }

    // What only the lowering sees, past a file `check` accepts: refused at
    // the element.
    let long = "A".repeat(256);
    let source = format!("@notation merise\n\nentity {long} {{ #id }}\n");
    assert_eq!(run_with(&["check", "-"], source.as_bytes()).0, 0);
    let (code, _, err) = run_with(&["draw", "-", &path], source.as_bytes());
    assert_eq!(code, 1);
    assert!(err.starts_with("<stdin>:3:1: error[SCH007]: "), "{err}");
    assert!(!image.exists());
}

#[test]
fn a_file_without_a_notation_is_checked_but_not_drawn() {
    let dir = scratch("draw-plain");
    let file = dir.join("plain.fg").display().to_string();
    let path = dir.join("plain.svg").display().to_string();
    std::fs::write(&file, "entity MEMBRE { #id }\n").unwrap();
    assert_eq!(run(&["check", &file]).0, 0);
    let (code, out, err) = run(&["draw", &file, &path]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(!std::path::Path::new(&path).exists());
    let doc = merise_doc();
    let err = err.replace(&file, "plain.fg");
    assert!(doc.contains(&format!("```\n{err}```")), "{err}");
    let (_, _, fr) = run(&["--lang", "fr", "draw", &file, &path]);
    assert!(
        fr.contains(":1:1: erreur[SRC018]\u{a0}: pas de `@notation`"),
        "{fr}"
    );
}

fn merise_doc() -> String {
    let dir = env!("CARGO_MANIFEST_DIR");
    std::fs::read_to_string(format!("{dir}/../../docs/merise.md")).unwrap()
}

#[test]
fn draw_is_documented_and_says_the_same_as_json() {
    let dir = scratch("draw-json");
    let file = corpus("gestpret.fg");
    let path = dir.join("gestpret.svg").display().to_string();
    let (_, text, _) = run(&["draw", &file, &path]);
    let shown = text
        .replace(&file, "gestpret.fg")
        .replace(&path, "gestpret.svg");
    assert!(
        merise_doc().contains(&format!("```\n{shown}```")),
        "{shown}"
    );

    let (code, out, err) = run(&["--json", "draw", &file, &path]);
    assert_eq!((code, err.as_str()), (0, ""));
    let all = objects(&out);
    assert_eq!(all.len(), 1);
    assert_eq!(keys(&all[0]), ["kind", "file", "key", "args", "text"]);
    assert_eq!(string(&all[0], "kind"), "rendered");
    assert_eq!(string(&all[0], "file"), file);
    assert_eq!(string(&all[0], "key"), "cli.drawn");
    assert_eq!(string(&all[0], "text"), text.trim_end());
}

#[test]
fn a_drawing_takes_its_title_from_its_file_and_its_direction_from_the_header() {
    let dir = scratch("draw-title");
    let source = std::fs::read_to_string(corpus("gestpret.fg")).unwrap();
    let draw = |name: &str, source: &str| {
        let file = dir.join(name).display().to_string();
        let image = dir.join("out.svg");
        std::fs::write(&file, source).unwrap();
        let (code, _, err) = run(&["draw", &file, &image.display().to_string()]);
        assert_eq!(code, 0, "{err}");
        std::fs::read_to_string(image).unwrap()
    };
    // The directory and the extension do not count, only the name.
    let same = draw("gestpret.fg", &source);
    assert!(same.as_bytes() == drawn("gestpret"));
    let other = draw("prêts & retours.v2.fg", &source);
    let title = "<title>prêts &amp; retours.v2</title>";
    assert_eq!(other, same.replacen("<title>gestpret</title>", title, 1));

    let image = dir.join("stdin.svg");
    let path = image.display().to_string();
    let (code, out, _) = run_with(&["draw", "-", &path], source.as_bytes());
    assert_eq!(code, 0);
    assert!(out.starts_with("<stdin>: drawn into "), "{out}");
    let piped = std::fs::read_to_string(&image).unwrap();
    assert!(piped.contains("<title>stdin</title>"));

    // `@direction` reaches the layout: the drawing is another one.
    assert!(!source.contains("@direction down"));
    let down = source.replace("@notation merise\n", "@notation merise\n@direction down\n");
    let down = draw("gestpret.fg", &down.replace("@direction right\n", ""));
    assert_ne!(down, same);
}

/// The model in Japanese the documentation shows.
const JAPANESE: &str = include_str!("drawn/juchu.fg");

#[test]
fn a_model_in_japanese_is_drawn_in_the_language_it_declares() {
    assert!(merise_doc().contains(&format!("```\n{JAPANESE}```")));
    let dir = scratch("draw-cjk");
    let file = dir.join("juchu.fg").display().to_string();
    let image = dir.join("juchu.svg");
    let path = image.display().to_string();
    let draw = |source: &str| {
        std::fs::write(&file, source).unwrap();
        run(&["draw", &file, &path])
    };
    if !CJK {
        // A build without the font refuses the first character, and says why.
        let (code, _, err) = draw(JAPANESE);
        assert_eq!(code, 1);
        assert_eq!(err.matches("error[").count(), 1, "{err}");
        assert!(err.contains(":4:18: error[FNT003]: "), "{err}");
        assert!(!image.exists());
        return;
    }
    let (code, _, err) = draw(JAPANESE);
    assert_eq!(code, 0, "{err}");
    let japanese = std::fs::read(&image).unwrap();
    assert!(japanese == drawn("juchu"), "tests/drawn/juchu.svg differs");
    // Another language draws other forms.
    let (code, _, _) = draw(&JAPANESE.replace("@lang ja", "@lang zh-Hant"));
    assert_eq!(code, 0);
    assert_ne!(std::fs::read(&image).unwrap(), japanese);
    // Without the directive, one refusal, at the first character.
    let (code, _, err) = draw(&JAPANESE.replace("@lang ja\n", ""));
    assert_eq!(code, 1);
    assert_eq!(err.matches("error[").count(), 1, "{err}");
    assert!(err.contains(":3:18: error[FNT002]: "), "{err}");
    // A PNG too.
    let png = dir.join("juchu.png").display().to_string();
    std::fs::write(&file, JAPANESE).unwrap();
    assert_eq!(run(&["draw", &file, &png, "--scale", "2"]).0, 0);
}

/// The model with emoji the documentation shows.
const EMOJI: &str = include_str!("drawn/livraison.fg");

#[test]
fn a_model_with_emoji_is_drawn_in_colour_or_in_the_ink() {
    assert!(merise_doc().contains(&format!("```\n{EMOJI}```")));
    let dir = scratch("draw-emoji");
    let file = dir.join("livraison.fg").display().to_string();
    let image = dir.join("livraison.svg");
    let path = image.display().to_string();
    let draw = |source: &str| {
        std::fs::write(&file, source).unwrap();
        run(&["draw", &file, &path])
    };
    if !cfg!(feature = "emoji") {
        // A build without the fonts refuses the first emoji, and says why.
        let (code, _, err) = draw(EMOJI);
        assert_eq!(code, 1);
        assert_eq!(err.matches("error[").count(), 1, "{err}");
        assert!(err.contains(":3:23: error[FNT005]: "), "{err}");
        assert!(!image.exists());
        return;
    }
    let (code, _, err) = draw(EMOJI);
    assert_eq!(code, 0, "{err}");
    let color = std::fs::read(&image).unwrap();
    assert!(
        color == drawn("livraison"),
        "tests/drawn/livraison.svg differs"
    );
    // In the ink, but for the two that ask for their colours.
    let mono = EMOJI.replacen('\n', "\n@emoji mono\n", 1);
    let (code, _, err) = draw(&mono);
    assert_eq!(code, 0, "{err}");
    let svg = std::fs::read_to_string(&image).unwrap();
    assert_eq!(svg.matches("<g id=\"emoji-mono-").count(), 5);
    assert!(svg.contains("<g id=\"emoji-26a0\">") && svg.contains("<g id=\"emoji-31-20e3\">"));
    // An emoji the ink has not is refused where it stands.
    let (code, _, err) = draw(&mono.replace("poids", "\"poids 🫩\""));
    assert_eq!(code, 1);
    assert!(
        err.contains(":18:10: error[FNT004]: the monochrome emoji font "),
        "{err}"
    );
    // A PNG too.
    let png = dir.join("livraison.png").display().to_string();
    std::fs::write(&file, EMOJI).unwrap();
    assert_eq!(run(&["draw", &file, &png, "--scale", "2"]).0, 0);
}

#[test]
fn an_empty_model_is_an_empty_sheet() {
    let dir = scratch("draw-empty");
    let path = dir.join("void.png").display().to_string();
    let (code, out, err) = run_with(&["draw", "-", &path], b"@notation merise\n");
    assert_eq!(code, 0, "{err}");
    assert!(out.ends_with(" (0 entities, 0 associations)\n"), "{out}");
    assert_eq!(png_size(&std::fs::read(&path).unwrap()), (20, 20));
}

#[test]
fn a_file_that_cannot_be_read_or_an_image_that_cannot_be_written_exits_two() {
    let dir = scratch("draw-io");
    let inside = dir.join("absent").join("g.svg").display().to_string();
    let (code, out, err) = run(&["draw", &corpus("gestpret.fg"), &inside]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(
        err.starts_with(&format!("{inside}: cannot write: ")),
        "{err}"
    );
    let path = dir.join("g.svg").display().to_string();
    let (code, _, err) = run(&["draw", "absent.fg", &path]);
    assert_eq!(code, 2);
    assert!(err.starts_with("absent.fg: cannot read: "), "{err}");
}

// ---------------------------------------------------------- standard input

#[test]
fn a_file_named_dash_is_the_standard_input() {
    let graph = std::fs::read(data("components.graph.json")).unwrap();
    let layout = data("components.layout.json");
    let (code, out, err) = run_with(&["validate", "-", &layout], &graph);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with("<stdin>: valid graph (4 nodes, 3 edges)\n"),
        "{out}"
    );

    let dir = scratch("render-stdin");
    let out_path = dir.join("components.svg");
    let out_file = out_path.display().to_string();
    let (code, _, err) = run_with(&["render", "-", &layout, &out_file], &graph);
    assert_eq!(code, 0, "{err}");
    assert_eq!(std::fs::read(&out_path).unwrap(), golden("components.svg"));

    // Refused, standard input is named.
    let (code, _, err) = run_with(&["validate", "-"], b"{");
    assert_eq!(code, 1);
    assert!(err.ends_with("<stdin>: refused (1 error)\n"), "{err}");
}

#[test]
fn the_standard_input_is_read_once_per_call() {
    let (code, out, err) = run(&["validate", "-", "-"]);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(err.starts_with("usage: foregram "), "{err}");
}

// --------------------------------------------------------------- the call

#[test]
fn lang_chooses_english_or_french_and_refuses_any_other() {
    let graph = data("gestpret.graph.json");
    let (code, out, _) = run(&["--lang", "en", "validate", &graph]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("{graph}: valid graph (3 nodes, 2 edges)\n"));
    let (code, out, _) = run(&["--lang", "fr", "validate", &graph]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("{graph}: graphe valide (3 nœuds, 2 liens)\n"));

    // Without `--lang`, English, whatever the system language.
    let english = Command::new(env!("CARGO_BIN_EXE_foregram"))
        .args(["validate", &graph])
        .env("LANG", "fr_FR.UTF-8")
        .env("LC_ALL", "fr_FR.UTF-8")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(english.stdout).unwrap(),
        format!("{graph}: valid graph (3 nodes, 2 edges)\n")
    );

    for lang in ["de", "FR", "fr-FR", ""] {
        let (code, out, err) = run(&["--lang", lang, "validate", &graph]);
        assert_eq!(code, 2);
        assert_eq!(out, "");
        assert_eq!(
            err,
            format!("unknown language `{lang}`: the catalogues are `en` and `fr`\n")
        );
    }
    let (code, _, err) = run(&["--lang", "fr", "--help"]);
    assert_eq!(code, 0);
    assert_eq!(err, "");
    let (_, out, _) = run(&["--lang", "fr", "--help"]);
    assert!(out.starts_with("usage\u{a0}: foregram [--lang"), "{out}");
}

#[test]
fn french_takes_the_singular_for_zero_and_one() {
    let graph = |nodes: usize| {
        let nodes: Vec<String> = (0..nodes)
            .map(|i| format!("{{\"id\": \"n{i}\", \"width\": 1, \"height\": 1}}"))
            .collect();
        format!(
            "{{\"format\": \"foregram-graph\", \"version\": 2, \"name\": \"g\",              \"nodes\": [{}], \"edges\": []}}",
            nodes.join(", ")
        )
    };
    for (nodes, en, fr) in [
        (0, "(0 nodes, 0 edges)", "(0 nœud, 0 lien)"),
        (1, "(1 node, 0 edges)", "(1 nœud, 0 lien)"),
        (2, "(2 nodes, 0 edges)", "(2 nœuds, 0 lien)"),
    ] {
        let text = graph(nodes);
        let (_, out, _) = run_with(&["validate", "-"], text.as_bytes());
        assert_eq!(out, format!("<stdin>: valid graph {en}\n"));
        let (_, out, _) = run_with(&["--lang", "fr", "validate", "-"], text.as_bytes());
        assert_eq!(out, format!("<stdin>: graphe valide {fr}\n"));
    }
}

#[test]
fn a_refusal_reads_in_french_with_the_same_code_and_position() {
    let graph = data("refuse-lien-orphelin.graph.json");
    let (code, _, err) = run(&["--lang", "fr", "validate", &graph]);
    assert_eq!(code, 1);
    let nb = '\u{a0}';
    assert_eq!(
        err,
        format!(
            "{graph}:7:5: erreur[GPH001]{nb}: identifiant de nœud «{nb}A{nb}» déjà employé (ligne 6)\n\
             {graph}:7:5: erreur[SCH008]{nb}: nœud «{nb}A{nb}»{nb}: `height`{nb}: 0 hors de l'intervalle de 1 à 1000000000\n\
             {graph}:10:5: erreur[GPH003]{nb}: lien «{nb}e1{nb}»{nb}: `target` désigne le nœud «{nb}B{nb}», qui n'existe pas\n\
             {graph}: refusé (3 erreurs)\n"
        )
    );
}

#[test]
fn the_documentation_shows_a_french_refusal_as_it_is() {
    let graph = data("refuse-lien-orphelin.graph.json");
    let (_, _, err) = run(&["--lang", "fr", "validate", &graph]);
    let line = err.lines().find(|l| l.contains("[GPH003]")).unwrap();
    let line = line.replace(&graph, "example.graph.json");
    let doc = std::fs::read_to_string(format!(
        "{}/../../docs/exchange-format.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert!(doc.contains(&format!("\n{line}\n")), "{line}");
}

#[test]
fn the_json_stream_is_the_same_in_every_language_but_its_text() {
    let graph = data("gestpret.graph.json");
    let calls: [&[&str]; 4] = [
        &["validate", &data("refuse-lien-orphelin.graph.json")],
        &[
            "validate",
            &graph,
            &data("gestpret.layout.json"),
            &data("refuse-hors-bord.layout.json"),
        ],
        &[
            "metrics",
            &data("components.graph.json"),
            &data("components.layout.json"),
        ],
        &["validate", "absent.json"],
    ];
    for call in calls {
        let (en_code, en, _) = run(&[&["--json"], call].concat());
        let (fr_code, fr, _) = run(&[&["--json", "--lang", "fr"], call].concat());
        assert_eq!(en_code, fr_code);
        let strip = |stream: &str| -> Vec<String> {
            stream
                .lines()
                .map(|line| line.split(", \"text\": ").next().unwrap().to_string())
                .collect()
        };
        assert_eq!(strip(&en), strip(&fr), "{call:?}");
        assert_ne!(en, fr, "{call:?}");
        assert!(objects(&fr).iter().all(|o| !string(o, "text").is_empty()));
    }
}

#[test]
fn a_wrong_call_exits_two_with_the_usage() {
    for args in [
        &[][..],
        &["validate"],
        &["check"],
        &["check", "-", "-"],
        &["canon"],
        &["canon", "a", "b"],
        &["metrics", "g"],
        &["render", "g", "l"],
        &["render", "g", "l", "out.pdf"],
        &["render", "g", "l", "out.png", "--scale", "deux"],
        &["draw", "a.fg"],
        &["draw", "a.fg", "out.pdf"],
        &["draw", "a.fg", "out"],
        &["draw", "a.fg", "-"],
        &["draw", "a.fg", "out.png", "--scale"],
        &["draw", "a.fg", "out.png", "--scale", "2.5"],
        &["draw", "a.fg", "out.png", "--size", "2"],
        &["graphml", "x"],
        &["--lang"],
        &["--help", "x"],
    ] {
        let (code, out, err) = run(args);
        assert_eq!(code, 2, "{args:?}");
        assert_eq!(out, "");
        assert!(
            err.starts_with("usage: foregram [--lang"),
            "{args:?} : {err}"
        );
    }
}

#[test]
fn help_and_version_exit_zero() {
    let (code, out, _) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("usage: foregram [--lang"));
    let (code, out, _) = run(&["--version"]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("foregram {}\n", env!("CARGO_PKG_VERSION")));
}

// -------------------------------------------------------------------- JSON

/// Every line of the stream, read back by the library's strict reader:
/// what a program will read.
fn objects(out: &str) -> Vec<Value> {
    out.lines()
        .map(|line| json::parse(line.as_bytes()).unwrap_or_else(|d| panic!("{line} : {d}")))
        .collect()
}

/// The value of a member of the object.
fn field<'a>(value: &'a Value, key: &str) -> &'a Kind {
    let Kind::Object(members) = &value.kind else {
        panic!("pas un objet : {value:?}");
    };
    &members.iter().find(|m| m.key == key).unwrap().value.kind
}

fn string(value: &Value, key: &str) -> String {
    match field(value, key) {
        Kind::Str(text) => text.clone(),
        other => panic!("{key} : {other:?}"),
    }
}

/// The keys of the object, in written order.
fn keys(value: &Value) -> Vec<&str> {
    let Kind::Object(members) = &value.kind else {
        panic!("pas un objet : {value:?}");
    };
    members.iter().map(|m| m.key.as_str()).collect()
}

#[test]
fn json_results_are_one_object_per_line_on_the_standard_output() {
    let graph = data("gestpret.graph.json");
    let layout = data("gestpret.layout.json");
    let (code, out, err) = run(&["--json", "validate", &graph, &layout]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(err, "");
    let path = json::quote(&graph);
    assert_eq!(
        out.lines().next().unwrap(),
        format!(
            "{{\"kind\": \"valid\", \"file\": {path}, \"key\": \"cli.valid-graph\", \
             \"args\": {{\"path\": {path}, \
             \"nodes\": {{\"key\": \"count.node\", \"args\": {{\"n\": \"3\"}}}}, \
             \"edges\": {{\"key\": \"count.edge\", \"args\": {{\"n\": \"2\"}}}}}}, \
             \"text\": {}}}",
            json::quote(&format!("{graph}: valid graph (3 nodes, 2 edges)"))
        )
    );
    let all = objects(&out);
    assert_eq!(all.len(), 2);
    assert_eq!(string(&all[1], "kind"), "valid");
    assert_eq!(string(&all[1], "file"), layout);
    assert_eq!(string(&all[1], "key"), "cli.valid-layout");
}

#[test]
fn json_refusals_carry_code_place_key_arguments_and_sentence() {
    let graph = data("refuse-lien-orphelin.graph.json");
    let layout = data("gestpret.layout.json");
    let (code, out, err) = run(&["--json", "validate", &graph, &layout]);
    assert_eq!(code, 1);
    assert_eq!(err, "");
    let all = objects(&out);
    assert_eq!(all.len(), 4, "{out}");
    let first = &all[0];
    assert_eq!(
        keys(first),
        ["kind", "file", "code", "line", "col", "key", "args", "text"]
    );
    assert_eq!(string(first, "kind"), "diagnostic");
    assert_eq!(string(first, "file"), graph);
    assert_eq!(string(first, "code"), "GPH001");
    assert_eq!(field(first, "line"), &Kind::Int(7));
    assert_eq!(field(first, "col"), &Kind::Int(5));
    assert_eq!(string(first, "key"), "GPH001.again");
    assert_eq!(
        string(first, "text"),
        "node identifier \"A\" already used (line 6)"
    );

    // A message within a message keeps its key and arguments, without a phrase.
    let nested = out.lines().nth(1).unwrap();
    assert!(
        nested.contains(
            "\"args\": {\"field\": {\"key\": \"field.at\", \"args\": {\"subject\": \
             {\"key\": \"subject.node\", \"args\": {\"id\": \"A\"}}, \"key\": \"height\"}}"
        ),
        "{nested}"
    );

    // The placement is not checked against the refused graph: an `error` object.
    assert_eq!(string(&all[3], "kind"), "error");
    assert_eq!(string(&all[3], "key"), "cli.not-checked");
}

#[test]
fn a_json_refusal_without_a_place_has_null_line_and_column() {
    let dir = scratch("json-no-place");
    let out_file = dir.join("trop.png").display().to_string();
    let graph = data("gestpret.graph.json");
    let layout = data("gestpret.layout.json");
    let (code, out, err) = run(&[
        "--json", "render", &graph, &layout, &out_file, "--scale", "9",
    ]);
    assert_eq!(code, 1);
    assert_eq!(err, "");
    let all = objects(&out);
    assert_eq!(all.len(), 1, "{out}");
    assert_eq!(string(&all[0], "code"), "DRW001");
    assert_eq!(string(&all[0], "file"), out_file);
    assert_eq!(field(&all[0], "line"), &Kind::Null);
    assert_eq!(field(&all[0], "col"), &Kind::Null);
}

#[test]
fn an_unreadable_file_is_a_json_error_with_its_name_escaped() {
    let missing = "/nonexistent/a \"b\"\tc\nd.json";
    let (code, out, err) = run(&["--json", "validate", missing]);
    assert_eq!(code, 2);
    assert_eq!(err, "");
    assert_eq!(out.lines().count(), 1, "{out}");
    let all = objects(&out);
    assert_eq!(string(&all[0], "kind"), "error");
    assert_eq!(string(&all[0], "key"), "cli.unreadable");
    assert_eq!(string(&all[0], "file"), missing);
}

#[test]
fn json_metrics_are_the_ones_of_the_library() {
    let graph = data("components.graph.json");
    let layout = data("components.layout.json");
    let (code, out, err) = run(&["--json", "metrics", &graph, &layout]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(err, "");
    let all = objects(&out);
    assert_eq!(all.len(), 1, "{out}");
    assert_eq!(string(&all[0], "kind"), "metrics");
    assert_eq!(string(&all[0], "key"), "cli.measured");
    let g = Graph::parse(&std::fs::read(&graph).unwrap()).unwrap();
    let l = Layout::parse(&std::fs::read(&layout).unwrap()).unwrap();
    let expected = format!(
        ", \"metrics\": {}}}\n",
        Metrics::measure(&g, &l).unwrap().to_json()
    );
    assert!(out.ends_with(&expected), "{out}");
}

#[test]
fn json_canon_wraps_the_canonical_document() {
    for name in ["gestpret.graph.json", "components.layout.json"] {
        let path = data(name);
        let (code, out, err) = run(&["--json", "canon", &path]);
        assert_eq!(code, 0, "{name} : {err}");
        assert_eq!(err, "");
        let canonical = String::from_utf8(std::fs::read(&path).unwrap()).unwrap();
        let expected = format!(
            "{{\n  \"kind\": \"canonical\",\n  \"file\": {},\n  \"document\": {}\n}}\n",
            json::quote(&path),
            canonical.trim_end_matches('\n').replace('\n', "\n  ")
        );
        assert_eq!(out, expected, "{name}");
        // A single object, which a JSON reader reads back whole.
        let value = json::parse(out.as_bytes()).unwrap();
        assert_eq!(keys(&value), ["kind", "file", "document"]);
    }
}

#[test]
fn json_canon_of_a_refused_file_is_its_refusals() {
    let path = data("refuse-lien-orphelin.graph.json");
    let (code, out, err) = run(&["--json", "canon", &path]);
    assert_eq!(code, 1);
    assert_eq!(err, "");
    let all = objects(&out);
    assert!(!all.is_empty());
    assert!(all.iter().all(|o| string(o, "kind") == "diagnostic"));
}

#[test]
fn json_render_says_what_was_drawn() {
    let dir = scratch("json-render");
    let out_file = dir.join("g.svg").display().to_string();
    let graph = data("gestpret.graph.json");
    let layout = data("gestpret.layout.json");
    let (code, out, err) = run(&["--json", "render", &graph, &layout, &out_file]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(err, "");
    let all = objects(&out);
    assert_eq!(all.len(), 1);
    assert_eq!(string(&all[0], "kind"), "rendered");
    assert_eq!(string(&all[0], "file"), layout);
    assert!(std::path::Path::new(&out_file).exists());
}

#[test]
fn json_and_lang_come_in_either_order_and_a_wrong_call_stays_text() {
    let graph = data("gestpret.graph.json");
    let (a, out_a, _) = run(&["--json", "--lang", "en", "validate", &graph]);
    let (b, out_b, _) = run(&["--lang", "en", "--json", "validate", &graph]);
    assert_eq!((a, b), (0, 0));
    assert_eq!(out_a, out_b);
    assert_eq!(objects(&out_a).len(), 1);

    let (code, out, err) = run(&["--json", "validate"]);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(err.starts_with("usage: foregram "), "{err}");
}

#[test]
fn the_documentation_shows_the_json_stream_as_it_is() {
    let bytes = std::fs::read(data("refuse-lien-orphelin.graph.json")).unwrap();
    let (code, out, _) = run_with(&["--json", "validate", "-"], &bytes);
    assert_eq!(code, 1);
    let doc_path = format!(
        "{}/../../docs/exchange-format.md",
        env!("CARGO_MANIFEST_DIR")
    );
    let doc = std::fs::read_to_string(doc_path).unwrap();
    assert!(
        doc.contains(&format!("```json\n{out}```")),
        "la documentation ne reprend plus le flux JSON tel quel :\n{out}"
    );
}
