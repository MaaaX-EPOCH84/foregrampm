# Merise notation: the conceptual data model

A conceptual data model (CDM, *modèle conceptuel de données*) says what
exists in a business and how it relates, before any table is chosen:
**entities**, the **associations** that relate them, and the
**properties** both carry. This document fixes how a CDM is written in a
[source file](source-format.md), what each line means, and what is
refused, then how the model becomes a graph to lay out and a drawing. The
layout itself is not fixed here: it belongs to the engine.

The grammar of the file — braces, comments, strings, identifiers,
`@` lines — belongs to the source format and is not repeated here. The
notation starts where the format stops: the format hands over elements
with a kind, an identifier, an optional label and **content lines**, each
a list of values it did not interpret; the notation reads them.

The notation takes over the text format of the seed, `dessiner_mcd.py`,
with the same four conventions — properties inside the entity,
identifier underlined, association carrying its own properties,
cardinalities against the entity — and with every refusal of the seed
kept; the section [From the seed](#from-the-seed) matches them one by
one. It is stricter than the seed on four points, where the seed drew
silently something Merise does not allow: an entity with no identifier,
an identifier in an association, a link whose cardinality was
forgotten, and a property given twice.

## Declaring the notation

```
@notation merise
```

A file is a Merise CDM when its header carries the directive `@notation`
with the single word `merise`, in lower case. Without it the file is
only a well-formed source file, and nothing below applies. Any other
notation — `merisse`, `Merise`, no word, two words — is refused by the
format itself, with `SRC016`: a mistyped notation would otherwise pass
for a file checked by none.

It is the only directive the notation reads. `@direction` belongs to the
layout — the format checks its word, and [the lowering](#lowering-to-a-graph)
carries it to the graph —, `@lang` and `@emoji` to the text of the
drawing, and none of them changes the model. The notation leaves any
other directive alone, known or not, and likewise the `@` attributes
written inside an element, such as `@layer 1`: they pin the drawing, not
the meaning.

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

The reader of the notation, the crate `foregram-merise`, produces them.
A test holds this table and the catalogue together, and each code is
provoked by a file of its own, shown under [Example files](#example-files).

## Checking

```
foregram check <file.fg>...
```

`check` reads each file as a source file first, as the [source
format](source-format.md#checking) describes; a well-formed file whose
header declares `@notation merise` is then read by this notation. A
valid CDM gets one line, which counts its entities and its associations:

```
gestpret.fg: valid Merise CDM (2 entities, 1 association)
```

A file refused by the format is not read by the notation: its refusals
are the format's alone. A refused CDM gets its refusals on the error
output, sorted by position, then one line that counts them. For the
file `check.fg`, one of the example files below:

```
@notation merise

entity MEMBRE {
  nom
}

association PRET {
  #date
  MEMBRE 0,n
}
```

```
check.fg:3:8: error[MER009]: entity `MEMBRE` has no identifier: one property at least starts with `#`
check.fg:7:13: error[MER007]: association `PRET` has 1 link: it needs two at least
check.fg:8:3: error[MER010]: identifier `#date` in association `PRET`: an association has no identifier of its own
check.fg: refused (3 errors)
```

The exit codes are those of the source format: 0 when every file is
valid, 1 when a file is refused, 2 on a wrong call or a file that cannot
be read. `--lang fr` says the same in French, with the same codes and
positions; `--json` writes one `valid` object per valid CDM, whose key is
`cli.valid-merise`, and one `diagnostic` object per refusal. The same
file, read from the standard input:

```json
{"kind": "diagnostic", "file": "<stdin>", "code": "MER009", "line": 3, "col": 8, "key": "MER009", "args": {"id": "MEMBRE"}, "text": "entity `MEMBRE` has no identifier: one property at least starts with `#`"}
{"kind": "diagnostic", "file": "<stdin>", "code": "MER007", "line": 7, "col": 13, "key": "MER007", "args": {"id": "PRET", "links": {"key": "count.link", "args": {"n": "1"}}}, "text": "association `PRET` has 1 link: it needs two at least"}
{"kind": "diagnostic", "file": "<stdin>", "code": "MER010", "line": 8, "col": 3, "key": "MER010", "args": {"name": "date", "id": "PRET"}, "text": "identifier `#date` in association `PRET`: an association has no identifier of its own"}
```

Every text the drawing will show — the label of an entity or an
association, and each property — is also checked against the embedded
fonts, Lato, a CJK font and those of the emoji, described with the
[rendering](exchange-format.md#embedded-fonts).
Identifiers, link targets and cardinalities are ASCII by their own rules.
A character the fonts do not draw is refused with `FNT001`, at the
column where it stands, the escapes of a string counted as written; a
combining mark is refused too, the precomposed letter being the way to
write it. A script written from right to left, or that needs shaping —
Arabic, Hebrew, Devanagari, Thai and others — is refused with `FNT006`, once,
at its first character: see
[Scripts left out](exchange-format.md#scripts-left-out). A character that takes the CJK font, in a file that declares no
`@lang`, is refused with `FNT002`: the first of the file alone, one
directive answering for all of them. An emoji its font does not have is
refused with `FNT004`, at the first of its characters. These refusals come with those of
the notation, in the order of the file. For a file `font.fg`:

```
@notation merise

entity CLIENT "Client 客户 ก" {
  #numéro
  "pre\u{301}nom"
}
```

```
font.fg:3:23: error[FNT002]: character U+5BA2 takes the CJK font, whose forms depend on the language: `@lang` declares one of `ja`, `zh-Hans`, `zh-Hant`, `ko`
font.fg:3:26: error[FNT006]: the Thai script is not drawn, first at character U+0E01: the shape or the place of its letters depends on their neighbours
font.fg:5:7: error[FNT001]: combining mark U+0301 cannot be placed without shaping: write the precomposed character
font.fg: refused (3 errors)
```

## Lowering to a graph

A CDM read without a refusal is lowered to a graph of the
[exchange format](exchange-format.md), which a layout engine places and
the renderer draws. The lowering is a function of the library,
`Cdm::lower` of `foregram-merise`; it gives the graph, and beside it the
text that sized it.

**Nodes.** One node per entity and per association, in the order of the
file, under the identifier of the element. A node has no port, no layer
and no child: the `@` attributes of an element pin nothing in this
version.

**Edges.** One edge per link, association after association in the
order of the file, link after link in the author's order, **from the
entity to the association**. Its identifier is `ASSOCIATION.ENTITY`;
when an association links the same entity again, the second edge is
`ASSOCIATION.ENTITY.2`, the third `ASSOCIATION.ENTITY.3`. The links of a
reflexive association, and those of two associations between the same
entities, thus stay distinct edges. Each edge carries one label, the
cardinality, anchored at its `source`: against the entity, where Merise
reads it.

**Direction.** The graph takes the `@direction` of the file. Without the
directive it gives none, and the layout goes `right`.

**Sizes.** The exchange format carries no text, only sizes. They come
from the text, measured with the [embedded fonts](exchange-format.md#embedded-fonts)
— the sum of the advances, no kerning — at the sizes of one look:

| Text | Size | Weight |
|---|---|---|
| name | 12 px | bold |
| property | 11 px | regular; bold when part of the identifier |
| cardinality | 10 px | bold |
| margin of a box | 6 px | |
| margin of a cardinality | 2 px | |

A line of text is as high as the ascent plus the descent of the font,
1.2 times its size. The box of an element is, from top to bottom: a
margin, the line of the name, a margin — the band of the name, 26.40 px
high —, then, when the element has properties, a margin, one line per
property in the author's order, and a margin. It is as wide as its
widest line, plus a margin on each side. The name is the label of the
element, its identifier when it has none; it is centred. The properties
are written without their `#`, from the left margin. An association is
sized like an entity; one without a property is the band of its name
alone.

The label of a cardinality is its text with a margin on each of the four
sides.

The ink of a few characters goes past the line of the font: a capital
under two stacked marks rises 1.09 px above it at the size of a name.
The margins are wider than that, so no box cuts a glyph.

**The text.** Beside the graph, the lowering returns every line it
measured — its characters, weight, size and width, and the start of its
baseline from the top left corner of its node, or of its label for a
cardinality —, so that the drawing writes each text where it was
measured, and measures nothing again.

This file, [`association.fg`](#example-files):

```
@notation merise

entity MEMBRE {
  #id_membre
  nom
}

entity MATERIEL {
  #id_materiel
  designation
}

association PRET {
  date_pret
  MEMBRE 0,n
  MATERIEL 0,n
}
```

lowers, under the name `association`, to this graph:

```json
{
  "format": "foregram-graph",
  "version": 2,
  "name": "association",
  "nodes": [
    {"id": "MEMBRE", "width": 6669, "height": 6480},
    {"id": "MATERIEL", "width": 7018, "height": 6480},
    {"id": "PRET", "width": 5835, "height": 5160}
  ],
  "edges": [
    {"id": "PRET.MEMBRE", "source": "MEMBRE", "target": "PRET", "labels": [{"width": 1778, "height": 1600, "at": "source"}]},
    {"id": "PRET.MATERIEL", "source": "MATERIEL", "target": "PRET", "labels": [{"width": 1778, "height": 1600, "at": "source"}]}
  ]
}
```

**Refusals.** A file that `foregram check` accepts lowers, within the
limits of the exchange format: an identifier of more than 255
characters — or two that make the identifier of an edge longer — and a
box larger than its coordinates allow are refused with the code of the
exchange format, `SCH007` or `SCH008`, at the element or the link. A
character the fonts do not draw is refused with the codes of `check`,
`FNT001` to `FNT006`, but at the element for a name and at the property, the lowering
having the model and no longer the file.

## Drawing

Once an engine has placed the graph, the model is drawn in the look of the
notation, in colour. `foregram draw` does it all, from the source file to
the image; see [The command](#the-command). In the library, the drawing is
`Drawing::picture` of `foregram-merise`: it takes the layout, checked
against the graph, and gives a picture of `foregram-render`, which writes
itself as SVG or as PNG — see
[Pictures](exchange-format.md#pictures-in-colour). It measures nothing:
every text stands where the lowering put it.

An **entity** is a white box with a blue border and its name in white on a
blue band, the band sharing the two round corners of the top and ending on
a straight line; under it the properties, those of the identifier in bold
and underlined. An **association** is a tinted box with an orange border,
rounder than an entity, its name in orange, without a band but with a thin
line under it when there are properties: the two kinds
differ by their shape as well as by their colour, and stay apart on a grey
print. A **link** is a plain line, without an arrowhead, a CDM having no
direction to show; its **cardinality** stands on it, against the entity,
on a small plate of the colour of the sheet which interrupts the line.

Every value is a field of one look, `Look`, the one the text was measured
with; this is its default:

| Of the drawing | Value |
|---|---|
| margin around the drawing | 10 px |
| sheet, and plate of a cardinality | `#ffffff` |
| border of a box | 1 px |
| corner of an entity | 5 px |
| border and band of an entity | `#3b6ea5` |
| inside of an entity | `#ffffff` |
| name of an entity | `#ffffff` |
| corner of an association | 12 px |
| border and name of an association | `#c2410c` |
| inside of an association | `#fff7ed` |
| line under the name of an association | 0.5 px |
| properties, and line under the identifier | `#1f2933` |
| from the baseline to the line under it | 2 px |
| line under the identifier | 0.6 px |
| link | `#9aa5b1` |
| width of a link | 1.4 px |
| cardinality | `#3e4c59` |

A corner is never rounder than half the smaller side of its box. A length
of this table is taken between zero and a million pixels.

The layers of the picture, from the bottom to the top, are the classes of
the SVG: `link`, `plate`, `cardinality`, `entity`, `band`,
`entity-border`, `association`, `separator`, `entity-name`,
`association-name`,
`property`, `identifier` — the lines under the properties. The border of
an entity, an association and a link carry their identifier in a
`<title>`.

### The command

```
foregram draw <file.fg> <out.svg|out.png> [--scale <n>]
```

`draw` reads the file and refuses what [`check`](#checking) refuses, with
the same codes at the same places; it then lowers the model, lays the graph
out with the [layout engine](exchange-format.md#layout-engine) of the
product, in the `@direction` of the file, and writes the image, SVG or PNG
by the extension of the output file. `--scale` gives the PNG its pixels per
pixel of the drawing, 1 by default and 8 at most; an SVG has none. The
sheet fits the drawing and its margin. The title of the drawing is the name
of the file without its extension, `stdin` for the standard input, `-`.

```
gestpret.fg: drawn into gestpret.svg (2 entities, 1 association)
```

A model whose texts are in Chinese, Japanese or Korean declares the
language, which picks the forms of the characters:

```
@notation merise
@lang ja

entity CUSTOMER "顧客" {
  #顧客番号
  氏名
  電話番号
}

entity PRODUCT "商品" {
  #商品コード
  商品名
  "単価 (€)"
}

association ORDER "注文する" {
  注文日
  数量
  CUSTOMER 0,n
  PRODUCT 0,n
}
```

Identifiers stay ASCII; the labels and the properties are what the drawing
shows. They may hold emoji, which are drawn in colour:

```
@notation merise

entity CLIENT "Client 🧑" {
  #id_client
  nom
  "pays 🇫🇷"
}

association RECOIT "reçoit 🚚 par" {
  "signé ✍🏽"
  CLIENT 0,n
  COLIS 1,1
}

entity COLIS "Colis 📦" {
  #numero
  poids
  "fragile ⚠️"
  "dépôt © 1️⃣"
}
```

With `@emoji mono` in the header, they take the ink of the text around them,
all but `⚠️` and `1️⃣`, which ask for their colours by U+FE0F.

A file that declares no notation is refused, though `check` finds it well
formed: nothing says how to draw it. For a file `plain.fg` that holds
`entity MEMBRE { #id }` alone:

```
plain.fg:1:1: error[SRC018]: no `@notation`: a file to draw declares one, and the notations are `merise`
plain.fg: refused (1 error)
```

A refused file writes no image, and leaves the one that was there. The exit
codes are those of `check`, 2 also when the image cannot be written, and 3
on an [internal error](exchange-format.md#internal-errors). Under `--json`,
the result is an object of kind `rendered`, whose key is `cli.drawn`.

The same file gives the same bytes, on every machine. The four models below,
the one in Japanese and the one with emoji above are held so, as SVG, in
`crates/foregram/tests/drawn/`: they change with the look, and with the
layout engine.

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

## Example files

The tests of the reader read these files by name, in
`crates/foregram-merise/tests/data/`; this section shows each of them as
it is, and a test holds the two together. Every file is well formed and
in canonical form; every accepted file is a valid CDM; every refused
file gets one refusal, of its own code, and its `check` output is shown
under it. The file of the section on checking, where refusals add up, is
in the same directory.

### Accepted

`entity.fg` — An entity: a composite identifier of two properties, a label, a property written as a string.

```
@notation merise

entity SIEGE "Siège" {
  #rang
  #numero
  categorie
  "prix de base"
}
```

`association.fg` — A binary association that carries a property of its own.

```
@notation merise

entity MEMBRE {
  #id_membre
  nom
}

entity MATERIEL {
  #id_materiel
  designation
}

association PRET {
  date_pret
  MEMBRE 0,n
  MATERIEL 0,n
}
```

`ternary.fg` — A ternary association: three links, and a property.

```
@notation merise

entity ENSEIGNANT {
  #id_enseignant
}

entity CLASSE {
  #id_classe
}

entity MATIERE {
  #id_matiere
}

association ENSEIGNER {
  heures
  ENSEIGNANT 0,n
  CLASSE 1,n
  MATIERE 0,n
}
```

`reflexive.fg` — A reflexive association: the same entity linked twice, the links told apart by their order.

```
@notation merise

entity EMPLOYE {
  #matricule
  nom
}

association ENCADRER {
  EMPLOYE 0,n
  EMPLOYE 0,1
}
```

`string.fg` — Strings: an identifier property with a blank, a property named like an entity, and a link whose entity is a string.

```
@notation merise

entity MEMBRE {
  "#numéro de membre"
}

entity CARTE {
  #numero
}

association DETENIR {
  "MEMBRE"
  "date d'émission"
  "MEMBRE" 1,1
  CARTE 0,1
}
```

`layout.fg` — What the notation leaves alone: a directive and attributes of the layout, and labels.

```
@notation merise
@direction right

entity CLIENT "Client" {
  @layer 1
  #id_client
  nom
}

entity COMMANDE "Commande" {
  @layer 2
  #numero
}

association PASSER "passe" {
  CLIENT 0,n
  COMMANDE 1,1
}
```

### Refused

`refuse-MER001.fg` — a kind that is neither `entity` nor `association`:

```
@notation merise

table CLIENT {
  #id
}
```

```
refuse-MER001.fg:3:1: error[MER001]: kind `table`: a Merise element is an `entity` or an `association`
refuse-MER001.fg: refused (1 error)
```

`refuse-MER002.fg` — an element inside another:

```
@notation merise

entity A {
  #id

  entity B {
    #id
  }
}
```

```
refuse-MER002.fg:6:3: error[MER002]: element `B` inside `A`: Merise has no container
refuse-MER002.fg: refused (1 error)
```

`refuse-MER003.fg` — a line that is neither a property nor a link:

```
@notation merise

entity A {
  #id
  nom : texte
}
```

```
refuse-MER003.fg:5:3: error[MER003]: a content line is a property, one value, or a link, an entity then its cardinality
refuse-MER003.fg: refused (1 error)
```

`refuse-MER004.fg` — a link in an entity:

```
@notation merise

entity A {
  #id
  B 0,n
}

entity B {
  #id
}
```

```
refuse-MER004.fg:5:3: error[MER004]: link to `B` in entity `A`: only an association carries links
refuse-MER004.fg: refused (1 error)
```

`refuse-MER005.fg` — a cardinality not written as one of the four words:

```
@notation merise

entity A {
  #id
}

entity B {
  #id
}

association R {
  A 0,N
  B 0,n
}
```

```
refuse-MER005.fg:12:5: error[MER005]: cardinality `0,N`: the cardinalities are `0,1`, `0,n`, `1,1` and `1,n`
refuse-MER005.fg: refused (1 error)
```

`refuse-MER006.fg` — a link to an association:

```
@notation merise

entity A {
  #id
}

entity B {
  #id
}

association R {
  A 0,n
  B 0,n
}

association S {
  A 0,n
  R 0,n
}
```

```
refuse-MER006.fg:18:3: error[MER006]: link to association `R`: a link names an entity
refuse-MER006.fg: refused (1 error)
```

`refuse-MER007.fg` — an association with a single link:

```
@notation merise

entity A {
  #id
}

association R {
  A 0,n
}
```

```
refuse-MER007.fg:7:13: error[MER007]: association `R` has 1 link: it needs two at least
refuse-MER007.fg: refused (1 error)
```

`refuse-MER008.fg` — a link with no cardinality:

```
@notation merise

entity A {
  #id
}

entity B {
  #id
}

association R {
  A
  B 0,n
}
```

```
refuse-MER008.fg:12:3: error[MER008]: link to entity `A` without its cardinality; a property of that name is written as a string
refuse-MER008.fg: refused (1 error)
```

`refuse-MER009.fg` — an entity with no identifier:

```
@notation merise

entity A {
  nom
}
```

```
refuse-MER009.fg:3:8: error[MER009]: entity `A` has no identifier: one property at least starts with `#`
refuse-MER009.fg: refused (1 error)
```

`refuse-MER010.fg` — an identifier in an association:

```
@notation merise

entity A {
  #id
}

entity B {
  #id
}

association R {
  #date
  A 0,n
  B 0,n
}
```

```
refuse-MER010.fg:12:3: error[MER010]: identifier `#date` in association `R`: an association has no identifier of its own
refuse-MER010.fg: refused (1 error)
```

`refuse-MER011.fg` — a property given twice:

```
@notation merise

entity A {
  #id
  nom
  nom
}
```

```
refuse-MER011.fg:6:3: error[MER011]: property `nom` already given at 5:3
refuse-MER011.fg: refused (1 error)
```

`refuse-MER012.fg` — a property with no name:

```
@notation merise

entity A {
  #id
  ""
}
```

```
refuse-MER012.fg:5:3: error[MER012]: property with no name: an empty string, or `#` with nothing after it
refuse-MER012.fg: refused (1 error)
```

`refuse-SRC015.fg` — a link to an identifier no element has, refused by the format's lookup:

```
@notation merise

entity A {
  #id
}

association R {
  A 0,n
  B 0,n
}
```

```
refuse-SRC015.fg:9:3: error[SRC015]: reference `B`: no element has this identifier
refuse-SRC015.fg: refused (1 error)
```
