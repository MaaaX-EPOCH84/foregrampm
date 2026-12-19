// ForegramPM — example: lay out a graph, check the layout, write it.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine in one pass: a graph in, its layout or refusals out. The
//! graph is embedded at compile time; a real caller reads it itself, the
//! library never does.

use foregram_graph::{Catalog, Graph, file_report};
use foregram_layout::{Options, layout};

const GRAPH: &[u8] = include_bytes!("../tests/data/fork.graph.json");

fn main() {
    let catalog = Catalog::english();

    let graph = match Graph::parse(GRAPH) {
        Ok(graph) => graph,
        Err(refusals) => {
            for line in file_report("fork.graph.json", &refusals, catalog) {
                eprintln!("{line}");
            }
            std::process::exit(1);
        }
    };

    // A graph with a container or a port is refused here, with a code.
    let layout = match layout(&graph, &Options::default()) {
        Ok(layout) => layout,
        Err(refusals) => {
            for line in file_report("fork.graph.json", &refusals, catalog) {
                eprintln!("{line}");
            }
            std::process::exit(1);
        }
    };

    // The engine answers for its layout: a refusal here would be its fault.
    let refusals = layout.check(&graph);
    if !refusals.is_empty() {
        for line in file_report("fork.layout.json", &refusals, catalog) {
            eprintln!("{line}");
        }
        std::process::exit(3);
    }

    // The canonical form: the same bytes for the same graph, everywhere.
    print!("{}", layout.to_json());
}
