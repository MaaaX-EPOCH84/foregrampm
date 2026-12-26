# The own engine, first figures

Recorded on 2026-12-15 from one full run of `foregram-bench board
corpus/cache corpus/board`, with Graphviz 16.1.0 (`dot`), ELK 0.12.0 and
the own engine `foregram`, version 1, on x86-64 Linux, glibc 2.39, OpenJDK
21.0.13.1, rustc 1.97.1. These are the first figures of ForegramPM's layout
engine beside the two references. They are a starting point, not a result:
this first engine is a simple one, and it does not have to beat the bar —
that is the stage "Layout engine". The engine is described in the section
"Layout engine" of `docs/exchange-format.md`, the measures in "Metrics",
the board in "Board and report".

Recorded again on 2026-12-23, from the run that recorded the bar again, with
the same engine, version 1: the in-house models are now read from their
source files, their boxes sized from their text. Their four layouts per
engine, their drawings and their figures changed; every layout and every
measure of Rome, North and elk-models is the same as on 2026-12-15.

| File | Content |
|---|---|
| `report.md` | The report as `board` wrote it: per corpus, graphs laid out and refused by each of the three engines, four statistics per measure, and one paired comparison per pair of engines, on the graphs both laid out |
| `digest.txt` | One SHA-256 per group of files of that run, from `corpus/fingerprint.sh digest`; a new run that gives the same lines reproduces these figures |

## Beside the bar

`report.md` and `digest.txt` are, for now, the very files of `corpus/bar/`:
one run recorded both. They part when the version of the engine changes:
this directory is then recorded again, and the bar stays. The sample of the
board is chosen between the two references alone, so the own engine adds its
column and takes no row away.

## What the engine lays out, and what it refuses

It lays out flat graphs and refuses the others with a code, where the
final engine will lay out every graph:

| Corpus | Graphs | Laid out and valid | Refused |
|---|---:|---:|---:|
| rome | 11534 | 11534 | 0 |
| north | 1277 | 1277 | 0 |
| elk-models | 898 | 130 | 768 |
| mcd | 4 | 4 | 0 |

Of the 768 elk-models graphs it refuses, 373 have a container (`ENG001`)
and 617 a node with ports (`ENG002`); 222 have both. Every layout it
returns passes the validator of the format, and no two nodes overlap in
any of them.

## Reading the figures

On the graphs both engines laid out, how often the own engine has fewer
crossings, as many, or more:

| Corpus | Against | Fewer | As many | More |
|---|---|---:|---:|---:|
| rome | dot | 127 | 640 | 10767 |
| rome | ELK | 1255 | 719 | 9560 |
| north | dot | 174 | 344 | 759 |
| north | ELK | 94 | 412 | 771 |
| elk-models | dot | 20 | 110 | 0 |
| elk-models | ELK | 0 | 130 | 0 |
| mcd | dot | 1 | 3 | 0 |
| mcd | ELK | 0 | 4 | 0 |

So the first engine is behind both references on Rome and North — about
twice the crossings of dot on Rome, a third more than ELK — and level on
the small flat graphs of elk-models and on the in-house models. Its routes
are polylines through one point per layer crossed: it counts more bends
than ELK on Rome and North in total, and fewer than ELK on most North
graphs. `report.md` has every measure.

Against the rule the engine starts from (`corpus/bar/README.md`), it fails
the first condition on Rome and North, which is expected of a first engine
and is what the stage "Layout engine" is for.

## The in-house models

The four `corpus/mcd/` models are measured as `foregram draw` lays them out.
The own engine has the crossings of ELK on each, seven fewer than dot in
total, the fewest label overlaps of the three (11, against 14 for dot and 30
for ELK), and the largest area on each.

## Checking these figures

```
corpus/fetch.sh
cargo run --release -p foregram-bench -- board corpus/cache corpus/board
corpus/fingerprint.sh sums corpus/board > sums.txt
corpus/fingerprint.sh digest sums.txt | diff - corpus/engine/digest.txt
```

No difference means the run reproduces these figures byte for byte, and
with them, for now, the bar. The own engine alone needs no cache
of engines and no Java: `layout-corpus foregram` lays the corpora out in
some twenty seconds. These figures are recorded again when the engine's
version changes; the note above then says what changed.
