// ForegramPM — the product's command line: validate, rewrite, measure, draw.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

//! `foregram` reads the interchange format and, for `check` and `canon`,
//! the source format of a diagram; `check` also reads a file under the
//! notation it declares, and refuses a character of a text to be drawn
//! that the embedded font does not draw. Imports of third-party formats (GraphML, ELK, MCD)
//! and the reference engines stay in the bench, whose output arrives here
//! on standard input (`-`).
//!
//! All input/output lives here: the library receives bytes and returns
//! values.
//!
//! Under `--json`, every result and every refusal is a JSON object on one
//! line, all on standard output and in file order; standard error
//! carries only the usage.
//!
//! `--lang` picks the phrase catalogue; without it, English. No
//! environment variable plays a part: same call, same bytes.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;

use foregram_graph::json::{self, Kind, quote};
use foregram_graph::{
    Catalog, Diagnostic, Graph, LAYOUT_FORMAT, Layout, Message, Metrics, file_report,
};
use foregram_merise::Cdm;
use foregram_render::{Font, Weight};
use foregram_source::{Document, Element, Item};

/// Everything is valid.
const VALID: u8 = 0;
/// At least one file is refused.
const REFUSED: u8 = 1;
/// The call is incorrect, or a file could not be read or written.
const UNUSABLE: u8 = 2;
/// An invariant of the product broke (family `INT`): the file may be right.
/// It wins over the other codes, a fault making the other verdicts suspect.
const INTERNAL: u8 = 3;

/// The file name that stands for standard input.
const STDIN: &str = "-";

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    ExitCode::from(run(&args))
}

fn run(args: &[OsString]) -> u8 {
    // General options come before the command.
    let mut rest = args;
    let mut out = Out {
        json: false,
        catalog: Catalog::english(),
    };
    loop {
        match rest.first().and_then(|a| a.to_str()) {
            Some("--lang") => match rest.get(1).and_then(|a| a.to_str()) {
                Some(lang) => match Catalog::for_language(lang) {
                    Some(catalog) => {
                        out.catalog = catalog;
                        rest = rest.get(2..).unwrap_or(&[]);
                    }
                    None => {
                        emit_err(&out.say(Message::new("cli.lang-unknown").text("lang", lang)));
                        return UNUSABLE;
                    }
                },
                None => return usage(out),
            },
            Some("--json") => {
                out.json = true;
                rest = rest.get(1..).unwrap_or(&[]);
            }
            _ => break,
        }
    }
    // Standard input can be read only once.
    if rest.iter().filter(|a| a.as_os_str() == STDIN).count() > 1 {
        return usage(out);
    }

    let command = rest.first().and_then(|a| a.to_str());
    match (command, rest.get(1..).unwrap_or(&[])) {
        (Some("--help"), []) => {
            emit(&out.say(Message::new("cli.usage")));
            VALID
        }
        (Some("--version"), []) => {
            emit(&format!("foregram {}", env!("CARGO_PKG_VERSION")));
            VALID
        }
        (Some("validate"), [graph, layouts @ ..]) => validate(out, graph, layouts),
        (Some("check"), files) if !files.is_empty() => check(out, files),
        (Some("canon"), [file]) => canon(out, file),
        (Some("metrics"), [graph, layouts @ ..]) if !layouts.is_empty() => {
            metrics(out, graph, layouts)
        }
        (Some("render"), [graph, layout, image]) => render(out, graph, layout, image.as_ref(), 1),
        (Some("render"), [graph, layout, image, flag, scale]) if flag == "--scale" => {
            match scale.to_str().and_then(|s| s.parse::<i64>().ok()) {
                Some(scale) => render(out, graph, layout, image.as_ref(), scale),
                None => usage(out),
            }
        }
        _ => usage(out),
    }
}

fn usage(out: Out) -> u8 {
    emit_err(&out.say(Message::new("cli.usage")));
    UNUSABLE
}

