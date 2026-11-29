//! Definition, references, prepareRename and rename (CAS-DOC-61 §9):
//! golden answers written by hand from the text, every refusal included.

mod common;

use common::{Golden, init, open, request, span};
use serde_json::{Value, json};

const URI: &str = "file:///t.cas";

/// A function, its parameter, a global used before its assignment, a call.
const TEXT: &str = "f(x) := x + y\ny := 2\nf(y)";
const RULES: &str = "f(0) := 1\nf(n) := n * f(n - 1)";
const GLOBALS: &str = "x := 1\nx := 2\n[a, b] := [x, 3]";
const BLOCK: &str = "r := begin x := 1; local y; for k in v do y := k end end";
const LAMBDA: &str = "g := x -> x";
const CURRIED: &str = "f(a)(b) := a + b";
/// Columns differ between the encodings: θ is 2 bytes and 1 unit, é 2 and
/// 1, 😀 4 and 2.
const WIDE: &str = "θ := \"é😀\"; φ := θ + θ";

/// The answer to `method` at `(line, character)` of `text`, with `extra`
/// parameters, in UTF-8 when `utf8`, else UTF-16.
fn ask(method: &str, text: &str, utf8: bool, at: (u32, u32), extra: &Value) -> Value {
    let mut server = init(utf8.then_some(&["utf-8"][..]));
    open(&mut server, URI, text);
    let mut params = json!({
        "textDocument": { "uri": URI },
        "position": { "line": at.0, "character": at.1 }
    });
    for (k, v) in extra.as_object().into_iter().flatten() {
        params[k] = v.clone();
    }
    request(&mut server, &format!("textDocument/{method}"), params)
}

/// One-line ranges: `(line, start, end)`.
fn on(line: u32, start: u32, end: u32) -> Value {
    span((line, start), (line, end))
}

/// A result of locations in this document.
fn locations(ranges: Vec<Value>) -> Value {
    let list: Vec<Value> = ranges
        .into_iter()
        .map(|r| json!({ "uri": URI, "range": r }))
        .collect();
    json!({ "result": list })
}

/// A rename's result: `new_text` over each range.
fn edits(ranges: Vec<Value>, new_text: &str) -> Value {
    let list: Vec<Value> = ranges
        .into_iter()
        .map(|r| json!({ "range": r, "newText": new_text }))
        .collect();
    json!({ "result": { "changes": { URI: list } } })
}

/// A rename's refusal.
fn refused(message: &str) -> Value {
    json!({ "error": { "code": -32803, "message": message } })
}

/// A null result.
fn null() -> Value {
    json!({ "result": null })
}

#[test]
#[allow(clippy::too_many_lines)] // One test collecting every mismatch (C0040).
fn definitions() {
    let mut golden = Golden::default();
    let none = json!({});
    let cases = [
        (
            "a parameter's use",
            TEXT,
            false,
            (0, 8),
            locations(vec![on(0, 2, 3)]),
        ),
        (
            "a global used before its assignment",
            TEXT,
            false,
            (0, 12),
            locations(vec![on(1, 0, 1)]),
        ),
        (
            "a call of the rule",
            TEXT,
            false,
            (2, 0),
            locations(vec![on(0, 0, 1)]),
        ),
        ("inside an operator", TEXT, false, (0, 6), null()),
        ("a reserved name", "sin(1)", false, (0, 1), null()),
        (
            "a variable with no definition",
            "diff(z, z)",
            false,
            (0, 5),
            null(),
        ),
        ("a keyword", "if 1 then 2 end", false, (0, 0), null()),
        (
            "a function of two rules",
            RULES,
            false,
            (1, 12),
            locations(vec![on(0, 0, 1), on(1, 0, 1)]),
        ),
        (
            "a parameter of the second rule",
            RULES,
            false,
            (1, 8),
            locations(vec![on(1, 2, 3)]),
        ),
        (
            "both assignments of a global",
            GLOBALS,
            false,
            (2, 11),
            locations(vec![on(0, 0, 1), on(1, 0, 1)]),
        ),
        (
            "one name of a list assignment",
            GLOBALS,
            false,
            (2, 4),
            locations(vec![on(2, 4, 5)]),
        ),
        (
            "a block local's local item and assignment",
            BLOCK,
            false,
            (0, 42),
            locations(vec![on(0, 25, 26), on(0, 42, 43)]),
        ),
        (
            "a loop variable's use",
            BLOCK,
            false,
            (0, 47),
            locations(vec![on(0, 32, 33)]),
        ),
        (
            "a lambda parameter's use",
            LAMBDA,
            false,
            (0, 10),
            locations(vec![on(0, 5, 6)]),
        ),
        (
            "a curried rule's second parameter",
            CURRIED,
            false,
            (0, 15),
            locations(vec![on(0, 5, 6)]),
        ),
        (
            "half-typed: a rule with no body",
            "f(x) := ",
            false,
            (0, 2),
            locations(vec![on(0, 2, 3)]),
        ),
        ("half-typed: a call", "f(x, ", false, (0, 0), null()),
        (
            "non-ASCII in UTF-8",
            WIDE,
            true,
            (0, 27),
            locations(vec![on(0, 0, 2)]),
        ),
        (
            "non-ASCII in UTF-16",
            WIDE,
            false,
            (0, 21),
            locations(vec![on(0, 0, 1)]),
        ),
    ];
    for (case, text, utf8, at, expected) in cases {
        golden.check(
            &format!("{case}: {text:?} at {at:?}"),
            &ask("definition", text, utf8, at, &none),
            &expected,
        );
    }
    golden.finish();
}

