# Source format of a diagram

A diagram is written in one text file, read by the compiler and by the
agent that drives it, and edited by hand. This document fixes the
**grammar** of that file and the **document model** it yields; it fixes
nothing about what the elements mean. Meaning belongs to the **notation**
the file declares — the Merise conceptual data model first, UML later —
and the notation's rules live in their own documents: [`merise.md`](merise.md)
for the first.

**One file is one drawing.** `gestpret.fg` becomes `gestpret.svg`.
Several views of the same elements, and elements shared between files,
are not described here; nothing in the grammar prevents them.

The file extension is `.fg`.

Three parties read the file, and the grammar serves all three:

- **the agent**, which needs a strict format: a refusal always carries a
  line and a column, and the same source always yields the same bytes;
- **the human**, who writes and reads it by hand, so the file stays close
  to prose: one line per fact, no quoting unless a label needs it;
- **the editor** to come, which rewrites the file in canonical form after
  every gesture, so the canonical form must lose nothing — not even a
  comment.

The reader is written by hand, with positions on every token and every
node from the first version; numbers are kept as text; lengths and
columns count code points; every refusal of a file is collected and
reported, sorted by position; the reader never panics. These rules
follow the lessons of an earlier parser of the same author, where
positions had to be retrofitted token by token.

## Text

- **UTF-8**, with or without a byte order mark, which is dropped. Any
  other encoding is refused at the first offending byte.
- **Lines** end with `LF` or `CRLF`; the canonical form writes `LF`.
- **Positions** are a line and a column, both from 1, the column in
  code points — the same convention as the exchange format.
- **Whitespace** is the space and the tab, between tokens. Indentation
  carries no meaning: blocks are delimited by braces, and the canonical
  form indents by two spaces per level.
- **Control characters** other than tab and the line ends are refused;
  a `CR` that is not followed by `LF` is one.

## Tokens

| Token | Form |
|---|---|
| **word** | a maximal run of characters that are neither whitespace nor `{`, `}`, `;` nor `"`, and that does not start `//` |
| **string** | `"…"` on one line, with the escapes `\"`, `\\`, `\n`, `\t` and `\u{H…}` (one to six hexadecimal digits, a Unicode scalar value) |
| **punctuation** | `{`, `}`, `;` |
| **end of line** | significant: it ends a directive, an element head or a content line |
| **comment** | `//` to the end of the line, kept by the canonical form |

A word is text and stays text: `0,n`, `#id_membre`, `12.5` and `MEMBRE`
are words, and the format converts none of them. A notation that wants
a number parses the word itself and refuses it with the word's position.

Comments are written `//`, not `#`: in the seed of the Merise notation a
`#` marks an identifier (`#id_membre`), and a content line must be able
to start with it.

## Structure

```
file       = header { element | ';' | eol }
header     = { directive | ';' | eol }
directive  = '@' word { value } end
element    = kind id [ label ] '{' body '}'
body       = { item }
item       = element | attribute | content | ';' | eol
attribute  = '@' word { value } end
content    = value { value } end
value      = word | string
end        = eol | ';'
```

where `kind` and `id` are words, `label` is a string, `@` followed by a
word is one word starting with `@`, and blank lines and comments may
appear anywhere a token may.

**Values followed by `{` are an element head; values that start with a
word starting with `@` are a directive or an attribute; any other values
are content.** An item ends at the end of its line, at a `;`, or before
a `}`. A line usually holds one item, so the rule reads line by line: a
line with `{` is an element head, a line starting with `@` a directive or
an attribute, any other line content. Nothing else tells them apart, and
in particular the format does not know the kinds of the notation: `entity`, `association`, `group`, or any other
word, parses the same way. The notation decides which kinds exist and
what their content means.

### Header

The header is the directives before the first element: what the file as
a whole declares.

```
@notation merise
@direction right
```

A directive is `@`, a key, then zero or more values. In this version of
the format every value is opaque but four: the format keeps the words and
strings with their positions and interprets none of them, except the
values of `@notation`, `@direction`, `@lang` and `@emoji`.

