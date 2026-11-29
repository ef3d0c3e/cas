//! In-process golden tests (CAS-DOC-61 §11): a `Server` driven through
//! `handle`, with full expected answers. Positions are written by hand from
//! the texts, never computed with `LineIndex`.

mod common;

use cas_lsp::Server;
use common::{Golden, init, initialize_params, notify, open, request};
use lsp_server::{Message, RequestId, Response};
use serde_json::{Value, json};

/// The capabilities of T3, T5 and T6 with `encoding` as the position encoding.
fn initialize_result(encoding: &str) -> Value {
    json!({
        "result": {
            "capabilities": {
                "positionEncoding": encoding,
                "textDocumentSync": { "openClose": true, "change": 1 },
                "codeActionProvider": { "codeActionKinds": ["quickfix"] },
                "semanticTokensProvider": {
                    "legend": {
                        "tokenTypes": [
                            "keyword", "number", "string", "comment", "operator",
                            "function", "variable", "parameter", "type"
                        ],
                        "tokenModifiers": ["declaration", "readonly", "defaultLibrary"]
                    },
                    "full": true,
                    "range": true
                },
                "completionProvider": { "triggerCharacters": [":"], "resolveProvider": true },
                "signatureHelpProvider": { "triggerCharacters": ["(", ","] },
                "hoverProvider": true,
                "documentSymbolProvider": true,
                "definitionProvider": true,
                "referencesProvider": true,
                "renameProvider": { "prepareProvider": true },
                "executeCommandProvider": { "commands": ["cas.run"] },
                "inlayHintProvider": true,
                "experimental": { "cas": { "version": 1 } }
            },
            "serverInfo": { "name": "cas-lsp", "version": env!("CARGO_PKG_VERSION") }
        }
    })
}

/// An LSP range from line and character pairs.
fn range(start: (u32, u32), end: (u32, u32)) -> Value {
    json!({
        "start": { "line": start.0, "character": start.1 },
        "end": { "line": end.0, "character": end.1 }
    })
}

/// An error diagnostic of cas.
fn error(range: &Value, code: &str, message: &str) -> Value {
    json!({
        "range": range,
        "severity": 1,
        "code": code,
        "source": "cas",
        "message": message
    })
}

/// The `textDocument/codeAction` parameters for `range` in `uri`.
fn code_action_params(uri: &str, range: &Value, only: Option<&[&str]>) -> Value {
    let mut context = json!({ "diagnostics": [] });
    if let Some(only) = only {
        context["only"] = json!(only);
    }
    json!({ "textDocument": { "uri": uri }, "range": range, "context": context })
}

/// A quick fix replacing `edit` in `uri` with `new_text`.
fn quick_fix(title: &str, diagnostics: &Value, uri: &str, edit: &Value, new_text: &str) -> Value {
    json!({
        "title": title,
        "kind": "quickfix",
        "diagnostics": diagnostics,
        "edit": { "changes": { uri: [{ "range": edit, "newText": new_text }] } },
        "isPreferred": true
    })
}

const EXPECTED_EXPRESSION: &str = "expected an expression";
const LEADING_POINT: &str = "a decimal needs a digit before the point: write 0.5, not .5";
const UNTERMINATED_STRING: &str = "string without its closing \"";

#[test]
fn initialize_picks_the_position_encoding() {
    let mut golden = Golden::default();
    let cases: [(&str, Option<&[&str]>, &str); 3] = [
        (
            "utf-8 and utf-16 offered",
            Some(&["utf-8", "utf-16"]),
            "utf-8",
        ),
        ("nothing offered", None, "utf-16"),
        ("utf-32 offered", Some(&["utf-32"]), "utf-16"),
    ];
    for (case, offer, picked) in cases {
        let mut server = Server::new();
        let got = request(&mut server, "initialize", initialize_params(offer));
        golden.check(case, &got, &initialize_result(picked));
    }
    golden.finish();
}

