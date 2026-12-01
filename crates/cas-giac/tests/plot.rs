//! Function plots against giac (CAS-721, CAS-DOC-63 §2, §9): giac's
//! `string(plotfunc(…))` decoded into primitives (kind, attribute word,
//! legend, runs of samples), ours read through the `Graphic` expression,
//! never through our printed text. Uniform rows (`xstep`, `nstep`) compare
//! sample by sample; the departure rows check ours only (C0044), each
//! naming its class of §9.

use cas_core::{Expr, Symbol, View};
use cas_giac::{Giac, ours};

/// The shared library, or `None` with a note: the checks skip.
fn giac() -> Option<&'static Giac> {
    let giac = Giac::shared();
    if giac.is_none() {
        eprintln!("libgiac is missing: skipped");
    }
    giac
}

/// A sample of giac's: `(re, im)`, `infinity` read as `f64::INFINITY`.
type Sample = (f64, f64);

/// One primitive of giac's printed form.
#[derive(Debug)]
struct Primitive {
    /// `curve`, `group` (a segment or polyline), `line`, `vector` or
    /// `point`.
    kind: &'static str,
    /// The attribute word, `--2147483648` read as `2^31`.
    attr: i64,
    legend: String,
    /// The function a curve records (`x+i*x^2`, as its tree), to join its
    /// runs.
    function: String,
    runs: Vec<Vec<Sample>>,
}

/// A node of giac's printed tree: `name(…)`, `name[…]`, `[…]` (name
/// empty), or an atom.
#[derive(Debug)]
enum Node<'a> {
    Call(&'a str, Vec<Node<'a>>),
    Atom(&'a str),
}

/// The index of the bracket closing the one at `open`, quotes skipped.
fn closing(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    for (k, c) in s.char_indices().skip_while(|&(k, _)| k < open) {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

/// `s` cut at its top-level commas.
fn split(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut quoted, mut start) = (0i32, false, 0);
    for (k, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                parts.push(s[start..k].trim());
                start = k + 1;
            }
            _ => {}
        }
    }
    if !s[start..].trim().is_empty() || !parts.is_empty() {
        parts.push(s[start..].trim());
    }
    parts
}

/// The tree of `s`.
fn node(s: &str) -> Node<'_> {
    let s = s.trim();
    let open = s.find(['(', '[']);
    if let Some(open) = open
        && s[..open]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        && closing(s, open) == Some(s.len() - 1)
    {
        let inner = &s[open + 1..s.len() - 1];
        return Node::Call(&s[..open], split(inner).into_iter().map(node).collect());
    }
    Node::Atom(s)
}

/// A number of giac's: a decimal or `infinity`.
fn number(s: &str) -> Result<f64, String> {
    if s == "infinity" {
        return Ok(f64::INFINITY);
    }
    s.parse().map_err(|_| format!("not a number: {s:?}"))
}

/// A sample as giac prints it: `a`, `a+b*i`, `a-i`, `b*i`, `i`,
/// `a+infinity*i`.
fn sample(text: &str) -> Result<Sample, String> {
    let (mut re, mut im) = (0.0, 0.0);
    let bytes = text.as_bytes();
    let mut start = 0;
    for k in 1..=bytes.len() {
        let cut = k == bytes.len()
            || (matches!(bytes[k], b'+' | b'-') && !matches!(bytes[k - 1], b'e' | b'E'));
        if !cut {
            continue;
        }
        let term = &text[start..k];
        start = k;
        let (sign, body) = match term.as_bytes().first() {
            Some(b'-') => (-1.0, &term[1..]),
            Some(b'+') => (1.0, &term[1..]),
            _ => (1.0, term),
        };
        if body == "i" {
            im += sign;
        } else if let Some(b) = body.strip_suffix("*i") {
            im += sign * number(b)?;
        } else if let Some(b) = body.strip_prefix("i*") {
            im += sign * number(b)?;
        } else {
            re += sign * number(body)?;
        }
    }
    Ok((re, im))
}

/// giac's attribute word: an integer, `--n` read as `n`, a negative one as
/// its 32-bit word.
fn word(s: &str) -> Result<i64, String> {
    let n: i64 = s
        .strip_prefix("--")
        .unwrap_or(s)
        .parse()
        .map_err(|_| format!("not an attribute: {s:?}"))?;
    Ok(if n < 0 { n + (1 << 32) } else { n })
}

