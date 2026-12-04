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
        "latex": latex, "mathml": format!("{MATHML}{mathml}</math>"),
        "graphics": null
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

/// A statement left open at the end, `z := 1 +`, is one skipped statement
/// carrying its error, not a second stray one (CAS-718).
#[test]
fn an_open_last_statement() {
    let mut server = init_inline(None);
    open(&mut server, URI, "x := 2\nz := 1 +\n");
    let got = run(&mut server, "cas/run", params(None));
    let statements = got["result"]["statements"].as_array().unwrap();
    assert_eq!(statements.len(), 2, "{got}");
    let last = &statements[1];
    // The statement's node holds its line break.
    assert_eq!(last["range"], span((1, 0), (2, 0)), "{got}");
    assert_eq!(last["status"], "skipped", "{got}");
    assert_eq!(last["result"], Value::Null, "{got}");
    let messages = last["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "{got}");
    assert_eq!(messages[0]["severity"], 1, "{got}");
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

/// A one-statement document's first statement result.
fn first_result(answer: &Value) -> Value {
    answer["result"]["statements"][0]["result"].clone()
}

/// `cas/plot` params of `URI`.
fn plot_params(version: i32, ids: Value, x: Value, y: Value) -> Value {
    let mut params = json!({ "textDocument": { "uri": URI }, "version": version });
    params["ids"] = ids;
    params["window"] = json!({});
    params["window"]["x"] = x;
    params["window"]["y"] = y;
    params
}

/// The style of a curve with giac's first attribute word, 56 (CAS-DOC-63 §6).
fn first_curve_style() -> Value {
    json!({
        "color": "#000000", "lineWidth": 1, "line": "solid", "cap": null, "point": "cross",
        "pointWidth": 1, "fill": false, "opacity": 1.0, "quadrant": 1, "hidden": false
    })
}

/// A curve (CAS-DOC-63 §6): no LaTeX or `MathML`, its command as input, one
/// graphic with id 0, a curve of five samples over `x = -1 .. 1`.
#[test]
fn a_curve() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "plotfunc(x^2, x = -1 .. 1, xstep = 0.5)");
    let got = first_result(&run(&mut server, "cas/run", params(None)));
    golden.check("latex", &got["latex"], &Value::Null);
    golden.check("mathml", &got["mathml"], &Value::Null);
    let input = got["input"].as_str().unwrap_or_default();
    golden.check(
        "input is the command",
        &json!(input.contains("plotfunc") && input.contains("x^2")),
        &json!(true),
    );
    let graphics = &got["graphics"];
    golden.check(
        "one graphic",
        &json!(graphics.as_array().map(Vec::len)),
        &json!(1),
    );
    let g = &graphics[0];
    golden.check("id", &g["id"], &json!(0));
    golden.check("truncated", &g["truncated"], &json!(false));
    golden.check("view.x", &g["view"]["x"], &json!([-1.0, 1.0]));
    golden.check("view.axes", &g["view"]["axes"], &json!(true));
    golden.check("view.ortho", &g["view"]["ortho"], &json!(false));
    golden.check("view.title", &g["view"]["title"], &Value::Null);
    golden.check(
        "one item",
        &json!(g["items"].as_array().map(Vec::len)),
        &json!(1),
    );
    let item = &g["items"][0];
    golden.check("kind", &item["kind"], &json!("curve"));
    golden.check("legend", &item["legend"], &Value::Null);
    golden.check("style", &item["style"], &first_curve_style());
    golden.check(
        "runs",
        &item["runs"],
        &json!([[-1.0, 1.0, -0.5, 0.25, 0.0, 0.0, 0.5, 0.25, 1.0, 1.0]]),
    );
    golden.finish();
}

/// A filled region: `plotarea` with a count gives filled polygons.
#[test]
fn a_filled_region() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "plotarea(x^2, x = 0 .. 1, 2, trapezoid)");
    let got = first_result(&run(&mut server, "cas/run", params(None)));
    let item = &got["graphics"][0]["items"][0];
    golden.check("kind", &item["kind"], &json!("polygon"));
    golden.check("fill", &item["style"]["fill"], &json!(true));
    golden.check("opacity", &item["style"]["opacity"], &json!(1.0));
    golden.check(
        "points are pairs",
        &json!(
            item["points"]
                .as_array()
                .is_some_and(|p| p.len() >= 6 && p.len() % 2 == 0)
        ),
        &json!(true),
    );
    golden.finish();
}

