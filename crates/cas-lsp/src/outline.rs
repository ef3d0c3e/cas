//! Document symbols (CAS-DOC-61 §9): the binding sites of the user's
//! globals at the top level, each rule a Function with its head as detail,
//! and the binding sites of block locals under the first top-level entry
//! containing them. Parameters are left out; builtins bind no user symbol.

use std::ops::Range;

use cas_lang::Names;
use cas_lang::analysis::lines::Encoding;
use cas_lang::analysis::symbols::{SymbolKind, symbols};
use lsp_types::DocumentSymbol;

use crate::convert;
use crate::documents::Document;

/// The outline of `document`, in text order, two levels deep.
pub(crate) fn document_symbols(document: &Document, encoding: Encoding) -> Vec<DocumentSymbol> {
    let symbols = symbols(&document.parse, Names::english());
    let text = &document.text;
    // Top-level entries with their nodes, and the locals with theirs.
    let mut top: Vec<(Range<usize>, DocumentSymbol)> = Vec::new();
    let mut locals: Vec<(Range<usize>, DocumentSymbol)> = Vec::new();
    for o in symbols.occurrences().iter().filter(|o| o.definition) {
        let info = &symbols.symbols()[o.symbol.0];
        let Some(site) = info.definitions.iter().find(|d| d.name == o.range) else {
            continue;
        };
        let entry = |kind, detail| {
            #[allow(deprecated)] // `deprecated` is a required field.
            DocumentSymbol {
                name: text[o.range.clone()].to_owned(),
                detail,
                kind,
                tags: None,
                deprecated: None,
                range: convert::range(&document.index, &site.node, encoding),
                selection_range: convert::range(&document.index, &site.name, encoding),
                children: None,
            }
        };
        match info.kind {
            SymbolKind::Function | SymbolKind::Variable => {
                let rule = symbols
                    .rules(o.symbol)
                    .into_iter()
                    .find(|r| r.definition == site.node);
                let symbol = match rule {
                    Some(rule) => entry(
                        lsp_types::SymbolKind::FUNCTION,
                        Some(text[rule.head].to_owned()),
                    ),
                    None => entry(lsp_types::SymbolKind::VARIABLE, None),
                };
                top.push((site.node.clone(), symbol));
            }
            SymbolKind::Local => {
                locals.push((
                    site.node.clone(),
                    entry(lsp_types::SymbolKind::VARIABLE, None),
                ));
            }
            _ => {}
        }
    }
    let globals = top.len();
    for (node, local) in locals {
        let parent = top[..globals]
            .iter_mut()
            .find(|(r, _)| r.start <= node.start && node.end <= r.end);
        match parent {
            Some((_, parent)) => parent.children.get_or_insert_with(Vec::new).push(local),
            None => top.push((node, local)),
        }
    }
    let mut out: Vec<DocumentSymbol> = top.into_iter().map(|(_, s)| s).collect();
    // Globals and parentless locals, merged by their names' positions.
    out.sort_by_key(|s| {
        let p = s.selection_range.start;
        (p.line, p.character)
    });
    out
}
