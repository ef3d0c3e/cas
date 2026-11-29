//! Running documents inline (CAS-DOC-61 §16-§18, §21): golden answers of
//! `cas/run`, `cas/reset`, `cas/interrupt`, `$/cancelRequest` and
//! `workspace/executeCommand`, written by
//! hand from the text, cas-lang's messages (`tests/sessions/errors.out`,
//! `lower.rs`) and its printers' tables (`markup/giac_latex.tsv`,
//! `giac_mathml.tsv`); positions by hand.

mod common;

use common::{Golden, init_inline, notify, open, queue, request, run, settled, span};
use serde_json::{Value, json};

const URI: &str = "file:///r.cas";

/// One statement per status we can reach inline, a result, a message with a
/// fix and a failing statement; `é` is two bytes and one UTF-16 unit.
const TEXT: &str = "\"é\"; 1/2\nx^2\nsin x\n[1, 2] + 1\n";

const MATHML: &str = "<math mode='display' xmlns='http://www.w3.org/1998/Math/MathML'>";

fn params(range: Option<Value>) -> Value {
    match range {
        None => json!({ "textDocument": { "uri": URI } }),
        Some(range) => json!({ "textDocument": { "uri": URI }, "range": range }),
    }
}

/// A shown result in input form, not cut.
fn shown(input: &str, latex: &str, mathml: &str) -> Value {
    json!({
        "input": input, "evaluator": false, "truncated": false,
        "latex": latex, "mathml": format!("{MATHML}{mathml}</math>")
    })
}

fn statement(range: Value, status: &str, result: Value, messages: Value) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("range".to_owned(), range),
        ("status".to_owned(), json!(status)),
        ("result".to_owned(), result),
        ("messages".to_owned(), messages),
    ]))
}

/// TEXT's statements, `utf8` saying where line 0's columns are; all of them
/// `notRun` when `stopped`.
fn statements(utf8: bool, stopped: bool) -> Vec<Value> {
    // `"é"` ends at byte 4, `1/2` is bytes 6..9: one less in UTF-16.
    let wide = u32::from(utf8);
    let status = |s| if stopped { "notRun" } else { s };
    let sin = json!([{
        "severity": 1,
        "range": span((2, 0), (2, 3)),
        "message": "sin takes its argument in parentheses: sin(x)",
        "fix": { "range": span((2, 0), (2, 5)), "newText": "sin(x)" }
    }]);
    let shapes = json!([{
        "severity": 1,
        "range": span((3, 0), (3, 10)),
        "message": "lists of different shapes",
        "fix": null
    }]);
    let half = shown("1/2", "\\frac{1}{2}", "<mfrac><mn>1</mn><mn>2</mn></mfrac>");
    let square = shown("x^2", "x^{2}", "<msup><mi>x</mi><mn>2</mn></msup>");
    let ran = |result: Value| if stopped { Value::Null } else { result };
    vec![
        statement(
            span((0, 0), (0, 3 + wide)),
            status("ran"),
            Value::Null,
            json!([]),
        ),
        statement(
            span((0, 5 + wide), (0, 8 + wide)),
            status("ran"),
            ran(half),
            json!([]),
        ),
        statement(span((1, 0), (1, 3)), status("ran"), ran(square), json!([])),
        statement(span((2, 0), (2, 5)), status("skipped"), Value::Null, sin),
        statement(
            span((3, 0), (3, 10)),
            status("ran"),
            Value::Null,
            if stopped { json!([]) } else { shapes },
        ),
    ]
}

fn answer(version: i32, stopped: bool, statements: &[Value]) -> Value {
    json!({
        "version": version,
        "stopped": if stopped { json!("interrupted") } else { Value::Null },
        "statements": statements
    })
}

/// The whole document and a range of it, in both encodings.
#[test]
fn runs() {
    let mut golden = Golden::default();
    for (case, offer, utf8) in [
        ("utf-16", None, false),
        ("utf-8", Some(&["utf-8"][..]), true),
    ] {
        let mut server = init_inline(offer);
        open(&mut server, URI, TEXT);
        let got = run(&mut server, "cas/run", params(None));
        let all = statements(utf8, false);
        golden.check(
            &format!("{case}: the whole document"),
            &got,
            &json!({ "result": answer(1, false, &all) }),
        );
        // From `1/2` to the end of `x^2`.
        let wide = u32::from(utf8);
        let range = span((0, 5 + wide), (1, 3));
        let got = run(&mut server, "cas/run", params(Some(range)));
        golden.check(
            &format!("{case}: a range"),
            &got,
            &json!({ "result": answer(1, false, &all[1..3]) }),
        );
    }
    golden.finish();
}

/// A cancel and an interrupt of a queued run: nothing runs; the cancel's
/// error carries the result.
#[test]
fn stopped_runs() {
    let mut golden = Golden::default();
    let stopped = answer(1, true, &statements(false, true));

    let mut server = init_inline(None);
    open(&mut server, URI, TEXT);
    let id = queue(&mut server, "cas/run", params(None));
    assert!(notify(&mut server, "$/cancelRequest", json!({ "id": id })).is_empty());
    let got = settled(&mut server, id);
    golden.check(
        "cancelled",
        &got,
        &json!({ "error": { "code": -32800, "message": "the run was cancelled", "data": stopped } }),
    );

    let id = queue(&mut server, "cas/run", params(None));
    assert!(notify(&mut server, "cas/interrupt", params(None)).is_empty());
    let got = settled(&mut server, id);
    golden.check("interrupted", &got, &json!({ "result": stopped }));

    // A cancel of an answered request is ignored; the next run runs.
    assert!(notify(&mut server, "$/cancelRequest", json!({ "id": id })).is_empty());
    let got = run(&mut server, "cas/run", params(None));
    golden.check(
        "after the stops",
        &got,
        &json!({ "result": answer(1, false, &statements(false, false)) }),
    );
    golden.finish();
}

