//! Hover (CAS-DOC-61 §8): golden answers written by hand from the text,
//! `names/en_docs.txt` and `names/en_docs_overlay.txt` (held fields replace,
//! notes add, a note-only overlay makes the record giac-amended), positions
//! by hand.

mod common;

use common::{Golden, init, open, request};
use serde_json::{Value, json};

const URI: &str = "file:///t.cas";

/// The hover answer at `(line, character)` of `text`, in UTF-16.
fn hover(text: &str, at: (u32, u32)) -> Value {
    let mut server = init(None);
    open(&mut server, URI, text);
    request(
        &mut server,
        "textDocument/hover",
        json!({
            "textDocument": { "uri": URI },
            "position": { "line": at.0, "character": at.1 }
        }),
    )
}

/// A hover with markdown `parts` joined by blank lines over `(line, start)`
/// to `(line, end)`.
fn answer(parts: &[&str], line: u32, (start, end): (u32, u32)) -> Value {
    json!({
        "result": {
            "contents": { "kind": "markdown", "value": parts.join("\n\n") },
            "range": {
                "start": { "line": line, "character": start },
                "end": { "line": line, "character": end }
            }
        }
    })
}

const NULL: Value = Value::Null;

const PARAMETERS: &str = "g(a, n = k, xs..., m :: real) := n";
const RULES: &str = "f(0) := 1\nf(n) := n*f(n-1)\n";
const BLOCK: &str = "r := begin x := 1; local y; for k in v do y := k end end";

/// Builtins (giac with a note, ours alone, an alias), user names, a type
/// and spots with nothing.
#[test]
#[allow(clippy::too_many_lines)] // One test collecting every mismatch (C0040).
fn hovers() {
    let mut golden = Golden::default();
    let newton = answer(
        &[
            "```cas\nnewton(Expr(f(x)),Var(x),[ApproxVal(a),NumIter(p)])\n```",
            "newton(f(x),x,a,p)=one root of f(x) by Newton method beginning with a and p \
             iterations (by default p=20).",
            "**Examples**\n\n```cas\nnewton(x^2-2,x)\nnewton(x^2-2,x,2)\nnewton(x^2-2,x,-2)\n\
             newton(x^2-2,x,2,5,1e-7)\n```",
            "**See also**: `rootof`",
            "**Notes**\n\n- Departs from giac: calls with no starting point, such as \
             `newton(x^2-2,x)`.",
            "*Adapted from giac's help, entry `newton` (aide_cas, GPL-3.0-or-later, \
             © 2000-2017 B. Parisse, R. De Graeve and others).*",
        ],
        0,
        (0, 6),
    );
    golden.check(
        "newton: giac, amended by a note",
        &hover("newton(x^2-2,x)", (0, 2)),
        &newton,
    );
    golden.check(
        "erfinv: the overlay alone, no credit",
        &hover("erfinv(1/2)", (0, 0)),
        &answer(
            &[
                "```cas\nerfinv(Real(x))\n```",
                "Returns the inverse of the error function erf at x, for x in [-1,1].",
                "**Examples**\n\n```cas\nerfinv(1/2)\nerfinv(-1)\n```",
                "**See also**: `erf`",
            ],
            0,
            (0, 6),
        ),
    );
    golden.check(
        "log: an alias of ln",
        &hover("log(1)", (0, 1)),
        &answer(
            &[
                "```cas\nlog(Expr or Opt)\n```",
                "`log` is an alias of `ln`.",
                "Natural logarithm or option of the convert or convertir command (id trig2exp).",
                "**Examples**\n\n```cas\nln(1)\nln(e)\nconvert(cos(x),ln)\n```",
                "**See also**: `exp`, `convert`, `trig2exp`, `log10`, `logb`",
                "*From giac's help, entry `ln`, `log`, `LN` (aide_cas, GPL-3.0-or-later, \
                 © 2000-2017 B. Parisse, R. De Graeve and others).*",
            ],
            0,
            (0, 3),
        ),
    );
    let f = |(start, end)| {
        answer(
            &[
                "**function** `f`",
                "```cas\nf(0) := 1\nf(n) := n*f(n-1)\n```",
            ],
            1,
            (start, end),
        )
    };
    golden.check(
        "a function with two rules, at a rule head",
        &hover(RULES, (1, 0)),
        &f((0, 1)),
    );
    golden.check(
        "a function with two rules, at a call",
        &hover(RULES, (1, 10)),
        &f((10, 11)),
    );
    golden.check(
        "a parameter with a default, at its use",
        &hover(PARAMETERS, (0, 33)),
        &answer(&["**parameter** `n`", "```cas\nn = k\n```"], 0, (33, 34)),
    );
    golden.check(
        "a local by `local` and by assignment",
        &hover(BLOCK, (0, 25)),
        &answer(&["**local** `y`", "```cas\ny\ny := k\n```"], 0, (25, 26)),
    );
    golden.check(
        "a loop variable",
        &hover(BLOCK, (0, 47)),
        &answer(
            &["**local** `k`", "```cas\nfor k in v do y := k end\n```"],
            0,
            (47, 48),
        ),
    );
    golden.check(
        "a variable with no definition",
        &hover(BLOCK, (0, 37)),
        &answer(
            &["**variable** `v`", "*No definition in this document.*"],
            0,
            (37, 38),
        ),
    );
    golden.check(
        "a type after `::`",
        &hover(PARAMETERS, (0, 25)),
        &answer(&["**type** `real`"], 0, (24, 28)),
    );
    let null = json!({ "result": NULL });
    golden.check("a number", &hover("newton(x^2-2,x)", (0, 9)), &null);
    golden.check("a space", &hover(PARAMETERS, (0, 4)), &null);
    golden.check("a keyword", &hover(BLOCK, (0, 6)), &null);
    golden.check("past the text", &hover("", (3, 3)), &null);
    golden.finish();
}
