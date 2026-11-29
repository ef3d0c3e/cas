//! Completion (CAS-DOC-61 §6): at a name, the reserved names (planned ones
//! left out), the keywords and the user names visible there; after `::`,
//! the type names; elsewhere nothing. Each item's edit replaces the name
//! being typed. Documentation comes lazily through `completionItem/resolve`.

use std::collections::HashMap;
use std::ops::Range;

use cas_lang::analysis::cursor::{CursorKind, KEYWORDS, cursor};
use cas_lang::analysis::docs::{Doc, Source, docs};
use cas_lang::analysis::lines::Encoding;
use cas_lang::analysis::symbols::{ScopeKind, SymbolId, SymbolKind, Symbols, symbols};
use cas_lang::{Names, Target};
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionList, CompletionTextEdit, Documentation,
    MarkupContent, MarkupKind, Position, TextEdit,
};
use serde_json::{Value, json};

use crate::convert;
use crate::documents::Document;
use crate::signature_help;

/// The items at `position`, sorted by `sortText` then label.
pub(crate) fn completion(
    document: &Document,
    position: Position,
    encoding: Encoding,
) -> CompletionList {
    let offset = convert::offset(&document.index, position, encoding);
    let at = cursor(&document.parse, offset);
    let (range, mut items) = match at.kind {
        CursorKind::Name { range } => {
            let names = Names::english();
            let mut items = reserved(names);
            items.extend(
                KEYWORDS
                    .iter()
                    .map(|k| item(k, CompletionItemKind::KEYWORD, "keyword", false)),
            );
            let symbols = symbols(&document.parse, names);
            items.extend(users(&document.text, &symbols, at.offset, &range));
            (range, items)
        }
        CursorKind::Type { range } => {
            let items = Names::english()
                .type_names()
                .map(|(name, _)| item(name, CompletionItemKind::TYPE_PARAMETER, "type", false))
                .collect();
            (range, items)
        }
        CursorKind::Comment | CursorKind::String | CursorKind::Number | CursorKind::Other => {
            (0..0, Vec::new())
        }
    };
    let edit_range = convert::range(&document.index, &range, encoding);
    for item in &mut items {
        item.text_edit = Some(CompletionTextEdit::Edit(TextEdit {
            range: edit_range,
            new_text: item.label.clone(),
        }));
    }
    items.sort_by(|a, b| (&a.sort_text, &a.label).cmp(&(&b.sort_text, &b.label)));
    CompletionList {
        is_incomplete: false,
        items,
    }
}

/// An item without its edit; `user` items sort first.
fn item(label: &str, kind: CompletionItemKind, detail: &str, user: bool) -> CompletionItem {
    CompletionItem {
        label: label.to_owned(),
        kind: Some(kind),
        detail: Some(detail.to_owned()),
        sort_text: Some(format!("{}{label}", if user { "0" } else { "1" })),
        ..CompletionItem::default()
    }
}

/// Every reserved spelling, aliases included, except planned ones; each
/// carries its name as `data` for resolve.
fn reserved(names: &Names) -> Vec<CompletionItem> {
    let mut items = Vec::new();
    for (name, target) in names.names() {
        let (kind, detail) = match target {
            Target::Planned(_) => continue,
            Target::Builtin(s) if SymbolKind::Builtin(*s).is_value() => {
                (CompletionItemKind::CONSTANT, "constant".to_owned())
            }
            Target::Imaginary => (CompletionItemKind::CONSTANT, "constant".to_owned()),
            Target::Builtin(_) => (
                CompletionItemKind::FUNCTION,
                docs()
                    .get(target)
                    .and_then(|d| d.signature.as_deref())
                    .map_or_else(
                        || "builtin".to_owned(),
                        |sig| signature_help::label(name, sig),
                    ),
            ),
            Target::Syntax(_) => (CompletionItemKind::KEYWORD, "syntax form".to_owned()),
        };
        let mut item = item(name, kind, &detail, false);
        item.data = Some(json!({ "name": name }));
        items.push(item);
    }
    items
}

/// The user names visible at `offset`, one per name, the innermost scope
/// winning; a symbol that occurs only inside `typed` is left out.
fn users(
    text: &str,
    symbols: &Symbols,
    offset: usize,
    typed: &Range<usize>,
) -> Vec<CompletionItem> {
    let scopes = symbols.scopes();
    // Each name's innermost visible symbol: scopes come parent first.
    let mut best: HashMap<&str, usize> = HashMap::new();
    for (id, info) in symbols.symbols().iter().enumerate() {
        if !info.kind.is_user() {
            continue;
        }
        let scope = &scopes[info.scope.0];
        let visible = scope.kind == ScopeKind::Document
            || (scope.range.start <= offset && offset <= scope.range.end);
        let only_typed = info
            .definitions
            .iter()
            .map(|d| &d.name)
            .chain(&info.uses)
            .all(|r| typed.start <= r.start && r.end <= typed.end);
        if !visible || only_typed {
            continue;
        }
        let entry = best.entry(info.name.as_str()).or_insert(id);
        if symbols.symbols()[*entry].scope.0 < info.scope.0 {
            *entry = id;
        }
    }
    best.into_values()
        .map(|id| {
            let info = &symbols.symbols()[id];
            let (kind, detail) = match info.kind {
                SymbolKind::Function => (
                    CompletionItemKind::FUNCTION,
                    symbols.rules(SymbolId(id)).first().map_or_else(
                        || "function".to_owned(),
                        |r| signature_help::collapse(&text[r.head.clone()]),
                    ),
                ),
                SymbolKind::Parameter => (CompletionItemKind::VARIABLE, "parameter".to_owned()),
                SymbolKind::Local => (CompletionItemKind::VARIABLE, "local".to_owned()),
                _ => (CompletionItemKind::VARIABLE, "variable".to_owned()),
            };
            item(&info.name, kind, &detail, true)
        })
        .collect()
}

/// `item` with its markdown documentation: for a reserved item (one with
/// `data.name`), "Alias of …" for an alias, the summary and the credit;
/// any other item unchanged.
pub(crate) fn resolve(mut item: CompletionItem) -> CompletionItem {
    let Some(name) = item
        .data
        .as_ref()
        .and_then(|d| d.get("name"))
        .and_then(Value::as_str)
        .map(str::to_owned)
    else {
        return item;
    };
    let names = Names::english();
    let Some(target) = names.target(&name) else {
        return item;
    };
    let mut parts = Vec::new();
    if let Some(spelling) = names.spelling(target).filter(|s| *s != name) {
        parts.push(format!("Alias of `{spelling}`."));
    }
    if let Some(doc) = docs().get(target) {
        parts.extend(doc.summary.clone());
        parts.extend(credit(doc));
    }
    if !parts.is_empty() {
        item.documentation = Some(Documentation::MarkupContent(MarkupContent {
            kind: MarkupKind::Markdown,
            value: parts.join("\n\n"),
        }));
    }
    item
}

/// The credit line of a record taken from giac's help (CAS-DOC-61 §8), in
/// italics; `None` for a record of ours.
pub(crate) fn credit(doc: &Doc) -> Option<String> {
    let lead = match doc.source {
        Source::Giac => "From",
        Source::GiacAmended => "Adapted from",
        Source::Ours => return None,
    };
    let entries: Vec<String> = doc.giac.iter().map(|e| format!("`{e}`")).collect();
    Some(format!(
        "*{lead} giac's help, entry {} (aide_cas, GPL-3.0-or-later, © 2000-2017 B. Parisse, \
         R. De Graeve and others).*",
        entries.join(", ")
    ))
}
