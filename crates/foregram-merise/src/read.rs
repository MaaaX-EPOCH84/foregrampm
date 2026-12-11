// ForegramPM — reader of the Merise notation: from a source document to a CDM.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use foregram_graph::{Diagnostic, Message, Pos};
use foregram_source::{Content, Document, Element, Index, Item, Value};

use crate::model::{Association, Cardinality, Cdm, Entity, Link, Property};

/// The kind word of an entity.
const ENTITY: &str = "entity";
/// The kind word of an association.
const ASSOCIATION: &str = "association";

impl Cdm {
    /// Reads a well-formed source document under the Merise notation.
    ///
    /// Returns the model, or every refusal found, sorted by position —
    /// never a partial model. The document is read as Merise whatever its
    /// `@notation` says: choosing the notation is the caller's business.
    pub fn read(document: &Document) -> Result<Cdm, Vec<Diagnostic>> {
        let index = Index::build(document);
        let mut reader = Reader {
            index,
            entities: BTreeSet::new(),
            silent: BTreeSet::new(),
            diags: Vec::new(),
        };
        reader.survey(document);
        let mut cdm = Cdm::default();
        for element in &document.elements {
            match element.kind.as_str() {
                ENTITY => cdm.entities.push(reader.entity(element)),
                ASSOCIATION => cdm.associations.push(reader.association(element)),
                _ => reader.refuse(
                    element.pos,
                    Message::new("MER001").text("kind", &element.kind),
                ),
            }
        }
        if reader.diags.is_empty() {
            Ok(cdm)
        } else {
            let mut diags = reader.diags;
            diags.sort_by(|a, b| (a.pos, a.code).cmp(&(b.pos, b.code)));
            Err(diags)
        }
    }
}

struct Reader<'a> {
    index: Index<'a>,
    /// The identifiers of the entities: the top-level elements of kind
    /// `entity`.
    entities: BTreeSet<&'a str>,
    /// The identifiers of the elements refused for their kind or their
    /// nesting, and of everything inside them: a link to one is not refused
    /// again.
    silent: BTreeSet<&'a str>,
    diags: Vec<Diagnostic>,
}

/// What a block has said so far.
#[derive(Default)]
struct Block {
    properties: Vec<Property>,
    links: Vec<Link>,
    /// The lines that count as links, faulty ones included.
    link_lines: usize,
    /// Whether a property bears the `#`, refused or not.
    marked: bool,
    /// The property names given so far, with their position.
    names: BTreeMap<String, Pos>,
}

impl<'a> Reader<'a> {
    fn refuse(&mut self, pos: Pos, message: Message) {
        self.diags.push(Diagnostic::new(pos, message));
    }

    /// Finds the entities and the elements that are refused before any
    /// line is read, a link possibly naming an element declared after it.
    fn survey(&mut self, document: &'a Document) {
        for element in &document.elements {
            match element.kind.as_str() {
                ENTITY => {
                    self.entities.insert(&element.id);
                }
                ASSOCIATION => {}
                _ => {
                    silence(element, &mut self.silent);
                    continue;
                }
            }
            for item in &element.items {
                if let Item::Element(child) = item {
                    silence(child, &mut self.silent);
                }
            }
        }
    }

    fn entity(&mut self, element: &Element) -> Entity {
        let block = self.block(element, false);
        if !block.marked {
            self.refuse(
                element.id_pos,
                Message::new("MER009").text("id", &element.id),
            );
        }
        Entity {
            id: element.id.clone(),
            label: element.label.as_ref().map(|label| label.text.clone()),
            properties: block.properties,
            pos: element.pos,
            id_pos: element.id_pos,
        }
    }

    fn association(&mut self, element: &Element) -> Association {
        let block = self.block(element, true);
        if block.link_lines < 2 {
            let message = Message::new("MER007")
                .text("id", &element.id)
                .msg("links", Message::count(block.link_lines, "count.link"));
            self.refuse(element.id_pos, message);
        }
        Association {
            id: element.id.clone(),
            label: element.label.as_ref().map(|label| label.text.clone()),
            properties: block.properties,
            links: block.links,
            pos: element.pos,
            id_pos: element.id_pos,
        }
    }

