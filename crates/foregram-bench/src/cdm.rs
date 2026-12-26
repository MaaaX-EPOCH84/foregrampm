// ForegramPM — placement bench: CDM source files (in-house corpus).
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the source file of a conceptual data model, `.fg`, and lowers it
//! to a [`Graph`] in the exchange format, in memory: the path `foregram
//! draw` takes, with the same look, so that the bench measures the graph
//! the product lays out, each box sized from its text.
//!
//! No refusal of its own: those of the source format (`SRC`), of the
//! notation (`MER`), of the embedded fonts (`FNT`) and of the exchange
//! format.

use foregram_graph::{Diagnostic, Graph};
use foregram_merise::{Cdm, Look};
use foregram_source::Document;

/// Reads a source file. `name` becomes the graph's name.
///
/// Returns the graph, or all the refusals found, by position.
pub fn import(name: &str, bytes: &[u8]) -> Result<Graph, Vec<Diagnostic>> {
    let document = Document::parse(bytes)?;
    // `merise` is the only notation the format knows: any other is refused
    // by the reading.
    document.require_notation().map_err(|diag| vec![diag])?;
    let cdm = Cdm::read(&document)?;
    let drawing = cdm.lower_with(
        name,
        document.direction(),
        document.writing(),
        &Look::default(),
    )?;
    Ok(drawing.graph)
}