/// How results are written: lines of text, refusals on
/// standard error; or, under `--json`, one object per line, all on
/// standard output. Phrases are composed in the catalogue's language.
#[derive(Clone, Copy)]
struct Out {
    json: bool,
    catalog: &'static Catalog,
}

impl Out {
    /// Composes a phrase in the chosen language.
    fn say(self, message: Message) -> String {
        debug_assert_eq!(message.check(self.catalog), Ok(()));
        message.render(self.catalog)
    }

    /// A result: a file that is valid, measured or drawn.
    fn said(self, kind: &str, file: &str, message: Message) {
        if self.json {
            emit(&self.object(kind, file, &message, ""));
        } else {
            emit(&self.say(message));
        }
    }

    /// A file that could not be read, written or checked against the graph.
    fn error(self, file: &str, message: Message) {
        if self.json {
            emit(&self.object("error", file, &message, ""));
        } else {
            emit_err(&self.say(message));
        }
    }

    fn refuse(self, file: &str, diags: &[Diagnostic], status: &mut u8) {
        if self.json {
            for diag in diags {
                emit(&diag.to_json(file, self.catalog));
            }
        } else {
            for line in file_report(file, diags, self.catalog) {
                emit_err(&line);
            }
        }
        *status = (*status).max(REFUSED);
    }

    /// A refusal that may be an internal error: reported like any other,
    /// but with the exit code of a fault of the product.
    fn fault(self, file: &str, diag: Diagnostic, status: &mut u8) {
        let internal = diag.code.starts_with("INT");
        self.refuse(file, &[diag], status);
        if internal {
            *status = (*status).max(INTERNAL);
        }
    }

    /// An object of the JSON stream other than a refusal: its kind, its file, its message
    /// as key and arguments, its phrase, then what the kind adds (`extra`,
    /// members preceded by a comma).
    fn object(self, kind: &str, file: &str, message: &Message, extra: &str) -> String {
        format!(
            "{{\"kind\": {}, \"file\": {}, \"key\": {}, \"args\": {}, \"text\": {}{extra}}}",
            quote(kind),
            quote(file),
            quote(message.key),
            message.args_json(),
            quote(&self.say(message.clone()))
        )
    }
}

/// A file read: the name to report it under, and its bytes.
struct Input {
    name: String,
    bytes: Vec<u8>,
}

/// Reads a file, or standard input for `-`. A failure is reported, and sets
/// the exit code to 2.
fn load(out: Out, arg: &OsStr, status: &mut u8) -> Option<Input> {
    let (name, read) = if arg == STDIN {
        let mut bytes = Vec::new();
        let read = std::io::stdin().read_to_end(&mut bytes).map(|_| bytes);
        (out.say(Message::new("cli.stdin")), read)
    } else {
        (Path::new(arg).display().to_string(), std::fs::read(arg))
    };
    match read {
        Ok(bytes) => Some(Input { name, bytes }),
        Err(error) => {
            let message = Message::new("cli.unreadable")
                .text("path", &name)
                .text("error", error);
            out.error(&name, message);
            *status = (*status).max(UNUSABLE);
            None
        }
    }
}

/// Validates the graph, then each placement and its check against the graph.
/// Every file is read, even after a refusal.
fn validate(out: Out, graph_arg: &OsStr, layout_args: &[OsString]) -> u8 {
    let mut status = VALID;
    let graph = match load(out, graph_arg, &mut status) {
        None => None,
        Some(input) => match Graph::parse(&input.bytes) {
            Ok(graph) => {
                let message = Message::new("cli.valid-graph")
                    .text("path", &input.name)
                    .msg("nodes", count_nodes(&graph))
                    .msg("edges", count_edges(&graph));
                out.said("valid", &input.name, message);
                Some(graph)
            }
            Err(diags) => {
                out.refuse(&input.name, &diags, &mut status);
                None
            }
        },
    };

    for arg in layout_args {
        let Some(input) = load(out, arg, &mut status) else {
            continue;
        };
        let layout = match Layout::parse(&input.bytes) {
            Ok(layout) => layout,
            Err(diags) => {
                out.refuse(&input.name, &diags, &mut status);
                continue;
            }
        };
        let Some(graph) = &graph else {
            let message = Message::new("cli.not-checked").text("path", &input.name);
            out.error(&input.name, message);
            status = status.max(REFUSED);
            continue;
        };
        let diags = layout.check(graph);
        if diags.is_empty() {
            let message = about_layout("cli.valid-layout", &input.name, &layout);
            out.said("valid", &input.name, message);
        } else {
            out.refuse(&input.name, &diags, &mut status);
        }
    }
    status
}

