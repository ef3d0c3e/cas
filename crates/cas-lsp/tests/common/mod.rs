//! Helpers of the in-process tests: a [`Server`] driven through `handle`,
//! answers as JSON values, and a collector that reports every mismatch of
//! a test at once (C0040).

use std::cell::Cell;
use std::sync::atomic::{AtomicI32, Ordering};

use cas_lsp::{Runs, Server};
use lsp_server::{Message, Notification, Request, RequestId};
use serde_json::{Value, json};

static NEXT_ID: AtomicI32 = AtomicI32::new(1);

thread_local! {
    /// The last server this test's thread initialized offered `refreshSupport`,
    /// so each settled run is followed by `workspace/inlayHint/refresh`.
    static REFRESH: Cell<bool> = const { Cell::new(false) };
}

/// The parameters of `initialize`, offering `encodings` in
/// `capabilities.general.positionEncodings` (nothing when `None`).
pub(crate) fn initialize_params(encodings: Option<&[&str]>) -> Value {
    match encodings {
        None => json!({ "processId": null, "capabilities": {} }),
        Some(offered) => json!({
            "processId": null,
            "capabilities": { "general": { "positionEncodings": offered } }
        }),
    }
}

/// A server through `initialize` (offering `encodings`) and `initialized`.
#[allow(dead_code)] // tests/run.rs uses `init_inline` instead.
pub(crate) fn init(encodings: Option<&[&str]>) -> Server {
    initialized(Server::new(), initialize_params(encodings))
}

/// [`init`] of a server that runs documents inline, in `settle`.
#[allow(dead_code)] // Used by tests/run.rs only.
pub(crate) fn init_inline(encodings: Option<&[&str]>) -> Server {
    let runs = Runs {
        inline: true,
        ..Runs::default()
    };
    initialized(Server::with_runs(runs), initialize_params(encodings))
}

/// [`init_inline`] with `workspace.inlayHint.refreshSupport` offered as
/// `refresh`.
#[allow(dead_code)] // Used by tests/hints.rs only.
pub(crate) fn init_inline_refresh(refresh: bool) -> Server {
    let runs = Runs {
        inline: true,
        ..Runs::default()
    };
    let params = json!({
        "processId": null,
        "capabilities": { "workspace": { "inlayHint": { "refreshSupport": refresh } } }
    });
    initialized(Server::with_runs(runs), params)
}

/// `server` through `initialize` (with `params`) and `initialized`.
fn initialized(mut server: Server, params: Value) -> Server {
    let refresh = params["capabilities"]["workspace"]["inlayHint"]["refreshSupport"] == json!(true);
    let answer = request(&mut server, "initialize", params);
    assert!(answer.get("result").is_some(), "initialize: {answer}");
    REFRESH.set(refresh);
    assert!(notify(&mut server, "initialized", json!({})).is_empty());
    server
}

/// Sends a request and gives its response without the id, `{"result": …}`
/// or `{"error": …}`, asserting that exactly one response with the id comes
/// back.
pub(crate) fn request(server: &mut Server, method: &str, params: Value) -> Value {
    let id = RequestId::from(NEXT_ID.fetch_add(1, Ordering::Relaxed));
    let out = server.handle(Message::Request(Request::new(
        id.clone(),
        method.to_owned(),
        params,
    )));
    assert_eq!(out.len(), 1, "{method}: {out:?}");
    let Some(Message::Response(response)) = out.into_iter().next() else {
        panic!("{method}: the answer is not a response");
    };
    assert_eq!(response.id, id, "{method}");
    let mut value = serde_json::to_value(&response).unwrap();
    value.as_object_mut().unwrap().remove("id");
    value
}

/// Sends a request that `handle` does not answer (a run or a reset) and
/// gives its id.
#[allow(dead_code)] // Used by tests/run.rs and tests/threads.rs only.
pub(crate) fn queue(server: &mut Server, method: &str, params: Value) -> i32 {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let out = server.handle(Message::Request(Request::new(
        RequestId::from(id),
        method.to_owned(),
        params,
    )));
    assert!(out.is_empty(), "{method}: answered in handle: {out:?}");
    id
}