/// A list of graphics is one statement's `graphics`; ids count across
/// the run, and a statement of another value has `graphics` null.
#[test]
fn a_list_of_graphics() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    let text = "[plotfunc(x, x = 0 .. 1, xstep = 1), plotfunc(x^2, x = 0 .. 1, xstep = 1)]\n\
                plotfunc(x^3, x = 0 .. 1, xstep = 1)\n1/2";
    open(&mut server, URI, text);
    let got = run(&mut server, "cas/run", params(None));
    let statements = &got["result"]["statements"];
    let ids = |n: usize| {
        json!(
            statements[n]["result"]["graphics"]
                .as_array()
                .map(|g| g.iter().map(|g| g["id"].clone()).collect::<Vec<_>>())
        )
    };
    golden.check("list", &ids(0), &json!([0, 1]));
    golden.check("next statement", &ids(1), &json!([2]));
    golden.check(
        "a number",
        &statements[2]["result"]["graphics"],
        &Value::Null,
    );
    golden.check(
        "kinds",
        &statements[0]["result"]["graphics"][1]["items"][0]["kind"],
        &json!("curve"),
    );
    golden.finish();
}

/// `cas/plot` re-samples a kept graphic over a new window: the same
/// sample count, the new view; `y` given is the view's height.
#[test]
fn plots() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "plotfunc(x^2, x = -1 .. 1, xstep = 0.5)");
    run(&mut server, "cas/run", params(None));
    let got = run(
        &mut server,
        "cas/plot",
        plot_params(1, json!([0]), json!([-2, 2]), Value::Null),
    );
    let result = &got["result"];
    golden.check("version", &result["version"], &json!(1));
    let g = &result["graphics"][0];
    golden.check("id", &g["id"], &json!(0));
    golden.check("view.x", &g["view"]["x"], &json!([-2.0, 2.0]));
    golden.check("kind", &g["items"][0]["kind"], &json!("curve"));
    golden.check("style", &g["items"][0]["style"], &first_curve_style());
    golden.check(
        "samples",
        &json!(g["items"][0]["runs"][0].as_array().map(Vec::len)),
        &json!(10),
    );
    let got = run(
        &mut server,
        "cas/plot",
        plot_params(1, json!([0, 0]), json!([0, 1]), json!([-3, 3])),
    );
    let graphics = &got["result"]["graphics"];
    golden.check("two", &json!(graphics.as_array().map(Vec::len)), &json!(2));
    golden.check("view.y", &graphics[1]["view"]["y"], &json!([-3.0, 3.0]));
    golden.finish();
}

/// A plot of a version or an id no run keeps, after a reset, or before
/// any run is stale (-32801).
#[test]
fn stale_plots() {
    let mut golden = Golden::default();
    let stale = json!({ "error": {
        "code": -32801, "message": "the graphic is stale: run the document again"
    } });
    let mut server = init_inline(None);
    open(&mut server, URI, "plotfunc(x^2, x = -1 .. 1, xstep = 0.5)");
    let window = || (json!([-2, 2]), Value::Null);
    let (x, y) = window();
    let got = request(&mut server, "cas/plot", plot_params(1, json!([0]), x, y));
    golden.check("no run", &got, &stale);
    run(&mut server, "cas/run", params(None));
    for (case, version, ids) in [("version", 2, json!([0])), ("id", 1, json!([0, 1]))] {
        let (x, y) = window();
        let got = run(&mut server, "cas/plot", plot_params(version, ids, x, y));
        golden.check(case, &got, &stale);
    }
    run(&mut server, "cas/reset", params(None));
    let (x, y) = window();
    let got = run(&mut server, "cas/plot", plot_params(1, json!([0]), x, y));
    golden.check("after a reset", &got, &stale);
    golden.finish();
}

