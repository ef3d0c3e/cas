//! Semantic tokens (CAS-DOC-61 §5): golden tokens, decoded from the relative
//! encoding into `(line, start, length, type, modifiers)` and written by hand
//! from the text. Types: keyword 0, number 1, string 2, comment 3,
//! operator 4, function 5, variable 6, parameter 7, type 8. Modifier bits:
//! declaration 1, readonly 2, defaultLibrary 4.

mod common;

use cas_lsp::Server;
use common::{Golden, decode, init, initialize_params, open, request};
use serde_json::{Value, json};

const URI: &str = "file:///t.cas";

/// The full answer for `text`, opened in a server offering `encodings`.
fn full(encodings: Option<&[&str]>, text: &str) -> Value {
    let mut server = init(encodings);
    open(&mut server, URI, text);
    request(
        &mut server,
        "textDocument/semanticTokens/full",
        json!({ "textDocument": { "uri": URI } }),
    )
}

/// The decoded tokens of an answer `{"result": {"data": […]}}`.
fn tokens(answer: &Value) -> Value {
    match answer.pointer("/result/data") {
        Some(data) => json!(decode(data)),
        None => json!({ "no data": answer }),
    }
}

/// A `semanticTokens/range` request's parameters.
fn range_params(start: (u32, u32), end: (u32, u32)) -> Value {
    json!({
        "textDocument": { "uri": URI },
        "range": {
            "start": { "line": start.0, "character": start.1 },
            "end": { "line": end.0, "character": end.1 }
        }
    })
}

/// Every class and modifier (no `Planned` name exists to test), with a
/// definition and a use of a parameter and of a global.
const CLASSES: &str = "f(x :: real) := sin(x) + pi * 2 // c\n\
                       r := begin local y; y := \"s\"; if true then call(r, i^2) end end";

fn classes_expected() -> Value {
    json!([
        [0, 0, 1, 5, 1],  // f, a function's definition
        [0, 2, 1, 7, 1],  // x, a parameter's definition
        [0, 4, 2, 4, 0],  // ::
        [0, 7, 4, 8, 4],  // real, a type
        [0, 13, 2, 4, 0], // :=
        [0, 16, 3, 5, 4], // sin, a builtin command
        [0, 20, 1, 7, 0], // x, a parameter's use
        [0, 23, 1, 4, 0], // +
        [0, 25, 2, 6, 6], // pi, a builtin value
        [0, 28, 1, 4, 0], // *
        [0, 30, 1, 1, 0], // 2
        [0, 32, 4, 3, 0], // // c
        [1, 0, 1, 6, 1],  // r, a global's definition
        [1, 2, 2, 4, 0],  // :=
        [1, 5, 5, 0, 0],  // begin
        [1, 11, 5, 0, 0], // local
        [1, 17, 1, 6, 1], // y, a local's declaration
        [1, 20, 1, 6, 1], // y, assigned
        [1, 22, 2, 4, 0], // :=
        [1, 25, 3, 2, 0], // "s"
        [1, 30, 2, 0, 0], // if
        [1, 33, 4, 6, 6], // true, a builtin value
        [1, 38, 4, 0, 0], // then
        [1, 43, 4, 0, 4], // call, a syntax form
        [1, 48, 1, 6, 0], // r, a global's use
        [1, 51, 1, 6, 6], // i, the imaginary unit
        [1, 52, 1, 4, 0], // ^
        [1, 53, 1, 1, 0], // 2
        [1, 56, 3, 0, 0], // end
        [1, 60, 3, 0, 0]  // end
    ])
}

/// A nested block comment over two lines, a name, and a string over three
/// lines whose middle one is empty.
const MULTI_LINE: &str = "/* a /* b */\nc */ x\n\"p\n\nq\"";

fn multi_line_expected() -> Value {
    json!([
        [0, 0, 12, 3, 0], // /* a /* b */
        [1, 0, 4, 3, 0],  // c */
        [1, 5, 1, 6, 0],  // x
        [2, 0, 2, 2, 0],  // "p
        [4, 0, 2, 2, 0]   // q"
    ])
}

#[test]
fn legend_in_initialize() {
    let mut golden = Golden::default();
    let mut server = Server::new();
    let answer = request(&mut server, "initialize", initialize_params(None));
    golden.check(
        "semanticTokensProvider",
        answer
            .pointer("/result/capabilities/semanticTokensProvider")
            .unwrap_or(&Value::Null),
        &json!({
            "legend": {
                "tokenTypes": [
                    "keyword", "number", "string", "comment", "operator",
                    "function", "variable", "parameter", "type"
                ],
                "tokenModifiers": ["declaration", "readonly", "defaultLibrary"]
            },
            "full": true,
            "range": true
        }),
    );
    golden.finish();
}

#[test]
fn classes_and_modifiers() {
    let mut golden = Golden::default();
    for offer in [None, Some(&["utf-8"][..])] {
        golden.check(
            &format!("classes, {offer:?}"),
            &tokens(&full(offer, CLASSES)),
            &classes_expected(),
        );
    }
    golden.finish();
}

