# Merise notation: the conceptual data model

A conceptual data model (CDM, *modèle conceptuel de données*) says what
exists in a business and how it relates, before any table is chosen:
**entities**, the **associations** that relate them, and the
**properties** both carry. This document fixes how a CDM is written in a
[source file](source-format.md), what each line means, and what is
refused. It fixes nothing about the drawing — sizes, layout and look
have their own rules.

The grammar of the file — braces, comments, strings, identifiers,
`@` lines — belongs to the source format and is not repeated here. The
notation starts where the format stops: the format hands over elements
with a kind, an identifier, an optional label and **content lines**, each
a list of values it did not interpret; the notation reads them.

The notation takes over the text format of the seed, `dessiner_mcd.py`,
with the same four conventions — properties inside the entity,
identifier underlined, association carrying its own properties,
cardinalities against the entity — and with every refusal of the seed
kept; the [last section](#from-the-seed) matches them one by one. It is
stricter than the seed on three points, where the seed drew silently
something Merise does not allow: an entity with no identifier, an
identifier in an association, and a link whose cardinality was
forgotten.

## Declaring the notation

```
@notation merise
```

A file is a Merise CDM when its header carries the directive `@notation`
with the single word `merise`, in lower case. Without it the file is
only a well-formed source file, and nothing below applies.

It is the only directive the notation reads. `@direction` belongs to the
layout, `@lang` and `@emoji` to the text of the drawing, and none of
them changes the model. The notation leaves any other directive alone,
known or not, and likewise the `@` attributes written inside an element,
such as `@layer 1`: they pin the drawing, not the meaning.

## Elements

A CDM has two kinds of elements, both at the top level of the file:

```
entity MEMBRE {
  #id_membre
  nom
  prenom
}

association PRET {
  date_pret
  MEMBRE 0,n
  MATERIEL 0,n
}
```

- an **`entity`** is a type of thing of the business, with its
  properties, one or several of which identify it;
- an **`association`** is a fact that relates entities, with one
  **link** per entity taking part, and possibly properties of its own.

Any other kind is refused, and so is an element written inside another:
Merise has no container. The identifier and the label are the format's:
`entity MATERIEL "Matériel prêté" { … }` is the entity `MATERIEL`, drawn
under the name « Matériel prêté ».

The usual conventions — entities in the singular and in capitals,
associations named by a verb — are conventions: the notation does not
check them.

## Content lines

Inside an element, the notation reads each content line by its number of
values:

| Line | Read as |
|---|---|
| one value, a word or a string | a **property** |
| two values, the second one of the words `0,1`, `0,n`, `1,1`, `1,n` | a **link** to the entity the first value names |
| anything else | refused |

Properties and links stand in any order; the notation keeps the order
of the author, for the properties and for the links alike.

### Properties

```
entity MATERIEL {
  #id_materiel
  designation
  "date d'achat"
}
```

A property is a name. A word is enough when the name has no blank; a
string carries any text. Names are compared as written, case included;
a name given twice in the same element is refused, at its second
occurrence. The same name in two elements is two properties.

A property has no type here: types belong to the data dictionary and to
the physical model, not to the conceptual drawing. `nom : texte` is
three values and is refused.

### Identifier

```
entity SIEGE {
  #rang
  #numero
  categorie
}
```

A property whose value starts with `#` is part of the **identifier** of
its entity; the name is what follows the `#`. The mark is read on a
word and on a string alike: `"#numéro de série"` is the identifier
property « numéro de série ». A `#` with nothing after it is refused.

- **Every entity has an identifier**: an entity with no `#` property is
  refused. It is what tells an entity from an association.
- **An identifier may be composite**: several `#` properties, wherever
  they stand in the block, form one identifier together — here a seat is
  known by its row and its number. Replacing it by a surrogate key is a
  decision of the logical model.
- **An association has no identifier of its own**: a `#` property in an
  association is refused. An occurrence of an association is known by
  the entities it relates; one that needs a number of its own — a loan
  that incidents refer to — is an entity.

`#nom` and `nom` are the same name: both in one element is a duplicate.

### Links

```
association PRET {
  date_pret
  MEMBRE 0,n
  MATERIEL 0,n
}
```

A link is the identifier of an entity, then a cardinality. It says that
the entity takes part in the association, and how many times.

**A cardinality is read against its entity**: it is the minimum and the
maximum number of times **one** occurrence of that entity takes part.
`MEMBRE 0,n` in `PRET` reads « one member takes part in zero to many
loans », `MATERIEL 0,n` « one piece of equipment is lent zero to many
times ». The four cardinalities, written exactly so:

| | One occurrence of the entity takes part |
|---|---|
| `0,1` | at most once |
| `1,1` | exactly once |
| `0,n` | any number of times, or never |
| `1,n` | at least once |

`1,N`, `(0,n)`, `0..n` and `0,*` are refused: one spelling, nothing to
normalise.

No link names a property: the property that relates two tables — a
foreign key — does not exist at this level. It is derived from the
cardinalities when the model is turned into tables, and it is always
the identifier of the entity linked.

- **Only an association carries links**: a link in an entity is refused.
- **An association has two links at least**, and no maximum: three links
  make a ternary association.
- **A link names an entity**: an identifier no element has is refused by
  the format's lookup (`SRC015`); the identifier of an association is
  refused by the notation — an association cannot be related to an
  association.
- **The same entity may be linked twice**: that is a reflexive
  association. The two links are told apart by their order, which is
  kept.

```
association ENCADRER {
  EMPLOYE 0,n
  EMPLOYE 0,1
}
```

- **A forgotten cardinality is refused**: in an association, a line made
  of one word that is the identifier of an entity is a link with no
  cardinality, not a property. A property that must bear the name of an
  entity is written as a string, `"MEMBRE"`.

The entity of a link is written as a word; the format's lookup answers
for a string as well, so `"MEMBRE" 0,n` is the same link. A cardinality
is always a word: `MEMBRE "0,n"` is not a link.

## The model

Read without a refusal, a file yields:

- its **entities**, in file order, each with its identifier, its label,
  and its properties in order, each marked as part of the identifier or
  not;
- its **associations**, in file order, each with its identifier, its
  label, its properties in order, and its links in order, each an entity
  and a cardinality.

Every position of the source is kept, so that a later stage — the
lowering to a graph, the layout, the drawing — refuses with the line of
the author.

## What the notation does not judge

The notation refuses what is not a CDM. It does not judge whether the
CDM is right: a ternary association that should be two binary ones, a
property placed in the wrong element, `0,n` written by reflex where the
minimum is `1`, a maximum of `1` that holds at an instant but not over
the history, an entity that is only a property. Those are questions for
the author; the drawing is there to ask them.

## Left out

Not written in this version of the notation, and refused where the
grammar would let them through:

- **functional integrity constraints** (CIF), which relate two
  associations;
- **inheritance**, generalisation and specialisation;
- **named roles** on the links of an association: the two links of a
  reflexive association are told apart by their order only;
- **property types** and the data dictionary;
- **containers**: no element groups others;
- **the logical model and SQL**: no table, no foreign key, no
  generation.

## Refusals

The notation reads a file the format has accepted: a file with one
`SRC` refusal of the reader is not read by the notation. It then
collects every refusal it can find and reports them sorted by position,
with a code of the family **`MER`**, a position, and a sentence from the
catalogue, exactly like the refusals of the format. A code is three
capital letters, then three digits; `000` is never given.

**One mistake is refused once.** An element refused for its kind or its
nesting is not read further, and a link to it is not refused again. A
line refused as a faulty link still counts as a link of its association,
and a property refused for its name still counts as part of the
identifier when it bears the `#`: the two-link rule and the identifier
rule do not repeat what a line already said.

| Code | Refuses | At |
|---|---|---|
| MER001 | an element whose kind is neither `entity` nor `association` | the kind |
| MER002 | an element written inside another | the kind of the inner element |
| MER003 | a content line that is neither a property nor a link: more than one value, without being two values ending in a cardinality | the first value of the line |
| MER004 | a link in an entity | the first value of the line |
| MER005 | in an association, a line of two values that starts with the identifier of an entity and whose second value is not one of the words `0,1`, `0,n`, `1,1`, `1,n` | the second value |
| MER006 | a link to an element that is not an entity | the first value of the line |
| MER007 | an association with fewer than two links, with the number it has | the identifier of the association |
| MER008 | in an association, a link with no cardinality: a single word that is the identifier of an entity | that word |
| MER009 | an entity with no identifier | the identifier of the entity |
| MER010 | an identifier, a `#` property, in an association | the value |
| MER011 | a property name given twice in the same element, with the position of the first | the second value |
| MER012 | a property with no name: an empty string, or a `#` with nothing after it | the value |

A link to an identifier no element has is refused with `SRC015`, the
code of the format's lookup, at the word.

A line is judged in this order: a single value is a property, and
`MER012`, `MER010`, `MER008` then `MER011` are tried on it, the first
that applies being the only one reported; two values ending in a
cardinality are a link, refused with `MER004` in an entity, otherwise
with `SRC015` or `MER006` on its first value; two values that start with
the identifier of an entity, in an association, are `MER005`; anything
else is `MER003`.

One line each, `A` and `B` being entities and `S` an association
declared in the same file where the line does not declare them:

```
table CLIENT { #id }                           // MER001
entity A { #id; entity B { #id } }             // MER002
entity A { #id; nom : texte }                  // MER003
entity A { #id; B 0,n }                        // MER004
association R { A 0,N; B 0,n }                 // MER005
association R { A 0,n; S 0,n }                 // MER006, S being an association
association R { A 0,n }                        // MER007
association R { A; B 0,n }                     // MER008
entity A { nom }                               // MER009
association R { #date; A 0,n; B 0,n }          // MER010
entity A { #id; nom; nom }                     // MER011
entity A { #id; "" }                           // MER012
```

The codes are reserved here. The reader of the notation produces them;
until it exists nothing does, and `foregram check` says of a Merise file
only that it is well-formed. When the reader comes, a test will hold
this table and the codes it produces together, each code provoked by a
file of its own, as for the source format.

## Examples

The four conceptual data models of the in-house corpus, under
`corpus/mcd/`, are valid under this notation as they stand:

| File | Shows |
|---|---|
| `gestpret.fg` | an association carrying properties; a composite identifier |
| `commande.fg` | one entity in eight associations; properties before the links |
| `employe.fg` | two reflexive associations, one carrying properties |
| `interpreteur_wl.fg` | eleven entities, most of them in no association |

The second example of the source format, with its `group`, is
well-formed and is **not** a valid CDM: it shows the grammar of a
container, which Merise does not have.

## From the seed

The seed refused eight things. Each is still refused, by the format
where the grammar now catches it, by the notation otherwise:

| Seed | The seed refused | Now |
|---|---|---|
| MCD001 | text that is not UTF-8 | `SRC001` |
| MCD002 | a word that starts no block, where `entite` or `association` was expected; a block with no name | `MER001` for the kind; `SRC008` for a head with no identifier |
| MCD003 | an indented line before any block | `SRC008`: a line outside every element |
| MCD004 | a link in an entity | `MER004` |
| MCD005 | a line that is neither a property nor an entity followed by a cardinality | `MER003`; `MER005` when only the cardinality is wrong |
| MCD006 | a block declared twice | `SRC012` |
| MCD007 | a link to what is not a declared entity | `SRC015` when no element has the identifier; `MER006` when the element is not an entity |
| MCD008 | an association with fewer than two links | `MER007` |

The kinds are now the English words `entity` and `association`; the
seed's `entite` is refused with `MER001`. What the seed accepted and the
notation refuses: an entity with no identifier (`MER009`), an identifier
in an association (`MER010`), a link with no cardinality read as a
property (`MER008`), a property given twice (`MER011`).
