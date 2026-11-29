//! Completion and resolve (CAS-DOC-61 §6): golden items written by hand from
//! the text, `names/en.txt` and `names/en_docs.txt`, positions by hand, in
//! both encodings. Kinds: Function 3, Variable 6, Keyword 14, Constant 21,
//! `TypeParameter` 25.

mod common;

use common::{Golden, init, open, request};
use serde_json::{Value, json};

const URI: &str = "file:///t.cas";

const UTF16: Option<&[&str]> = None;
const UTF8: Option<&[&str]> = Some(&["utf-8", "utf-16"]);

/// The completion answer at `(line, character)` of `text`, opened in a
/// server offering `encodings`.
fn complete(encodings: Option<&[&str]>, text: &str, at: (u32, u32)) -> Value {
    let mut server = init(encodings);
    open(&mut server, URI, text);
    request(
        &mut server,
        "textDocument/completion",
        json!({
            "textDocument": { "uri": URI },
            "position": { "line": at.0, "character": at.1 }
        }),
    )
}

/// An LSP range.
fn range(start: (u32, u32), end: (u32, u32)) -> Value {
    json!({
        "start": { "line": start.0, "character": start.1 },
        "end": { "line": end.0, "character": end.1 }
    })
}

/// An item as the server gives it: `label` replacing `edit`.
fn item(label: &str, kind: u32, detail: &str, sort: &str, edit: &Value) -> Value {
    json!({
        "label": label,
        "kind": kind,
        "detail": detail,
        "sortText": format!("{sort}{label}"),
        "textEdit": { "range": edit, "newText": label }
    })
}

/// A user item (sortText `0…`).
fn user(label: &str, kind: u32, detail: &str, edit: &Value) -> Value {
    item(label, kind, detail, "0", edit)
}

/// A reserved item (sortText `1…`, `data.name`).
fn reserved(label: &str, kind: u32, detail: &str, edit: &Value) -> Value {
    let mut item = item(label, kind, detail, "1", edit);
    item["data"] = json!({ "name": label });
    item
}