/// Checks that each source file is well formed: its grammar, its
/// identifiers, its `@notation`. A file that declares a notation is then
/// read by its rules; one that declares none is only well formed.
/// Every file is read, even after a refusal.
fn check(out: Out, args: &[OsString]) -> u8 {
    let mut status = VALID;
    // Both weights cover the same characters: the regular one answers for both.
    let font = Font::embedded(Weight::Regular);
    for arg in args {
        let Some(input) = load(out, arg, &mut status) else {
            continue;
        };
        match Document::parse(&input.bytes) {
            // `Document::parse` refuses any other notation (`SRC016`).
            Ok(document) if document.notation() == Some("merise") => {
                let font = match &font {
                    Ok(font) => font,
                    Err(fault) => {
                        out.fault(&input.name, fault.clone(), &mut status);
                        continue;
                    }
                };
                let read = Cdm::read(&document);
                let mut diags = match &read {
                    Ok(_) => Vec::new(),
                    Err(diags) => diags.clone(),
                };
                diags.extend(uncovered_text(font, &document, &input.bytes));
                diags.sort_by(|a, b| (a.pos, a.code).cmp(&(b.pos, b.code)));
                match read {
                    Ok(cdm) if diags.is_empty() => {
                        let message = Message::new("cli.valid-merise")
                            .text("path", &input.name)
                            .msg(
                                "entities",
                                Message::count(cdm.entities.len(), "count.entity"),
                            )
                            .msg(
                                "associations",
                                Message::count(cdm.associations.len(), "count.association"),
                            );
                        out.said("valid", &input.name, message);
                    }
                    _ => out.refuse(&input.name, &diags, &mut status),
                }
            }
            Ok(document) => {
                let message = Message::new("cli.valid-source")
                    .text("path", &input.name)
                    .msg(
                        "elements",
                        Message::count(count_elements(&document.elements), "count.element"),
                    )
                    .msg(
                        "directives",
                        Message::count(document.directives.len(), "count.directive"),
                    );
                out.said("valid", &input.name, message);
            }
            Err(diags) => out.refuse(&input.name, &diags, &mut status),
        }
    }
    status
}

/// The characters the embedded font does not draw, in the texts a Merise
/// drawing shows: the label of each entity and association, and each of
/// their properties — a content line of one value. Identifiers, link
/// targets and cardinalities are ASCII by their own rules. Each character
/// is refused where it stands in the file.
fn uncovered_text(font: &Font, document: &Document, file: &[u8]) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for element in &document.elements {
        if !matches!(element.kind.as_str(), "entity" | "association") {
            continue;
        }
        let properties = element.items.iter().filter_map(|item| match item {
            Item::Content(content) if content.values.len() == 1 => content.values.first(),
            Item::Content(_) | Item::Attribute(_) | Item::Element(_) => None,
        });
        for value in element.label.iter().chain(properties) {
            for missing in font.uncovered(&value.text) {
                diags.push(missing.diagnostic(value.char_pos(file, missing.index)));
            }
        }
    }
    diags
}

/// The elements, at every depth.
fn count_elements(elements: &[Element]) -> usize {
    elements.iter().map(count_element).sum()
}

/// An element and those it contains.
fn count_element(element: &Element) -> usize {
    let children = element.items.iter().map(|item| match item {
        Item::Element(child) => count_element(child),
        Item::Attribute(_) | Item::Content(_) => 0,
    });
    1 + children.sum::<usize>()
}