#[test]
fn lifecycle_errors() {
    let mut golden = Golden::default();
    let params = code_action_params("file:///a.cas", &range((0, 0), (0, 0)), None);

    // Before initialize: requests are refused, notifications dropped.
    let mut server = Server::new();
    let got = request(&mut server, "textDocument/codeAction", params.clone());
    golden.check(
        "request before initialize",
        &got,
        &json!({ "error": { "code": -32002, "message": "the server is not initialized" } }),
    );
    let got = Value::from(open(&mut server, "file:///a.cas", ".5"));
    golden.check("didOpen before initialize", &got, &json!([]));
    let got = request(&mut server, "initialize", initialize_params(None));
    golden.check("initialize", &got, &initialize_result("utf-16"));
    let got = request(&mut server, "initialize", initialize_params(None));
    golden.check(
        "second initialize",
        &got,
        &json!({ "error": { "code": -32600, "message": "the server is already initialized" } }),
    );
    // The document sent before initialize was dropped.
    let got = request(&mut server, "textDocument/codeAction", params.clone());
    golden.check(
        "document opened before initialize",
        &got,
        &json!({ "result": null }),
    );

    // Dispatch.
    let got = request(&mut server, "cas/unknown", json!({}));
    golden.check(
        "unknown request",
        &got,
        &json!({ "error": { "code": -32601, "message": "unknown method cas/unknown" } }),
    );
    let got = request(&mut server, "textDocument/codeAction", json!({}));
    golden.check(
        "invalid params",
        &got,
        &json!({ "error": { "code": -32602, "message": "missing field `textDocument`" } }),
    );
    for method in ["$/cancelRequest", "$/setTrace", "cas/unknown"] {
        let got = Value::from(notify(&mut server, method, json!({ "id": 1 })));
        golden.check(method, &got, &json!([]));
    }
    let reply = Message::Response(Response::new_ok(RequestId::from(99), Value::Null));
    let got = Value::from(
        server
            .handle(reply)
            .iter()
            .map(|m| serde_json::to_value(m).unwrap())
            .collect::<Vec<_>>(),
    );
    golden.check("a response from the client", &got, &json!([]));

    // Shutdown, then exit.
    let got = request(&mut server, "shutdown", Value::Null);
    golden.check("shutdown", &got, &json!({ "result": null }));
    let got = request(&mut server, "textDocument/codeAction", params);
    golden.check(
        "request after shutdown",
        &got,
        &json!({ "error": { "code": -32600, "message": "the server is shut down" } }),
    );
    let got = Value::from(open(&mut server, "file:///a.cas", ".5"));
    golden.check("didOpen after shutdown", &got, &json!([]));
    golden.check(
        "exit code before exit",
        &json!(server.exit_code()),
        &json!(null),
    );
    let got = Value::from(notify(&mut server, "exit", Value::Null));
    golden.check("exit", &got, &json!([]));
    golden.check(
        "exit code after shutdown",
        &json!(server.exit_code()),
        &json!(0),
    );

    // Exit without shutdown, initialized or not.
    let mut server = init(None);
    notify(&mut server, "exit", Value::Null);
    golden.check(
        "exit without shutdown",
        &json!(server.exit_code()),
        &json!(1),
    );
    let mut server = Server::new();
    notify(&mut server, "exit", Value::Null);
    golden.check(
        "exit before initialize",
        &json!(server.exit_code()),
        &json!(1),
    );
    golden.finish();
}