/// A legend slot: a quoted string.
fn legend(n: &Node<'_>) -> Result<String, String> {
    match n {
        Node::Atom(s) if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') => {
            Ok(s[1..s.len() - 1].to_owned())
        }
        _ => Err(format!("not a legend: {n:?}")),
    }
}

/// The samples of a `group[…]`'s items.
fn samples(items: &[Node<'_>]) -> Result<Vec<Sample>, String> {
    items
        .iter()
        .map(|n| match n {
            Node::Atom(s) => sample(s),
            Node::Call(..) => Err(format!("not a sample: {n:?}")),
        })
        .collect()
}

/// The primitive of `pnt[object, attr, legend]`'s items.
fn primitive(items: &[Node<'_>]) -> Result<Primitive, String> {
    let [object, attr, rest @ ..] = items else {
        return Err(format!("pnt without attribute: {items:?}"));
    };
    let (attr, mut legend_text) = match attr {
        Node::Atom(a) => (word(a)?, String::new()),
        // `[word, legend, legend]` (legend(1+i,"A",quadrant2)).
        Node::Call("", parts) => match &parts[..] {
            [Node::Atom(a)] => (word(a)?, String::new()),
            [Node::Atom(a), l, ..] => (word(a)?, legend(l)?),
            _ => return Err(format!("attribute list: {parts:?}")),
        },
        Node::Call(..) => return Err(format!("attribute: {attr:?}")),
    };
    if let Some(l) = rest.first() {
        legend_text = legend(l)?;
    }
    let (kind, function, run) = match object {
        Node::Call("curve", inner) => match &inner[..] {
            [Node::Call("group", parts)] => match &parts[..] {
                [Node::Call("pnt", param), Node::Call("group", points)] => match param.first() {
                    Some(f) => ("curve", format!("{f:?}"), samples(points)?),
                    None => return Err("curve without function".to_owned()),
                },
                _ => return Err(format!("curve: {parts:?}")),
            },
            _ => return Err(format!("curve: {inner:?}")),
        },
        Node::Call("group", points) => ("group", String::new(), samples(points)?),
        Node::Call("line", points) => ("line", String::new(), samples(points)?),
        Node::Call("vector", points) => ("vector", String::new(), samples(points)?),
        Node::Atom(p) => ("point", String::new(), vec![sample(p)?]),
        Node::Call(..) => return Err(format!("object: {object:?}")),
    };
    Ok(Primitive {
        kind,
        attr,
        legend: legend_text,
        function,
        runs: vec![run],
    })
}

/// giac's primitives in its printed `string(…)`: quotes removed, doubled
/// quotes undone; one `pnt(pnt[…])`, a list of them, or several cut by
/// commas; the `gl_* = …` equations of a list skipped (§2.4: the view is
/// ours). The runs of one curve, printed as consecutive curves of the same
/// function and attribute, are joined.
fn primitives(printed: &str) -> Result<Vec<Primitive>, String> {
    let text = printed
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .ok_or_else(|| format!("not a string: {printed}"))?
        .replace("\"\"", "\"");
    let items: Vec<&str> = match node(&text) {
        Node::Call("", _) => split(&text[1..text.len() - 1]),
        _ => split(&text),
    };
    let mut found: Vec<Primitive> = Vec::new();
    for item in items {
        match node(item) {
            Node::Atom(a) if a.contains('=') => {}
            Node::Call("pnt", inner) => match &inner[..] {
                [Node::Call("pnt", parts)] => {
                    let p = primitive(parts)?;
                    match found.last_mut() {
                        Some(last)
                            if p.kind == "curve"
                                && last.kind == "curve"
                                && last.function == p.function
                                && last.attr == p.attr
                                && last.legend == p.legend =>
                        {
                            last.runs.extend(p.runs);
                        }
                        _ => found.push(p),
                    }
                }
                _ => return Err(format!("pnt: {inner:?}")),
            },
            other => return Err(format!("not a primitive: {other:?}")),
        }
    }
    Ok(found)
}

/// One part of our sample: the ball's midpoint and radius as doubles (a
/// midpoint beyond `f64` is ±infinity).
#[derive(Clone, Copy, Debug)]
struct Part {
    mid: f64,
    rad: f64,
}

/// Our sample: `(re, im)`.
type Point = (Part, Part);

/// Our curve: `GraphicCurve[attr, legend, runs]`.
#[derive(Debug)]
struct Curve {
    attr: i64,
    legend: String,
    runs: Vec<Vec<Point>>,
}

/// The part of a real ball.
macro_rules! part {
    ($b:expr) => {
        Part {
            mid: $b.mid().to_f64(),
            rad: $b.rad().to_float().map_or(f64::INFINITY, |r| r.to_f64()),
        }
    };
}

/// A sample of ours: a `ComplexBall`, or a `Ball` when `im` is exactly 0.
fn point(z: &Expr) -> Result<Point, String> {
    match z.view() {
        View::Ball(b) => Ok((part!(b), Part { mid: 0.0, rad: 0.0 })),
        View::ComplexBall(z) => Ok((part!(z.re()), part!(z.im()))),
        _ => Err(format!("not a sample: {z:?}")),
    }
}

/// Our `Graphic[command, view, items]`: its view and curves.
fn graphic(input: &str) -> Result<(Expr, Vec<Curve>), String> {
    let g = ours(input).map_err(|e| format!("ours: {e}"))?;
    if g.head().and_then(Expr::as_symbol) != Some(Symbol::GRAPHIC) || g.args().len() != 3 {
        return Err(format!("not a graphic: {g:?}"));
    }
    let mut curves = Vec::new();
    for item in g.args()[2].args() {
        let args = item.args();
        if item.head().and_then(Expr::as_symbol) != Some(Symbol::GRAPHIC_CURVE) || args.len() != 3 {
            return Err(format!("not a curve: {item:?}"));
        }
        let attr = args[0]
            .as_i64()
            .ok_or_else(|| format!("attribute: {:?}", args[0]))?;
        let legend = args[1]
            .as_str()
            .ok_or_else(|| format!("legend: {:?}", args[1]))?
            .to_owned();
        let runs = args[2]
            .args()
            .iter()
            .map(|run| run.args().iter().map(point).collect())
            .collect::<Result<Vec<Vec<Point>>, String>>()?;
        curves.push(Curve { attr, legend, runs });
    }
    Ok((g.args()[1].clone(), curves))
}

/// giac's 12-digit `g` inside our ball widened by `5e-12·max(1, |g|)`
/// (C0100); giac's `infinity` against a part beyond `f64` (§2.3).
fn agrees(g: f64, p: Part) -> bool {
    if g.is_infinite() {
        return p.mid.is_infinite() && p.mid.is_sign_positive() == g.is_sign_positive();
    }
    (g - p.mid).abs() <= p.rad + 5e-12 * g.abs().max(1.0)
}

/// What differs between giac's primitives and our curves, by §9: kind, run
/// structure, attribute, legend, samples by parts (C0010).
fn differences(theirs: &[Primitive], mine: &[Curve]) -> Vec<String> {
    if theirs.len() != mine.len() {
        return vec![format!("{} curves, giac's {}", mine.len(), theirs.len())];
    }
    let mut wrong = Vec::new();
    for (k, (t, m)) in theirs.iter().zip(mine).enumerate() {
        if t.kind != "curve" {
            wrong.push(format!("curve {k}: giac's is a {}", t.kind));
        }
        if t.attr != m.attr {
            wrong.push(format!("curve {k}: attr {}, giac's {}", m.attr, t.attr));
        }
        if t.legend != m.legend {
            wrong.push(format!(
                "curve {k}: legend {:?}, giac's {:?}",
                m.legend, t.legend
            ));
        }
        let tl: Vec<usize> = t.runs.iter().map(Vec::len).collect();
        let ml: Vec<usize> = m.runs.iter().map(Vec::len).collect();
        if tl != ml {
            wrong.push(format!("curve {k}: runs {ml:?}, giac's {tl:?}"));
            continue;
        }
        for (g, o) in t.runs.iter().flatten().zip(m.runs.iter().flatten()) {
            if !agrees(g.0, o.0) || !agrees(g.1, o.1) {
                wrong.push(format!("curve {k}: sample {o:?}, giac's {g:?}"));
            }
        }
    }
    wrong
}

/// One uniform row: giac's primitives, their run lengths as probed, and
/// ours against them.
fn compare(giac: &Giac, input: &str, probed: &[&[usize]]) -> Result<(), String> {
    let printed = giac
        .eval(&format!("string({input})"))
        .map_err(|e| format!("giac: {e}"))?;
    let theirs = primitives(&printed).map_err(|e| format!("giac's {printed}: {e}"))?;
    let lengths: Vec<Vec<usize>> = theirs
        .iter()
        .map(|p| p.runs.iter().map(Vec::len).collect())
        .collect();
    let mut wrong = Vec::new();
    if lengths != probed {
        wrong.push(format!("giac's runs {lengths:?}, probed {probed:?}"));
    }
    let (_, mine) = graphic(input)?;
    wrong.extend(differences(&theirs, &mine));
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("; "))
    }
}