#[test]
fn multi_line_tokens() {
    let mut golden = Golden::default();
    let answer = full(None, MULTI_LINE);
    golden.check("LF", &tokens(&answer), &multi_line_expected());
    // The relative encoding itself.
    golden.check(
        "LF data",
        answer.pointer("/result/data").unwrap_or(&Value::Null),
        &json!([
            0, 0, 12, 3, 0, 1, 0, 4, 3, 0, 0, 5, 1, 6, 0, 1, 0, 2, 2, 0, 2, 0, 2, 2, 0
        ]),
    );
    golden.check(
        "CRLF",
        &tokens(&full(None, &MULTI_LINE.replace('\n', "\r\n"))),
        &multi_line_expected(),
    );
    golden.finish();
}

#[test]
fn non_ascii_text() {
    let mut golden = Golden::default();
    let text = "θ := \"é😀\" + x²\ny := \"é\n😀\"";
    golden.check(
        "utf-8",
        &tokens(&full(Some(&["utf-8", "utf-16"]), text)),
        &json!([
            [0, 0, 2, 6, 1],  // θ
            [0, 3, 2, 4, 0],  // :=
            [0, 6, 8, 2, 0],  // "é😀"
            [0, 15, 1, 4, 0], // +
            [0, 17, 1, 6, 0], // x
            [0, 18, 2, 1, 0], // ²
            [1, 0, 1, 6, 1],  // y
            [1, 2, 2, 4, 0],  // :=
            [1, 5, 3, 2, 0],  // "é
            [2, 0, 5, 2, 0]   // 😀"
        ]),
    );
    golden.check(
        "utf-16",
        &tokens(&full(None, text)),
        &json!([
            [0, 0, 1, 6, 1],
            [0, 2, 2, 4, 0],
            [0, 5, 5, 2, 0],
            [0, 11, 1, 4, 0],
            [0, 13, 1, 6, 0],
            [0, 14, 1, 1, 0],
            [1, 0, 1, 6, 1],
            [1, 2, 2, 4, 0],
            [1, 5, 2, 2, 0],
            [2, 0, 3, 2, 0]
        ]),
    );
    golden.finish();
}

#[test]
fn half_typed_input() {
    let mut golden = Golden::default();
    // `:= 1 z := 2` is an error node: its operators and numbers keep their
    // class, the name `z` gets no token.
    golden.check(
        "f(g(x, ",
        &tokens(&full(None, "f(g(x, \ny := 1\nz := 2")),
        &json!([
            [0, 0, 1, 6, 0], // f
            [0, 2, 1, 6, 0], // g
            [0, 4, 1, 6, 0], // x
            [1, 0, 1, 6, 0], // y
            [1, 2, 2, 4, 0], // :=
            [1, 5, 1, 1, 0], // 1
            [2, 2, 2, 4, 0], // :=
            [2, 5, 1, 1, 0]  // 2
        ]),
    );
    golden.check("empty text", &tokens(&full(None, "")), &json!([]));
    let mut server = init(None);
    golden.check(
        "full, not open",
        &request(
            &mut server,
            "textDocument/semanticTokens/full",
            json!({ "textDocument": { "uri": URI } }),
        ),
        &json!({ "result": null }),
    );
    golden.check(
        "range, not open",
        &request(
            &mut server,
            "textDocument/semanticTokens/range",
            range_params((0, 0), (0, 1)),
        ),
        &json!({ "result": null }),
    );
    golden.finish();
}

/// A range case: its name, the text, the range's start and end, the tokens.
type Case = (&'static str, &'static str, (u32, u32), (u32, u32), Value);

#[test]
fn range_requests() {
    let mut golden = Golden::default();
    let all = classes_expected();
    let all = all.as_array().unwrap();
    let cases: [Case; 6] = [
        (
            "across a line break",
            CLASSES,
            (0, 13),
            (1, 3),
            json!(all[4..14]),
        ),
        (
            "empty, inside sin",
            CLASSES,
            (0, 17),
            (0, 17),
            json!([all[5]]),
        ),
        (
            "empty, at sin's start",
            CLASSES,
            (0, 16),
            (0, 16),
            json!([all[5]]),
        ),
        ("empty, after sin", CLASSES, (0, 19), (0, 19), json!([])),
        ("the whole document", CLASSES, (0, 0), (2, 0), json!(all)),
        (
            "inside the string's segments",
            MULTI_LINE,
            (2, 1),
            (4, 1),
            json!([[2, 0, 2, 2, 0], [4, 0, 2, 2, 0]]),
        ),
    ];
    for (case, text, start, end, expected) in cases {
        let mut server = init(None);
        open(&mut server, URI, text);
        let answer = request(
            &mut server,
            "textDocument/semanticTokens/range",
            range_params(start, end),
        );
        golden.check(case, &tokens(&answer), &expected);
    }
    golden.finish();
}
