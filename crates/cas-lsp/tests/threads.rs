//! Running documents on worker threads (CAS-DOC-61 §16-§18, §21 "Threaded"),
//! with `Server::new()`: what inline cannot show. Every wait is
//! `server.reports().recv_timeout(20 s)` and panics on a timeout (C0078).
//!
//! No test guesses when a run starts. The spin (§23) never ends unless it
//! is stopped, so while nothing stops it no report can come, and each test
//! has at most one report it can be waiting for. A stop is sent right after
//! the run is queued: the flag is per job and never lost (§18), so the run
//! answers stopped whether the worker had started it (`interrupted`) or not
//! (`notRun`).

mod common;

use std::time::Duration;

use cas_lsp::Server;
use common::{init, notify, open, queue, request, span};
use lsp_server::{Message, RequestId};
use serde_json::{Value, json};

const URI: &str = "file:///spin.cas";

/// §23's spin: a loop that never ends and polls the interrupt every turn.
const SPIN: &str = "begin k := 0; while true do k := k + 1 end; k end";

const WAIT: Duration = Duration::from_secs(20);

fn params(uri: &str) -> Value {
    json!({ "textDocument": { "uri": uri } })
}

/// The response to `id` that the next report gives, without the id; panics
/// when no report comes within [`WAIT`].
fn reported(server: &mut Server, id: i32) -> Value {
    let Ok(report) = server.reports().recv_timeout(WAIT) else {
        panic!("no report for request {id} within {WAIT:?}");
    };
    let out = server.finished(report);
    assert_eq!(out.len(), 1, "finished: {out:?}");
    let Some(Message::Response(response)) = out.into_iter().next() else {
        panic!("finished: the answer is not a response");
    };
    assert_eq!(response.id, RequestId::from(id), "finished");
    let mut value = serde_json::to_value(&response).unwrap();
    value.as_object_mut().unwrap().remove("id");
    value
}

/// Asserts that `result` is the spin's answer after a stop: `stopped` is
/// `"interrupted"`, and its one statement was interrupted while it ran, or
/// never started when the stop came first.
fn assert_stopped(result: &Value) {
    assert_eq!(result["stopped"], "interrupted", "{result}");
    let statements = result["statements"].as_array().expect("statements");
    assert_eq!(statements.len(), 1, "{result}");
    let spin = &statements[0];
    assert_eq!(spin["range"], span((0, 0), (0, 49)), "{result}");
    assert_eq!(spin["result"], Value::Null, "{result}");
    match spin["status"].as_str() {
        Some("interrupted") => {
            let last = spin["messages"].as_array().and_then(|m| m.last());
            assert_eq!(
                last.map(|m| &m["message"]),
                Some(&json!("interrupted")),
                "{result}"
            );
        }
        Some("notRun") => assert_eq!(spin["messages"], json!([]), "{result}"),
        _ => panic!("the spin neither interrupted nor not run: {result}"),
    }
}

/// The input shown for the first statement of a run's answer.
fn first_input(answer: &Value) -> Value {
    answer["result"]["statements"][0]["result"]["input"].clone()
}

/// (a) Hover and completion are answered inside `handle` while the spin
/// runs, so before its report.
#[test]
fn queries_are_answered_while_a_run_spins() {
    let mut server = init(None);
    open(&mut server, URI, SPIN);
    let id = queue(&mut server, "cas/run", params(URI));
    let at = |character| {
        json!({
            "textDocument": { "uri": URI },
            "position": { "line": 0, "character": character }
        })
    };
    // At `k` and just after it.
    let hover = request(&mut server, "textDocument/hover", at(6));
    assert_eq!(hover["result"]["range"], span((0, 6), (0, 7)), "{hover}");
    assert_eq!(hover["result"]["contents"]["kind"], "markdown", "{hover}");
    let completion = request(&mut server, "textDocument/completion", at(7));
    assert!(
        completion["result"]["items"].is_array(),
        "completion: {completion}"
    );
    // Nothing has stopped the spin, so it has not reported.
    assert!(server.reports().try_recv().is_err(), "the spin reported");
    assert!(notify(&mut server, "cas/interrupt", params(URI)).is_empty());
    assert_stopped(&reported(&mut server, id)["result"]);
}

/// (b) A cancel of the spin: `RequestCanceled`, the stopped run as `data`.
#[test]
fn a_cancel_stops_the_spin() {
    let mut server = init(None);
    open(&mut server, URI, SPIN);
    let id = queue(&mut server, "cas/run", params(URI));
    assert!(notify(&mut server, "$/cancelRequest", json!({ "id": id })).is_empty());
    let got = reported(&mut server, id);
    assert_eq!(got["error"]["code"], -32800, "{got}");
    assert_eq!(got["error"]["message"], "the run was cancelled", "{got}");
    assert_stopped(&got["error"]["data"]);
}

