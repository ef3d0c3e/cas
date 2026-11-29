//! `cas/symbols` (CAS-DOC-61 §17): a session's definitions as the worker
//! gives them after a run, and the answer the server makes of them.

use cas_lang::analysis::lines::{Encoding, LineIndex};
use cas_lang::{Definition, DefinitionKind};
use serde_json::{Value, json};

use crate::convert;

/// A definition of the session, as `cas/symbols` lists it.
#[derive(Clone, Debug)]
pub(crate) struct Symbol {
    name: String,
    kind: DefinitionKind,
    text: String,
    /// Where it was made, when its run ran the version of this run.
    range: Option<lsp_types::Range>,
}

/// `definitions` after a run of `version`, in §17's order: by name, then
/// kind, then as made. `runs[n - 1]` is run `n`'s version and slice start;
/// a definition gets a range only when its run ran `version` too, converted
/// through `index`, the index of that text.
pub(crate) fn symbols(
    definitions: Vec<Definition>,
    runs: &[(i32, usize)],
    version: i32,
    index: &LineIndex,
    encoding: Encoding,
) -> Vec<Symbol> {
    let mut symbols: Vec<Symbol> = definitions
        .into_iter()
        .map(|d| {
            let made = usize::try_from(d.run)
                .ok()
                .and_then(|n| runs.get(n.checked_sub(1)?));
            let range = match made {
                Some(&(v, start)) if v == version => Some(convert::range(
                    index,
                    &(start + d.range.start..start + d.range.end),
                    encoding,
                )),
                _ => None,
            };
            Symbol {
                name: d.name,
                kind: d.kind,
                text: d.text,
                range,
            }
        })
        .collect();
    // Stable: the made order stays among equals.
    symbols.sort_by(|a, b| a.name.cmp(&b.name).then(rank(a.kind).cmp(&rank(b.kind))));
    symbols
}

/// A kind's place in the order, and its name.
fn rank(kind: DefinitionKind) -> (u8, &'static str) {
    match kind {
        DefinitionKind::Value => (0, "value"),
        DefinitionKind::Rule => (1, "rule"),
        DefinitionKind::Assumption => (2, "assumption"),
    }
}

/// The answer of `cas/symbols` from the last report's `version` and
/// `symbols`; `current` says whether the document still has that version
/// (otherwise every range is null).
pub(crate) fn answer(version: Option<i32>, symbols: &[Symbol], current: bool) -> Value {
    let definitions: Vec<Value> = symbols
        .iter()
        .map(|s| {
            json!({
                "name": s.name,
                "kind": rank(s.kind).1,
                "text": s.text,
                "range": s.range.filter(|_| current),
            })
        })
        .collect();
    json!({ "version": version, "definitions": definitions })
}