/// Refused `cas/plot` params (-32602), answered at once.
#[test]
fn invalid_plot_params() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "plotfunc(x^2, x = -1 .. 1, xstep = 0.5)");
    run(&mut server, "cas/run", params(None));
    let invalid = |message: &str| json!({ "error": { "code": -32602, "message": message } });
    let ids = "`ids` holds 1 to 64 ids";
    for (case, params, expected) in [
        (
            "no ids",
            plot_params(1, json!([]), json!([0, 1]), Value::Null),
            invalid(ids),
        ),
        (
            "65 ids",
            plot_params(1, json!(vec![0; 65]), json!([0, 1]), Value::Null),
            invalid(ids),
        ),
        (
            "empty x",
            plot_params(1, json!([0]), json!([1, 1]), Value::Null),
            invalid("`window.x` is not a range"),
        ),
        (
            "reversed y",
            plot_params(1, json!([0]), json!([0, 1]), json!([2, 1])),
            invalid("`window.y` is not a range"),
        ),
        (
            "no version",
            json!({ "textDocument": { "uri": URI }, "ids": [0], "window": { "x": [0, 1] } }),
            invalid("`version` is not a version"),
        ),
        (
            "ids not integers",
            plot_params(1, json!(["a"]), json!([0, 1]), Value::Null),
            invalid("`ids` is not a list of integers"),
        ),
    ] {
        let got = request(&mut server, "cas/plot", params);
        golden.check(case, &got, &expected);
    }
    golden.finish();
}

/// The view's 2.7 fields of a graphic with none set.
fn no_z_fields(golden: &mut Golden, view: &Value) {
    for key in [
        "ztick",
        "zAxisUnit",
        "zAxisColor",
        "zAxisName",
        "quaternion",
        "texture",
        "axesMode",
    ] {
        golden.check(key, &view[key], &Value::Null);
    }
}

/// A surface (CAS-DOC-63 §13.1): `ranges`, `rows` by `cols` samples of
/// three numbers (or three nulls), `holes` pairs; the view's `z`.
#[test]
fn a_surface() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "plot3d(x*y, x = -1 .. 1, y = -1 .. 1)");
    let got = first_result(&run(&mut server, "cas/run", params(None)));
    let g = &got["graphics"][0];
    golden.check("truncated", &g["truncated"], &json!(false));
    golden.check(
        "view.z is a range",
        &json!(g["view"]["z"].as_array().map(Vec::len)),
        &json!(2),
    );
    golden.check("view.x", &g["view"]["x"], &json!([-1.0, 1.0]));
    let item = &g["items"][0];
    golden.check("kind", &item["kind"], &json!("surface"));
    golden.check("ranges", &item["ranges"], &json!([-1.0, 1.0, -1.0, 1.0]));
    let (rows, cols) = (item["rows"].as_u64(), item["cols"].as_u64());
    golden.check(
        "a grid",
        &json!(rows.zip(cols).is_some_and(|(n, m)| n > 1 && m > 1)),
        &json!(true),
    );
    let n = rows.zip(cols).map(|(n, m)| 3 * n * m);
    golden.check(
        "points",
        &json!(item["points"].as_array().map(|p| p.len() as u64)),
        &json!(n),
    );
    golden.check(
        "holes are pairs",
        &json!(item["holes"].as_array().map(|h| h.len() % 2)),
        &json!(0),
    );
    golden.finish();
}

/// A space curve (CAS-DOC-63 §13.2): runs of `x, y, z` triples.
#[test]
fn a_space_curve() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(
        &mut server,
        URI,
        "plotparam([cos(t), sin(t), t], t = 0 .. 1, tstep = 0.5)",
    );
    let got = first_result(&run(&mut server, "cas/run", params(None)));
    let g = &got["graphics"][0];
    let item = &g["items"][0];
    golden.check("kind", &item["kind"], &json!("curve3d"));
    golden.check(
        "triples",
        &json!(
            item["runs"][0]
                .as_array()
                .is_some_and(|r| r.len() >= 6 && r.len() % 3 == 0)
        ),
        &json!(true),
    );
    golden.check(
        "first sample",
        &json!(item["runs"][0].as_array().map(|r| r[..3].to_vec())),
        &json!([1.0, 0.0, 0.0]),
    );
    golden.finish();
}

