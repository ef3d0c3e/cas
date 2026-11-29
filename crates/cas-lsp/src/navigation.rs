//! Definition, references and rename (CAS-DOC-61 §9), all from the name at
//! the position as hover finds it (§8). Rename refuses what L7 forbids and
//! checks for capture by indexing the renamed text again, with no scope
//! logic here.

use std::collections::HashMap;
use std::ops::Range;

use cas_lang::analysis::cursor::{CursorKind, cursor};
use cas_lang::analysis::lines::Encoding;
use cas_lang::analysis::symbols::{Occurrence, SymbolId, SymbolKind, Symbols, symbols};
use cas_lang::{Names, SyntaxKind, lex, name, parse};
use lsp_types::{
    GotoDefinitionResponse, Location, Position, PrepareRenameResponse, TextEdit, WorkspaceEdit,
};

use crate::convert;
use crate::documents::Document;

/// The occurrence of the name or type at `position`: the cursor's non-empty
/// range, when an occurrence covers exactly it.
fn occurrence<'s>(
    document: &Document,
    symbols: &'s Symbols,
    position: Position,
    encoding: Encoding,
) -> Option<&'s Occurrence> {
    let offset = convert::offset(&document.index, position, encoding);
    let range = match cursor(&document.parse, offset).kind {
        CursorKind::Name { range } | CursorKind::Type { range } if !range.is_empty() => range,
        _ => return None,
    };
    symbols.at(range.start).filter(|o| o.range == range)
}

/// The location of the bytes `range`.
fn location(document: &Document, range: &Range<usize>, encoding: Encoding) -> Location {
    Location {
        uri: document.uri.clone(),
        range: convert::range(&document.index, range, encoding),
    }
}

/// The names of the binding sites of the user symbol at `position`, in text
/// order; `None` at a reserved name, a symbol with no definition or no name.
pub(crate) fn definition(
    document: &Document,
    position: Position,
    encoding: Encoding,
) -> Option<GotoDefinitionResponse> {
    let symbols = symbols(&document.parse, Names::english());
    let o = occurrence(document, &symbols, position, encoding)?;
    let info = &symbols.symbols()[o.symbol.0];
    if !info.kind.is_user() || info.definitions.is_empty() {
        return None;
    }
    let mut names: Vec<&Range<usize>> = info.definitions.iter().map(|d| &d.name).collect();
    names.sort_by_key(|r| r.start);
    Some(GotoDefinitionResponse::Array(
        names
            .into_iter()
            .map(|r| location(document, r, encoding))
            .collect(),
    ))
}

/// Every occurrence of the symbol at `position` in text order, binding
/// sites only when `include_declaration`; `None` where there is none.
pub(crate) fn references(
    document: &Document,
    position: Position,
    include_declaration: bool,
    encoding: Encoding,
) -> Option<Vec<Location>> {
    let symbols = symbols(&document.parse, Names::english());
    let o = occurrence(document, &symbols, position, encoding)?;
    Some(
        symbols
            .occurrences()
            .iter()
            .filter(|x| x.symbol == o.symbol && (include_declaration || !x.definition))
            .map(|x| location(document, &x.range, encoding))
            .collect(),
    )
}

/// The occurrence of a user symbol at `position` with its text; `None` at a
/// reserved name, a keyword or a spot with no occurrence.
pub(crate) fn prepare_rename(
    document: &Document,
    position: Position,
    encoding: Encoding,
) -> Option<PrepareRenameResponse> {
    let symbols = symbols(&document.parse, Names::english());
    let o = occurrence(document, &symbols, position, encoding)?;
    if !symbols.symbols()[o.symbol.0].kind.is_user() {
        return None;
    }
    Some(PrepareRenameResponse::RangeWithPlaceholder {
        range: convert::range(&document.index, &o.range, encoding),
        placeholder: document.text[o.range.clone()].to_owned(),
    })
}