#[test]
#[allow(clippy::too_many_lines)] // One test collecting every mismatch (C0040).
fn references() {
    let mut golden = Golden::default();
    let cases = [
        (
            "a global, declaration included",
            TEXT,
            false,
            (0, 12),
            true,
            locations(vec![on(0, 12, 13), on(1, 0, 1), on(2, 2, 3)]),
        ),
        (
            "a global, declaration left out",
            TEXT,
            false,
            (0, 12),
            false,
            locations(vec![on(0, 12, 13), on(2, 2, 3)]),
        ),
        (
            "a reserved name",
            "sin(1) + sin(2)",
            false,
            (0, 9),
            true,
            locations(vec![on(0, 0, 3), on(0, 9, 12)]),
        ),
        ("no name", TEXT, false, (0, 6), true, null()),
        ("a keyword", "if 1 then 2 end", false, (0, 0), true, null()),
        (
            "the parameter of one rule",
            RULES,
            false,
            (1, 8),
            true,
            locations(vec![on(1, 2, 3), on(1, 8, 9), on(1, 14, 15)]),
        ),
        (
            "a list assignment's name alone",
            GLOBALS,
            false,
            (2, 1),
            false,
            locations(vec![]),
        ),
        (
            "a block local",
            BLOCK,
            false,
            (0, 25),
            true,
            locations(vec![on(0, 25, 26), on(0, 42, 43)]),
        ),
        (
            "half-typed: a call's name",
            "f(x, ",
            false,
            (0, 0),
            true,
            locations(vec![on(0, 0, 1)]),
        ),
        (
            "non-ASCII in UTF-8",
            WIDE,
            true,
            (0, 22),
            true,
            locations(vec![on(0, 0, 2), on(0, 22, 24), on(0, 27, 29)]),
        ),
        (
            "non-ASCII in UTF-16",
            WIDE,
            false,
            (0, 17),
            false,
            locations(vec![on(0, 17, 18), on(0, 21, 22)]),
        ),
    ];
    for (case, text, utf8, at, include, expected) in cases {
        let extra = json!({ "context": { "includeDeclaration": include } });
        golden.check(
            &format!("{case}: {text:?} at {at:?}"),
            &ask("references", text, utf8, at, &extra),
            &expected,
        );
    }
    golden.finish();
}

#[test]
fn prepare_rename() {
    let mut golden = Golden::default();
    let none = json!({});
    let answer = |range: Value, placeholder: &str| json!({ "result": { "range": range, "placeholder": placeholder } });
    let cases = [
        (
            "a parameter's use",
            TEXT,
            false,
            (0, 8),
            answer(on(0, 8, 9), "x"),
        ),
        (
            "a call of the rule",
            TEXT,
            false,
            (2, 0),
            answer(on(2, 0, 1), "f"),
        ),
        (
            "a block local",
            BLOCK,
            false,
            (0, 42),
            answer(on(0, 42, 43), "y"),
        ),
        ("a reserved name", "sin(1)", false, (0, 0), null()),
        ("a reserved alias", "π + 1", false, (0, 0), null()),
        ("a type", "f(x :: real) := x", false, (0, 7), null()),
        ("a keyword", "if 1 then 2 end", false, (0, 0), null()),
        ("no name", TEXT, false, (0, 6), null()),
        (
            "half-typed",
            "f(x) := ",
            false,
            (0, 2),
            answer(on(0, 2, 3), "x"),
        ),
        (
            "non-ASCII in UTF-8",
            WIDE,
            true,
            (0, 27),
            answer(on(0, 27, 29), "θ"),
        ),
        (
            "non-ASCII in UTF-16",
            WIDE,
            false,
            (0, 21),
            answer(on(0, 21, 22), "θ"),
        ),
    ];
    for (case, text, utf8, at, expected) in cases {
        golden.check(
            &format!("{case}: {text:?} at {at:?}"),
            &ask("prepareRename", text, utf8, at, &none),
            &expected,
        );
    }
    golden.finish();
}

