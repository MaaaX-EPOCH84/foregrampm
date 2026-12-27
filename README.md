# ForegramPM

Project management in text files, driven by an AI: UML and Merise
diagrams written as text and rendered as images for the documentation.

The name: *foreman* + *diagram*, and *PM* for *project management*.

The project is being scoped — see `docs/genese.md` (in French).

The project lives on GitHub: https://github.com/MaaaX-EPOCH84/foregrampm.
Issues and pull requests go there; any other copy is only a mirror.

## Layout benchmark

The layout engine is judged on a benchmark. Its exchange format — the
graph an engine receives, the layout it returns — is described in
[`docs/exchange-format.md`](docs/exchange-format.md).

`foregram` is the product command line: it validates, rewrites in
canonical form, measures and draws files of that format — and checks,
rewrites and draws the source file of a diagram, `.fg`, described in
[`docs/source-format.md`](docs/source-format.md) — and with
`--json` writes its results and refusals as JSON, one object per line;
`--lang fr` says them in French, English being the default. It exits 0
when everything is valid, 1 on a refused file, 2 on a wrong call or an
unreadable file, 3 on an internal error — a fault of the product, family
`INT`, which asks to be reported.

The first notation a source file is written in is the Merise conceptual
data model: entities, associations, properties and cardinalities, and
what is refused, are described in [`docs/merise.md`](docs/merise.md).
`foregram check` reads a file that declares `@notation merise` by its
rules, and says of a valid one how many entities and associations it
has; a file with no `@notation` is only said to be well-formed.
`foregram draw` turns a valid model into an SVG or a PNG: it lowers it to
a graph of the exchange format, each box sized from its text measured with
the embedded font, lays the graph out with its own engine, a first simple
one, and draws it in colour in the look of the notation.

```
cargo test
cargo run -p foregram -- validate <graph.json> [<layout.json>...]
cargo run -p foregram -- check <file.fg>...
cargo run -p foregram -- canon <file.json|file.fg>
cargo run -p foregram -- metrics <graph.json> <layout.json>...
cargo run -p foregram -- render <graph.json> <layout.json> <out.svg|out.png> [--scale <n>]
cargo run -p foregram -- draw <file.fg> <out.svg|out.png> [--scale <n>]
```

`foregram-bench` converts the third-party formats and drives the engines
it compares, the two references and the product's own; a converted graph
goes to `foregram` through the standard input:

```
cargo run -p foregram-bench -- graphml g.graphml | cargo run -p foregram -- validate -
cargo run -p foregram-bench -- layout foregram corpus/cache g.graphml
```

The public corpora — Rome, North and elk-models — are not versioned.
`corpus/fetch.sh` downloads them into `corpus/cache/` (ignored by Git)
and checks them against [`corpus/manifest.txt`](corpus/manifest.txt),
which records each address, version, SHA-256 or commit, file count and
licence. Running it again downloads nothing and checks everything; it
needs `curl`, `git`, `tar` and `sha256sum`.

```
corpus/fetch.sh [rome] [north] [elk-models]
```

Rome and North are GraphML; the benchmark converts them in memory. The
check below converts all 12,811 graphs and compares each with the
`Graph.log` of its archive:

```
cargo run --release -p foregram-bench -- check-corpus corpus/cache
cargo run -p foregram-bench -- graphml <file.graphml>
```

`corpus/fingerprint.sh` takes the SHA-256 of everything the bench writes
and compares two runs; `corpus/docker/run.sh` repeats a full run in a
Debian container to compare environments. Both are described in the
section "Determinism" of the format document. The figures of both
reference engines, recorded as the bar the own layout engine has to beat,
are under [`corpus/bar/`](corpus/bar/README.md); those of the own engine,
a first simple one, are beside them under
[`corpus/engine/`](corpus/engine/README.md).

