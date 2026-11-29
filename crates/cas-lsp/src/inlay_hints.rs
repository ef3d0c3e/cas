//! `textDocument/inlayHint` (CAS-DOC-61 §19): one hint per statement of a
//! run that ran and shows a result or an Error, built on the worker in the
//! run's version; the server filters them by the requested range.

use std::ops::Range;

use cas_lang::analysis::lines::{Encoding, LineIndex};
use cas_lang::{Level, Output, Progress};
use lsp_types::{InlayHint, InlayHintLabel, InlayHintTooltip};

use crate::convert;
use crate::run::{MAX_TEXT, cut};

/// The longest label, in characters.
const MAX_LABEL: usize = 80;

/// The hints of a run of `text[range]`'s `outputs`, in text order: their
/// positions shifted by `range.start` and converted through `index`, the
/// index of `text`.
pub(crate) fn hints(
    outputs: &[Output],
    text: &str,
    range: &Range<usize>,
    index: &LineIndex,
    encoding: Encoding,
) -> Vec<InlayHint> {
    let slice = &text[range.clone()];
    outputs
        .iter()
        .filter(|o| matches!(o.progress, Progress::Ran | Progress::Interrupted))
        .filter_map(|output| {
            let (label, tooltip) = if let Some(shown) = &output.result {
                let input = cut(shown.text(), MAX_TEXT).0;
                (format!("= {input}"), input.to_owned())
            } else {
                let error = output.messages.iter().find(|m| m.level == Level::Error)?;
                (format!("error: {}", error.text), error.text.clone())
            };
            Some(InlayHint {
                position: convert::position(
                    index,
                    range.start + end(slice, &output.range),
                    encoding,
                ),
                label: InlayHintLabel::String(shorten(&label)),
                kind: None,
                text_edits: None,
                tooltip: Some(InlayHintTooltip::String(tooltip)),
                padding_left: Some(true),
                padding_right: None,
                data: None,
            })
        })
        .collect()
}

/// Where a statement's hint goes in `slice`: the end of its range trimmed of
/// trailing white space, past its `;` when one follows on the line (the
/// parser leaves `;` out of the statement's range).
fn end(slice: &str, range: &Range<usize>) -> usize {
    let end = range.start + slice[range.clone()].trim_end().len();
    let rest = &slice[end..];
    let gap = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    if rest[gap..].starts_with(';') {
        end + gap + 1
    } else {
        end
    }
}

/// `label` cut to [`MAX_LABEL`] characters, the last one "…" when cut.
fn shorten(label: &str) -> String {
    if label.chars().count() <= MAX_LABEL {
        return label.to_owned();
    }
    let mut short: String = label.chars().take(MAX_LABEL - 1).collect();
    short.push('…');
    short
}

/// The hints of `hints` whose positions lie in `range`, ends included.
pub(crate) fn in_range(hints: &[InlayHint], range: lsp_types::Range) -> Vec<InlayHint> {
    let at = |p: lsp_types::Position| (p.line, p.character);
    hints
        .iter()
        .filter(|h| at(range.start) <= at(h.position) && at(h.position) <= at(range.end))
        .cloned()
        .collect()
}
