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
//! Like the rest of the product library, this crate takes values and
//! returns values: no file, clock or environment.
//!
//! # Public surface
//!
//! Held by `tests/api.rs`, which lists every exported name.
//!
//! - **Model**: [`Cdm`], [`Entity`], [`Association`], [`Property`],
//!   [`Link`], [`Cardinality`]. Their fields are public, like those of the
//!   source document.
//! - **Reading**: `Cdm::read`, which returns the model or every refusal of
//!   the file, never a partial model.
//! - **Refusals**: the `Diagnostic`, `Pos` and catalogues of
//!   `foregram-graph`, family `MER`.

#![deny(missing_docs)]

mod model;
mod read;

pub use model::{Association, Cardinality, Cdm, Entity, Link, Property};