/// `θ := "é😀" +`: θ, é take 2 bytes and 1 UTF-16 unit, 😀 4 bytes and 2
/// units, so the end is column 16 in UTF-8 and 12 in UTF-16.
/// `s := "é😀`: the string runs from column 5 to the end, 12 or 9.
#[test]
fn diagnostics_over_non_ascii_text() {
    let mut golden = Golden::default();
    for (encoding, offer, end, string_end) in [
        ("utf-8", Some(&["utf-8", "utf-16"][..]), 16, 12),
        ("utf-16", None, 12, 9),
    ] {
        let mut server = init(offer);
        let got = Value::from(open(&mut server, "file:///t.cas", "θ := \"é😀\" +"));
        let expected = json!([{
            "uri": "file:///t.cas",
            "diagnostics": [error(
                &range((0, end), (0, end)),
                "ExpectedExpression",
                EXPECTED_EXPRESSION,
            )],
            "version": 1
        }]);
        golden.check(&format!("{encoding}: incomplete sum"), &got, &expected);

        let got = Value::from(open(&mut server, "file:///s.cas", "s := \"é😀"));
        let diagnostic = error(
            &range((0, 5), (0, string_end)),
            "UnterminatedString",
            UNTERMINATED_STRING,
        );
        let expected = json!([{
            "uri": "file:///s.cas",
            "diagnostics": [diagnostic.clone()],
            "version": 1
        }]);
        golden.check(&format!("{encoding}: unterminated string"), &got, &expected);

        // Column 6 is the start of é in both encodings.
        let got = request(
            &mut server,
            "textDocument/codeAction",
            code_action_params("file:///s.cas", &range((0, 6), (0, 6)), None),
        );
        let expected = json!({ "result": [quick_fix(
            "Insert `\"`",
            &json!([diagnostic]),
            "file:///s.cas",
            &range((0, string_end), (0, string_end)),
            "\"",
        )] });
        golden.check(&format!("{encoding}: closing quote"), &got, &expected);
    }
    golden.finish();
}

/// `y := 1\r\nz := .5\r\n`: `.5` is bytes 13..15, line 1 columns 5..7.
#[test]
fn crlf_document() {
    let mut golden = Golden::default();
    let uri = "file:///crlf.cas";
    let mut server = init(None);
    let got = Value::from(open(&mut server, uri, "y := 1\r\nz := .5\r\n"));
    let diagnostic = error(&range((1, 5), (1, 7)), "LeadingPoint", LEADING_POINT);
    let expected = json!([{ "uri": uri, "diagnostics": [diagnostic.clone()], "version": 1 }]);
    golden.check("diagnostics", &got, &expected);

    let got = request(
        &mut server,
        "textDocument/codeAction",
        code_action_params(uri, &range((1, 0), (1, 7)), None),
    );
    let expected = json!({ "result": [quick_fix(
        "Insert `0`",
        &json!([diagnostic]),
        uri,
        &range((1, 5), (1, 5)),
        "0",
    )] });
    golden.check("code action", &got, &expected);

    // The edit applied as a ranged change, through the index.
    let got = Value::from(notify(
        &mut server,
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri, "version": 2 },
            "contentChanges": [{ "range": range((1, 5), (1, 5)), "text": "0" }]
        }),
    ));
    let expected = json!([{ "uri": uri, "diagnostics": [], "version": 2 }]);
    golden.check("after the ranged change", &got, &expected);
    golden.finish();
}

/// `f(x, `: the call is not closed; `)` goes at the end, column 5.
#[test]
fn half_typed_call() {
    let mut golden = Golden::default();
    let uri = "file:///call.cas";
    let mut server = init(Some(&["utf-8"]));
    let got = Value::from(open(&mut server, uri, "f(x, "));
    let diagnostic = error(&range((0, 5), (0, 5)), "Expected", "expected `)`");
    let expected = json!([{ "uri": uri, "diagnostics": [diagnostic.clone()], "version": 1 }]);
    golden.check("diagnostics", &got, &expected);

    let got = request(
        &mut server,
        "textDocument/codeAction",
        code_action_params(uri, &range((0, 5), (0, 5)), None),
    );
    let expected = json!({ "result": [quick_fix(
        "Insert `)`",
        &json!([diagnostic]),
        uri,
        &range((0, 5), (0, 5)),
        ")",
    )] });
    golden.check("code action", &got, &expected);
    golden.finish();
}