`@notation` picks the rules the content lines are read by. It must be
one value naming a notation the format knows — `merise` only in this
version, written so —, otherwise the file is refused with `SRC016`: a
mistyped notation would otherwise pass for a file checked by none. A file
with no `@notation` is well formed; it can be checked and rewritten, not
drawn: `foregram draw` refuses it with `SRC018`, rather than guess.

`@direction` says in which direction the layers of the drawing follow
one another, whatever the notation: `right`, `down`, `left` or `up`, the
words of the exchange format, written so. It must be one of them,
otherwise the file is refused with `SRC017`: a mistyped direction would
otherwise be drawn in another one without a word. A file with no
`@direction` leaves the choice to the layout, which goes `right`.

`@lang` says in which language the Chinese, Japanese or Korean texts of
the drawing are, whatever the notation: `ja`, `zh-Hans`, `zh-Hant` or
`ko`, the BCP 47 tags, written so. The characters do not say it: Unicode
gives one code to an ideograph these languages draw differently. It must
be one of them, otherwise the file is refused with `SRC019`; `zh` alone,
which does not tell simplified from traditional characters, is not one. A
file with no `@lang` is well formed, and none is supposed: a character
that takes the CJK font is then refused where the texts are checked, see
[Embedded fonts](exchange-format.md#embedded-fonts). In a file without
such a character the directive is allowed and changes nothing.

`@emoji` says how the emoji of the drawing are shown, whatever the
notation: `color`, in their colours, or `mono`, in the ink of the text
around them. It must be one of the two, otherwise the file is refused with
`SRC020`. A file with no `@emoji` shows them in colour. An emoji followed by
a selector of its own, U+FE0F for the colours or U+FE0E for the ink, keeps
to it; what each font has is said under
[Embedded fonts](exchange-format.md#embedded-fonts).

The layout and the renderer will read the other directives that pin a
drawing — window, ratio — when they exist. A directive after the first
element is refused: the header is in one place. A key given twice in the
header is refused.

### Element

```
entity MATERIEL "Matériel prêté" {
  #id_materiel
  designation
  @layer 0
}
```

An element is a **kind**, an **identifier**, an optional **label**, and a
block.

- The **kind** is a word, meaningful to the notation only.
- The **identifier** names the element for every reader: a reference in
  another element, a refusal, the agent that asks for a change, the
  editor that applies one. It is made of ASCII letters, digits and `_`,
  starts with a letter or `_`, and is case-sensitive. Accents and spaces
  belong to the label. An identifier is **unique in the whole file**,
  nesting included: the second definition is refused, with the position
  of the first.
- The **label** is a string, the text the drawing shows when it differs
  from the identifier; without a label the identifier is shown. Only a
  string may stand between the identifier and the brace.
- The **block** is mandatory, opened on the head line and closed by `}`
  on any later line, or on the same one. An empty block is `{}`.

The head is the tokens before `{` on its line: the kind, the identifier
and the label, in that order, and nothing else is accepted there.

### Body

The block holds **items**, in the author's order, which the format
keeps:

- a **child element**, with the same grammar, which makes its parent a
  container — `group VENTES "Ventes" { entity CLIENT { … } }`;
- an **attribute**, `@` then a key and values, read by the format or by
  the layout, never by the notation: `@layer 1`;
- a **content line**, one or more values that the notation reads and
  the format keeps as a list of tokens: `#id_membre`, `nom`,
  `MEMBRE 0,n`.

The end of the line ends an attribute or a content line; `;` ends one on
the same line, so that `entity CLIENT { #id_client; nom }` is the same
element as its four-line form. A `}` also ends the item before it on the
same line. Nesting is limited to 32 levels of blocks; deeper is refused.

A key given twice in the same block is refused.

### What the format checks, and what it leaves

The format refuses what breaks the grammar above, and what breaks the
two rules it owns: the identifier's form and its uniqueness. It accepts
any kind, any directive key, any content: a file with no `@notation`
is **well-formed** when its text parses, and that is all `foregram
check` says of it. A file that declares a notation is then read by it,
by rules of their own: [`merise.md`](merise.md) for Merise.

Which content words name other elements is the notation's business —
in Merise, the first word of `MEMBRE 0,n` does. The format provides the
lookup, by identifier, that a notation uses to resolve them and to
refuse a reference to an element that does not exist: an **index** of
every element of the document, nesting included, built once the whole
file is read. Hence a reference may stand before the definition it
points to. The index answers for any text, a word or a string alike,
with case mattering; it refuses an unknown identifier with `SRC015`, at
the position of the value given; and it knows nothing of the element a
value comes from, so an element may name itself and the notation judges
whether that makes sense. Nothing in the format itself produces `SRC015`:
the notation does, when it resolves the entity of a link.

## Document model

What a well-formed file becomes, and what the public API of the reader
returns:

- a **document**: its directives, then its top-level elements, in file
  order;
- a **directive**: key, values, position of the `@`;
- an **element**: kind, identifier, optional label, items in file
  order, position of the kind; each item is a child element, an
  attribute (key, values, position) or a content line (values,
  position of the first);
- a **value**: a word or a string, its text — the string decoded —, its
  position.

Every node carries the position of its first character, so that any
later refusal — by the notation, by the layout — points into the file
the author wrote; an element also carries the position of its
identifier and of its closing `}`.

**Comments** are kept, each with its text after `//` (trailing blanks
dropped) and its position, attached to the item they stand with, for the
canonical form to write them back there; the notation does not read
them. A comment at the end of a line belongs to the item on that line:
the directive, attribute or content line it ends, the element whose `{`
or whose `}` it follows. A comment on its own line belongs to the item
that follows it, or, when none follows in the block, to the end of that
block. The comments before the first directive or element of the file
are its **preamble**, and the comments on their own line after the last
item of the file are its end. The layout of whitespace — blank lines,
indentation, items on one line — is not kept.

## Canonical form

```
foregram canon <file.fg>
```

rewrites a source file in its one fixed form, and `Document::to_text`
is the function behind it. Reading the canonical form gives the same
document, positions apart, and writing it again gives the same bytes:
two files with the same content are the same bytes, whatever their
layout. This is the form the editor rewrites after every gesture. The
rules:

- **one item per line**: a directive, an attribute, a content line, an
  element head, a `}`; `;` is never written; an empty block is `{}` on
  the head line, unless a comment follows its `{`;
- **two spaces per level** of block, one space between tokens, no
  trailing blank, `LF`, a final line break — and no line at all for the
  empty document;
- **the author's order** of directives, elements and items, untouched;
- **the label** written only when it differs from the identifier;
- **a word as written, a string as a string**, with the shortest escape
  for each character: `\"`, `\\`, `\n`, `\t`, `\u{…}` for the other
  control characters, every other character as itself; a value that
  cannot stand as a word — one with a blank, say — is written as a
  string;
- **every comment where it stood**: the preamble first, then a blank
  line; a comment on its own line just above its item, at the item's
  indentation, or at the end of its block; a comment at the end of a
  line after one space;
- **blank lines by rule**, never the author's: one after the preamble,
  one between two entries of a file or of a block when at least one of
  them is an element — between the header and the first element,
  between two elements, between a content line and a child element —
  and none anywhere else: none between content lines and attributes,
  none inside the header, none before the `}`.

One file, as written and as rewritten:

```
// GestPret, folded.

// (the drawing)
@notation merise ; @direction right
entity MEMBRE "MEMBRE" { #id_membre; nom }   // members
   entity   MATERIEL   {
  #id_materiel // key

  designation
  @layer 1 }
// the association
association PRET { date_pret;
  MEMBRE 0,n; MATERIEL 0,n
  // that is all
}
```

```
// GestPret, folded.
// (the drawing)

@notation merise
@direction right

entity MEMBRE {
  #id_membre
  nom
} // members

entity MATERIEL {
  #id_materiel // key
  designation
  @layer 1
}

// the association
association PRET {
  date_pret
  MEMBRE 0,n
  MATERIEL 0,n
  // that is all
}
```

Under `--json`, the result of `canon` is one object on one line, `kind`
`canonical`, with the canonical text as a string under `document`:

```
{"kind": "canonical", "file": "g.fg", "document": "@notation merise\n\nentity A {}\n"}
```

A refused file is not rewritten: its refusals come out instead, with
exit code 1, as for the exchange format.

## Checking

```
foregram check <file.fg>...
```

`check` reads each file, even after a refusal, and says whether it is
well formed: its text, its grammar, its identifiers, as the rest of this
document describes them. A file named `-` is the standard input. A
well-formed file with no `@notation` gets one line, which counts its
elements, at every depth, and the directives of its header — here
`container.fg`, one of the example files below:

```
container.fg: well-formed source (5 elements, 0 directives)
```

A well-formed file that declares a notation is then read by its rules,
and the line is the notation's: [`merise.md`](merise.md#checking) for
Merise.

A refused file gets its refusals on the error output, sorted by
position, then one line that counts them, as for the exchange format.
For the file `check.fg`, one of the example files below:

```
entity A {
  #a
}
entity 1b {
```

```
check.fg:4:8: error[SRC009]: identifier `1b`: only ASCII letters, digits and `_`, not starting with a digit
check.fg:4:11: error[SRC007]: block not closed before the end of the file
check.fg: refused (2 errors)
```

The exit code is 0 when every file is well formed, 1 when a file is
refused, 2 on a wrong call or a file that cannot be read; 3 is reserved
to an internal error, as in [the exchange
format](exchange-format.md#internal-errors), which no reading of a source
file produces. For a file with no `@notation`, `check` builds no
index: nothing resolves its content words, and `SRC015` comes out only
of a notation, under its own rules.

`--lang fr` says the same in French, with the same codes and positions;
`--json` writes the stream described in
[the exchange format](exchange-format.md#diagnostics-as-json): one
`valid` object per well-formed file, one `diagnostic` object per
refusal, one `error` object per file that cannot be read. The same file,
read from the standard input:

```json
{"kind": "diagnostic", "file": "<stdin>", "code": "SRC009", "line": 4, "col": 8, "key": "SRC009", "args": {"id": "1b"}, "text": "identifier `1b`: only ASCII letters, digits and `_`, not starting with a digit"}
{"kind": "diagnostic", "file": "<stdin>", "code": "SRC007", "line": 4, "col": 11, "key": "SRC007", "args": {}, "text": "block not closed before the end of the file"}
```

## Refusals

A refusal carries a code of the family **`SRC`**, a position, and a
sentence from the catalogue, in English or in French, as text or as
JSON, exactly like the refusals of the exchange format. The reader
collects every refusal it can find in the file and reports them sorted
by position; a file with one refusal is not read further by the
notation, and the reader returns no partial document.

After a refusal the reader goes on, so that one pass reports what it
can:

- bytes that are not UTF-8 stop the reading: `SRC001` is then the only
  refusal;
- a control character is skipped as a blank, and refused once per line
  at most;
- a faulty escape is skipped; a string not closed ends with its line;
- a faulty item — a directive, an attribute, an element head — is
  dropped up to its end, the end of its line, a `;` or a `}`; a faulty
  element head still opens its block, so that the braces stay paired
  and the block is read for its own refusals;
- outside every element, a run of lines that are not element heads is
  refused once, at its first line;
- a block deeper than 32 levels is refused at its `{` and skipped
  without being read, its braces only counted;
- each block still open at the end of the file is refused at its `{`.

A duplicate identifier or key is refused at its second occurrence; the
sentence gives the position of the first.

A code is three capital letters, then three digits; `000` is never
given. The family of the source format was once `T`, with the same
numbers:

| Before | Now | Family |
|---|---|---|
| `T` | `SRC` | source format |

| Code | Refuses |
|---|---|
| SRC001 | text that is not UTF-8 |
| SRC002 | a control character other than tab and the line ends, a lone `CR` included |
| SRC003 | a string not closed before the end of its line |
| SRC004 | an escape that is not `\"`, `\\`, `\n`, `\t` or `\u{H…}` |
| SRC005 | a `\u{…}` that is not a Unicode scalar value |
| SRC006 | a `}` with no open block |
| SRC007 | the end of the file inside a block, at the block's `{` |
| SRC008 | an element head that is not kind, identifier, optional label; outside every element, a line that is neither an element head nor, before the first element, a directive |
| SRC009 | an identifier with a character outside ASCII letters, digits and `_`, or starting with a digit |
| SRC010 | a directive after the first element |
| SRC011 | a `@` with no key |
| SRC012 | an identifier already defined, with the position of the first definition |
| SRC013 | a directive or attribute key given twice in the same header or block |
| SRC014 | more than 32 nested blocks |
| SRC015 | a reference to an identifier no element has — produced by the lookup, when a notation resolves a content word |
| SRC016 | a `@notation` that does not name one known notation: an unknown word, no word, or more than one |
| SRC017 | a `@direction` that does not name one direction: an unknown word, no word, or more than one |
| SRC018 | a file to draw with no `@notation`, at the start of the file — produced by `foregram draw`, never by `check` |
| SRC019 | a `@lang` that does not name one language: an unknown word, no word, or more than one |
| SRC020 | an `@emoji` that does not name one way to show them: an unknown word, no word, or more than one |

The codes are reserved here and produced by the reader, `SRC015` by its
lookup and `SRC018` when the document is to be drawn; the
documentation of the reader lists exactly the codes it produces, and a
test holds the two together.

## Example

GestPret, the seed's example model, in the source format:

```
// GestPret: members borrow equipment.

@notation merise
@direction right

entity MEMBRE {
  #id_membre
  nom
  prenom
  courriel
  date_adhesion
  actif
}

entity MATERIEL "Matériel" {
  #id_materiel
  #reference
  designation
  date_achat
  valeur_achat
  en_service
}

association PRET {
  date_pret
  date_retour_prevue
  date_retour_reelle
  MEMBRE 0,n
  MATERIEL 0,n
}
```

The same with a container and items on one line, which the canonical
form unfolds:

```
@notation merise

group PERSONNES "Personnes" {
  entity MEMBRE { #id_membre; nom; prenom }
}
entity MATERIEL { #id_materiel; designation }
association PRET { date_pret; MEMBRE 0,n; MATERIEL 0,n }
```

```
@notation merise

group PERSONNES "Personnes" {
  entity MEMBRE {
    #id_membre
    nom
    prenom
  }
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

That file shows the grammar of a container. It is well-formed, and it
is not a valid Merise model: the notation knows no `group` and refuses
an element inside another — see [`merise.md`](merise.md).

The four conceptual data models of the in-house corpus are written in
this format next to their seed form, under `corpus/mcd/`:
`gestpret.fg`, `commande.fg`, `employe.fg` and `interpreteur_wl.fg`.

## Example files

The tests of the reader read these files by name, in
`crates/foregram-source/tests/data/`; this section shows each of them
as it is, and a test holds the two together. Every accepted file is in
canonical form but one, which the canonical form unfolds; every refused
file gets one refusal, of its own code, and its `check` output is shown
under it. The file of the section on checking, where refusals add up,
is in the same directory.

Two refused files are not text: in them, and only in them, `\xHH`
stands for the byte of hexadecimal value `HH`. `SRC015` has no file
here: only the lookup produces it, when a notation resolves a reference,
and its file is with [the notation's](merise.md#example-files). `SRC018`
has none either: `check` accepts the files it refuses to draw. The
accepted files show the grammar alone: those that declare `@notation
merise` are not all valid conceptual data models, which `check` reads
them as.

### Accepted

`empty.fg` — The empty file: no header, no element.

```
```

`header.fg` — A header: directives, before the first element, whose
values the format keeps opaque.

```
@notation merise
@direction right
@title "Members and loans"

entity MEMBRE {}
```

`element.fg` — Elements: a kind word, an identifier, a block. The kind
is any word; the notation gives it its sense.

```
entity MEMBRE {
  nom
}

association PRET {
  date_pret
}
```

`label.fg` — Labels: a string after the identifier, with accents and
blanks the identifier cannot hold.

```
entity MATERIEL "Matériel" {
  designation
}

entity LIEU "Lieu de prêt" {
  adresse
}
```

`content.fg` — Content lines: words, as many as the line holds, read by
the notation; a word may hold `/` and `#`.

```
entity MEMBRE {
  #id_membre
  nom
  page http://example.org/membres
}

association PRET {
  date_pret
  MEMBRE 0,n
  MATERIEL 0,n
}
```

`attribute.fg` — Attributes: a `@` line in a block, among its content
lines.

```
entity MEMBRE {
  @layer 1
  @order 2
  #id_membre
  nom
}
```

`semicolon.fg` — Items on one line, apart by `;`; this file is not in
canonical form.

```
entity MEMBRE { #id_membre; nom; prenom }
association PRET { date_pret; MEMBRE 0,n; MATERIEL 0,n }
```

Its canonical form:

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

`container.fg` — Containers: an element whose block holds elements, at
any depth up to 32 blocks.

```
group PERSONNES "Personnes" {
  @layer 0

  entity MEMBRE {
    nom
  }

  group BUREAU "Bureau" {
    entity PRESIDENT {}
  }
}

entity MATERIEL {}
```

`string.fg` — Strings and their escapes, in a label and in content
lines; the empty string is a value.

```
entity MEMBRE "Membre \"actif\"" {
  note "deux mots"
  chemin "C:\\prets"
  lignes "un\ndeux" "a\tb" "bip\u{7}"
  vide ""
}
```

`comment.fg` — Comments: the preamble, a comment on its own line before
its item or at the end of a block, a comment at the end of a line.

```
// Members and loans: the preamble, set apart by a blank line.

@notation merise

// Comes with the element below.
entity MEMBRE {
  #id_membre // the key
  nom
  // Ends the block.
} // after the closing brace
```

`empty-block.fg` — Empty blocks: `{}` on the head line, or the `}` on
its own line when a comment follows the `{`.

```
entity MEMBRE {}

entity MATERIEL { // to be filled
}
```

### Refused

`refuse-SRC001.fg` — bytes that are not UTF-8: here `\xff`:

```
entity A {
  ab\xffc
}
```

```
refuse-SRC001.fg:2:5: error[SRC001]: invalid bytes: the text must be UTF-8
refuse-SRC001.fg: refused (1 error)
```

`refuse-SRC002.fg` — a control character: here `\x07`, the bell:

```
entity A {
  a\x07b
}
```

```
refuse-SRC002.fg:2:4: error[SRC002]: control character U+0007 refused: only tab and line ends are allowed
refuse-SRC002.fg: refused (1 error)
```

`refuse-SRC003.fg` — a string not closed on its line:

```
entity A {
  "open
}
```

```
refuse-SRC003.fg:2:3: error[SRC003]: string not closed before the end of its line
refuse-SRC003.fg: refused (1 error)
```

`refuse-SRC004.fg` — an unknown escape:

```
entity A {
  "\q"
}
```

```
refuse-SRC004.fg:2:4: error[SRC004]: unknown escape `\q`
refuse-SRC004.fg: refused (1 error)
```

`refuse-SRC005.fg` — an escape outside the Unicode scalar values:

```
entity A {
  "\u{D800}"
}
```

```
refuse-SRC005.fg:2:4: error[SRC005]: escape `\u{D800}` is not a Unicode scalar value
refuse-SRC005.fg: refused (1 error)
```

`refuse-SRC006.fg` — a `}` with no open block:

```
entity A {}
}
```

```
refuse-SRC006.fg:2:1: error[SRC006]: `}` with no open block
refuse-SRC006.fg: refused (1 error)
```

`refuse-SRC007.fg` — a block not closed at the end of the file:

```
entity A {
  nom
```

```
refuse-SRC007.fg:1:10: error[SRC007]: block not closed before the end of the file
refuse-SRC007.fg: refused (1 error)
```

`refuse-SRC008.fg` — a line outside every element:

```
entity A {
  nom
}
prenom
```

```
refuse-SRC008.fg:4:1: error[SRC008]: outside every element, a line is an element head or, before the first element, a directive
refuse-SRC008.fg: refused (1 error)
```

`refuse-SRC009.fg` — an identifier starting with a digit:

```
entity 1b {}
```

```
refuse-SRC009.fg:1:8: error[SRC009]: identifier `1b`: only ASCII letters, digits and `_`, not starting with a digit
refuse-SRC009.fg: refused (1 error)
```

`refuse-SRC010.fg` — a directive after the first element:

```
entity A {}

@notation merise
```

```
refuse-SRC010.fg:3:1: error[SRC010]: directive `@notation` after the first element: the header comes before every element
refuse-SRC010.fg: refused (1 error)
```

`refuse-SRC011.fg` — a `@` with no key:

```
@ notation merise
```

```
refuse-SRC011.fg:1:1: error[SRC011]: `@` with no key
refuse-SRC011.fg: refused (1 error)
```

`refuse-SRC012.fg` — an identifier defined twice:

```
entity A {}

entity A {}
```

```
refuse-SRC012.fg:3:8: error[SRC012]: identifier `A` already defined at 1:8
refuse-SRC012.fg: refused (1 error)
```

`refuse-SRC013.fg` — a header key given twice:

```
@notation merise
@notation uml
```

```
refuse-SRC013.fg:2:1: error[SRC013]: key `@notation` already given at 1:1
refuse-SRC013.fg: refused (1 error)
```

`refuse-SRC014.fg` — 33 nested blocks:

```
group G0 {
  group G1 {
    group G2 {
      group G3 {
        group G4 {
          group G5 {
            group G6 {
              group G7 {
                group G8 {
                  group G9 {
                    group G10 {
                      group G11 {
                        group G12 {
                          group G13 {
                            group G14 {
                              group G15 {
                                group G16 {
                                  group G17 {
                                    group G18 {
                                      group G19 {
                                        group G20 {
                                          group G21 {
                                            group G22 {
                                              group G23 {
                                                group G24 {
                                                  group G25 {
                                                    group G26 {
                                                      group G27 {
                                                        group G28 {
                                                          group G29 {
                                                            group G30 {
                                                              group G31 {
                                                                group G32 {
}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}
```

```
refuse-SRC014.fg:33:75: error[SRC014]: more than 32 nested blocks
refuse-SRC014.fg: refused (1 error)
```

`refuse-SRC016.fg` — a notation the format does not know:

```
@notation merisse

entity A {
  #id
}
```

```
refuse-SRC016.fg:1:11: error[SRC016]: unknown notation `merisse`: the notations are `merise`
refuse-SRC016.fg: refused (1 error)
```

`refuse-SRC017.fg` — a direction the format does not know:

```
@notation merise
@direction sideways

entity A {
  #id
}
```

```
refuse-SRC017.fg:2:12: error[SRC017]: unknown direction `sideways`: the directions are `right`, `down`, `left`, `up`
refuse-SRC017.fg: refused (1 error)
```

`refuse-SRC019.fg` — a language the format does not know:

```
@notation merise
@lang zh

entity A {
  #id
}
```

```
refuse-SRC019.fg:2:7: error[SRC019]: unknown language `zh`: the languages are `ja`, `zh-Hans`, `zh-Hant`, `ko`
refuse-SRC019.fg: refused (1 error)
```

`refuse-SRC020.fg` — a way to show the emoji the format does not know:

```
@notation merise
@emoji black

entity A {
  #id
}
```

```
refuse-SRC020.fg:2:8: error[SRC020]: unknown way to show the emoji `black`: the ways are `color`, `mono`
refuse-SRC020.fg: refused (1 error)
```
