//! Document symbols (CAS-DOC-61 §9): golden answers written by hand from
//! the text, node ranges as cas-lang's symbol tests give them (C0129).

mod common;

use common::{Golden, init, open, request, span};
use serde_json::{Value, json};

const URI: &str = "file:///t.cas";

/// The documentSymbol answer of `text`, in UTF-8 when `utf8`, else UTF-16.
fn outline(text: &str, utf8: bool) -> Value {
    let mut server = init(utf8.then_some(&["utf-8"][..]));
    open(&mut server, URI, text);
    request(
        &mut server,
        "textDocument/documentSymbol",
        json!({ "textDocument": { "uri": URI } }),
    )
}

/// A Variable (13) entry over `range` named at `selection`, one-line
/// ranges as `(line, start, end)`.
fn variable(name: &str, range: (u32, u32, u32), selection: (u32, u32, u32)) -> Value {
    json!({
        "name": name, "kind": 13, "range": on(range), "selectionRange": on(selection)
    })
}

/// A Function (12) entry with the rule head `detail`.
fn function(name: &str, detail: &str, range: (u32, u32, u32), selection: (u32, u32, u32)) -> Value {
    json!({
        "name": name, "detail": detail, "kind": 12,
        "range": on(range), "selectionRange": on(selection)
    })
}

/// One-line ranges: `(line, start, end)`.
fn on((line, start, end): (u32, u32, u32)) -> Value {
    span((line, start), (line, end))
}

/// Globals, rules, locals, a curried rule, half-typed text, builtins and
/// non-ASCII text in both encodings.
#[test]
#[allow(clippy::too_many_lines)] // One test collecting every mismatch (C0040).
fn document_symbols() {
    let mut golden = Golden::default();
    let cases: Vec<(&str, &str, bool, Value)> = vec![
        (
            "each assignment its own entry, two for a list assignment",
            "x := 1\nx := 2\n[a, b] := [x, 3]",
            false,
            json!([
                variable("x", (0, 0, 6), (0, 0, 1)),
                variable("x", (1, 0, 6), (1, 0, 1)),
                variable("a", (2, 0, 16), (2, 1, 2)),
                variable("b", (2, 0, 16), (2, 4, 5)),
            ]),
        ),
        (
            "a function with two rules; parameters not listed",
            "f(0) := 1\nf(n) := n * f(n - 1)",
            false,
            json!([
                function("f", "f(0)", (0, 0, 9), (0, 0, 1)),
                function("f", "f(n)", (1, 0, 20), (1, 0, 1)),
            ]),
        ),
        (
            "a function's plain assignment is a Variable entry",
            "y := f(2); f := 1; f(x) := x",
            false,
            json!([
                variable("y", (0, 0, 9), (0, 0, 1)),
                variable("f", (0, 11, 17), (0, 11, 12)),
                function("f", "f(x)", (0, 19, 28), (0, 19, 20)),
            ]),
        ),
        (
            "block locals, a local item and a loop variable under the global",
            "r := begin x := 1; local y; for k in v do y := k end end",
            false,
            json!([{
                "name": "r", "kind": 13, "range": on((0, 0, 56)), "selectionRange": on((0, 0, 1)),
                "children": [
                    variable("x", (0, 11, 17), (0, 11, 12)),
                    variable("y", (0, 25, 26), (0, 25, 26)),
                    variable("k", (0, 28, 52), (0, 32, 33)),
                    variable("y", (0, 42, 48), (0, 42, 43)),
                ]
            }]),
        ),
        (
            "a lambda's local under the global; its parameter not listed",
            "g := x -> begin y := 1; y end",
            false,
            json!([{
                "name": "g", "kind": 13, "range": on((0, 0, 29)), "selectionRange": on((0, 0, 1)),
                "children": [variable("y", (0, 16, 22), (0, 16, 17))]
            }]),
        ),
        (
            "a local of a top-level block is top level",
            "begin t := 1 end\nz := t",
            false,
            json!([
                variable("t", (0, 6, 12), (0, 6, 7)),
                variable("z", (1, 0, 6), (1, 0, 1)),
            ]),
        ),
        (
            "a curried rule's detail is its whole head (CAS-670)",
            "f(a)(b) := a + b",
            false,
            json!([function("f", "f(a)(b)", (0, 0, 16), (0, 0, 1))]),
        ),
        (
            "a Fill target",
            "Fill(v, A)",
            false,
            json!([variable("A", (0, 0, 10), (0, 8, 9))]),
        ),
        (
            "half-typed: a rule with no body holds the trailing space",
            "f(x) := ",
            false,
            json!([function("f", "f(x)", (0, 0, 8), (0, 0, 1))]),
        ),
        (
            "half-typed: an assignment with no value",
            "x := ",
            false,
            json!([variable("x", (0, 0, 5), (0, 0, 1))]),
        ),
        (
            "half-typed: a call binds nothing",
            "f(x, ",
            false,
            json!([]),
        ),
        (
            "an up-rule and a builtin's assignment bind no user symbol",
            "sin(x :: real) := x; cos := 3",
            false,
            json!([]),
        ),
        ("an empty document", "", false, json!([])),
        (
            "non-ASCII text in UTF-8",
            "s := \"é😀\"; θ := s",
            true,
            json!([
                variable("s", (0, 0, 13), (0, 0, 1)),
                variable("θ", (0, 15, 22), (0, 15, 17)),
            ]),
        ),
        (
            "non-ASCII text in UTF-16",
            "s := \"é😀\"; θ := s",
            false,
            json!([
                variable("s", (0, 0, 10), (0, 0, 1)),
                variable("θ", (0, 12, 18), (0, 12, 13)),
            ]),
        ),
    ];
    for (case, text, utf8, expected) in cases {
        golden.check(
            &format!("{case}: {text:?}"),
            &outline(text, utf8),
            &json!({ "result": expected }),
        );
    }
    golden.finish();
}
