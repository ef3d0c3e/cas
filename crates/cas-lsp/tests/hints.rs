//! The last report of a run inline (CAS-DOC-61 §17, §19, §21): inlay hints,
//! `cas/symbols` and the refresh, written by hand from the text and
//! cas-lang's messages and definitions (`session/tests.rs`); positions by
//! hand.

mod common;

use common::{
    Golden, init_inline, init_inline_refresh, notify, open, queue, request, run, settled, span,
};
use lsp_server::{Message, RequestId, Response};
use serde_json::{Value, json};

const URI: &str = "file:///h.cas";

/// A definition and a rule (no hint), a quiet string and a result, a
/// failing statement whose `;` follows a space, a skipped statement, and a
/// result too long for its label: `é` is two bytes and one UTF-16 unit.
fn text() -> String {
    format!(
        "x := 1/2\nf(t) := t^2\n\"é\"; y^2\n[1, 2] + 1 ;  \nsin x\n{}\n",
        "a".repeat(100)
    )
}

fn document() -> Value {
    json!({ "textDocument": { "uri": URI } })
}

fn hint(at: (u32, u32), label: &str, tooltip: &str) -> Value {
    json!({
        "position": { "line": at.0, "character": at.1 },
        "label": label,
        "tooltip": tooltip,
        "paddingLeft": true
    })
}

/// TEXT's hints, `utf8` saying where line 2's columns are.
fn hints(utf8: bool) -> Vec<Value> {
    let long = "a".repeat(100);
    vec![
        hint((0, 8), "= 1/2", "1/2"),
        hint((2, 8 + u32::from(utf8)), "= y^2", "y^2"),
        hint(
            (3, 12),
            "error: lists of different shapes",
            "lists of different shapes",
        ),
        hint((5, 100), &format!("= {}…", &long[..77]), &long),
    ]
}

fn inlay_hints(range: &Value) -> Value {
    json!({ "textDocument": { "uri": URI }, "range": range })
}

fn change(server: &mut cas_lsp::Server, version: i32, text: &str) {
    notify(
        server,
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": URI, "version": version },
            "contentChanges": [{ "text": text }]
        }),
    );
}

/// Positions in both encodings, a ranged run, the range filter (ends
/// included), and `[]` before a run, after an edit, after a stopped run
/// and after a reopen; null for a document not open.
#[test]
fn inlay_hints_of_the_last_run() {
    let mut golden = Golden::default();
    let all = inlay_hints(&span((0, 0), (7, 0)));
    for (case, offer, utf8) in [
        ("utf-16", None, false),
        ("utf-8", Some(&["utf-8"][..]), true),
    ] {
        let mut server = init_inline(offer);
        let got = request(&mut server, "textDocument/inlayHint", all.clone());
        golden.check(
            &format!("{case}: not open"),
            &got,
            &json!({ "result": null }),
        );
        open(&mut server, URI, &text());
        let got = request(&mut server, "textDocument/inlayHint", all.clone());
        golden.check(
            &format!("{case}: never run"),
            &got,
            &json!({ "result": [] }),
        );
        run(&mut server, "cas/run", document());
        let got = request(&mut server, "textDocument/inlayHint", all.clone());
        golden.check(
            &format!("{case}: the whole document"),
            &got,
            &json!({ "result": hints(utf8) }),
        );
    }

    let mut server = init_inline(None);
    open(&mut server, URI, &text());
    // Lines 2 and 3 alone: the positions are the document's.
    let ranged = json!({ "textDocument": { "uri": URI }, "range": span((2, 0), (4, 0)) });
    run(&mut server, "cas/run", ranged);
    let got = request(&mut server, "textDocument/inlayHint", all.clone());
    golden.check("a range", &got, &json!({ "result": &hints(false)[1..3] }));
    run(&mut server, "cas/run", document());
    let got = request(
        &mut server,
        "textDocument/inlayHint",
        inlay_hints(&span((2, 8), (3, 12))),
    );
    golden.check(
        "ends included",
        &got,
        &json!({ "result": &hints(false)[1..3] }),
    );
    let got = request(
        &mut server,
        "textDocument/inlayHint",
        inlay_hints(&span((2, 9), (3, 11))),
    );
    golden.check("ends excluded", &got, &json!({ "result": [] }));

    // Stopped before it ran: every statement `notRun`, no hint.
    let id = queue(&mut server, "cas/run", document());
    assert!(notify(&mut server, "cas/interrupt", document()).is_empty());
    settled(&mut server, id);
    let got = request(&mut server, "textDocument/inlayHint", all.clone());
    golden.check("a stopped run", &got, &json!({ "result": [] }));

    run(&mut server, "cas/run", document());
    change(&mut server, 2, &text());
    let got = request(&mut server, "textDocument/inlayHint", all.clone());
    golden.check("after an edit", &got, &json!({ "result": [] }));

    run(&mut server, "cas/run", document());
    notify(
        &mut server,
        "textDocument/didClose",
        json!({ "textDocument": { "uri": URI } }),
    );
    open(&mut server, URI, &text());
    let got = request(&mut server, "textDocument/inlayHint", all);
    golden.check("closed and opened again", &got, &json!({ "result": [] }));
    golden.finish();
}

