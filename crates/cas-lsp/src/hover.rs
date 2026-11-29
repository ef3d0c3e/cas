//! Hover (CAS-DOC-61 §8): the documentation of the name under the cursor,
//! a reserved name from its docs record and a user name from its
//! definitions, as markdown over the hovered occurrence's range.

use std::ops::Range;

use cas_lang::analysis::cursor::{CursorKind, cursor};
use cas_lang::analysis::docs::{Doc, docs};
use cas_lang::analysis::lines::Encoding;
use cas_lang::analysis::symbols::{SymbolInfo, SymbolKind, symbols};
use cas_lang::{Names, Target};
use lsp_types::{Hover, HoverContents, MarkupContent, MarkupKind, Position};

use crate::completion;
use crate::convert;
use crate::documents::Document;
use crate::signature_help;

/// The most examples or definitions shown before "and N more".
const SHOWN: usize = 5;

/// The most lines of one definition shown before "…".
const LINES: usize = 10;

/// The hover at `position`, or `None` where no name of the table or of the
/// document is (keywords, numbers, strings, comments, empty spots).
pub(crate) fn hover(document: &Document, position: Position, encoding: Encoding) -> Option<Hover> {
    let offset = convert::offset(&document.index, position, encoding);
    let range = match cursor(&document.parse, offset).kind {
        CursorKind::Name { range } | CursorKind::Type { range } if !range.is_empty() => range,
        _ => return None,
    };
    let names = Names::english();
    let symbols = symbols(&document.parse, names);
    let occurrence = symbols.at(range.start)?;
    if occurrence.range != range {
        return None;
    }
    let info = &symbols.symbols()[occurrence.symbol.0];
    let name = info.name.as_str();
    let parts = match info.kind {
        SymbolKind::Builtin(_) | SymbolKind::Imaginary | SymbolKind::Syntax(_) => {
            let record = names
                .target(name)
                .and_then(|target| docs().get(target).map(|doc| (target, doc)));
            match record {
                Some((target, doc)) => reserved(names, &document.text[range.clone()], target, doc),
                None if matches!(info.kind, SymbolKind::Syntax(_)) => {
                    vec![format!("**`{name}`**: a statement form of the language.")]
                }
                None => vec![code(&document.text[range.clone()])],
            }
        }
        SymbolKind::Planned => {
            vec![format!(
                "**`{name}`** is reserved for a command that is not built yet."
            )]
        }
        SymbolKind::Type(ty) => vec![format!(
            "**type** `{}`",
            names.type_spelling(ty).unwrap_or(name)
        )],
        SymbolKind::Function | SymbolKind::Variable | SymbolKind::Parameter | SymbolKind::Local => {
            user(&document.text, info)
        }
    };
    Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: parts.join("\n\n"),
        }),
        range: Some(convert::range(&document.index, &range, encoding)),
    })
}

/// The parts of a reserved name's record (§8 items 1-7); `spelling` is the
/// text as written.
fn reserved(names: &Names, spelling: &str, target: &Target, doc: &Doc) -> Vec<String> {
    let label = doc.signature.as_deref().map_or_else(
        || spelling.to_owned(),
        |sig| signature_help::label(spelling, sig),
    );
    let mut parts = vec![code(&label)];
    // The symbol's name is the canonical key, so the alias test reads the
    // text as written.
    if let Some(primary) = names.spelling(target).filter(|s| *s != spelling) {
        parts.push(format!("`{spelling}` is an alias of `{primary}`."));
    }
    parts.extend(doc.summary.clone());
    if !doc.examples.is_empty() {
        let shown: Vec<&str> = doc
            .examples
            .iter()
            .take(SHOWN)
            .map(String::as_str)
            .collect();
        parts.push(format!("**Examples**\n\n{}", code(&shown.join("\n"))));
        parts.extend(more(doc.examples.len()));
    }
    let see: Vec<String> = doc
        .see
        .iter()
        .filter_map(|t| names.spelling(t))
        .map(|s| format!("`{s}`"))
        .collect();
    if !see.is_empty() {
        parts.push(format!("**See also**: {}", see.join(", ")));
    }
    if !doc.notes.is_empty() {
        let notes: Vec<String> = doc.notes.iter().map(|n| format!("- {n}")).collect();
        parts.push(format!("**Notes**\n\n{}", notes.join("\n")));
    }
    parts.extend(completion::credit(doc));
    parts
}

/// The parts of a user name: its kind and name, then the text of its
/// definitions in text order.
fn user(text: &str, info: &SymbolInfo) -> Vec<String> {
    let kind = match info.kind {
        SymbolKind::Function => "function",
        SymbolKind::Parameter => "parameter",
        SymbolKind::Local => "local",
        _ => "variable",
    };
    let mut parts = vec![format!("**{kind}** `{}`", info.name)];
    let mut nodes: Vec<&Range<usize>> = info.definitions.iter().map(|d| &d.node).collect();
    nodes.sort_by_key(|r| (r.start, r.end));
    if nodes.is_empty() {
        parts.push("*No definition in this document.*".to_owned());
    } else {
        let shown: Vec<String> = nodes
            .iter()
            .take(SHOWN)
            .map(|r| cut(text[(*r).clone()].trim_end()))
            .collect();
        parts.push(code(&shown.join("\n")));
        parts.extend(more(nodes.len()));
    }
    parts
}

/// `text`'s first [`LINES`] lines, then "…" when there are more.
fn cut(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = lines[..lines.len().min(LINES)].join("\n");
    if lines.len() > LINES {
        out.push_str("\n…");
    }
    out
}

/// "and N more" past the first [`SHOWN`] of `n`.
fn more(n: usize) -> Option<String> {
    (n > SHOWN).then(|| format!("and {} more", n - SHOWN))
}

/// A `cas` code block of `text`.
fn code(text: &str) -> String {
    format!("```cas\n{text}\n```")
}
