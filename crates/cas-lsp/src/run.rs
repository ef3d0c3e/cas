//! `cas/run`'s params and result (CAS-DOC-61 §17): which bytes to run, and
//! the statements a run gave as JSON, every range a range of the document.

use std::ops::Range;

use cas_lang::analysis::lines::{Encoding, LineIndex};
use cas_lang::{Level, MathmlKind, Output, Progress, Session, Shown, export_mathml, latex};
use lsp_types::{TextDocumentIdentifier, Uri};
use serde_json::{Value, json};

use crate::convert;

/// The longest `input` and `latex`, in bytes.
const MAX_TEXT: usize = 65536;
/// The longest `mathml`, in bytes.
const MAX_MATHML: usize = 262_144;

/// The params of `cas/run`, `cas/reset` and `cas/interrupt`: the document,
/// and the range to run (`cas/run` only).
#[derive(Debug)]
pub(crate) struct Params {
    pub(crate) uri: Uri,
    pub(crate) range: Option<lsp_types::Range>,
}

/// Reads `{ textDocument: { uri }, range?: Range }`; serde's message when
/// they do not fit, or when the range ends before it starts.
pub(crate) fn params(value: Value) -> Result<Params, String> {
    let Value::Object(mut map) = value else {
        return Err("invalid type: expected the params object".to_owned());
    };
    let document = map
        .remove("textDocument")
        .ok_or_else(|| "missing field `textDocument`".to_owned())?;
    let document: TextDocumentIdentifier =
        serde_json::from_value(document).map_err(|e| e.to_string())?;
    let range = match map.remove("range") {
        None | Some(Value::Null) => None,
        Some(range) => {
            let range: lsp_types::Range =
                serde_json::from_value(range).map_err(|e| e.to_string())?;
            if (range.end.line, range.end.character) < (range.start.line, range.start.character) {
                return Err("the range ends before it starts".to_owned());
            }
            Some(range)
        }
    };
    Ok(Params {
        uri: document.uri,
        range,
    })
}

/// The result of a run of `text[start..]`'s `outputs`, and whether it was
/// stopped: its byte ranges shifted by `start` and converted through an
/// index of `text`.
pub(crate) fn result(
    outputs: &[Output],
    session: &Session,
    text: &str,
    start: usize,
    version: i32,
    encoding: Encoding,
) -> (Value, bool) {
    let index = LineIndex::new(text);
    let range = |r: &Range<usize>| {
        json!(convert::range(
            &index,
            &(start + r.start..start + r.end),
            encoding
        ))
    };
    let mut stopped = false;
    let statements: Vec<Value> = outputs
        .iter()
        .map(|output| {
            let status = match output.progress {
                Progress::Ran => "ran",
                Progress::Skipped => "skipped",
                Progress::Interrupted => "interrupted",
                Progress::NotRun => "notRun",
            };
            stopped |= matches!(output.progress, Progress::Interrupted | Progress::NotRun);
            let result = output.result.as_ref().map_or(Value::Null, |shown| {
                let (input, truncated) = cut(shown.text(), MAX_TEXT);
                let value = output.value.as_ref();
                let names = session.names();
                json!({
                    "input": input,
                    "evaluator": matches!(shown, Shown::Evaluator(_)),
                    "truncated": truncated,
                    "latex": value.and_then(|v| latex(&v.expr, names, v.balls, MAX_TEXT).ok()),
                    "mathml": value.and_then(|v| {
                        export_mathml(&v.expr, names, v.balls, MAX_MATHML, MathmlKind::Display)
                            .ok()
                    }),
                })
            });
            let messages: Vec<Value> = output
                .messages
                .iter()
                .map(|m| {
                    json!({
                        "severity": match m.level {
                            Level::Error => 1,
                            Level::Warning => 2,
                            Level::Note => 3,
                        },
                        "range": range(&m.range),
                        "message": m.text,
                        "fix": m.fix.as_ref().map(|fix| json!({
                            "range": range(&fix.range),
                            "newText": fix.replacement,
                        })),
                    })
                })
                .collect();
            json!({
                "range": range(&output.range),
                "status": status,
                "result": result,
                "messages": messages,
            })
        })
        .collect();
    let result = json!({
        "version": version,
        "stopped": if stopped { json!("interrupted") } else { Value::Null },
        "statements": statements,
    });
    (result, stopped)
}

/// `text` cut to at most `max` bytes at a character boundary, and whether it
/// was cut.
fn cut(text: &str, max: usize) -> (&str, bool) {
    if text.len() <= max {
        return (text, false);
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}