fn symbol(name: &str, kind: &str, text: &str, range: Value) -> Value {
    let mut symbol = json!({ "name": name, "kind": kind, "text": text });
    symbol["range"] = range;
    symbol
}

/// Each kind with its range, §17's order, the version rule after an edit
/// and a run of the new version, and a reset; null for a document not open.
#[test]
fn symbols() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    let got = request(&mut server, "cas/symbols", document());
    golden.check("not open", &got, &json!({ "result": null }));
    let got = request(&mut server, "cas/symbols", json!({}));
    golden.check(
        "no textDocument",
        &got,
        &json!({ "error": { "code": -32602, "message": "missing field `textDocument`" } }),
    );
    open(&mut server, URI, "x := 1\nf(x) := x^2\nf(0) := 1");
    let empty = json!({ "result": { "version": null, "definitions": [] } });
    let got = request(&mut server, "cas/symbols", document());
    golden.check("never run", &got, &empty);

    run(&mut server, "cas/run", document());
    let first = |ranges: bool| {
        let at = |range: Value| if ranges { range } else { Value::Null };
        vec![
            symbol("f", "rule", "f(x) := x^2", at(span((1, 0), (1, 11)))),
            symbol("f", "rule", "f(0) := 1", at(span((2, 0), (2, 9)))),
            symbol("x", "value", "1", at(span((0, 0), (0, 6)))),
        ]
    };
    let got = request(&mut server, "cas/symbols", document());
    golden.check(
        "run 1",
        &got,
        &json!({ "result": { "version": 1, "definitions": first(true) } }),
    );

    change(&mut server, 2, "f(x) := x^3\nassume(x > 0)");
    let got = request(&mut server, "cas/symbols", document());
    golden.check(
        "after an edit",
        &got,
        &json!({ "result": { "version": 1, "definitions": first(false) } }),
    );

    // `f(x) := x^3` replaces `f(x) := x^2` where it stood; run 1's
    // definitions hold but lose their ranges.
    run(&mut server, "cas/run", document());
    let got = request(&mut server, "cas/symbols", document());
    golden.check(
        "run 2",
        &got,
        &json!({ "result": { "version": 2, "definitions": [
            symbol("f", "rule", "f(x) := x^3", span((0, 0), (0, 11))),
            symbol("f", "rule", "f(0) := 1", Value::Null),
            symbol("x", "value", "1", Value::Null),
            symbol("x", "assumption", "x > 0", span((1, 0), (1, 13))),
        ] } }),
    );

    run(&mut server, "cas/reset", document());
    let got = request(&mut server, "cas/symbols", document());
    golden.check("after a reset", &got, &empty);
    golden.finish();
}

/// The messages `settle` gives, as JSON.
fn settle(server: &mut cas_lsp::Server) -> Vec<Value> {
    server
        .settle()
        .iter()
        .map(|m| serde_json::to_value(m).unwrap())
        .collect()
}

fn refresh(n: u32) -> Value {
    json!({ "id": format!("cas-refresh-{n}"), "method": "workspace/inlayHint/refresh" })
}

/// A run's or a reset's response `id`, then refresh `n`, as `settle` gave
/// them.
fn check(golden: &mut Golden, case: &str, got: &[Value], id: i32, n: u32) {
    golden.check(&format!("{case}: count"), &json!(got.len()), &json!(2));
    golden.check(&format!("{case}: response"), &got[0]["id"], &json!(id));
    golden.check(&format!("{case}: refresh"), &got[1], &refresh(n));
}

/// With `refreshSupport`, each run (cancelled too) and each reset is
/// followed by a numbered refresh, whose answers are consumed; without it,
/// or with it false, nothing follows.
#[test]
fn refreshes() {
    let mut golden = Golden::default();
    let mut server = init_inline_refresh(true);
    open(&mut server, URI, "1");
    let id = queue(&mut server, "cas/run", document());
    check(&mut golden, "a run", &settle(&mut server), id, 1);
    let id = queue(&mut server, "cas/run", document());
    assert!(notify(&mut server, "$/cancelRequest", json!({ "id": id })).is_empty());
    check(&mut golden, "a cancelled run", &settle(&mut server), id, 2);
    let id = queue(&mut server, "cas/reset", document());
    check(&mut golden, "a reset", &settle(&mut server), id, 3);
    for (case, response) in [
        (
            "a refresh answered",
            Response::new_ok(RequestId::from("cas-refresh-1".to_owned()), Value::Null),
        ),
        (
            "a refresh refused",
            Response::new_err(
                RequestId::from("cas-refresh-2".to_owned()),
                -32601,
                "no".to_owned(),
            ),
        ),
        (
            "another response",
            Response::new_ok(RequestId::from(99), Value::Null),
        ),
    ] {
        let got = server.handle(Message::Response(response));
        golden.check(case, &json!(got.len()), &json!(0));
    }
    let id = queue(&mut server, "cas/run", document());
    check(&mut golden, "the next run", &settle(&mut server), id, 4);

    for (case, mut server) in [
        ("not offered", init_inline(None)),
        ("offered false", init_inline_refresh(false)),
    ] {
        open(&mut server, URI, "1");
        // `run` asserts that the response is all `settle` gives.
        let got = run(&mut server, "cas/run", document());
        golden.check(case, &got["result"]["version"], &json!(1));
    }
    golden.finish();
}
