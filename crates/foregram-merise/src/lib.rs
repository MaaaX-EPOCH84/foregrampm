// ForegramPM — Merise notation: the conceptual data model.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads a source [`Document`](foregram_source::Document) under the Merise
//! notation, described in `docs/merise.md`, into a conceptual data model, a
//! [`Cdm`]: entities with their properties and identifier, associations
//! with their properties and their links, each link an entity and a
//! [`Cardinality`].
//!
//! The format has already read the grammar and checked the identifiers;
//! the notation reads the kinds and the content lines, and resolves the
//! entity of each link through the format's
//! [`Index`](foregram_source::Index). Every refusal of a file is collected
//! and returned sorted by position, with a stable code of the family `MER`
//! — or `SRC015`, the format's own refusal of an unknown reference — and a
//! message composed from the catalogues of `foregram-graph`. One mistake is
//! refused once.
//!
//! Every position of the source is kept in the model, so that a later
//! stage refuses with the line of the author.
//!
//! A model is then lowered to a graph of the exchange format, a
//! [`Drawing`]: one node per entity and per association, sized from its
//! text measured with the embedded font of `foregram-render` at the sizes
//! of a [`Look`], one edge per link with its cardinality as a label. The
//! graph carries no text: the lines measured come beside it, each where
//! the drawing will write it. Once a layout engine has placed the graph,
//! the drawing gives its [`Picture`](foregram_render::Picture) in the look
//! of the notation, which writes itself as SVG or PNG.
//!
//! Like the rest of the product library, this crate takes values and
//! returns values: no file, clock or environment.
//!
//! # Public surface
//!
//! This is the contract frozen for the callers of the library, from version
//! 0.1.0 on. It is held by `tests/api.rs`, which lists every exported name:
//! adding one means adding it there.
//!
//! - **Model**: [`Cdm`], [`Entity`], [`Association`], [`Property`],
//!   [`Link`], [`Cardinality`]. Their fields are public, like those of the
//!   source document, so that a caller can build a model by hand; adding a
//!   field is therefore a change of the contract.
//! - **Reading**: `Cdm::read`, which returns the model or every refusal of
//!   the file, never a partial model.
//! - **Lowering**: `Cdm::lower`, which returns a [`Drawing`] — the graph,
//!   a [`TextBox`] per node and a [`Line`] per cardinality — or every
//!   refusal; [`Look`], every size and colour of the drawing, whose
//!   default is the documented one. Their fields are public, under the same
//!   rule; the values of the default look are not frozen, they belong to
//!   `docs/merise.md`.
//! - **Drawing**: `Drawing::picture`, from a checked layout of its graph to
//!   a `Picture` of `foregram-render`.
//! - **Refusals**: the `Diagnostic`, `Pos` and catalogues of
//!   `foregram-graph`, family `MER`; from the lowering, `FNT001` of the
//!   font and the refusals of the exchange format.

#![deny(missing_docs)]

mod draw;
mod lower;
mod model;
mod read;

pub use lower::{Drawing, Line, Look, TextBox};
pub use model::{Association, Cardinality, Cdm, Entity, Link, Property};
