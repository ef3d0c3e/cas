//! Quick fixes (CAS-DOC-61 §4): one `CodeAction` per distinct fix of the
//! problems that overlap or touch the requested range, recomputed from the
//! current text since the client's diagnostics may be stale.

use std::collections::HashMap;

use cas_lang::Fix;
use cas_lang::analysis::lines::Encoding;
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, Diagnostic, TextEdit,
    WorkspaceEdit,
};

use crate::convert;
use crate::diagnostics::problems;
use crate::documents::Document;

/// The longest replaced or replacing text a title shows, in characters.
const TITLE_TEXT: usize = 40;

/// The quick fixes for `params` in `document`.
pub(crate) fn code_actions(
    document: &Document,
    params: &CodeActionParams,
    encoding: Encoding,
) -> Vec<CodeActionOrCommand> {
    let only = params.context.only.as_deref();
    if only.is_some_and(|only| !only.iter().any(|kind| covers_quickfix(kind.as_str()))) {
        return Vec::new();
    }
    let start = convert::offset(&document.index, params.range.start, encoding);
    let end = convert::offset(&document.index, params.range.end, encoding).max(start);
    // Identical fixes (the two bars of `|e|`) make one action.
    let mut fixes: Vec<(Fix, Vec<Diagnostic>)> = Vec::new();
    for problem in problems(document, encoding) {
        let Some(fix) = problem.fix else { continue };
        if problem.range.start > end || problem.range.end < start {
            continue;
        }
        match fixes.iter_mut().find(|(f, _)| *f == fix) {
            Some((_, diagnostics)) => diagnostics.push(problem.diagnostic),
            None => fixes.push((fix, vec![problem.diagnostic])),
        }
    }
    fixes
        .into_iter()
        .map(|(fix, diagnostics)| {
            let edit = TextEdit {
                range: convert::range(&document.index, &fix.range, encoding),
                new_text: fix.replacement.clone(),
            };
            CodeActionOrCommand::CodeAction(CodeAction {
                title: title(&document.text, &fix),
                kind: Some(CodeActionKind::QUICKFIX),
                diagnostics: Some(diagnostics),
                edit: Some(WorkspaceEdit {
                    changes: Some(HashMap::from([(document.uri.clone(), vec![edit])])),
                    document_changes: None,
                    change_annotations: None,
                }),
                command: None,
                is_preferred: Some(true),
                disabled: None,
                data: None,
            })
        })
        .collect()
}

/// Whether a kind of `context.only` asks for quick fixes: `quickfix` or a
/// prefix of it in the kinds' dotted hierarchy.
fn covers_quickfix(kind: &str) -> bool {
    let quickfix = CodeActionKind::QUICKFIX;
    let quickfix = quickfix.as_str();
    kind.is_empty()
        || kind == quickfix
        || quickfix
            .strip_prefix(kind)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// The title of `fix` on `text`.
fn title(text: &str, fix: &Fix) -> String {
    let replacement = &fix.replacement;
    if replacement.contains(['\n', '\r']) {
        return "Start a new line".to_owned();
    }
    let replaced = &text[fix.range.clone()];
    if replaced.is_empty() {
        format!("Insert `{}`", cut(replacement))
    } else if replacement.is_empty() {
        format!("Remove `{}`", cut(replaced))
    } else {
        format!("Replace `{}` with `{}`", cut(replaced), cut(replacement))
    }
}

/// `s` cut to [`TITLE_TEXT`] characters, the last one `…` when cut.
fn cut(s: &str) -> String {
    if s.chars().count() <= TITLE_TEXT {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(TITLE_TEXT - 1).collect();
    out.push('…');
    out
}