/// Each `(input, giac's run lengths per curve)` against giac (C0040).
fn check(rows: &[(&str, &[&[usize]])]) {
    let Some(giac) = giac() else {
        return;
    };
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(input, probed)| {
            compare(giac, input, probed)
                .err()
                .map(|e| format!("{input}: {e}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Uniform rows (§2.1), run lengths from the probes
/// (crates/cas-core/proto/plot/p1.out, p2.out; .run/2.6/probes/t3c2.out):
/// a polynomial, `1/x` with a sample on its pole (two runs), `sqrt` and
/// `ln` leaving the reals, `exp` past `f64` (giac's `800.0+infinity*i`),
/// a list (attributes 56 and 57), `nstep`, and `xstep = 0.3`'s accumulated
/// abscissas (`nstep = int(2/0.3 + .5) = 7`).
#[test]
fn uniform() {
    check(&[
        ("plotfunc(x^3-2*x,x=-2..2,xstep=0.5)", &[&[9]]),
        ("plotfunc(1/x,x=-1..1,xstep=0.25)", &[&[4, 4]]),
        ("plotfunc(sqrt(x),x=-2..2,xstep=0.5)", &[&[5]]),
        ("plotfunc(ln(x),x=-2..2,nstep=8)", &[&[4]]),
        ("plotfunc(exp(x),x=0..800,xstep=400)", &[&[3]]),
        ("plotfunc([x^2,x^3],x=-1..1,xstep=0.5)", &[&[5], &[5]]),
        ("plotfunc(x^2,x=-1..1,nstep=4)", &[&[5]]),
        ("plotfunc(x^2,x=-1..1,xstep=0.3)", &[&[8]]),
    ]);
}

/// giac's other names for `plotfunc`, and `plot`, in forms where giac
/// steps: `plot(f,x,a,b,xstep=)` steps where `plotfunc(f,x,a,b,xstep=)`
/// ignores `xstep` (.run/2.6/probes/t3c1b.out:1), so that form is not a
/// row; `DrawInv` steps only without a range (t3c1.out:14-18), so it is a
/// class 4 row of [`adaptive_defaults`].
#[test]
fn commands() {
    check(&[
        ("plot(x^2,x=-1..1,xstep=0.5)", &[&[5]]),
        ("plot(x^2,x,-1,1,xstep=1)", &[&[3]]),
        ("funcplot(x^2,x=-1..1,xstep=1)", &[&[3]]),
        ("DrawFunc(x^2,x=-1..1,xstep=1)", &[&[3]]),
        ("Graph(x^2,x=-1..1,xstep=1)", &[&[3]]),
    ]);
}

/// giac's abscissas under `xstep = h` over `lo .. hi` (§2.1):
/// `nstep = int((hi-lo)/h + .5)`, `step = (hi-lo)/nstep`, accumulated
/// while `x < hi + step/2`.
fn grid(lo: f64, hi: f64, h: f64) -> Vec<f64> {
    let step = (hi - lo) / ((hi - lo) / h + 0.5).trunc();
    let mut xs = Vec::new();
    let mut x = lo;
    while x < hi + step / 2.0 {
        xs.push(x);
        x += step;
    }
    xs
}

/// The single curve of `input`, or why not.
fn one_curve(input: &str) -> Result<(Expr, Curve), String> {
    let (view, mut curves) = graphic(input)?;
    if curves.len() != 1 {
        return Err(format!("{} curves", curves.len()));
    }
    Ok((view, curves.remove(0)))
}

/// Our abscissas, one run after the other, against giac's grid, and every
/// ordinate `f(x)` and finite.
fn on_grid(curve: &Curve, grid: &[f64], f: fn(f64) -> f64, wrong: &mut Vec<String>) {
    let points: Vec<&Point> = curve.runs.iter().flatten().collect();
    if points.len() != grid.len() {
        wrong.push(format!("{} samples, the grid {}", points.len(), grid.len()));
        return;
    }
    for (&&(x, y), &g) in points.iter().zip(grid) {
        let finite = [x.mid, x.rad, y.mid, y.rad].iter().all(|v| v.is_finite());
        if !finite || !agrees(g, x) || !agrees(f(x.mid), y) {
            wrong.push(format!("sample {:?} at {g}", (x, y)));
        }
    }
}

/// Each `(input, failures)` as one report.
fn report(failures: Vec<(&str, Vec<String>)>) {
    let wrong: Vec<String> = failures
        .into_iter()
        .filter(|(_, w)| !w.is_empty())
        .map(|(input, w)| format!("{input}: {}", w.join("; ")))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A class 1 row: `xstep = step` over `lo .. hi`, `f`, and whether `f` is
/// continuous on the closed `[a, b]`.
struct Jump {
    input: &'static str,
    lo: f64,
    hi: f64,
    step: f64,
    f: fn(f64) -> f64,
    continuous: fn(f64, f64) -> bool,
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// Class 1, jump splits (§9): giac's `4|dy| > ymax-ymin` guess against our
/// enclosure; giac joins `sign` and `floor` across their jumps (p2.out:3,
/// t3c2.out:9-10) and splits `tan` at its poles, as ours. Ours: the runs
/// split exactly at the discontinuities in the window (no run straddles
/// one, every split has one), every sample finite, on giac's grid and on
/// the function.
#[test]
fn jump_splits() {
    let rows = [
        Jump {
            input: "plotfunc(sign(x),x=-1..1,xstep=0.5)",
            lo: -1.0,
            hi: 1.0,
            step: 0.5,
            f: sign,
            continuous: |a, b| (a > 0.0 && b > 0.0) || (a < 0.0 && b < 0.0),
        },
        Jump {
            input: "plotfunc(floor(x),x=-2..2,xstep=0.3)",
            lo: -2.0,
            hi: 2.0,
            step: 0.3,
            f: f64::floor,
            continuous: |a, b| (a.floor() - b.floor()).abs() < 0.5,
        },
        Jump {
            input: "plotfunc(tan(x),x=-2..2,xstep=0.5)",
            lo: -2.0,
            hi: 2.0,
            step: 0.5,
            f: f64::tan,
            continuous: |a, b| {
                let pole = |x: f64| (x / std::f64::consts::PI - 0.5).floor();
                (pole(a) - pole(b)).abs() < 0.5
            },
        },
    ];
    let failures = rows
        .iter()
        .map(|row| {
            let mut wrong = Vec::new();
            match one_curve(row.input) {
                Err(e) => wrong.push(e),
                Ok((_, curve)) => {
                    on_grid(&curve, &grid(row.lo, row.hi, row.step), row.f, &mut wrong);
                    for run in &curve.runs {
                        for w in run.windows(2) {
                            if !(row.continuous)(w[0].0.mid, w[1].0.mid) {
                                wrong.push(format!(
                                    "a run straddles a jump in [{}, {}]",
                                    w[0].0.mid, w[1].0.mid
                                ));
                            }
                        }
                    }
                    for pair in curve.runs.windows(2) {
                        let (Some(a), Some(b)) = (pair[0].last(), pair[1].first()) else {
                            wrong.push("an empty run".to_owned());
                            continue;
                        };
                        if (row.continuous)(a.0.mid, b.0.mid) {
                            wrong.push(format!(
                                "a split with no jump in [{}, {}]",
                                a.0.mid, b.0.mid
                            ));
                        }
                    }
                }
            }
            (row.input, wrong)
        })
        .collect();
    report(failures);
}

/// Class 2, linear to segment (§2.5, §9): giac answers a segment
/// (`plotfunc(2*x+1,x=-1..1,xstep=0.5)`: `pnt(pnt[group[-1.0-i,1.0+3.0*i],
/// 56])`, t3c2.out:3; `[x,x^2]`'s `x`: `group[-1.0-i,1.0+i]`, p1.out:8);
/// ours samples it like any function. Ours: `(input, lo, hi, xstep, the
/// line's curve, curves, the line)`, every sample on giac's grid and on
/// the line, one run.
#[test]
fn linear_segments() {
    type Row = (&'static str, f64, f64, f64, usize, usize, fn(f64) -> f64);
    let rows: [Row; 2] = [
        (
            "plotfunc(2*x+1,x=-1..1,xstep=0.5)",
            -1.0,
            1.0,
            0.5,
            0,
            1,
            |x| 2.0 * x + 1.0,
        ),
        (
            "plotfunc([x,x^2],x=-1..1,xstep=1)",
            -1.0,
            1.0,
            1.0,
            0,
            2,
            |x| x,
        ),
    ];
    let failures = rows
        .iter()
        .map(|&(input, lo, hi, step, k, count, f)| {
            let mut wrong = Vec::new();
            match graphic(input) {
                Err(e) => wrong.push(e),
                Ok((_, curves)) if curves.len() != count => {
                    wrong.push(format!("{} curves", curves.len()));
                }
                Ok((_, curves)) => {
                    let line = &curves[k];
                    if line.runs.len() != 1 {
                        wrong.push(format!("{} runs", line.runs.len()));
                    }
                    if line.attr != 56 {
                        wrong.push(format!("attr {}", line.attr));
                    }
                    on_grid(line, &grid(lo, hi, step), f, &mut wrong);
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Class 4, adaptive defaults (§2.2, §9): no step option. Ours: giac's
/// default window `-5 .. 5` (the first and last abscissas, and `plotfunc`'s
/// `gl_x`), one run, increasing abscissas, at most 2001 samples, `f` at
/// every one (point evaluation). `DrawInv(x^2)` samples `x^2 + i*x`; giac
/// steps it uniformly, 402 samples (t3c1.out:14).
#[test]
fn adaptive_defaults() {
    type Row = (&'static str, bool, fn(f64) -> f64);
    let rows: [Row; 2] = [
        ("plotfunc(sin(x),x)", false, f64::sin),
        ("DrawInv(x^2)", true, |x| x * x),
    ];
    let failures = rows
        .iter()
        .map(|&(input, inverse, f)| {
            let mut wrong = Vec::new();
            match one_curve(input) {
                Err(e) => wrong.push(e),
                Ok((view, curve)) => {
                    if curve.runs.len() != 1 {
                        wrong.push(format!("{} runs", curve.runs.len()));
                    }
                    let points: Vec<(Part, Part)> = curve
                        .runs
                        .iter()
                        .flatten()
                        .map(|&(re, im)| if inverse { (im, re) } else { (re, im) })
                        .collect();
                    if !(101..=2001).contains(&points.len()) {
                        wrong.push(format!("{} samples", points.len()));
                    }
                    let ends = points.first().zip(points.last());
                    if ends.map(|(a, b)| (a.0.mid, b.0.mid)) != Some((-5.0, 5.0)) {
                        wrong.push(format!("window {ends:?}"));
                    }
                    if !points.windows(2).all(|w| w[0].0.mid < w[1].0.mid) {
                        wrong.push("abscissas not increasing".to_owned());
                    }
                    for &(x, y) in &points {
                        if !agrees(f(x.mid), y) {
                            wrong.push(format!("{y:?} at {x:?}"));
                        }
                    }
                    if !inverse {
                        let gl_x = view.args().first();
                        let ok = gl_x.is_some_and(|e| {
                            e.args().first().and_then(Expr::as_symbol) == Some(Symbol::GL_X)
                                && e.args().get(1).is_some_and(|r| {
                                    r.args().iter().map(Expr::as_i64).collect::<Vec<_>>()
                                        == [Some(-5), Some(5)]
                                })
                        });
                        if !ok {
                            wrong.push(format!("gl_x {gl_x:?}"));
                        }
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}
