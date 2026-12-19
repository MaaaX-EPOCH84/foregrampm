// ForegramPM — layout engine: the gaps of a drawing.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use foregram_graph::COORD_MAX;

/// The gaps of a drawing, in hundredths of a pixel. A gap below zero is
/// read as zero, one beyond the coordinates of the format as their end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Between two nodes that follow one another in a layer.
    pub node_gap: i64,
    /// Between a layer and the next, where no label asks for more.
    pub layer_gap: i64,
    /// Between an edge that crosses a layer and its neighbours there;
    /// also how far a loop goes out of its node, and each further loop
    /// of the node beyond the one before.
    pub edge_gap: i64,
    /// Around a label, along its edge.
    pub label_gap: i64,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            node_gap: 4000,
            layer_gap: 8000,
            edge_gap: 2000,
            label_gap: 500,
        }
    }
}

impl Options {
    /// The options as a layout gives them: each gap by its name, as it
    /// was read.
    pub fn describe(&self) -> String {
        let read = self.read();
        format!(
            "node_gap={} layer_gap={} edge_gap={} label_gap={}",
            read.node_gap, read.layer_gap, read.edge_gap, read.label_gap
        )
    }

    /// The options as the engine reads them, every gap within the format.
    pub(crate) fn read(&self) -> Options {
        Options {
            node_gap: self.node_gap.clamp(0, COORD_MAX),
            layer_gap: self.layer_gap.clamp(0, COORD_MAX),
            edge_gap: self.edge_gap.clamp(0, COORD_MAX),
            label_gap: self.label_gap.clamp(0, COORD_MAX),
        }
    }
}