/// The input shown for the first statement of a run's answer.
fn first_input(answer: &Value) -> Value {
    answer["result"]["statements"][0]["result"]["input"].clone()
}

/// A reset gives a fresh session; without a worker it is answered at once.
#[test]
fn resets() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "a := 1/2");
    let got = request(&mut server, "cas/reset", params(None));
    golden.check("no worker yet", &got, &json!({ "result": null }));
    run(&mut server, "cas/run", params(None));
    notify(
        &mut server,
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": URI, "version": 2 },
            "contentChanges": [{ "text": "a" }]
        }),
    );
    let got = run(&mut server, "cas/run", params(None));
    golden.check("a before the reset", &first_input(&got), &json!("1/2"));
    golden.check("version", &got["result"]["version"], &json!(2));
    let got = run(&mut server, "cas/reset", params(None));
    golden.check("reset", &got, &json!({ "result": null }));
    let got = run(&mut server, "cas/run", params(None));
    golden.check("a after the reset", &first_input(&got), &json!("a"));
    golden.finish();
}

/// Errors: a document not open, a backward range, params that do not fit.
#[test]
fn errors() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    let got = request(&mut server, "cas/run", params(None));
    golden.check(
        "run, not open",
        &got,
        &json!({ "error": { "code": -32803, "message": "the document is not open" } }),
    );
    let got = request(&mut server, "cas/reset", params(None));
    golden.check("reset, not open", &got, &json!({ "result": null }));
    open(&mut server, URI, TEXT);
    let got = request(&mut server, "cas/run", params(Some(span((1, 2), (0, 4)))));
    golden.check(
        "backward range",
        &got,
        &json!({ "error": { "code": -32602, "message": "the range ends before it starts" } }),
    );
    let got = request(&mut server, "cas/run", json!({}));
    golden.check(
        "no textDocument",
        &got,
        &json!({ "error": { "code": -32602, "message": "missing field `textDocument`" } }),
    );
    golden.finish();
}

/// `workspace/executeCommand` `cas.run` (§19): both argument forms run as
/// `cas/run` does, with its cancel and errors, and the refusals of its own.
#[test]
fn execute_command() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    let command = |arguments: Value| json!({ "command": "cas.run", "arguments": arguments });
    let got = request(
        &mut server,
        "workspace/executeCommand",
        command(json!([URI])),
    );
    golden.check(
        "not open",
        &got,
        &json!({ "error": { "code": -32803, "message": "the document is not open" } }),
    );
    open(&mut server, URI, TEXT);
    let all = statements(false, false);
    let got = run(
        &mut server,
        "workspace/executeCommand",
        command(json!([URI])),
    );
    golden.check("[uri]", &got, &json!({ "result": answer(1, false, &all) }));
    let range = span((0, 5), (1, 3));
    let got = run(
        &mut server,
        "workspace/executeCommand",
        command(json!([URI, range])),
    );
    golden.check(
        "[uri, range]",
        &got,
        &json!({ "result": answer(1, false, &all[1..3]) }),
    );
    let id = queue(
        &mut server,
        "workspace/executeCommand",
        command(json!([URI])),
    );
    assert!(notify(&mut server, "$/cancelRequest", json!({ "id": id })).is_empty());
    let got = settled(&mut server, id);
    golden.check(
        "cancelled",
        &got,
        &json!({ "error": {
            "code": -32800,
            "message": "the run was cancelled",
            "data": answer(1, true, &statements(false, true))
        } }),
    );
    let wrong = json!({ "error": {
        "code": -32602,
        "message": "cas.run takes a document's URI and, optionally, a range"
    } });
    for (case, params, expected) in [
        (
            "unknown command",
            json!({ "command": "cas.other", "arguments": [URI] }),
            json!({ "error": { "code": -32602, "message": "unknown command `cas.other`" } }),
        ),
        (
            "no command",
            json!({ "arguments": [URI] }),
            json!({ "error": { "code": -32602, "message": "missing field `command`" } }),
        ),
        (
            "no arguments",
            json!({ "command": "cas.run" }),
            wrong.clone(),
        ),
        ("a number", command(json!([1])), wrong.clone()),
        ("not a range", command(json!([URI, "x"])), wrong.clone()),
        (
            "three arguments",
            command(json!([URI, span((0, 0), (0, 1)), 1])),
            wrong.clone(),
        ),
        (
            "backward range",
            command(json!([URI, span((1, 2), (0, 4))])),
            json!({ "error": { "code": -32602, "message": "the range ends before it starts" } }),
        ),
    ] {
        let got = request(&mut server, "workspace/executeCommand", params);
        golden.check(case, &got, &expected);
    }
    golden.finish();
}
