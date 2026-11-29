//! Signature help (CAS-DOC-61 §7): golden answers written by hand from the
//! text and `names/en_docs.txt`, positions by hand, in both encodings.
//! Parameter offsets are UTF-16 units of the label whatever the encoding.

mod common;

use common::{Golden, init, open, request};
use serde_json::{Value, json};

const URI: &str = "file:///t.cas";

const UTF16: Option<&[&str]> = None;
const UTF8: Option<&[&str]> = Some(&["utf-8", "utf-16"]);

/// The signatureHelp answer at `(line, character)` of `text`, opened in a
/// server offering `encodings`.
fn help(encodings: Option<&[&str]>, text: &str, at: (u32, u32)) -> Value {
    let mut server = init(encodings);
    open(&mut server, URI, text);
    request(
        &mut server,
        "textDocument/signatureHelp",
        json!({
            "textDocument": { "uri": URI },
            "position": { "line": at.0, "character": at.1 }
        }),
    )
}

/// One signature: its label, parameter offsets and active parameter.
fn signature(label: &str, parameters: &[[u32; 2]], active: Option<u32>) -> Value {
    let mut s = json!({
        "label": label,
        "parameters": parameters.iter().map(|p| json!({ "label": p })).collect::<Vec<_>>()
    });
    if let Some(active) = active {
        s["activeParameter"] = json!(active);
    }
    s
}

/// `signature` with a markdown summary.
fn documented(label: &str, parameters: &[[u32; 2]], active: u32, summary: &str) -> Value {
    let mut s = signature(label, parameters, Some(active));
    s["documentation"] = json!({ "kind": "markdown", "value": summary });
    s
}

/// The answer with `signatures` and `activeSignature`.
fn answer(signatures: &[Value], active: u32) -> Value {
    json!({ "result": { "signatures": signatures, "activeSignature": active } })
}

const INTEGRATE: &str = "Indefinite integral, you can specify a variable of integration or \
                         calculate the integral (bounds a and b).";
const SIN: &str = "Sine or option of the convert or convertir command (id trigsin).";

/// Builtins with a docs signature: the label with the spelling as written
/// (an alias too), parameters split at top-level commas, the summary, the
/// active parameter; half-typed, nested and inside a string.
#[test]
fn builtins() {
    let mut golden = Golden::default();
    let integrate = |active| {
        answer(
            &[documented(
                "integrate(Expr,[Var(x)],[Real(a)],[Real(b)])",
                &[[10, 14], [15, 23], [24, 33], [34, 43]],
                active,
                INTEGRATE,
            )],
            0,
        )
    };
    let int = answer(
        &[documented(
            "int(Expr,[Var(x)],[Real(a)],[Real(b)])",
            &[[4, 8], [9, 17], [18, 27], [28, 37]],
            0,
            INTEGRATE,
        )],
        0,
    );
    let sin = answer(&[documented("sin(Expr or Opt)", &[[4, 15]], 0, SIN)], 0);
    let cases = [
        // Non-ASCII before the cursor: `θ` is 1 UTF-16 unit and 2 bytes.
        (
            "integrate utf-16",
            UTF16,
            "integrate(θ, ",
            (0, 13),
            integrate(1),
        ),
        (
            "integrate utf-8",
            UTF8,
            "integrate(θ, ",
            (0, 14),
            integrate(1),
        ),
        ("alias utf-16", UTF16, "int(", (0, 4), int.clone()),
        ("alias utf-8", UTF8, "int(", (0, 4), int),
        ("sin( utf-16", UTF16, "sin(", (0, 4), sin.clone()),
        ("sin( utf-8", UTF8, "sin(", (0, 4), sin.clone()),
        // The innermost call: `integrate`, at its second argument.
        (
            "nested utf-16",
            UTF16,
            "sin(integrate(θ, ",
            (0, 17),
            integrate(1),
        ),
        (
            "nested utf-8",
            UTF8,
            "sin(integrate(θ, ",
            (0, 18),
            integrate(1),
        ),
        // Past the last parameter: one past the end.
        ("too many utf-16", UTF16, "sin(θ, ", (0, 7), {
            answer(&[documented("sin(Expr or Opt)", &[[4, 15]], 1, SIN)], 0)
        }),
        ("too many utf-8", UTF8, "sin(θ, ", (0, 8), {
            answer(&[documented("sin(Expr or Opt)", &[[4, 15]], 1, SIN)], 0)
        }),
        // Inside a string argument.
        ("string utf-16", UTF16, "sin(\"é😀", (0, 8), sin.clone()),
        ("string utf-8", UTF8, "sin(\"é😀", (0, 11), sin),
    ];
    for (case, offered, text, at, expected) in cases {
        golden.check(case, &help(offered, text, at), &expected);
    }
    golden.finish();
}