/// Reads back a graph, a placement or a source file and writes it in its
/// canonical form. A file that opens with `{` or `[` is in the exchange
/// format — a graph or a placement, told apart by their `format` key;
/// failing one that says placement, the file is read as a graph, whose
/// refusals will say what is missing. Any other file is a source file.
fn canon(out: Out, arg: &OsStr) -> u8 {
    let mut status = VALID;
    let Some(input) = load(out, arg, &mut status) else {
        return status;
    };
    if is_json(&input.bytes) {
        let written = if is_layout(&input.bytes) {
            Layout::parse(&input.bytes).map(|layout| layout.to_json())
        } else {
            Graph::parse(&input.bytes).map(|graph| graph.to_json())
        };
        match written {
            Ok(text) if out.json => write_out(&canonical_json(&input.name, &text)),
            Ok(text) => write_out(&text),
            Err(diags) => out.refuse(&input.name, &diags, &mut status),
        }
    } else {
        match Document::parse(&input.bytes) {
            Ok(document) if out.json => {
                write_out(&canonical_text(&input.name, &document.to_text()))
            }
            Ok(document) => write_out(&document.to_text()),
            Err(diags) => out.refuse(&input.name, &diags, &mut status),
        }
    }
    status
}

/// The canonical form of a graph or a placement inside its object of the
/// JSON stream: the only one on several lines, the document as is under
/// `document`, indented one step.
fn canonical_json(file: &str, text: &str) -> String {
    let document = text.trim_end_matches('\n').replace('\n', "\n  ");
    format!(
        "{{\n  \"kind\": \"canonical\",\n  \"file\": {},\n  \"document\": {document}\n}}\n",
        quote(file)
    )
}

/// The canonical form of a source file inside its object of the JSON
/// stream: one line, the text as a string under `document`.
fn canonical_text(file: &str, text: &str) -> String {
    format!(
        "{{\"kind\": \"canonical\", \"file\": {}, \"document\": {}}}\n",
        quote(file),
        quote(text)
    )
}