/// The items of an answer `{"result": {"isIncomplete": false, "items": […]}}`.
fn items(answer: &Value) -> Vec<Value> {
    assert_eq!(
        answer.pointer("/result/isIncomplete"),
        Some(&json!(false)),
        "{answer}"
    );
    answer
        .pointer("/result/items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_else(|| panic!("no items: {answer}"))
}

/// The items whose sortText starts with "0": the user names.
fn users(items: &[Value]) -> Value {
    json!(
        items
            .iter()
            .filter(|i| i["sortText"].as_str().is_some_and(|s| s.starts_with('0')))
            .collect::<Vec<_>>()
    )
}

/// The item labelled `label`, or null.
fn find(items: &[Value], label: &str) -> Value {
    items
        .iter()
        .find(|i| i["label"] == label)
        .cloned()
        .unwrap_or(Value::Null)
}

/// Checks that `items` are sorted by sortText then label, and that each
/// edit replaces `edit` with the label.
fn check_order_and_edits(golden: &mut Golden, case: &str, items: &[Value], edit: &Value) {
    let keys: Vec<(String, String)> = items
        .iter()
        .map(|i| {
            (
                i["sortText"].as_str().unwrap_or("").to_owned(),
                i["label"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    golden.check(&format!("{case}: sorted"), &json!(keys), &json!(sorted));
    let wrong: Vec<&Value> = items
        .iter()
        .filter(|i| i["textEdit"] != json!({ "range": edit, "newText": i["label"] }))
        .collect();
    golden.check(&format!("{case}: edits"), &json!(wrong), &json!([]));
}

/// The 21 keywords of `cursor::KEYWORDS`.
const KEYWORDS: [&str; 21] = [
    "if",
    "then",
    "elif",
    "else",
    "end",
    "for",
    "in",
    "do",
    "while",
    "begin",
    "return",
    "break",
    "continue",
    "local",
    "when",
    "and",
    "or",
    "not",
    "union",
    "intersect",
    "minus",
];

/// A global, a function with parameters, a block local and non-ASCII text;
/// the cursor at the end of the last `t` (UTF-16 column 31, UTF-8 32).
const NAMES: &str = "θ := \"é😀\"; g(x, y) := x + y\n\
                     h := begin local t; t := g(θ, t) end";

/// At a name: the reserved names with their kinds and details, aliases as
/// items of their own, the keywords, and the visible user names (not `g`'s
/// parameters), each edit replacing the name typed, sorted.
#[test]
fn names() {
    let mut golden = Golden::default();
    for (encoding, offered, at, edit) in [
        ("utf-16", UTF16, (1, 31), range((1, 30), (1, 31))),
        ("utf-8", UTF8, (1, 32), range((1, 31), (1, 32))),
    ] {
        let items = items(&complete(offered, NAMES, at));
        check_order_and_edits(&mut golden, encoding, &items, &edit);
        golden.check(
            &format!("{encoding}: user names"),
            &users(&items),
            &json!([
                user("g", 3, "g(x, y)", &edit),
                user("h", 6, "variable", &edit),
                user("t", 6, "local", &edit),
                user("θ", 6, "variable", &edit),
            ]),
        );
        for expected in [
            reserved("sin", 3, "sin(Expr or Opt)", &edit),
            reserved("ln", 3, "ln(Expr or Opt)", &edit),
            reserved("log", 3, "log(Expr or Opt)", &edit),
            reserved(
                "integrate",
                3,
                "integrate(Expr,[Var(x)],[Real(a)],[Real(b)])",
                &edit,
            ),
            reserved("int", 3, "int(Expr,[Var(x)],[Real(a)],[Real(b)])", &edit),
            reserved("pi", 21, "constant", &edit),
            reserved("true", 21, "constant", &edit),
            reserved("i", 21, "constant", &edit),
            reserved("call", 14, "syntax form", &edit),
            reserved("assume", 14, "syntax form", &edit),
            reserved("additionally", 14, "syntax form", &edit),
        ] {
            let label = expected["label"].as_str().unwrap();
            golden.check(
                &format!("{encoding}: {label}"),
                &find(&items, label),
                &expected,
            );
        }
        for keyword in KEYWORDS {
            golden.check(
                &format!("{encoding}: keyword {keyword}"),
                &find(&items, keyword),
                &item(keyword, 14, "keyword", "1", &edit),
            );
        }
        let keywords = items.iter().filter(|i| i["detail"] == "keyword").count();
        golden.check(
            &format!("{encoding}: 21 keywords"),
            &json!(keywords),
            &json!(21),
        );
    }
    golden.finish();
}

/// The visible user names in other spots: a rule's parameters inside it,
/// a name occurring only where it is typed left out, an empty range after
/// `(`.
#[test]
fn scopes() {
    let mut golden = Golden::default();
    let cases = [
        // Inside the rule: its parameters; the cursor at the end of `θ`.
        (
            "rule",
            "f(θ, n) := n + θ",
            [(0, 16), (0, 18)],
            [range((0, 15), (0, 16)), range((0, 16), (0, 18))],
            vec![
                ("f", 3, "f(θ, n)"),
                ("n", 6, "parameter"),
                ("θ", 6, "parameter"),
            ],
        ),
        // `ab` occurs only where it is typed.
        (
            "typed",
            "θ := 1; ab",
            [(0, 10), (0, 11)],
            [range((0, 8), (0, 10)), range((0, 9), (0, 11))],
            vec![("θ", 6, "variable")],
        ),
        // After `(`: an insertion; `x` is not visible outside its rule.
        (
            "insertion",
            "g(x) := x\ng(",
            [(1, 2), (1, 2)],
            [range((1, 2), (1, 2)), range((1, 2), (1, 2))],
            vec![("g", 3, "g(x)")],
        ),
    ];
    for (case, text, positions, edits, expected) in cases {
        for (k, (encoding, offered)) in [("utf-16", UTF16), ("utf-8", UTF8)].into_iter().enumerate()
        {
            let items = items(&complete(offered, text, positions[k]));
            let case = format!("{case} {encoding}");
            check_order_and_edits(&mut golden, &case, &items, &edits[k]);
            let expected: Vec<Value> = expected
                .iter()
                .map(|(label, kind, detail)| user(label, *kind, detail, &edits[k]))
                .collect();
            golden.check(&case, &users(&items), &json!(expected));
            if case.starts_with("insertion") {
                golden.check(
                    &format!("{case}: sin"),
                    &find(&items, "sin"),
                    &reserved("sin", 3, "sin(Expr or Opt)", &edits[k]),
                );
            }
        }
    }
    golden.finish();
}

/// After `::`, the type names, begun or at once; the full answer.
#[test]
fn types() {
    let mut golden = Golden::default();
    let cases = [
        (
            "begun utf-16",
            UTF16,
            "f(θ :: re",
            (0, 9),
            range((0, 7), (0, 9)),
        ),
        (
            "begun utf-8",
            UTF8,
            "f(θ :: re",
            (0, 10),
            range((0, 8), (0, 10)),
        ),
        (
            "at once utf-16",
            UTF16,
            "f(x ::",
            (0, 6),
            range((0, 6), (0, 6)),
        ),
        (
            "at once utf-8",
            UTF8,
            "f(x ::",
            (0, 6),
            range((0, 6), (0, 6)),
        ),
    ];
    for (case, offered, text, at, edit) in cases {
        let expected: Vec<Value> = [
            "any", "complex", "integer", "list", "matrix", "number", "rational", "real", "string",
            "symbol",
        ]
        .iter()
        .map(|t| item(t, 25, "type", "1", &edit))
        .collect();
        golden.check(
            case,
            &complete(offered, text, at),
            &json!({ "result": { "isIncomplete": false, "items": expected } }),
        );
    }
    golden.finish();
}

/// Nothing in a string, a number or a comment, inside an operator, or in a
/// document not open.
#[test]
fn nothing() {
    let mut golden = Golden::default();
    let text = "s := \"é😀\" + 12 // cé\nx := 1";
    let empty = json!({ "result": { "isIncomplete": false, "items": [] } });
    for (case, offered, at) in [
        ("string utf-16", UTF16, (0, 7)),
        ("string utf-8", UTF8, (0, 8)),
        ("number utf-16", UTF16, (0, 14)),
        ("number utf-8", UTF8, (0, 17)),
        ("comment utf-16", UTF16, (0, 20)),
        ("comment utf-8", UTF8, (0, 23)),
        ("operator utf-16", UTF16, (1, 3)),
        ("operator utf-8", UTF8, (1, 3)),
    ] {
        golden.check(case, &complete(offered, text, at), &empty);
    }
    let mut server = init(UTF16);
    let answer = request(
        &mut server,
        "textDocument/completion",
        json!({
            "textDocument": { "uri": URI },
            "position": { "line": 0, "character": 0 }
        }),
    );
    golden.check("not open", &answer, &json!({ "result": null }));
    golden.finish();
}

/// The credit of a record from giac's help, `entries` as written there.
fn credit(lead: &str, entries: &str) -> String {
    format!(
        "*{lead} giac's help, entry {entries} (aide_cas, GPL-3.0-or-later, © 2000-2017 B. \
         Parisse, R. De Graeve and others).*"
    )
}

/// `completionItem/resolve`: an alias, a giac record, an amended one, one of
/// ours, and items without data (user names, keywords) unchanged; also an
/// item straight from a completion answer.
#[test]
fn resolve() {
    let mut golden = Golden::default();
    let mut server = init(UTF16);
    let markdown = |value: String| json!({ "kind": "markdown", "value": value });
    let cases = [
        (
            "alias",
            json!({ "label": "log", "data": { "name": "log" } }),
            Some(markdown(format!(
                "Alias of `ln`.\n\nNatural logarithm or option of the convert or convertir \
                 command (id trig2exp).\n\n{}",
                credit("From", "`ln`, `log`, `LN`")
            ))),
        ),
        (
            "amended",
            json!({ "label": "convert", "data": { "name": "convert" } }),
            Some(markdown(format!(
                "Returns the value of cmd(Xpr), cmd is the name of a command specified by the \
                 2nd argument (for ex option sin=command trigsin).\n\n{}",
                credit("Adapted from", "`convert`, `convertir`")
            ))),
        ),
        (
            "ours",
            json!({ "label": "erfinv", "data": { "name": "erfinv" } }),
            Some(markdown(
                "Returns the inverse of the error function erf at x, for x in [-1,1].".to_owned(),
            )),
        ),
        (
            "user",
            json!({ "label": "t", "kind": 6, "detail": "local", "sortText": "0t" }),
            None,
        ),
        (
            "keyword",
            json!({ "label": "if", "kind": 14, "detail": "keyword", "sortText": "1if" }),
            None,
        ),
    ];
    for (case, sent, documentation) in cases {
        let mut expected = sent.clone();
        if let Some(d) = documentation {
            expected["documentation"] = d;
        }
        let answer = request(&mut server, "completionItem/resolve", sent);
        golden.check(case, &answer, &json!({ "result": expected }));
    }
    let items = items(&complete(UTF8, NAMES, (1, 32)));
    let sin = find(&items, "sin");
    let mut expected = sin.clone();
    expected["documentation"] = markdown(format!(
        "Sine or option of the convert or convertir command (id trigsin).\n\n{}",
        credit("From", "`sin`, `SIN`")
    ));
    let answer = request(&mut server, "completionItem/resolve", sin);
    golden.check("round trip", &answer, &json!({ "result": expected }));
    golden.finish();
}