    /// Reads the items of an entity or an association. Attributes belong
    /// to the layout and are left alone.
    fn block(&mut self, element: &Element, association: bool) -> Block {
        let mut block = Block::default();
        for item in &element.items {
            match item {
                Item::Element(child) => {
                    let message = Message::new("MER002")
                        .text("id", &child.id)
                        .text("parent", &element.id);
                    self.refuse(child.pos, message);
                }
                Item::Attribute(_) => {}
                Item::Content(content) => self.line(element, association, content, &mut block),
            }
        }
        block
    }

    /// Reads a content line, in the order of the documentation: one value
    /// is a property; two values ending in a cardinality are a link; two
    /// values starting with an entity, in an association, are a link with
    /// a wrong cardinality; anything else is refused.
    fn line(&mut self, element: &Element, association: bool, content: &Content, block: &mut Block) {
        let [first, second] = match content.values.as_slice() {
            [value] => return self.property(element, association, value, block),
            [first, second] => [first, second],
            _ => return self.refuse(content.pos, Message::new("MER003")),
        };
        match cardinality(second) {
            Some(cardinality) if association => {
                block.link_lines += 1;
                self.link(first, second, cardinality, block);
            }
            Some(_) => {
                let message = Message::new("MER004")
                    .text("entity", &first.text)
                    .text("id", &element.id);
                self.refuse(first.pos, message);
            }
            None if association && self.entities.contains(first.text.as_str()) => {
                block.link_lines += 1;
                self.refuse(
                    second.pos,
                    Message::new("MER005").text("card", &second.text),
                );
            }
            None => self.refuse(content.pos, Message::new("MER003")),
        }
    }

    /// A line of one value: `MER012`, `MER010`, `MER008` then `MER011` are
    /// tried, the first that applies being the only one reported.
    fn property(&mut self, element: &Element, association: bool, value: &Value, block: &mut Block) {
        let (marked, name) = match value.text.strip_prefix('#') {
            Some(rest) => (true, rest),
            None => (false, value.text.as_str()),
        };
        block.marked |= marked;
        if name.is_empty() {
            self.refuse(value.pos, Message::new("MER012"));
        } else if association && marked {
            let message = Message::new("MER010")
                .text("name", name)
                .text("id", &element.id);
            self.refuse(value.pos, message);
        } else if association && !value.quoted && self.entities.contains(value.text.as_str()) {
            block.link_lines += 1;
            self.refuse(value.pos, Message::new("MER008").text("id", &value.text));
        } else if let Some(first) = block.names.get(name) {
            let message = Message::new("MER011")
                .text("name", name)
                .text("line", first.line)
                .text("col", first.col);
            self.refuse(value.pos, message);
        } else {
            block.names.insert(name.to_string(), value.pos);
            block.properties.push(Property {
                name: name.to_string(),
                identifier: marked,
                pos: value.pos,
            });
        }
    }

    /// A line of an association that ends in a cardinality: the entity is
    /// resolved through the format's index.
    fn link(&mut self, entity: &Value, word: &Value, cardinality: Cardinality, block: &mut Block) {
        let target = match self.index.resolve(entity) {
            Ok(target) => target,
            Err(diag) => {
                self.diags.push(diag);
                return;
            }
        };
        if self.silent.contains(target.id.as_str()) {
            return;
        }
        if !self.entities.contains(target.id.as_str()) {
            self.refuse(entity.pos, Message::new("MER006").text("id", &target.id));
            return;
        }
        block.links.push(Link {
            entity: target.id.clone(),
            cardinality,
            pos: entity.pos,
            cardinality_pos: word.pos,
        });
    }
}

/// The cardinality a value writes: always a word, never a string.
fn cardinality(value: &Value) -> Option<Cardinality> {
    if value.quoted {
        None
    } else {
        Cardinality::from_word(&value.text)
    }
}

/// Adds an element refused as a whole, and everything inside it.
fn silence<'a>(element: &'a Element, into: &mut BTreeSet<&'a str>) {
    into.insert(&element.id);
    for item in &element.items {
        if let Item::Element(child) = item {
            silence(child, into);
        }
    }
}
