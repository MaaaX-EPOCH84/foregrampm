// ForegramPM — model of a Merise conceptual data model.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use foregram_graph::Pos;

/// A conceptual data model: what a source file under `@notation merise`
/// says, once read without a refusal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cdm {
    /// The entities, in file order.
    pub entities: Vec<Entity>,
    /// The associations, in file order.
    pub associations: Vec<Association>,
}

/// A type of thing of the business, with its properties, some of which
/// identify it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entity {
    /// The identifier of the element, which links name.
    pub id: String,
    /// The label, the name the entity is drawn under, when the author gave
    /// one.
    pub label: Option<String>,
    /// The properties, in the author's order; at least one is part of the
    /// identifier.
    pub properties: Vec<Property>,
    /// Position of the kind word, the first character of the element.
    pub pos: Pos,
    /// Position of the identifier.
    pub id_pos: Pos,
}

/// A fact that relates entities, with one link per entity taking part and
/// possibly properties of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Association {
    /// The identifier of the element.
    pub id: String,
    /// The label, when the author gave one.
    pub label: Option<String>,
    /// The properties, in the author's order; none is part of an
    /// identifier.
    pub properties: Vec<Property>,
    /// The links, in the author's order, two at least; the same entity may
    /// stand in several.
    pub links: Vec<Link>,
    /// Position of the kind word.
    pub pos: Pos,
    /// Position of the identifier.
    pub id_pos: Pos,
}

/// A property: a name, possibly part of the identifier of its entity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    /// The name, without the `#` that marks an identifier.
    pub name: String,
    /// Whether the property is part of the identifier.
    pub identifier: bool,
    /// Position of the value, the `#` or the opening quote included.
    pub pos: Pos,
}

/// A link of an association to one entity taking part in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The identifier of the entity.
    pub entity: String,
    /// How many times one occurrence of the entity takes part.
    pub cardinality: Cardinality,
    /// Position of the entity, the first value of the line.
    pub pos: Pos,
    /// Position of the cardinality.
    pub cardinality_pos: Pos,
}

/// A cardinality, read against its entity: the minimum and the maximum
/// number of times one occurrence of the entity takes part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cardinality {
    /// `0,1`: at most once.
    ZeroOne,
    /// `1,1`: exactly once.
    OneOne,
    /// `0,n`: any number of times, or never.
    ZeroMany,
    /// `1,n`: at least once.
    OneMany,
}

impl Cardinality {
    /// The four cardinalities, in the order of the documentation.
    pub const ALL: [Cardinality; 4] = [
        Cardinality::ZeroOne,
        Cardinality::OneOne,
        Cardinality::ZeroMany,
        Cardinality::OneMany,
    ];

    /// The cardinality a word writes, exactly: `0,1`, `1,1`, `0,n` or
    /// `1,n`; any other spelling is none.
    pub fn from_word(word: &str) -> Option<Cardinality> {
        Cardinality::ALL
            .into_iter()
            .find(|cardinality| cardinality.as_str() == word)
    }

    /// The word that writes the cardinality.
    pub fn as_str(self) -> &'static str {
        match self {
            Cardinality::ZeroOne => "0,1",
            Cardinality::OneOne => "1,1",
            Cardinality::ZeroMany => "0,n",
            Cardinality::OneMany => "1,n",
        }
    }
}