/// `.5`: its code action inserts `0`, and the text the client sends back
/// has no diagnostic.
#[test]
fn leading_point_fixed_by_its_code_action() {
    let mut golden = Golden::default();
    let uri = "file:///point.cas";
    let mut server = init(Some(&["utf-8", "utf-16"]));
    let got = Value::from(open(&mut server, uri, ".5"));
    let diagnostic = error(&range((0, 0), (0, 2)), "LeadingPoint", LEADING_POINT);
    let expected = json!([{ "uri": uri, "diagnostics": [diagnostic.clone()], "version": 1 }]);
    golden.check("diagnostics", &got, &expected);

    let action = quick_fix(
        "Insert `0`",
        &json!([diagnostic]),
        uri,
        &range((0, 0), (0, 0)),
        "0",
    );
    for (case, only, expected) in [
        ("no only", None, json!([action.clone()])),
        (
            "only quickfix",
            Some(&["quickfix"][..]),
            json!([action.clone()]),
        ),
        ("only refactor", Some(&["refactor"][..]), json!([])),
    ] {
        let got = request(
            &mut server,
            "textDocument/codeAction",
            code_action_params(uri, &range((0, 1), (0, 1)), only),
        );
        golden.check(case, &got, &json!({ "result": expected }));
    }
    // A document that is not open answers null.
    let got = request(
        &mut server,
        "textDocument/codeAction",
        code_action_params("file:///other.cas", &range((0, 0), (0, 0)), None),
    );
    golden.check("a document not open", &got, &json!({ "result": null }));

    let got = Value::from(notify(
        &mut server,
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri, "version": 2 },
            "contentChanges": [{ "text": "0.5" }]
        }),
    ));
    let expected = json!([{ "uri": uri, "diagnostics": [], "version": 2 }]);
    golden.check("after the fix", &got, &expected);
    golden.finish();
}

/// `|x|`: both bars carry the fix `abs(x)`, which is one action.
#[test]
fn identical_fixes_make_one_action() {
    let mut golden = Golden::default();
    let uri = "file:///bars.cas";
    let mut server = init(None);
    let bar = "`|` is not part of the language: write absolute values with abs, as in abs(x)";
    let diagnostics = json!([
        error(&range((0, 0), (0, 1)), "Bar", bar),
        error(&range((0, 2), (0, 3)), "Bar", bar),
    ]);
    let got = Value::from(open(&mut server, uri, "|x|"));
    let expected = json!([{ "uri": uri, "diagnostics": diagnostics.clone(), "version": 1 }]);
    golden.check("diagnostics", &got, &expected);
    let got = request(
        &mut server,
        "textDocument/codeAction",
        code_action_params(uri, &range((0, 0), (0, 3)), None),
    );
    let expected = json!({ "result": [quick_fix(
        "Replace `|x|` with `abs(x)`",
        &diagnostics,
        uri,
        &range((0, 0), (0, 3)),
        "abs(x)",
    )] });
    golden.check("code action", &got, &expected);
    golden.finish();
}

#[test]
fn did_close_publishes_an_empty_list() {
    let mut golden = Golden::default();
    let uri = "file:///closed.cas";
    let mut server = init(None);
    open(&mut server, uri, ".5");
    let got = Value::from(notify(
        &mut server,
        "textDocument/didClose",
        json!({ "textDocument": { "uri": uri } }),
    ));
    golden.check(
        "didClose",
        &got,
        &json!([{ "uri": uri, "diagnostics": [] }]),
    );
    let got = request(
        &mut server,
        "textDocument/codeAction",
        code_action_params(uri, &range((0, 0), (0, 0)), None),
    );
    golden.check("code action after close", &got, &json!({ "result": null }));
    let got = Value::from(notify(
        &mut server,
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri, "version": 2 },
            "contentChanges": [{ "text": "0.5" }]
        }),
    ));
    golden.check("didChange after close", &got, &json!([]));
    golden.finish();
}