/// Settles an inline server and gives the response to `id` without the id,
/// asserting that it is all `settle` gives but, when the server was offered
/// `refreshSupport`, the `workspace/inlayHint/refresh` after it.
#[allow(dead_code)] // Used by tests/run.rs and tests/hints.rs only.
pub(crate) fn settled(server: &mut Server, id: i32) -> Value {
    let out = server.settle();
    let refresh = REFRESH.get();
    assert_eq!(out.len(), 1 + usize::from(refresh), "settle: {out:?}");
    let mut out = out.into_iter();
    let Some(Message::Response(response)) = out.next() else {
        panic!("settle: the answer is not a response");
    };
    if refresh {
        match out.next() {
            Some(Message::Request(r))
                if r.method == "workspace/inlayHint/refresh" && r.params.is_null() => {}
            other => panic!("settle: not a refresh: {other:?}"),
        }
    }
    assert_eq!(response.id, RequestId::from(id), "settle");
    let mut value = serde_json::to_value(&response).unwrap();
    value.as_object_mut().unwrap().remove("id");
    value
}

/// A run or a reset: no answer from `handle`, then exactly one from
/// `settle`, given without the id (CAS-DOC-61 §21), and the refresh when
/// the server was offered `refreshSupport`.
#[allow(dead_code)] // Used by tests/run.rs and tests/hints.rs only.
pub(crate) fn run(server: &mut Server, method: &str, params: Value) -> Value {
    let id = queue(server, method, params);
    settled(server, id)
}

/// Sends a notification and gives the parameters of the
/// `textDocument/publishDiagnostics` notifications it causes, asserting that
/// it causes nothing else.
pub(crate) fn notify(server: &mut Server, method: &str, params: Value) -> Vec<Value> {
    server
        .handle(Message::Notification(Notification::new(
            method.to_owned(),
            params,
        )))
        .into_iter()
        .map(|out| match out {
            Message::Notification(n) if n.method == "textDocument/publishDiagnostics" => n.params,
            other => panic!("{method}: unexpected {other:?}"),
        })
        .collect()
}

/// Opens `text` as `uri` at version 1 and gives what is published.
pub(crate) fn open(server: &mut Server, uri: &str, text: &str) -> Vec<Value> {
    notify(
        server,
        "textDocument/didOpen",
        json!({
            "textDocument": { "uri": uri, "languageId": "cas", "version": 1, "text": text }
        }),
    )
}

/// An LSP range from `(line, character)` pairs, as JSON.
#[allow(dead_code)] // Used by tests/outline.rs and tests/navigation.rs only.
pub(crate) fn span(start: (u32, u32), end: (u32, u32)) -> Value {
    json!({
        "start": { "line": start.0, "character": start.1 },
        "end": { "line": end.0, "character": end.1 }
    })
}

/// The `data` of a semantic tokens answer, decoded from the relative
/// encoding into `(line, start, length, type, modifiers)` tuples.
#[allow(dead_code)] // Used by tests/semantic_tokens.rs only.
pub(crate) fn decode(data: &Value) -> Vec<(u64, u64, u64, u64, u64)> {
    let numbers: Vec<u64> = data
        .as_array()
        .expect("data is an array")
        .iter()
        .map(|n| n.as_u64().expect("data holds unsigned integers"))
        .collect();
    assert_eq!(numbers.len() % 5, 0, "data's length is a multiple of 5");
    let (mut line, mut start) = (0, 0);
    numbers
        .chunks(5)
        .map(|t| {
            if t[0] > 0 {
                start = 0;
            }
            line += t[0];
            start += t[1];
            (line, start, t[2], t[3], t[4])
        })
        .collect()
}

/// The mismatches of one test, reported together by [`Golden::finish`].
#[allow(dead_code)] // Unused by tests/threads.rs.
#[derive(Debug, Default)]
pub(crate) struct Golden {
    wrong: Vec<String>,
}

#[allow(dead_code)] // Unused by tests/threads.rs.
impl Golden {
    /// Records a mismatch of `case` when `got` is not `expected`.
    pub(crate) fn check(&mut self, case: &str, got: &Value, expected: &Value) {
        if got != expected {
            self.wrong.push(format!(
                "{case}\nexpected:\n{}\ngot:\n{}",
                serde_json::to_string_pretty(expected).unwrap(),
                serde_json::to_string_pretty(got).unwrap()
            ));
        }
    }

    /// Panics with every mismatch, if there is one.
    pub(crate) fn finish(self) {
        assert!(
            self.wrong.is_empty(),
            "{} mismatch(es):\n\n{}",
            self.wrong.len(),
            self.wrong.join("\n\n")
        );
    }
}
