// ForegramPM — example: draw a Merise source file as SVG.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The whole path of `foregram draw`: bytes in, a document, its model, a
//! graph sized from the text, a layout, and the picture out, or the refusals
//! of the first stage that has any. The file is embedded at compile time; a
//! real caller reads it itself, the library never does. The PNG goes the
//! same way, behind the `png` feature of `foregram-render`, with
//! `picture.png(scale)`.

use foregram_graph::{Catalog, Diagnostic, file_report};
use foregram_layout::{Options, layout};
use foregram_merise::{Cdm, Look};
use foregram_source::Document;

const NAME: &str = "gestpret.fg";
const SOURCE: &[u8] = include_bytes!("../../../corpus/mcd/gestpret.fg");

fn draw(file: &[u8]) -> Result<String, Vec<Diagnostic>> {
    let document = Document::parse(file)?;
    // A file to draw says its notation; `merise` is the only one there is.
    document
        .require_notation()
        .map_err(|refusal| vec![refusal])?;
    let cdm = Cdm::read(&document)?;

    // The graph goes to the engine; the text that sized it stays beside it.
    let drawing = cdm.lower("gestpret", document.direction(), &Look::default())?;
    let layout = layout(&drawing.graph, &Options::default())?;

    // The engine places every node and every link. The layout of another
    // engine would be checked first, with `layout.check(&drawing.graph)`.
    let picture = drawing.picture(&layout).map_err(|fault| vec![fault])?;
    picture.svg().map_err(|refusal| vec![refusal])
}

fn main() {
    match draw(SOURCE) {
        Ok(svg) => print!("{svg}"),
        Err(refusals) => {
            for line in file_report(NAME, &refusals, Catalog::english()) {
                eprintln!("{line}");
            }
            std::process::exit(1);
        }
    }
}