/// User functions: one signature per rule in text order, heads with
/// whitespace collapsed, the active parameter per rule (inside, a spread,
/// one past the end, none without parameters) and the active signature.
#[test]
fn rules() {
    let mut golden = Golden::default();
    let two = "f(0) := 1\nf(n :: integer, xs...) := n\n";
    let first = |a| signature("f(0)", &[[2, 3]], Some(a));
    let second = |a| signature("f(n :: integer, xs...)", &[[2, 14], [16, 21]], Some(a));
    let spread = format!("{two}f(1, 2, ");
    let start = format!("{two}f(");
    // `h`'s head spans two lines; `θ` is 1 UTF-16 unit and 2 bytes.
    let multiline = "h(θ,\n  b) := θ\nh(θ, b, ";
    let h = answer(&[signature("h(θ, b)", &[[2, 3], [5, 6]], Some(2))], 0);
    let nested = "g(u, v) := u\nf(g(x, ";
    let g = answer(&[signature("g(u, v)", &[[2, 3], [5, 6]], Some(1))], 0);
    let empty = "k() := 1\nk(";
    let k = answer(&[signature("k()", &[], None)], 0);
    let cases = [
        // n = 2: past `f(0)`'s one parameter (1); the spread of the second
        // (1), which is the active signature.
        (
            "spread utf-16",
            UTF16,
            spread.as_str(),
            (2, 8),
            answer(&[first(1), second(1)], 1),
        ),
        (
            "spread utf-8",
            UTF8,
            spread.as_str(),
            (2, 8),
            answer(&[first(1), second(1)], 1),
        ),
        // n = 0: the first rule.
        (
            "start utf-16",
            UTF16,
            start.as_str(),
            (2, 2),
            answer(&[first(0), second(0)], 0),
        ),
        (
            "start utf-8",
            UTF8,
            start.as_str(),
            (2, 2),
            answer(&[first(0), second(0)], 0),
        ),
        (
            "multi-line head utf-16",
            UTF16,
            multiline,
            (2, 8),
            h.clone(),
        ),
        ("multi-line head utf-8", UTF8, multiline, (2, 9), h),
        ("nested utf-16", UTF16, nested, (1, 7), g.clone()),
        ("nested utf-8", UTF8, nested, (1, 7), g),
        ("no parameters utf-16", UTF16, empty, (1, 2), k.clone()),
        ("no parameters utf-8", UTF8, empty, (1, 2), k),
    ];
    for (case, offered, text, at, expected) in cases {
        golden.check(case, &help(offered, text, at), &expected);
    }
    golden.finish();
}

/// Null: no call, a variable, a curried callee, a builtin without a docs
/// signature, a document not open.
#[test]
fn none() {
    let mut golden = Golden::default();
    let null = json!({ "result": null });
    for (case, text, at) in [
        ("no call", "θ := 1", (0, 5)),
        ("variable", "x := 1\nx(", (1, 2)),
        ("curried", "f(a)(b) := a\nf(1)(", (1, 5)),
        ("no signature", "pi(", (0, 3)),
    ] {
        golden.check(case, &help(UTF16, text, at), &null);
    }
    let mut server = init(UTF16);
    let answer = request(
        &mut server,
        "textDocument/signatureHelp",
        json!({
            "textDocument": { "uri": URI },
            "position": { "line": 0, "character": 0 }
        }),
    );
    golden.check("not open", &answer, &null);
    golden.finish();
}