Chinese, Japanese and Korean texts are drawn with a font of 40 MB, compiled
in by default; a file that holds some declares its language, `@lang ja` for
instance. Emoji are drawn too, in colour, or in the ink of the text with
`@emoji mono`, from 7 MB of fonts. Scripts written from right to left or
that need shaping, such as Arabic, Hebrew, Devanagari or Thai, are refused,
never drawn wrong: see
[Scripts left out](docs/exchange-format.md#scripts-left-out). Without those
fonts, the command is much smaller:

```
cargo build --release -p foregram --no-default-features
```

## Library

Five product crates, with no I/O and no dependency outside the `png`
feature: `foregram-graph` (graph, layout, strict JSON reader, validation,
canonical form, metrics), `foregram-render` (SVG, and PNG behind the `png`
feature, in the neutral grey look or in the colours of a notation; the
embedded fonts, Lato 2.015 and, behind the `cjk` feature, Noto Sans CJK
2.004, behind the `emoji` one, Noto Color Emoji 2.057 and Noto Emoji 3.002,
for the width of a text, the characters they
draw, the subsets an SVG embeds and the outlines a PNG fills),
`foregram-source` (reader of the source format, lookup by identifier,
canonical form), `foregram-merise` (the Merise notation, from a source
document to a conceptual data model, from the model to a graph sized from
its text, and from its layout to a picture) and `foregram-layout` (the
layout engine: a flat graph in, its layout out, in integers). The public
surface of the five is frozen from **version 0.1.0** on: each crate
documents it at the top of its `src/lib.rs`, `cargo doc` renders it, and a
test (`tests/api.rs`) lists every exported name, so that a new `pub` is a
decision. One example per crate shows its whole path, bytes in, values out;
that of `foregram-merise` goes from a source file to its drawing:

```
cargo run -p foregram-graph --example measure
cargo run -p foregram-render --example draw > components.svg
cargo run -p foregram-source --example read
cargo run -p foregram-merise --example diagram > gestpret.svg
cargo run -p foregram-layout --example place > fork.layout.json
```

## WebAssembly

`scripts/wasm.sh` checks that `foregram-graph`, `foregram-render` (without
the `png`, `cjk` and `emoji` features), `foregram-source`, `foregram-merise` and
`foregram-layout` build for `wasm32-unknown-unknown`
with no special flag. Only the build is held: nothing is run and no web API
is exposed. The target is not installed by the script; if it is missing the
script says so (exit 2):

```
rustup target add wasm32-unknown-unknown
scripts/wasm.sh
```

## Checking the project

`scripts/check.sh` runs every check and prints one line per check: rustfmt,
Clippy (default and all features, warnings denied), the tests (default and all
features), both again on the crates that draw without the CJK font, ShellCheck on the tracked shell scripts, the WebAssembly build, and
the copyright and SPDX header of every tracked `.rs`, `.sh` and `.java` file,
and the fingerprints of the embedded font files.
It exits 0 when all pass and 1 otherwise; a missing tool or target counts as a
failure.

```
scripts/check.sh
```

## Licence

GPL v3 or later — see [LICENSE](LICENSE).

The embedded fonts, under `crates/foregram-render/fonts/`, are under the SIL
Open Font License 1.1: Lato 2.015 by Łukasz Dziedzic, with the Reserved Font
Name "Lato" — see [OFL.txt](crates/foregram-render/fonts/OFL.txt) —, Noto
Sans CJK 2.004 by Adobe — see
[OFL-NotoSansCJK.txt](crates/foregram-render/fonts/OFL-NotoSansCJK.txt) —,
and Noto Color Emoji 2.057 and Noto Emoji 3.002 by Google — see
[OFL-NotoColorEmoji.txt](crates/foregram-render/fonts/OFL-NotoColorEmoji.txt)
and [OFL-NotoEmoji.txt](crates/foregram-render/fonts/OFL-NotoEmoji.txt).
Noto is a trademark of Google Inc.

Maxime MARCONATO (MaaaX / EPOCH84)