/// A pie (CAS-DOC-63 §15.3): sectors as `arc` items (centre, radius,
/// angles); its view `axes = 0`, so `axes` false and `axesMode` null.
#[test]
fn a_pie() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "pie([1, 1])");
    let got = first_result(&run(&mut server, "cas/run", params(None)));
    let g = &got["graphics"][0];
    golden.check("axes", &g["view"]["axes"], &json!(false));
    golden.check("ortho", &g["view"]["ortho"], &json!(true));
    golden.check("view.z", &g["view"]["z"], &Value::Null);
    no_z_fields(&mut golden, &g["view"]);
    // The first sector; the labels are text items.
    let item = g["items"]
        .as_array()
        .and_then(|items| items.iter().find(|i| i["kind"] == "arc"))
        .unwrap_or(&Value::Null);
    golden.check("kind", &item["kind"], &json!("arc"));
    golden.check("center", &item["center"], &json!([0.0, 0.0]));
    golden.check("radius", &item["radius"], &json!(1.0));
    golden.check(
        "angles",
        &item["angles"],
        &json!([0.0, std::f64::consts::PI]),
    );
    golden.check("fill", &item["style"]["fill"], &json!(true));
    golden.finish();
}

/// `cas/plot` of a surface over a new `x`, `y` with `window.z`: the view's
/// `z` is it, the grid kept.
#[test]
fn plots_a_surface() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "plot3d(x*y, x = -1 .. 1, y = -1 .. 1)");
    let got = first_result(&run(&mut server, "cas/run", params(None)));
    let before = &got["graphics"][0]["items"][0];
    let grid = |item: &Value| json!([item["rows"], item["cols"]]);
    let expected = grid(before);
    let mut window = plot_params(1, json!([0]), json!([0, 2]), json!([0, 3]));
    window["window"]["z"] = json!([-5, 5]);
    let got = run(&mut server, "cas/plot", window);
    let g = &got["result"]["graphics"][0];
    golden.check("view.x", &g["view"]["x"], &json!([0.0, 2.0]));
    golden.check("view.y", &g["view"]["y"], &json!([0.0, 3.0]));
    golden.check("view.z", &g["view"]["z"], &json!([-5.0, 5.0]));
    golden.check("kind", &g["items"][0]["kind"], &json!("surface"));
    golden.check(
        "ranges",
        &g["items"][0]["ranges"],
        &json!([0.0, 2.0, 0.0, 3.0]),
    );
    golden.check("grid kept", &grid(&g["items"][0]), &expected);
    golden.finish();
}

/// `window.z` for a 2D graphic is ignored: its view's `z` stays null.
#[test]
fn a_z_window_on_a_2d_graphic() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "plotfunc(x^2, x = -1 .. 1, xstep = 0.5)");
    run(&mut server, "cas/run", params(None));
    let mut window = plot_params(1, json!([0]), json!([-2, 2]), Value::Null);
    window["window"]["z"] = json!([-5, 5]);
    let got = run(&mut server, "cas/plot", window);
    let g = &got["result"]["graphics"][0];
    golden.check("view.x", &g["view"]["x"], &json!([-2.0, 2.0]));
    golden.check("view.z", &g["view"]["z"], &Value::Null);
    no_z_fields(&mut golden, &g["view"]);
    golden.check("kind", &g["items"][0]["kind"], &json!("curve"));
    let mut window = plot_params(1, json!([0]), json!([-2, 2]), Value::Null);
    window["window"]["z"] = json!([1, 1]);
    let got = request(&mut server, "cas/plot", window);
    golden.check(
        "empty z",
        &got,
        &json!({ "error": { "code": -32602, "message": "`window.z` is not a range" } }),
    );
    golden.finish();
}

/// A ball its radius cuts (CAS-717): input form the decimal it shows, its
/// markup `c ± r`, the texts of cas-lang's prototypes
/// (`proto/{latex,mathml}/proto/markup.py`) on `pm(0.1, 0.01)`.
#[test]
fn a_ball_shows_its_radius() {
    let mut golden = Golden::default();
    let mut server = init_inline(None);
    open(&mut server, URI, "ball(0.1, 0.01)");
    let got = first_result(&run(&mut server, "cas/run", params(None)));
    golden.check(
        "ball",
        &got,
        &shown(
            "0.1",
            "0.1\\pm 0.01",
            "<mrow><mn>0.1</mn><mo>±</mo><mn>0.01</mn></mrow>",
        ),
    );
    golden.finish();
}