/// (c) `cas/interrupt` of the spin: its result, `"stopped": "interrupted"`.
#[test]
fn an_interrupt_stops_the_spin() {
    let mut server = init(None);
    open(&mut server, URI, SPIN);
    let id = queue(&mut server, "cas/run", params(URI));
    assert!(notify(&mut server, "cas/interrupt", params(URI)).is_empty());
    let got = reported(&mut server, id);
    assert_eq!(got["result"]["version"], 1, "{got}");
    assert_stopped(&got["result"]);
}

/// Replaces the text of `URI` with `text` at `version`.
fn change(server: &mut Server, version: i32, text: &str) {
    notify(
        server,
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": URI, "version": version },
            "contentChanges": [{ "text": text }]
        }),
    );
}

/// (d) The session outlives a stopped spin: `a := 1` from before it holds
/// in the next run, and after `cas/reset` `a` is `a`.
#[test]
fn the_session_outlives_a_stop() {
    let mut server = init(None);
    open(&mut server, URI, "a := 1");
    let id = queue(&mut server, "cas/run", params(URI));
    let got = reported(&mut server, id);
    assert_eq!(got["result"]["statements"][0]["status"], "ran", "{got}");
    change(&mut server, 2, SPIN);
    let id = queue(&mut server, "cas/run", params(URI));
    assert!(notify(&mut server, "cas/interrupt", params(URI)).is_empty());
    assert_stopped(&reported(&mut server, id)["result"]);
    change(&mut server, 3, "a");
    let id = queue(&mut server, "cas/run", params(URI));
    let got = reported(&mut server, id);
    assert_eq!(first_input(&got), "1", "a after the spin: {got}");
    let id = queue(&mut server, "cas/reset", params(URI));
    assert_eq!(reported(&mut server, id), json!({ "result": null }));
    let id = queue(&mut server, "cas/run", params(URI));
    let got = reported(&mut server, id);
    assert_eq!(first_input(&got), "a", "a after the reset: {got}");
}

/// (e) Two documents run in parallel: one spins while the other answers.
#[test]
fn documents_run_in_parallel() {
    let other = "file:///other.cas";
    let mut server = init(None);
    open(&mut server, URI, SPIN);
    open(&mut server, other, "1 + 1");
    let spin = queue(&mut server, "cas/run", params(URI));
    let id = queue(&mut server, "cas/run", params(other));
    // The spin cannot report until it is stopped: this report is the other's.
    let got = reported(&mut server, id);
    assert_eq!(got["result"]["stopped"], Value::Null, "{got}");
    assert_eq!(first_input(&got), "2", "{got}");
    assert!(notify(&mut server, "cas/interrupt", params(URI)).is_empty());
    assert_stopped(&reported(&mut server, spin)["result"]);
}

/// (f) `didClose` during a run stops it, and the run is still answered.
#[test]
fn a_close_stops_the_run() {
    let mut server = init(None);
    open(&mut server, URI, SPIN);
    let id = queue(&mut server, "cas/run", params(URI));
    let published = notify(&mut server, "textDocument/didClose", params(URI));
    assert_eq!(
        published,
        vec![json!({ "uri": URI, "diagnostics": [] })],
        "didClose"
    );
    assert_stopped(&reported(&mut server, id)["result"]);
}

/// (g) `cas/interrupt` stops a `cas/plot` whose re-sample spins: the run
/// kept `g(x)` unevaluated, and `g` is the spin by the time of the plot
/// (CAS-DOC-63 §7's known gap). Stopped while queued or running, it is
/// answered -32800, never with a partial result.
#[test]
fn an_interrupt_stops_a_plot() {
    let text = "plotfunc(g(x), x = -1 .. 1, xstep = 0.5)\n\
                g(x) := begin k := 0; while true do k := k + 1 end; k end";
    let mut server = init(None);
    open(&mut server, URI, text);
    let id = queue(&mut server, "cas/run", params(URI));
    let got = reported(&mut server, id);
    let graphic = &got["result"]["statements"][0]["result"]["graphics"][0];
    assert_eq!(graphic["id"], json!(0), "{got}");
    let plot = json!({
        "textDocument": { "uri": URI },
        "version": 1,
        "ids": [0],
        "window": { "x": [-2, 2], "y": null }
    });
    let id = queue(&mut server, "cas/plot", plot);
    assert!(notify(&mut server, "cas/interrupt", params(URI)).is_empty());
    assert_eq!(
        reported(&mut server, id),
        json!({ "error": { "code": -32800, "message": "the plot was cancelled" } })
    );
}