/// The edits renaming the user symbol at `position` to `new_name`, one per
/// occurrence not already spelled so, or the refusal's message (§9 steps
/// 1-5).
pub(crate) fn rename(
    document: &Document,
    position: Position,
    new_name: &str,
    encoding: Encoding,
) -> Result<WorkspaceEdit, String> {
    let names = Names::english();
    let old = symbols(&document.parse, names);
    let text = &document.text;
    let found = occurrence(document, &old, position, encoding);
    let Some(o) = found.filter(|o| old.symbols()[o.symbol.0].kind.is_user()) else {
        return Err(match found {
            Some(o) if names.is_reserved(&old.symbols()[o.symbol.0].name) => format!(
                "`{}` is a name of the language and cannot be renamed",
                &text[o.range.clone()]
            ),
            _ => "no name to rename here".to_owned(),
        });
    };
    let lexed = lex(new_name);
    let one = lexed.len() == 1 && lexed.errors().is_empty();
    if one && lexed.kind(0).is_keyword() {
        return Err(format!("`{new_name}` is a keyword"));
    }
    if !(one && lexed.kind(0) == SyntaxKind::Ident) {
        return Err(format!("`{new_name}` is not a name"));
    }
    if names.is_reserved(&name(new_name)) {
        return Err(format!("`{new_name}` is a name of the language (L7)"));
    }
    let symbol = o.symbol;
    let edited: Vec<Range<usize>> = old
        .occurrences()
        .iter()
        .filter(|x| x.symbol == symbol && text[x.range.clone()] != *new_name)
        .map(|x| x.range.clone())
        .collect();
    let mut renamed = String::with_capacity(text.len());
    let mut last = 0;
    for r in &edited {
        renamed.push_str(&text[last..r.start]);
        renamed.push_str(new_name);
        last = r.end;
    }
    renamed.push_str(&text[last..]);
    let new = symbols(&parse(&renamed), names);
    if !unchanged(&old, &new, text, new_name, symbol) {
        return Err(format!(
            "renaming to `{new_name}` would change what another name refers to"
        ));
    }
    let edits = edited
        .iter()
        .map(|r| TextEdit {
            range: convert::range(&document.index, r, encoding),
            new_text: new_name.to_owned(),
        })
        .collect();
    Ok(WorkspaceEdit {
        changes: Some(HashMap::from([(document.uri.clone(), edits)])),
        ..WorkspaceEdit::default()
    })
}

/// Whether the renamed text's occurrences `new` are the old ones of `old`
/// (over `text`) shifted, each with its binding flag, two sharing a symbol
/// exactly when they did, and `symbol`'s still a symbol of its kind (§9
/// step 4).
fn unchanged(old: &Symbols, new: &Symbols, text: &str, new_name: &str, symbol: SymbolId) -> bool {
    let (a, b) = (old.occurrences(), new.occurrences());
    if a.len() != b.len() {
        return false;
    }
    let kind: SymbolKind = old.symbols()[symbol.0].kind;
    let mut forward: HashMap<SymbolId, SymbolId> = HashMap::new();
    let mut backward: HashMap<SymbolId, SymbolId> = HashMap::new();
    // Bytes added by the edits so far, minus bytes removed.
    let (mut added, mut removed) = (0usize, 0usize);
    for (x, y) in a.iter().zip(b) {
        let start = x.range.start + added - removed;
        let edited = x.symbol == symbol && text[x.range.clone()] != *new_name;
        let len = if edited {
            new_name.len()
        } else {
            x.range.len()
        };
        if y.range != (start..start + len) || y.definition != x.definition {
            return false;
        }
        if *forward.entry(x.symbol).or_insert(y.symbol) != y.symbol
            || *backward.entry(y.symbol).or_insert(x.symbol) != x.symbol
        {
            return false;
        }
        if x.symbol == symbol && new.symbols()[y.symbol.0].kind != kind {
            return false;
        }
        if edited {
            added += new_name.len();
            removed += x.range.len();
        }
    }
    true
}