/// Whether the file is in the exchange format: its first character after
/// the blanks, and a byte order mark, opens a JSON object or array. A
/// source file cannot start so.
fn is_json(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes
        .iter()
        .find(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
        .is_some_and(|b| matches!(b, b'{' | b'['))
}

/// The text is a JSON object whose `format` key names the placement.
fn is_layout(bytes: &[u8]) -> bool {
    let Ok(value) = json::parse(bytes) else {
        return false;
    };
    let Kind::Object(members) = value.kind else {
        return false;
    };
    members
        .iter()
        .any(|m| m.key == "format" && m.value.kind == Kind::Str(LAYOUT_FORMAT.to_string()))
}

/// Measures each placement for the graph. A placement that fails the
/// check against the graph is refused, not measured.
fn metrics(out: Out, graph_arg: &OsStr, layout_args: &[OsString]) -> u8 {
    let mut status = VALID;
    let Some(graph) = load_graph(out, graph_arg, &mut status) else {
        return status;
    };
    for arg in layout_args {
        let Some((name, layout)) = load_layout(out, arg, &graph, &mut status) else {
            continue;
        };
        let header = about_layout("cli.measured", &name, &layout);
        let measured = match Metrics::measure(&graph, &layout) {
            Ok(measured) => measured,
            Err(diag) => {
                out.fault(&name, diag, &mut status);
                continue;
            }
        };
        if out.json {
            let extra = format!(", \"metrics\": {}", measured.to_json());
            emit(&out.object("metrics", &name, &header, &extra));
            continue;
        }
        emit(&out.say(header));
        for line in measured.report() {
            emit(&format!("  {}", out.say(line)));
        }
    }
    status
}

/// Draws a placement for its graph, as SVG or PNG depending on the extension
/// of the output file. A refused placement is not drawn.
fn render(out: Out, graph_arg: &OsStr, layout_arg: &OsStr, image_path: &Path, scale: i64) -> u8 {
    let svg = match image_path.extension().and_then(|e| e.to_str()) {
        Some("svg") => true,
        Some("png") => false,
        _ => return usage(out),
    };
    let mut status = VALID;
    let Some(graph) = load_graph(out, graph_arg, &mut status) else {
        return status;
    };
    let Some((name, layout)) = load_layout(out, layout_arg, &graph, &mut status) else {
        return status;
    };
    let style = foregram_render::Style::default();
    let image = if svg {
        foregram_render::svg(&graph, &layout, &style).map(String::into_bytes)
    } else {
        foregram_render::png(&graph, &layout, &style, scale)
    };
    let image = match image {
        Ok(image) => image,
        Err(diag) => {
            out.fault(&image_path.display().to_string(), diag, &mut status);
            return status;
        }
    };
    if let Err(error) = std::fs::write(image_path, &image) {
        let path = image_path.display().to_string();
        let message = Message::new("cli.unwritable")
            .text("path", &path)
            .text("error", error);
        out.error(&path, message);
        return UNUSABLE;
    }
    let message = about_layout("cli.rendered", &name, &layout).text("out", image_path.display());
    out.said("rendered", &name, message);
    status
}

fn load_graph(out: Out, arg: &OsStr, status: &mut u8) -> Option<Graph> {
    let input = load(out, arg, status)?;
    match Graph::parse(&input.bytes) {
        Ok(graph) => Some(graph),
        Err(diags) => {
            out.refuse(&input.name, &diags, status);
            None
        }
    }
}

/// A placement read and checked against the graph, with the name to report it under.
fn load_layout(out: Out, arg: &OsStr, graph: &Graph, status: &mut u8) -> Option<(String, Layout)> {
    let input = load(out, arg, status)?;
    let layout = match Layout::parse(&input.bytes) {
        Ok(layout) => layout,
        Err(diags) => {
            out.refuse(&input.name, &diags, status);
            return None;
        }
    };
    let diags = layout.check(graph);
    if diags.is_empty() {
        Some((input.name, layout))
    } else {
        out.refuse(&input.name, &diags, status);
        None
    }
}

/// A line naming a placement: its file, its graph, its engine.
fn about_layout(key: &'static str, name: &str, layout: &Layout) -> Message {
    Message::new(key)
        .text("path", name)
        .text("graph", &layout.graph)
        .text("engine", &layout.engine.name)
        .text("version", &layout.engine.version)
}

fn count_nodes(graph: &Graph) -> Message {
    Message::count(graph.all_nodes().len(), "count.node")
}

fn count_edges(graph: &Graph) -> Message {
    Message::count(graph.edges.len(), "count.edge")
}

/// A line on standard output. A reader that closes the pipe before the
/// end (`foregram metrics … | head`) is not a fault of the call: the
/// lost output is ignored, the exit code still reports validity.
fn emit(line: &str) {
    write_out(&format!("{line}\n"));
}

fn write_out(text: &str) {
    let _ = std::io::stdout().lock().write_all(text.as_bytes());
}

/// A line on standard error, under the same conditions.
fn emit_err(line: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use foregram_graph::Pos;

    #[test]
    fn an_internal_error_sets_the_exit_code_three_over_the_others() {
        let out = Out {
            json: true,
            catalog: Catalog::english(),
        };
        let fault = || Diagnostic::new(Pos::NONE, Message::new("INT003").text("id", "e"));
        let mut status = REFUSED;
        out.fault("g.json", fault(), &mut status);
        assert_eq!(status, INTERNAL);
        let mut status = UNUSABLE;
        out.fault("g.json", fault(), &mut status);
        assert_eq!(status, INTERNAL);
        // A refusal of another family keeps the ordinary code.
        let refusal = Diagnostic::new(
            Pos::NONE,
            Message::new("DRW001").text("scale", 9).text("max", 8),
        );
        let mut status = VALID;
        out.fault("g.png", refusal, &mut status);
        assert_eq!(status, REFUSED);
    }
}
