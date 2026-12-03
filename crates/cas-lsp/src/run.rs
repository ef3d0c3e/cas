//! `cas/run`'s params and result (CAS-DOC-61 §17): which bytes to run, and
//! the statements a run gave as JSON, every range a range of the document,
//! a graphic's as CAS-DOC-63 §6's `graphics`.

use std::ops::Range;

use cas_core::graphic::{self, Graphic};
use cas_core::{Expr, Symbol};
use cas_lang::analysis::lines::{Encoding, LineIndex};
use cas_lang::{
    Level, MathmlKind, Output, Progress, Session, Shown, export_mathml, latex, print_with,
};
use lsp_types::{TextDocumentIdentifier, Uri};
use serde_json::{Value, json};

use crate::{convert, graphics};

/// The longest `input` and `latex`, in bytes.
pub(crate) const MAX_TEXT: usize = 65536;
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

/// The result of a run of `text[start..]`'s `outputs`, whether it was
/// stopped, and the commands of its graphics, the ids of `graphics` (at
/// most 256, counted across the run): its byte ranges shifted by `start`
/// and converted through `index`, the index of `text`.
pub(crate) fn result(
    outputs: &[Output],
    session: &Session,
    index: &LineIndex,
    start: usize,
    version: i32,
    encoding: Encoding,
) -> (Value, bool, Vec<(Expr, bool)>) {
    let range = |r: &Range<usize>| {
        json!(convert::range(
            index,
            &(start + r.start..start + r.end),
            encoding
        ))
    };
    let mut stopped = false;
    let mut kept = Vec::new();
    let mut ids = 0;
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
                let value = output.value.as_ref();
                let names = session.names();
                // A graphic shows its command(s), and §6's objects.
                let drawn = value.and_then(|v| Some((v, drawn(session, &v.expr)?)));
                if let Some((v, (commands, drawn))) = drawn {
                    let text = print_with(&commands, names, v.balls);
                    let (input, truncated) = cut(text.as_deref().unwrap_or(shown.text()), MAX_TEXT);
                    let mut budget = graphics::Budget::new();
                    let objects: Vec<Value> = drawn
                        .into_iter()
                        .map(|g| {
                            let id = (ids < graphics::MAX_KEPT).then_some(ids);
                            ids += 1;
                            let object = graphics::json(&g, id, &mut budget);
                            if id.is_some() {
                                let three_d = g.is_3d();
                                kept.push((g.command, three_d));
                            }
                            object
                        })
                        .collect();
                    return json!({
                        "input": input,
                        "evaluator": matches!(shown, Shown::Evaluator(_)),
                        "truncated": truncated,
                        "latex": null,
                        "mathml": null,
                        "graphics": objects,
                    });
                }
                let (input, truncated) = cut(shown.text(), MAX_TEXT);
                json!({
                    "input": input,
                    "evaluator": matches!(shown, Shown::Evaluator(_)),
                    "truncated": truncated,
                    "latex": value.and_then(|v| latex(&v.expr, names, v.balls, MAX_TEXT).ok()),
                    "mathml": value.and_then(|v| {
                        export_mathml(&v.expr, names, v.balls, MAX_MATHML, MathmlKind::Display)
                            .ok()
                    }),
                    "graphics": null,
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
    (result, stopped, kept)
}

/// When `value` is a graphic or a flat list of them, each well formed: the
/// command(s) to print (a list for a list) and the first 64 decoded.
fn drawn(session: &Session, value: &Expr) -> Option<(Expr, Vec<Graphic>)> {
    let all = graphic::graphics(value)?;
    let drawn = all
        .iter()
        .take(graphics::MAX_GRAPHICS)
        .map(|g| graphic::read(session.context(), g))
        .collect::<Option<Vec<_>>>()?;
    // `Graphic[command, view, items]`: its first argument, not decoded.
    let command = |g: &Expr| g.args().first().cloned();
    let commands = if value.head().and_then(Expr::as_symbol) == Some(Symbol::LIST) {
        let commands = all.iter().map(|g| command(g)).collect::<Option<Vec<_>>>()?;
        Expr::call(Symbol::LIST, commands)
    } else {
        command(value)?
    };
    Some((commands, drawn))
}

/// `text` cut to at most `max` bytes at a character boundary, and whether it
/// was cut.
pub(crate) fn cut(text: &str, max: usize) -> (&str, bool) {
    if text.len() <= max {
        return (text, false);
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}