#[test]
#[allow(clippy::too_many_lines)] // One test collecting every mismatch (C0040).
fn rename() {
    let mut golden = Golden::default();
    let capture = |n: &str| {
        refused(&format!(
            "renaming to `{n}` would change what another name refers to"
        ))
    };
    let cases = [
        (
            "a global",
            TEXT,
            false,
            (2, 2),
            "z",
            edits(vec![on(0, 12, 13), on(1, 0, 1), on(2, 2, 3)], "z"),
        ),
        (
            "a parameter",
            TEXT,
            false,
            (0, 8),
            "w",
            edits(vec![on(0, 2, 3), on(0, 8, 9)], "w"),
        ),
        (
            "a function of two rules",
            RULES,
            false,
            (1, 12),
            "g",
            edits(vec![on(0, 0, 1), on(1, 0, 1), on(1, 12, 13)], "g"),
        ),
        (
            "a block local",
            BLOCK,
            false,
            (0, 42),
            "z",
            edits(vec![on(0, 25, 26), on(0, 42, 43)], "z"),
        ),
        (
            "a lambda parameter",
            LAMBDA,
            false,
            (0, 10),
            "t",
            edits(vec![on(0, 5, 6), on(0, 10, 11)], "t"),
        ),
        (
            "a curried rule's second parameter",
            CURRIED,
            false,
            (0, 15),
            "c",
            edits(vec![on(0, 5, 6), on(0, 15, 16)], "c"),
        ),
        (
            "half-typed: a call",
            "f(x, ",
            false,
            (0, 0),
            "g",
            edits(vec![on(0, 0, 1)], "g"),
        ),
        (
            "half-typed: a rule with no body",
            "f(x) := ",
            false,
            (0, 0),
            "g",
            edits(vec![on(0, 0, 1)], "g"),
        ),
        (
            "non-ASCII in UTF-8",
            WIDE,
            true,
            (0, 27),
            "t",
            edits(vec![on(0, 0, 2), on(0, 22, 24), on(0, 27, 29)], "t"),
        ),
        (
            "non-ASCII in UTF-16",
            WIDE,
            false,
            (0, 21),
            "t",
            edits(vec![on(0, 0, 1), on(0, 17, 18), on(0, 21, 22)], "t"),
        ),
        (
            "the same name: no edits",
            TEXT,
            false,
            (0, 12),
            "y",
            edits(vec![], "y"),
        ),
        (
            "a reserved name",
            "sin(1) + sin(2)",
            false,
            (0, 9),
            "s",
            refused("`sin` is a name of the language and cannot be renamed"),
        ),
        (
            "a reserved alias, as written",
            "π + 1",
            false,
            (0, 0),
            "p",
            refused("`π` is a name of the language and cannot be renamed"),
        ),
        (
            "no name",
            TEXT,
            false,
            (0, 6),
            "z",
            refused("no name to rename here"),
        ),
        (
            "a keyword's spot",
            "if 1 then 2 end",
            false,
            (0, 0),
            "z",
            refused("no name to rename here"),
        ),
        (
            "not a name: two names",
            TEXT,
            false,
            (0, 12),
            "a b",
            refused("`a b` is not a name"),
        ),
        (
            "not a name: a number",
            TEXT,
            false,
            (0, 12),
            "2",
            refused("`2` is not a name"),
        ),
        (
            "a keyword",
            TEXT,
            false,
            (0, 12),
            "end",
            refused("`end` is a keyword"),
        ),
        (
            "a reserved new name",
            TEXT,
            false,
            (0, 12),
            "sin",
            refused("`sin` is a name of the language (L7)"),
        ),
        (
            "capture inward: the global becomes the parameter",
            TEXT,
            false,
            (0, 12),
            "x",
            capture("x"),
        ),
        (
            "capture outward: the parameter takes the global",
            TEXT,
            false,
            (0, 8),
            "y",
            capture("y"),
        ),
    ];
    for (case, text, utf8, at, new_name, expected) in cases {
        golden.check(
            &format!("{case}: {text:?} at {at:?} to {new_name:?}"),
            &ask("rename", text, utf8, at, &json!({ "newName": new_name })),
            &expected,
        );
    }
    golden.finish();
}
