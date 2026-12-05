//! Plots against giac (CAS-721, CAS-722, CAS-DOC-63 §1, §2, §9): giac's
//! `string(…)` decoded into primitives (kind, attribute word, legend, runs
//! of samples) and view equations, ours read through the `Graphic`
//! expression, never through our printed text. Uniform rows (`xstep`,
//! `nstep`, `tstep`) compare sample by sample; the departure rows check
//! ours only (C0044), each naming its class of §9.

use cas_core::{Expr, Symbol, View};
use cas_giac::{Giac, ours};
use proptest::prelude::*;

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

/// The fill bit of an attribute word.
const FILL: i64 = 1 << 30;

/// A view equation of giac's: `axes=3` as `("axes", [3])`,
/// `gl_y=((-1.0) .. 1.0)` as `("gl_y", [-1, 1])`.
type Equation = (String, Vec<f64>);

/// `name=value` or `name=(a .. b)`, parentheses dropped.
fn equation(text: &str) -> Result<Equation, String> {
    let (name, value) = text
        .split_once('=')
        .ok_or_else(|| format!("not an equation: {text:?}"))?;
    let value = value.replace(['(', ')'], "");
    let values = value
        .split("..")
        .map(|v| number(v.trim()))
        .collect::<Result<Vec<f64>, String>>()?;
    Ok((name.trim().to_owned(), values))
}

/// One primitive of giac's printed form.
#[derive(Debug)]
struct Primitive {
    /// `curve`, `group` (a segment or polyline), `polygon` (a filled
    /// `group` closed by repeating its first point, the repeat dropped),
    /// `line` (two points an infinite line, more a polyline), `vector`,
    /// `point` or `label` (a point whose attribute is `[word, "L", "L"]`),
    /// `arc` (plotproba's `circle`, no runs; a pie's `circle(pnt[[c1, c2],
    /// a0, a1])`, one run `[centre, radius, a0, a1]`), `point3d` (`point[x,
    /// y, z]`, one run of the three), `curve3d`, `segment3d` or `vector3d`
    /// (one run of 3D points, three samples a point) or `surface` (a
    /// `hypersurface`, no runs: `ranges` and `rows`).
    kind: &'static str,
    /// The attribute word, `--2147483648` read as `2^31`.
    attr: i64,
    legend: String,
    /// The function a curve records (`x+i*x^2`, as its tree), to join its
    /// runs.
    function: String,
    runs: Vec<Vec<Sample>>,
    /// A surface's `[u0, v0, u1, v1]` (giac's `[umin, vmin], [umax, vmax]`).
    ranges: Vec<f64>,
    /// A surface's rows of samples `[x, y, z]`, the first parameter outer.
    rows: Vec<Vec<[Sample; 3]>>,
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

/// A number of giac's: a decimal, `infinity` or `pi` (plotarea's ends).
fn number(s: &str) -> Result<f64, String> {
    match s {
        "infinity" => return Ok(f64::INFINITY),
        "pi" => return Ok(std::f64::consts::PI),
        _ => {}
    }
    s.parse().map_err(|_| format!("not a number: {s:?}"))
}

/// A sample as giac prints it: `a`, `a+b*i`, `a-i`, `b*i`, `i`,
/// `a+infinity*i`, or an exact `(a+b*i)/d` (plotarea's vertices,
/// p9.out:5).
fn sample(text: &str) -> Result<Sample, String> {
    if let Some((inner, d)) = text.strip_prefix('(').and_then(|t| t.split_once(")/")) {
        let ((re, im), d) = (sample(inner)?, number(d)?);
        return Ok((re / d, im / d));
    }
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

/// A sample, or an exact value [`sample`] does not read (a pie's angles
/// `2*pi*6/23`, its label points `exp(i*…)`, `5+exp(…)`,
/// `sqrt(2)/2+i*sqrt(2)/2`) through libgiac's `evalf` (CAS-DOC-63 §9).
fn exact(text: &str) -> Result<Sample, String> {
    sample(text).or_else(|_| {
        let giac = Giac::shared().ok_or("libgiac is missing")?;
        let value = giac
            .eval(&format!("evalf({text})"))
            .map_err(|e| format!("giac: {e}"))?;
        sample(&value)
    })
}

/// giac's attribute word: an integer, `--n` read as `n` (`hidden_name`'s
/// `--2147483648` is 2^31), a negative one as its 32-bit word.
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

/// The samples of a `group[…]`'s items, exact ones (`i/16`, plotcdf's,
/// stats3.out:7) through [`exact`].
fn samples(items: &[Node<'_>]) -> Result<Vec<Sample>, String> {
    items
        .iter()
        .map(|n| match n {
            Node::Atom(s) => exact(s),
            Node::Call(..) => Err(format!("not a sample: {n:?}")),
        })
        .collect()
}

/// `point[x, y, z]`'s coordinates (a complex `z`, `infinity`, s3d2.out:17-18).
fn point3(coords: &[Node<'_>]) -> Result<[Sample; 3], String> {
    match coords {
        [Node::Atom(x), Node::Atom(y), Node::Atom(z)] => Ok([sample(x)?, sample(y)?, sample(z)?]),
        _ => Err(format!("point: {coords:?}")),
    }
}

/// Whether `items` are 3D points `point[x, y, z]`, at least one.
fn space(items: &[Node<'_>]) -> bool {
    !items.is_empty() && items.iter().all(|n| matches!(n, Node::Call("point", _)))
}

/// The coordinates of [`space`] points, flat, three samples a point.
fn points3(items: &[Node<'_>]) -> Result<Vec<Sample>, String> {
    let mut flat = Vec::new();
    for n in items {
        match n {
            Node::Call("point", coords) => flat.extend(point3(coords)?),
            _ => return Err(format!("not a point: {n:?}")),
        }
    }
    Ok(flat)
}

/// `hypersurface(group[pnt[[f…], [u, v], [u0, v0], [u1, v1],
/// group[group[point[x, y, z], …], …]], equation | undef, vars])`'s ranges
/// `[u0, v0, u1, v1]` and rows (CAS-DOC-63 §9, s3d.out:2, s3d3.out:4), as
/// the `surface` primitive of `attr` and `legend`.
fn hypersurface(inner: &[Node<'_>], attr: i64, legend: String) -> Result<Primitive, String> {
    // giac prints the equation and variables inside the group:
    // `hypersurface(group[pnt[…], z-f, [x, y, z]])` (s3d.out:2).
    let [Node::Call("group", group)] = inner else {
        return Err(format!("hypersurface: {inner:?}"));
    };
    let [Node::Call("pnt", parts), _, _] = &group[..] else {
        return Err(format!("hypersurface: {group:?}"));
    };
    let [
        _,
        _,
        Node::Call("", lo),
        Node::Call("", hi),
        Node::Call("group", rows),
    ] = &parts[..]
    else {
        return Err(format!("hypersurface: {parts:?}"));
    };
    let ranges = lo
        .iter()
        .chain(hi)
        .map(|n| match n {
            Node::Atom(s) => number(s),
            Node::Call(..) => Err(format!("range: {n:?}")),
        })
        .collect::<Result<Vec<f64>, String>>()?;
    let point = |p: &Node<'_>| match p {
        Node::Call("point", coords) => point3(coords),
        _ => Err(format!("not a point: {p:?}")),
    };
    let rows = rows
        .iter()
        .map(|r| match r {
            Node::Call("group", points) => points.iter().map(point).collect(),
            _ => Err(format!("not a row: {r:?}")),
        })
        .collect::<Result<Vec<Vec<[Sample; 3]>>, String>>()?;
    Ok(Primitive {
        kind: "surface",
        attr,
        legend,
        function: String::new(),
        runs: Vec::new(),
        ranges,
        rows,
    })
}

/// The kind, function and run of `curve(…)`'s items.
fn curve(inner: &[Node<'_>]) -> Result<(&'static str, String, Vec<Sample>), String> {
    match inner {
        [Node::Call("group", parts)] => match &parts[..] {
            [Node::Call("pnt", param), Node::Call("group", points)] => match param.first() {
                Some(f) => Ok(("curve", format!("{f:?}"), samples(points)?)),
                None => Err("curve without function".to_owned()),
            },
            // A space curve as the parser reads `curve(group[pnt[[x, y, z], t,
            // t0, t1, group[point[…], …]]], undef)` (s3d.out:8): the `undef`
            // lands inside the group (oracle jobs 144071176096, 144076308653).
            [Node::Call("pnt", param), Node::Atom("undef")] => {
                match (param.first(), param.last()) {
                    (Some(f), Some(Node::Call("group", points))) if space(points) => {
                        Ok(("curve3d", format!("{f:?}"), points3(points)?))
                    }
                    _ => Err(format!("curve: {param:?}")),
                }
            }
            _ => Err(format!("curve: {parts:?}")),
        },
        // A space curve `curve(group[pnt[[x, y, z], t, t0, t1,
        // group[point[…], …]]], undef)` (s3d.out:8).
        [Node::Call("group", parts), _] => match &parts[..] {
            [Node::Call("pnt", param)] => match (param.first(), param.last()) {
                (Some(f), Some(Node::Call("group", points))) if space(points) => {
                    Ok(("curve3d", format!("{f:?}"), points3(points)?))
                }
                _ => Err(format!("curve: {param:?}")),
            },
            _ => Err(format!("curve: {parts:?}")),
        },
        _ => Err(format!("curve: {inner:?}")),
    }
}

/// The word and legend of giac's attribute slot.
fn attribute(attr: &Node<'_>) -> Result<(i64, String), String> {
    Ok(match attr {
        Node::Atom(a) => (word(a)?, String::new()),
        // `[word]` (`color=[red]` on one curve, giac keeps the list) or
        // `[word, legend, legend]` (legend(1+i,"A",quadrant2)); a list of
        // several words (`frame_2d(color=[red,blue])`) is no row's.
        Node::Call("", parts) => match &parts[..] {
            [Node::Atom(a)] => (word(a)?, String::new()),
            [Node::Atom(a), l, ..] => (word(a)?, legend(l)?),
            _ => return Err(format!("attribute list: {parts:?}")),
        },
        // giac's texture form `color([word, legend, [gl_texture, file]])`
        // (s3d2.out:8, s3d4.out:8-9): the word and that legend.
        Node::Call("color", inner) => match &inner[..] {
            [Node::Call("", parts)] => match &parts[..] {
                [Node::Atom(a), l, Node::Call("", t)]
                    if matches!(t.first(), Some(Node::Atom("gl_texture"))) =>
                {
                    (word(a)?, legend(l)?)
                }
                _ => return Err(format!("texture: {parts:?}")),
            },
            _ => return Err(format!("attribute: {attr:?}")),
        },
        Node::Call(..) => return Err(format!("attribute: {attr:?}")),
    })
}

/// The primitive of `pnt[object, attr, legend]`'s items.
fn primitive(items: &[Node<'_>]) -> Result<Primitive, String> {
    let [object, attr, rest @ ..] = items else {
        return Err(format!("pnt without attribute: {items:?}"));
    };
    // A list `[word, "", ""]` with empty legends (boxwhisker's point at
    // max, stats.out:8) is a point, not a label.
    let labelled = matches!(attr, Node::Call("", parts)
        if parts.len() > 1 && !matches!(parts[1], Node::Atom("\"\"")));
    let (attr, mut legend_text) = attribute(attr)?;
    if let Some(l) = rest.first() {
        legend_text = match l {
            // plotcontour's level, a number (p9.out:19-23).
            Node::Atom(s) if !s.starts_with('"') => (*s).to_owned(),
            _ => legend(l)?,
        };
    }
    if let Node::Call("hypersurface", inner) = object {
        return hypersurface(inner, attr, legend_text);
    }
    let (kind, function, run) = match object {
        Node::Call("curve", inner) => curve(inner)?,
        // frame_3d's `vector[point[…], point[…]]` and `[point[…], point[…]]`
        // (s3d2.out:1).
        Node::Call(f @ ("vector" | ""), points) if space(points) => (
            if *f == "vector" {
                "vector3d"
            } else {
                "segment3d"
            },
            String::new(),
            points3(points)?,
        ),
        // A filled group whose last point repeats its first: a polygon
        // (plotspectrum's bars; plotarea's, a `group` or a plain list;
        // histogram's and bar_plot's, a `line`), closed implicitly as ours.
        Node::Call("group" | "" | "line", points)
            if attr & FILL != 0
                && points.len() > 3
                && matches!((&points[0], points.last()),
                    (Node::Atom(a), Some(Node::Atom(b))) if a == b) =>
        {
            let mut run = samples(points)?;
            run.pop();
            ("polygon", String::new(), run)
        }
        // A bare list of points is a polyline (polygonplot's
        // `pnt(pnt[[a,b,c],0,""])`, stats.out:12).
        Node::Call("group" | "", points) => ("group", String::new(), samples(points)?),
        Node::Call("line", points) => ("line", String::new(), samples(points)?),
        Node::Call("vector", points) => ("vector", String::new(), samples(points)?),
        // A pie's sector `circle(pnt[[c1, c2], a0, a1])`, the circle on the
        // diameter [c1, c2] (stats.out:18): centre, radius and angles.
        Node::Call("circle", inner) => match &inner[..] {
            [Node::Call("pnt", parts)] => match &parts[..] {
                [Node::Call("", ends), Node::Atom(a0), Node::Atom(a1)] => match &ends[..] {
                    [Node::Atom(c1), Node::Atom(c2)] => {
                        let (c1, c2) = (exact(c1)?, exact(c2)?);
                        let centre = (f64::midpoint(c1.0, c2.0), f64::midpoint(c1.1, c2.1));
                        let radius = (c2.0 - c1.0).hypot(c2.1 - c1.1) / 2.0;
                        let run = vec![centre, (radius, 0.0), exact(a0)?, exact(a1)?];
                        ("arc", String::new(), run)
                    }
                    _ => return Err(format!("circle: {ends:?}")),
                },
                // plotproba's transition arc `circle(pnt[group[…], 0, 0.6,
                // 2])` (p10.out:19): its geometry is class 5, not read.
                _ => ("arc", String::new(), Vec::new()),
            },
            _ => return Err(format!("circle: {inner:?}")),
        },
        Node::Call("point", coords) => ("point3d", String::new(), point3(coords)?.to_vec()),
        Node::Atom(p) if labelled => ("label", String::new(), vec![exact(p)?]),
        Node::Atom(p) => ("point", String::new(), vec![exact(p)?]),
        // A pie label's exact position `exp(i*(…))` (stats.out:18).
        Node::Call(f, args) if !f.is_empty() && args.iter().all(|a| matches!(a, Node::Atom(_))) => {
            let args: Vec<&str> = args
                .iter()
                .filter_map(|a| match a {
                    Node::Atom(s) => Some(*s),
                    Node::Call(..) => None,
                })
                .collect();
            let p = exact(&format!("{f}({})", args.join(",")))?;
            (
                if labelled { "label" } else { "point" },
                String::new(),
                vec![p],
            )
        }
        Node::Call(..) => return Err(format!("object: {object:?}")),
    };
    Ok(Primitive {
        kind,
        attr,
        legend: legend_text,
        function,
        runs: vec![run],
        ranges: Vec::new(),
        rows: Vec::new(),
    })
}

/// giac's primitives and view equations in its printed `string(…)`: quotes
/// removed, doubled quotes undone; one `pnt(pnt[…])`, a list of them, or
/// several cut by commas; the equations (`axes=3`, `gl_x=(0.0 .. 1.0)`)
/// apart. The runs of one curve, printed as consecutive curves of the same
/// function and attribute, are joined.
fn primitives(printed: &str) -> Result<(Vec<Primitive>, Vec<Equation>), String> {
    let text = printed
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .ok_or_else(|| format!("not a string: {printed}"))?
        .replace("\"\"", "\"");
    let mut items: Vec<&str> = match node(&text) {
        Node::Call("", _) => split(&text[1..text.len() - 1]),
        _ => split(&text),
    };
    // A field's `group[pnt(…), …]` holds primitives (plotfield, p10.out:8).
    let mut k = 0;
    while k < items.len() {
        match items[k]
            .strip_prefix("group[")
            .and_then(|t| t.strip_suffix(']'))
        {
            Some(inner) if inner.starts_with("pnt(") => {
                items.splice(k..=k, split(inner));
            }
            _ => k += 1,
        }
    }
    let mut found: Vec<Primitive> = Vec::new();
    let mut view = Vec::new();
    for item in items {
        match node(item) {
            Node::Atom(a) if a.contains('=') => view.push(equation(a)?),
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
    Ok((found, view))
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

/// Our item: `GraphicCurve[attr, legend, runs]` (kind `curve`), or a
/// primitive's points as one run: `GraphicSegment`, `GraphicLine`,
/// `GraphicVector[attr, legend, z1, z2]` (`segment`, `line`, `vector`),
/// `GraphicPoint[attr, legend, z]` (`point`), `GraphicText[attr, text, z]`
/// (`text`, the text as legend), `GraphicPolygon[attr, legend, {z…}]`
/// (`polygon`), `GraphicArc[attr, legend, centre, radius, a0, a1]` (`arc`,
/// one run of the four, read by head name); `GraphicCurve3D[attr, legend,
/// runs]` (`curve3d`), `GraphicSegment3D`, `GraphicVector3D[attr, legend,
/// p1, p2]` (`segment3d`, `vector3d`), a point `{x, y, z}` as three samples
/// of zero imaginary part (read by head name); `GraphicSurface[attr, legend,
/// ranges, rows, holes]` (`surface`, no runs, read by [`surfaces`]).
#[derive(Debug)]
struct Item {
    kind: &'static str,
    attr: i64,
    legend: String,
    runs: Vec<Vec<Point>>,
    /// A surface's `[u0, u1, v0, v1]`.
    ranges: Vec<Part>,
    /// A surface's rows of samples `[x, y, z]`, `None` a hole.
    rows: Vec<Vec<Option<[Part; 3]>>>,
    /// A surface's dropped cells, flat `[i0, j0, i1, j1, …]`.
    holes: Vec<i64>,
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

/// A sample of ours: a `ComplexBall`, or a `Ball` when `im` is exactly 0;
/// an exact number (the statistics plots' exact geometry, §15) as parts
/// of radius 0.
fn point(z: &Expr) -> Result<Point, String> {
    match z.view() {
        View::ComplexBall(z) => Ok((part!(z.re()), part!(z.im()))),
        View::Complex(c) => exact_part(&c.re().to_string())
            .zip(exact_part(&c.im().to_string()))
            .ok_or_else(|| format!("not a sample: {z:?}")),
        _ => value(z)
            .map(|p| (p, Part { mid: 0.0, rad: 0.0 }))
            .ok_or_else(|| format!("not a sample: {z:?}")),
    }
}

/// An exact number printed `a` or `a/b` as a part of radius 0.
fn exact_part(text: &str) -> Option<Part> {
    let (a, b) = text.split_once('/').unwrap_or((text, "1"));
    Some(Part {
        mid: a.parse::<f64>().ok()? / b.parse::<f64>().ok()?,
        rad: 0.0,
    })
}

/// The points of `zs`.
fn points(zs: &[Expr]) -> Result<Vec<Point>, String> {
    zs.iter().map(point).collect()
}

/// Our 3D points `{x, y, z}` (balls, or exact as `frame_3d`'s, CAS-DOC-63
/// §13), flat as giac's: three real samples a point.
fn space_points(ps: &[Expr]) -> Result<Vec<Point>, String> {
    let mut flat = Vec::new();
    for p in ps {
        let (Some(Symbol::LIST), [x, y, z]) = (p.head().and_then(Expr::as_symbol), p.args()) else {
            return Err(format!("not a 3D point: {p:?}"));
        };
        for c in [x, y, z] {
            let part = value(c).ok_or_else(|| format!("not a coordinate: {c:?}"))?;
            flat.push((part, Part { mid: 0.0, rad: 0.0 }));
        }
    }
    Ok(flat)
}

/// Our `Graphic[command, view, items]`: its view and items.
fn graphic(input: &str) -> Result<(Expr, Vec<Item>), String> {
    let g = ours(input).map_err(|e| format!("ours: {e}"))?;
    if g.head().and_then(Expr::as_symbol) != Some(Symbol::GRAPHIC) || g.args().len() != 3 {
        return Err(format!("not a graphic: {g:?}"));
    }
    let mut items = Vec::new();
    for item in g.args()[2].args() {
        let args = item.args();
        let head = item.head().and_then(Expr::as_symbol);
        let kind = match head {
            Some(Symbol::GRAPHIC_CURVE) => "curve",
            Some(Symbol::GRAPHIC_SEGMENT) => "segment",
            Some(Symbol::GRAPHIC_LINE) => "line",
            Some(Symbol::GRAPHIC_VECTOR) => "vector",
            Some(Symbol::GRAPHIC_POINT) => "point",
            Some(Symbol::GRAPHIC_TEXT) => "text",
            Some(Symbol::GRAPHIC_POLYGON) => "polygon",
            Some(s) if s.name() == "GraphicArc" => "arc",
            Some(s) if s.name() == "GraphicCurve3D" => "curve3d",
            Some(s) if s.name() == "GraphicSegment3D" => "segment3d",
            Some(s) if s.name() == "GraphicVector3D" => "vector3d",
            _ => return Err(format!("not an item: {item:?}")),
        };
        let one = matches!(kind, "curve" | "curve3d" | "point" | "text" | "polygon");
        if args.len() < 3 || (one && args.len() != 3) || (kind == "arc" && args.len() != 6) {
            return Err(format!("{kind}: {item:?}"));
        }
        let attr = args[0]
            .as_i64()
            .ok_or_else(|| format!("attribute: {:?}", args[0]))?;
        let legend = args[1]
            .as_str()
            .ok_or_else(|| format!("legend: {:?}", args[1]))?
            .to_owned();
        let runs = match kind {
            "curve" => args[2]
                .args()
                .iter()
                .map(|run| points(run.args()))
                .collect::<Result<Vec<Vec<Point>>, String>>()?,
            "curve3d" => args[2]
                .args()
                .iter()
                .map(|run| space_points(run.args()))
                .collect::<Result<Vec<Vec<Point>>, String>>()?,
            "segment3d" | "vector3d" => vec![space_points(&args[2..])?],
            "polygon" => vec![points(args[2].args())?],
            _ => vec![points(&args[2..])?],
        };
        items.push(Item {
            kind,
            attr,
            legend,
            runs,
            ranges: Vec::new(),
            rows: Vec::new(),
            holes: Vec::new(),
        });
    }
    Ok((g.args()[1].clone(), items))
}

/// A view value of ours as a part: a ball, an integer or a rational.
fn value(e: &Expr) -> Option<Part> {
    match e.view() {
        View::Ball(b) => return Some(part!(b)),
        View::Integer(n) => return exact_part(&n.to_string()),
        View::Rational(q) => return exact_part(&q.to_string()),
        _ => {}
    }
    let n = i32::try_from(e.as_i64()?).ok()?;
    Some(Part {
        mid: f64::from(n),
        rad: 0.0,
    })
}

/// Our view equation named as giac prints it (`gl_x`, `gl_y`, `gl_z`,
/// `axes`, `gl_ortho`) or as given (`title`, `labels`, the other `gl_*` settings;
/// `gl_showaxes` is stored as `axes`).
fn view_entry<'a>(view: &'a Expr, name: &str) -> Option<&'a Expr> {
    let symbol = match name {
        "gl_x" => Symbol::GL_X,
        "gl_y" => Symbol::GL_Y,
        "gl_z" => Symbol::GL_Z,
        "axes" | "gl_showaxes" => Symbol::AXES,
        "title" => Symbol::TITLE,
        "labels" => Symbol::LABELS,
        "gl_ortho" => Symbol::GL_ORTHO,
        "gl_xtick" => Symbol::GL_XTICK,
        "gl_ytick" => Symbol::GL_YTICK,
        "gl_shownames" => Symbol::GL_SHOWNAMES,
        "gl_x_axis_unit" => Symbol::GL_X_AXIS_UNIT,
        "gl_y_axis_unit" => Symbol::GL_Y_AXIS_UNIT,
        "gl_x_axis_color" => Symbol::GL_X_AXIS_COLOR,
        "gl_y_axis_color" => Symbol::GL_Y_AXIS_COLOR,
        "gl_x_axis_name" => Symbol::GL_X_AXIS_NAME,
        "gl_y_axis_name" => Symbol::GL_Y_AXIS_NAME,
        "gl_ztick" => Symbol::GL_ZTICK,
        "gl_z_axis_unit" => Symbol::GL_Z_AXIS_UNIT,
        "gl_z_axis_color" => Symbol::GL_Z_AXIS_COLOR,
        "gl_z_axis_name" => Symbol::GL_Z_AXIS_NAME,
        "gl_quaternion" => Symbol::GL_QUATERNION,
        "gl_texture" => Symbol::GL_TEXTURE,
        _ => return None,
    };
    view.args().iter().find_map(|e| match e.args() {
        [lhs, rhs]
            if e.head().and_then(Expr::as_symbol) == Some(Symbol::EQUATION)
                && lhs.as_symbol() == Some(symbol) =>
        {
            Some(rhs)
        }
        _ => None,
    })
}

/// What differs between giac's view equations and ours.
fn view_differences(theirs: &[Equation], view: &Expr) -> Vec<String> {
    let mut wrong = Vec::new();
    for (name, values) in theirs {
        let Some(rhs) = view_entry(view, name) else {
            wrong.push(format!("no {name} in our view, giac's {values:?}"));
            continue;
        };
        let mine: Vec<Option<Part>> = if rhs.head().and_then(Expr::as_symbol) == Some(Symbol::RANGE)
        {
            rhs.args().iter().map(value).collect()
        } else {
            vec![value(rhs)]
        };
        let agree = mine.len() == values.len()
            && values
                .iter()
                .zip(&mine)
                .all(|(&g, m)| m.is_some_and(|m| agrees(g, m)));
        if !agree {
            wrong.push(format!("{name} {rhs:?}, giac's {values:?}"));
        }
    }
    wrong
}

/// giac's 12-digit `g` inside our ball widened by `5e-12·max(1, |g|)`
/// (C0100); giac's `infinity` against a part beyond `f64` (§2.3).
fn agrees(g: f64, p: Part) -> bool {
    if g.is_infinite() {
        return p.mid.is_infinite() && p.mid.is_sign_positive() == g.is_sign_positive();
    }
    (g - p.mid).abs() <= p.rad + 5e-12 * g.abs().max(1.0)
}

/// Whether giac's primitive is drawn as our item: the same kind, or giac's
/// two-point `group` as our segment, its `group` or longer `line` (a
/// polyline: plotlist, plotwav, plotseq's cobweb) as our one-run curve, its
/// label as our text, its closed `group` (imfplot's frames) as our polygon,
/// its point of the invisible style (`1 << 27`: `bar_plot`'s and pie's
/// labels, stats.out:16, :18) as our text.
fn same_kind(theirs: &Primitive, mine: &Item) -> bool {
    let points: usize = theirs.runs.iter().map(Vec::len).sum();
    match (theirs.kind, mine.kind) {
        ("group", "segment") | ("line", "line") => points == 2,
        ("group" | "line", "curve") => mine.runs.len() == 1,
        ("label", "text") => true,
        ("point", "text") => theirs.attr & (7 << 25) == 1 << 27,
        ("group", "polygon") => closed(theirs),
        (giac, ours) => giac == ours && giac != "group",
    }
}

/// Whether giac's primitive is one run of more than three points whose last
/// repeats its first.
fn closed(theirs: &Primitive) -> bool {
    matches!(&theirs.runs[..], [run] if run.len() > 3 && run.first() == run.last())
}

/// giac's runs as ours: a closed `group` against our polygon without its
/// repeated first point.
fn their_runs(theirs: &Primitive, mine: &Item) -> Vec<Vec<Sample>> {
    let mut runs = theirs.runs.clone();
    if theirs.kind == "group" && mine.kind == "polygon" && closed(theirs) {
        runs[0].pop();
    }
    runs
}

/// What differs between giac's primitives and our items, by §9: kind, run
/// structure, attribute, legend, samples by parts (C0010).
fn differences(theirs: &[Primitive], mine: &[Item]) -> Vec<String> {
    if theirs.len() != mine.len() {
        return vec![format!("{} items, giac's {}", mine.len(), theirs.len())];
    }
    let mut wrong = Vec::new();
    for (k, (t, m)) in theirs.iter().zip(mine).enumerate() {
        if !same_kind(t, m) {
            wrong.push(format!("item {k}: {}, giac's {}", m.kind, t.kind));
        }
        if t.attr != m.attr {
            wrong.push(format!("item {k}: attr {}, giac's {}", m.attr, t.attr));
        }
        if t.legend != m.legend {
            wrong.push(format!(
                "item {k}: legend {:?}, giac's {:?}",
                m.legend, t.legend
            ));
        }
        let t_runs = their_runs(t, m);
        let tl: Vec<usize> = t_runs.iter().map(Vec::len).collect();
        let ml: Vec<usize> = m.runs.iter().map(Vec::len).collect();
        if tl != ml {
            wrong.push(format!("item {k}: runs {ml:?}, giac's {tl:?}"));
            continue;
        }
        for (g, o) in t_runs.iter().flatten().zip(m.runs.iter().flatten()) {
            if !agrees(g.0, o.0) || !agrees(g.1, o.1) {
                wrong.push(format!("item {k}: sample {o:?}, giac's {g:?}"));
            }
        }
    }
    wrong
}

/// giac's primitives and view equations for `input`.
fn answer(giac: &Giac, input: &str) -> Result<(Vec<Primitive>, Vec<Equation>), String> {
    let printed = giac
        .eval(&format!("string({input})"))
        .map_err(|e| format!("giac: {e}"))?;
    primitives(&printed).map_err(|e| format!("giac's {printed}: {e}"))
}

/// One uniform row from item `from` on (both sides): giac's primitives,
/// their run lengths as probed (`[]`: not recorded, a paper's), ours
/// against them, and giac's view equations against ours.
fn compare(giac: &Giac, input: &str, probed: &[&[usize]], from: usize) -> Result<(), String> {
    let (theirs, equations) = answer(giac, input)?;
    let theirs = theirs.get(from..).unwrap_or_default();
    let lengths: Vec<Vec<usize>> = theirs
        .iter()
        .map(|p| p.runs.iter().map(Vec::len).collect())
        .collect();
    let mut wrong = Vec::new();
    if !probed.is_empty() && lengths != probed {
        wrong.push(format!("giac's runs {lengths:?}, probed {probed:?}"));
    }
    let (view, mine) = graphic(input)?;
    wrong.extend(differences(theirs, mine.get(from..).unwrap_or_default()));
    wrong.extend(view_differences(&equations, &view));
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("; "))
    }
}

/// Each `(input, giac's run lengths per item)` against giac (C0040).
fn check(rows: &[(&str, &[&[usize]])]) {
    check_from(0, rows);
}

/// [`check`] from item `from` on.
fn check_from(from: usize, rows: &[(&str, &[&[usize]])]) {
    let Some(giac) = giac() else {
        return;
    };
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(input, probed)| {
            compare(giac, input, probed, from)
                .err()
                .map(|e| format!("{input}: {e}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Uniform rows (§2.1), run lengths from the probes
/// (crates/cas-core/proto/plot/p1.out, p2.out, t3c2.out):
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
/// ignores `xstep` (proto/plot/t3c1b.out:1), so that form is not a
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
fn one_curve(input: &str) -> Result<(Expr, Item), String> {
    let (view, mut curves) = graphic(input)?;
    if curves.len() != 1 || curves[0].kind != "curve" {
        return Err(format!("not one curve: {curves:?}"));
    }
    Ok((view, curves.remove(0)))
}

/// Our abscissas, one run after the other, against giac's grid, and every
/// ordinate `f(x)` and finite.
fn on_grid(curve: &Item, grid: &[f64], f: fn(f64) -> f64, wrong: &mut Vec<String>) {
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

/// Parametric and polar curves on `tstep`/`nstep` (CAS-722, §2.1;
/// crates/cas-core/proto/plot p1.out:9-11, p5.out:2-18, p6.out:15):
/// giac keeps the given `tstep` (`0.3` over `0 .. 1` ends at `0.9`, C0162),
/// drops a sample off the plane (`1/t` at 0: two runs), splits `z(t)` into
/// its parts (`t+i*sqrt(t)` at -1 is `-2`); every alias once.
#[test]
fn parametric() {
    check(&[
        ("plotparam([cos(t),sin(t)],t=0..pi,tstep=pi/2)", &[&[3]]),
        ("plotparam(cos(t)+i*sin(t),t=0..pi,tstep=pi/2)", &[&[3]]),
        ("plotpolar(1,t=0..pi,tstep=pi/2)", &[&[3]]),
        ("plotparam(cos(t)+i*sin(t),t=0..1,tstep=0.25)", &[&[5]]),
        ("plotparam([t,1/t],t=-1..1,tstep=0.5)", &[&[2, 2]]),
        ("plotparam(t+i*sqrt(t),t=-1..1,tstep=0.5)", &[&[5]]),
        ("plotparam([t,t^2],t=0..1,nstep=4)", &[&[5]]),
        ("plotparam([cos(t),sin(t)],t,0,pi,tstep=pi/2)", &[&[3]]),
        ("paramplot([t,t^2],t=0..1,tstep=0.5)", &[&[3]]),
        ("DrawParm([t,t^2],t=0..1,tstep=0.5)", &[&[3]]),
        ("plotparam(t^2,t=0..1,tstep=0.5)", &[&[3]]),
        ("plotpolar(sin(2*x),x,0,pi,tstep=0.5)", &[&[7]]),
        ("plotpolar(1/t,t=-1..1,tstep=0.5)", &[&[2, 2]]),
        ("polarplot(t,t=0..1,tstep=0.5)", &[&[3]]),
        ("DrawPol(t,t=0..1,tstep=0.5)", &[&[3]]),
        ("plotpolar(t,t=0..3,tstep=1)", &[&[4]]),
        ("plotparam([t,t^2],t=0..1,tstep=0.3)", &[&[4]]),
    ]);
}

/// `bezier(…, plot)` at its default `tstep = 0.01`, 101 samples (p1.out:15,
/// p5.out:37-38; giac's curve head has 8 slots, the 7th the curve or
/// `[x(t), y(t)]`); `plotlist` and `listplot`, a polyline `group` of giac's
/// against our one-run curve (p1.out:12-13, p5.out:21-23).
#[test]
fn bezier_and_lists() {
    check(&[
        ("bezier(1,1+i,2+i,3-i,plot)", &[&[101]]),
        ("bezier(0,1,plot)", &[&[101]]),
        ("bezier([0,0],[1,1],[2,0],plot)", &[&[101]]),
        ("plotlist([1,4,9])", &[&[3]]),
        ("plotlist([[0,1],[1,2],[2,0]])", &[&[3]]),
        ("plotlist([1,13],[2,10],[3,15])", &[&[3]]),
        ("listplot([[0,13],[2,10],[4,15]])", &[&[3]]),
        ("plotlist([1,i,2])", &[&[3]]),
    ]);
}

/// `Line` (giac's two-point `group`, our segment) and `LineHorz`,
/// `LineVert` (giac's `line[z1,z2]`, ours) (p4.out:10-11,
/// p5.out:39,43-44); the papers whose item count stays put when the angle,
/// its tangent and an irrational step move by giac's evalf error (C0163; a
/// Python model of lines.rs perturbed by 1e-14): `grid_paper`,
/// `triangle_paper`, `line_paper` at a right angle, `dot_paper` (p4.out:20,
/// p5.out:51,53-56, p6.out:11, 424 items).
#[test]
fn lines_and_papers() {
    check(&[
        ("LineHorz(1)", &[&[2]]),
        ("LineVert(1)", &[&[2]]),
        ("Line(-1,-2,1,2)", &[&[2]]),
        ("LineHorz(-1)", &[&[2]]),
        ("LineVert(2)", &[&[2]]),
        ("grid_paper(1,pi/3,sqrt(3)/2,x=-1..1,y=-1..1)", &[]),
        ("triangle_paper(1,pi/3,sqrt(3)/2,x=-1..1,y=-1..1)", &[]),
        ("grid_paper(0.5,3*pi/4,0.5,x=0..1,y=0..1)", &[]),
        ("line_paper(0.5,pi/2,x=0..1,y=0..1)", &[]),
        ("dot_paper(1,pi/2,1,x=0..2,y=0..2)", &[]),
        ("dot_paper()", &[]),
        ("dot_paper(1,pi/3,1,x=0..1,y=0..1)", &[]),
    ]);
}

/// `plotseq` and `seqplot` from the second item on (p5.out:28-31,
/// p6.out:7-10): the diagonal `line[a+i*a, b+i*b]`, the cobweb (giac's
/// longer `line`, attribute 248, our one-run curve) and the arrow `vector`
/// (attribute 4194552); the curve, item 1, is [`sequence_curves`]'s.
#[test]
fn sequences() {
    check_from(
        1,
        &[
            ("plotseq(sqrt(2+x),6.0,5)", &[&[2], &[11], &[2]]),
            ("plotseq(sqrt(2+t),t=6,5)", &[&[2], &[11], &[2]]),
            ("plotseq(sqrt(2+x),x=[6,1,7],5)", &[&[2], &[11], &[2]]),
            ("seqplot(cos(x),x=[0,-1,1],2)", &[&[2], &[5], &[2]]),
            ("plotseq(cos(x),x,0,3)", &[&[2], &[7], &[2]]),
            ("plotseq(cos(x),x=0)", &[&[2], &[21], &[2]]),
            ("plotseq(x/2,x=[1,-1,2],2)", &[&[2], &[5], &[2]]),
            ("plotseq(x^2,x=2,3)", &[&[2], &[7], &[2]]),
        ],
    );
}

/// `plotseq` departures, ours checked (C0044). Without a window giac's
/// first pass (plot.cc:12858-12866) substitutes each term without `evalf`
/// and stops at a value that is no double: in `x/k+c` at `u_j = k`,
/// `rdiv(k.0, k)` is the exact 1 (gen.cc:8274), so its window is the terms
/// before `j` widened 10% (`plotseq(x/5+0,x=5,2)`: `4 .. 6`, the cobweb from
/// 4; `x/2` from 4: `1.8 .. 4.2`; CI 47470921597). Ours: every term widened
/// 10% (`-0.28 .. 5.48`, from 0; `0.7 .. 4.3`, from 0.7).
#[test]
fn sequence_departures() {
    let rows = [
        ("plotseq(x/5+0,x=5,2)", (-0.28, 5.48), (5.0, 0.0)),
        ("plotseq(x/2,x=4,2)", (0.7, 4.3), (4.0, 0.7)),
    ];
    let near =
        |p: &Point, (x, y): (f64, f64)| (p.0.mid - x).abs() < 1e-12 && (p.1.mid - y).abs() < 1e-12;
    let mut failures = Vec::new();
    for (input, (a, b), start) in rows {
        let mut wrong = Vec::new();
        match graphic(input) {
            Err(e) => wrong.push(e),
            Ok((_, items)) if items.len() != 4 => wrong.push(format!("{} items", items.len())),
            Ok((_, items)) => {
                let diagonal = items[1].runs.first().map(Vec::as_slice);
                if !matches!(diagonal, Some([p, q]) if near(p, (a, a)) && near(q, (b, b))) {
                    wrong.push(format!("diagonal {diagonal:?}"));
                }
                let first = items[2].runs.first().and_then(|r| r.first());
                if !first.is_some_and(|p| near(p, start)) {
                    wrong.push(format!("cobweb from {first:?}"));
                }
            }
        }
        failures.push((input, wrong));
    }
    report(failures);
}

/// `plotwav` of clips no longer than its width (p5.out:57-60): giac's
/// polyline `group` (216) against our one-run curve, the separator (giac's
/// two-point `group`, our segment), the labels `L` and `R` (giac's labelled
/// points, our texts); and `plotspectrum` (p5.out:61,64, p6.out:1-5): the
/// bars, giac's filled closed `group`s against our polygons, by DFT
/// (`len < 2·bins`) or `stft`. The view equations giac prints (`axes`,
/// `gl_x`, `gl_y`) against ours.
#[test]
fn sound_clips() {
    /// A bar: four points.
    const BAR: &[usize] = &[4];
    let wave = "createwav(seq(sin(k/10.0),k,0,999),samplerate=1000)";
    let long = "createwav(seq(sin(k/10.0),k,0,2047),samplerate=1000)";
    let rows: Vec<(String, &[&[usize]])> = vec![
        (
            "plotwav(createwav([0,0.5,1,-0.5],samplerate=4))".to_owned(),
            &[&[4]],
        ),
        (
            "plotwav(createwav([[0,0.5,1,-0.5],[1,0,0,1]],samplerate=4))".to_owned(),
            &[&[4], &[2], &[4], &[1], &[1]],
        ),
        (
            "plotwav(createwav([0,0.5,1,-0.5,0,0.25],samplerate=4),range=[1,3])".to_owned(),
            &[&[2]],
        ),
        (
            "plotwav(createwav([0,0.5,1,-0.5,0,0.25],samplerate=4),range=0.25..1.0)".to_owned(),
            &[&[3]],
        ),
        (
            "plotspectrum(createwav([0,0.5,1,-0.5],samplerate=4))".to_owned(),
            &[&[4], &[4]],
        ),
        (format!("plotspectrum({wave})"), &[BAR; 5]),
        (format!("plotspectrum({long})"), &[BAR; 4]),
        (format!("plotspectrum({wave},[10,100])"), &[BAR; 5]),
        (
            format!("plotspectrum({wave},frequencies=10..100)"),
            &[BAR; 5],
        ),
        (format!("plotspectrum({long},bins=256)"), &[BAR; 6]),
        (
            "plotspectrum(createwav([[0,0.5,1,-0.5],[1,0,0,1]],samplerate=4))".to_owned(),
            &[&[4]],
        ),
    ];
    let rows: Vec<(&str, &[&[usize]])> = rows.iter().map(|(s, p)| (s.as_str(), *p)).collect();
    check(&rows);
}

/// `n` as a double.
fn float(n: usize) -> f64 {
    f64::from(u32::try_from(n).expect("a small count"))
}

/// Class 1, jump splits (§9): giac's jump test splits `t*exp(i*t)` where
/// `|z|` grows (p5.out:19-20: runs 5, 2, 2 and 4, 1); ours has no jump to
/// split at: one run holding every giac sample, in order.
#[test]
fn polar_jump_splits() {
    let Some(giac) = giac() else {
        return;
    };
    let rows = [
        "plotpolar(t,t=0..2*pi,tstep=pi/4)",
        "plotpolar(t,t=0..4,tstep=1)",
    ];
    let failures = rows
        .iter()
        .map(|&input| {
            let mut wrong = Vec::new();
            match (answer(giac, input), one_curve(input)) {
                (Err(e), _) | (_, Err(e)) => wrong.push(e),
                (Ok((theirs, _)), Ok((_, curve))) => {
                    let samples: Vec<Sample> = theirs
                        .iter()
                        .flat_map(|p| p.runs.iter().flatten().copied())
                        .collect();
                    let run: Vec<&Point> = curve.runs.iter().flatten().collect();
                    if curve.runs.len() != 1 || run.len() != samples.len() {
                        let lengths: Vec<usize> = curve.runs.iter().map(Vec::len).collect();
                        wrong.push(format!(
                            "runs {lengths:?}, giac's {} samples",
                            samples.len()
                        ));
                    } else {
                        for (g, o) in samples.iter().zip(run) {
                            if !agrees(g.0, o.0) || !agrees(g.1, o.1) {
                                wrong.push(format!("sample {o:?}, giac's {g:?}"));
                            }
                        }
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Class 4, adaptive defaults (§2.2, §9): no step option; giac steps
/// `t = -6 .. 6` uniformly, 402 samples (p5.out:1,17). Ours: one run of
/// 101 to 2001 samples from `t = -6` to `t = 6`, every one on the unit
/// circle.
#[test]
fn parametric_adaptive() {
    let rows = ["plotparam([cos(t),sin(t)],t)", "plotpolar(1,t)"];
    let failures = rows
        .iter()
        .map(|&input| {
            let mut wrong = Vec::new();
            match one_curve(input) {
                Err(e) => wrong.push(e),
                Ok((_, curve)) => {
                    let run: Vec<&Point> = curve.runs.iter().flatten().collect();
                    if curve.runs.len() != 1 || !(101..=2001).contains(&run.len()) {
                        let lengths: Vec<usize> = curve.runs.iter().map(Vec::len).collect();
                        wrong.push(format!("runs {lengths:?}"));
                    }
                    let at = |t: f64, z: Option<&&Point>| {
                        z.is_some_and(|z| agrees(t.cos(), z.0) && agrees(t.sin(), z.1))
                    };
                    if !at(-6.0, run.first()) || !at(6.0, run.last()) {
                        wrong.push(format!("ends {:?}, {:?}", run.first(), run.last()));
                    }
                    for z in &run {
                        if (z.0.mid.hypot(z.1.mid) - 1.0).abs() > 1e-12 {
                            wrong.push(format!("off the circle: {z:?}"));
                        }
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// `plotseq`'s curve, item 1 (p5.out:28-31, p6.out:7-10). Class 4,
/// adaptive (§2.2): giac steps the window uniformly, 402 samples; class 2,
/// linear to segment (§2.5): `x/2` giac answers `group[-1.0-0.5*i,2.0+i]`.
/// Ours: one run, at most 2001 samples, increasing abscissas from giac's
/// first sample's to its last's, `f` at every one.
#[test]
fn sequence_curves() {
    type Row = (&'static str, fn(f64) -> f64);
    let Some(giac) = giac() else {
        return;
    };
    let rows: [Row; 8] = [
        ("plotseq(sqrt(2+x),6.0,5)", |x| (2.0 + x).sqrt()),
        ("plotseq(sqrt(2+t),t=6,5)", |x| (2.0 + x).sqrt()),
        ("plotseq(sqrt(2+x),x=[6,1,7],5)", |x| (2.0 + x).sqrt()),
        ("seqplot(cos(x),x=[0,-1,1],2)", f64::cos),
        ("plotseq(cos(x),x,0,3)", f64::cos),
        ("plotseq(cos(x),x=0)", f64::cos),
        ("plotseq(x^2,x=2,3)", |x| x * x),
        ("plotseq(x/2,x=[1,-1,2],2)", |x| x / 2.0),
    ];
    let failures = rows
        .iter()
        .map(|&(input, f)| {
            let mut wrong = Vec::new();
            match (answer(giac, input), graphic(input)) {
                (Err(e), _) | (_, Err(e)) => wrong.push(e),
                (Ok((theirs, _)), Ok((_, mine))) => {
                    let ends = theirs.first().map(|p| {
                        let s: Vec<&Sample> = p.runs.iter().flatten().collect();
                        (s.first().map(|s| s.0), s.last().map(|s| s.0))
                    });
                    match (mine.first(), ends) {
                        (Some(curve), Some((Some(lo), Some(hi)))) if curve.kind == "curve" => {
                            let run: Vec<&Point> = curve.runs.iter().flatten().collect();
                            if curve.runs.len() != 1 || run.len() > 2001 || curve.attr != 56 {
                                wrong.push(format!(
                                    "{} runs, {} samples, attr {}",
                                    curve.runs.len(),
                                    run.len(),
                                    curve.attr
                                ));
                            }
                            let (first, last) = (run.first(), run.last());
                            if !first.is_some_and(|z| agrees(lo, z.0))
                                || !last.is_some_and(|z| agrees(hi, z.0))
                            {
                                wrong.push(format!("ends {first:?}, {last:?}, giac's {lo}, {hi}"));
                            }
                            if !run.windows(2).all(|w| w[0].0.mid < w[1].0.mid) {
                                wrong.push("abscissas not increasing".to_owned());
                            }
                            for z in &run {
                                if !agrees(f(z.0.mid), z.1) {
                                    wrong.push(format!("{:?} at {:?}", z.1, z.0));
                                }
                            }
                        }
                        _ => wrong.push(format!(
                            "item 1: {:?}, giac's {:?}",
                            mine.first(),
                            theirs.first()
                        )),
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// The Bézier curve through `controls` at `t`, by de Casteljau.
fn bezier_at(controls: &[Sample], t: f64) -> Sample {
    let mut p = controls.to_vec();
    while p.len() > 1 {
        p = p
            .windows(2)
            .map(|w| {
                (
                    (1.0 - t) * w[0].0 + t * w[1].0,
                    (1.0 - t) * w[0].1 + t * w[1].1,
                )
            })
            .collect();
    }
    p[0]
}

/// `bezier` departures (C0162): giac ignores `tstep` and `nstep` (101
/// samples, p5.out:35-36, p6.out:14) and answers a `Bezier(group[…])`
/// object without `plot` (p5.out:34); ours honours the step (`n + 1`
/// samples, `t` accumulated by `h`) and draws without `plot` at `h = 0.01`.
/// Ours: one run, every sample on the curve at its `t`.
#[test]
fn bezier_departures() {
    let cubic: &[Sample] = &[(1.0, 0.0), (1.0, 1.0), (2.0, 1.0), (3.0, -1.0)];
    let segment: &[Sample] = &[(1.0, 0.0), (2.0, 1.0)];
    let rows: [(&str, &[Sample], f64, usize); 4] = [
        ("bezier(1,1+i,2+i,3-i)", cubic, 0.01, 100),
        ("bezier(1,1+i,2+i,3-i,plot,tstep=0.25)", cubic, 0.25, 4),
        ("bezier(1,1+i,2+i,3-i,plot,nstep=4)", cubic, 0.25, 4),
        ("bezier(1,2+i,plot,tstep=0.5)", segment, 0.5, 2),
    ];
    let failures = rows
        .iter()
        .map(|&(input, controls, h, n)| {
            let mut wrong = Vec::new();
            match one_curve(input) {
                Err(e) => wrong.push(e),
                Ok((_, curve)) => {
                    let run: Vec<&Point> = curve.runs.iter().flatten().collect();
                    if curve.runs.len() != 1 || run.len() != n + 1 {
                        let lengths: Vec<usize> = curve.runs.iter().map(Vec::len).collect();
                        wrong.push(format!("runs {lengths:?}, {} samples expected", n + 1));
                    }
                    let mut t = 0.0;
                    for z in &run {
                        let b = bezier_at(controls, t);
                        if !agrees(b.0, z.0) || !agrees(b.1, z.1) {
                            wrong.push(format!("{z:?} at t = {t}, the curve {b:?}"));
                        }
                        t += h;
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Paper departures (C0163). Counts that flip with one ulp of the angle or
/// a step: `dot_paper(1,pi/3,sqrt(3)/2,…)` (giac 10 items, a correctly
/// rounded `pi/3` 11) and `line_paper(0.4,pi/3,…)` (giac 13, ours 12).
/// `grid_paper(1)`: giac reads a lone argument as none (`ux = 0.5`, 46
/// items, p6.out:12), ours as `ux = 1`: 21 horizontal lines, the frame, 11
/// vertical lines. Ours: the kinds and attribute of the paper, every point
/// in the window, the view the window, the count where it is ours to fix.
#[test]
fn paper_departures() {
    type Row = (
        &'static str,
        &'static [&'static str],
        i64,
        f64,
        Option<usize>,
    );
    let rows: [Row; 3] = [
        (
            "dot_paper(1,pi/3,sqrt(3)/2,x=-1..1,y=-1..1)",
            &["segment", "point"],
            235_405_368,
            1.0,
            None,
        ),
        (
            "line_paper(0.4,pi/3,x=-1..1,y=-1..1)",
            &["segment"],
            56,
            1.0,
            None,
        ),
        ("grid_paper(1)", &["segment"], 56, 5.0, Some(36)),
    ];
    let failures = rows
        .iter()
        .map(|&(input, kinds, attr, side, count)| {
            let mut wrong = Vec::new();
            match graphic(input) {
                Err(e) => wrong.push(e),
                Ok((view, items)) => {
                    if count.is_some_and(|c| c != items.len()) {
                        wrong.push(format!("{} items", items.len()));
                    }
                    for item in &items {
                        if !kinds.contains(&item.kind) || item.attr != attr {
                            wrong.push(format!("{} attr {}", item.kind, item.attr));
                        }
                        for z in item.runs.iter().flatten() {
                            if z.0.mid.abs() > side + 1e-12 || z.1.mid.abs() > side + 1e-12 {
                                wrong.push(format!("outside the window: {z:?}"));
                            }
                        }
                    }
                    let window = [
                        ("gl_x".to_owned(), vec![-side, side]),
                        ("gl_y".to_owned(), vec![-side, side]),
                    ];
                    wrong.extend(view_differences(&window, &view));
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// `floor(x)` of a small `x ≥ 0`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "x ≥ 0 and small"
)]
fn floor(x: f64) -> usize {
    x.floor() as usize
}

/// `plotwav` departure: a clip longer than its width (500 columns, or
/// `floor(dur/tstep + .5)`; p5.out:63, p6.out:6). giac draws three bands
/// per column, dozens of items; ours one filled polygon (216 with the fill
/// bit), the envelope through each column's maximum left to right then its
/// minimum right to left, column `i` at `i·dur/width`. Ours: that polygon,
/// every sample of column `i` (`floor(i·sc) .. floor((i+1)·sc)`, `sc =
/// len/width`) between its two points within two 16-bit codes, the view
/// `gl_x = 0 .. dur`. A sample is the input as `createwav` stores it: its
/// peak at −1 dBFS, code `k` decoded `k/32768` (giac's: `0.5` of
/// `[0,0.5,1,-0.5]` reads `0.445617675781`, p5.out:57).
#[test]
fn wav_envelopes() {
    let sines: Vec<f64> = (0..1000).map(|k| (float(k) / 10.0).sin()).collect();
    let short = [0.0, 0.5, 1.0, -0.5, 0.0, 0.25];
    let rows: [(&str, &[f64], f64, usize); 2] = [
        (
            "plotwav(createwav(seq(sin(k/10.0),k,0,999),samplerate=1000))",
            &sines,
            1000.0,
            500,
        ),
        (
            "plotwav(createwav([0,0.5,1,-0.5,0,0.25],samplerate=4),tstep=0.5)",
            &short,
            4.0,
            3,
        ),
    ];
    let failures = rows
        .iter()
        .map(|&(input, samples, rate, width)| {
            let mut wrong = Vec::new();
            match graphic(input) {
                Err(e) => wrong.push(e),
                Ok((view, items)) => {
                    let dur = float(samples.len()) / rate;
                    envelope(&items, samples, dur, width, &mut wrong);
                    let window = [("gl_x".to_owned(), vec![0.0, dur])];
                    wrong.extend(view_differences(&window, &view));
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// The checks of [`wav_envelopes`] on our items.
fn envelope(items: &[Item], samples: &[f64], dur: f64, width: usize, wrong: &mut Vec<String>) {
    const QUANTUM: f64 = 1.0 / 16384.0;
    /// plotwav's colour.
    const WAVE: i64 = 0xd8;
    let polygon = match items {
        [p] if p.kind == "polygon" && p.attr == WAVE | FILL && p.runs.len() == 1 => &p.runs[0],
        _ => {
            wrong.push(format!("not one polygon: {items:?}"));
            return;
        }
    };
    if polygon.len() != 2 * width {
        wrong.push(format!("{} points, 2·{width} expected", polygon.len()));
        return;
    }
    let peak = samples.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
    let gain = 10_f64.powf(-0.05) / peak * 32767.0 / 32768.0;
    let sc = float(samples.len()) / float(width);
    for i in 0..width {
        let (upper, lower) = (polygon[i], polygon[2 * width - 1 - i]);
        let x = float(i) * dur / float(width);
        if !agrees(x, upper.0) || !agrees(x, lower.0) {
            wrong.push(format!("column {i}: {upper:?}, {lower:?}, at {x}"));
        }
        let chunk = floor(float(i) * sc)..floor(float(i + 1) * sc).min(samples.len());
        for &s in &samples[chunk] {
            let s = s * gain;
            if s > upper.1.mid + QUANTUM || s < lower.1.mid - QUANTUM {
                wrong.push(format!("column {i}: {s} outside {lower:?} .. {upper:?}"));
            }
        }
    }
}

/// Refusals where giac answers: a reversed range and a list of lists (giac
/// answers `[]`, p6.out:16, p5.out:9). Ours: the call stays, not a
/// `Graphic`. `plotparam` with `xstep` is accepted and ignored since T5,
/// as giac does (p5.out:10).
#[test]
fn refusals() {
    let rows = [
        "plotparam([t,t^2],t=1..0,tstep=0.5)",
        "plotparam([[t,t^2],[t,t^3]],t=0..1,tstep=0.5)",
    ];
    let failures = rows
        .iter()
        .map(|&input| {
            let wrong = match ours(input) {
                Err(e) => vec![format!("ours: {e}")],
                Ok(e) if e.head().and_then(Expr::as_symbol) == Some(Symbol::GRAPHIC) => {
                    vec!["drawn".to_owned()]
                }
                Ok(_) => Vec::new(),
            };
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// giac's colour words.
const COLOURS: [&str; 18] = [
    "black", "white", "red", "green", "blue", "yellow", "magenta", "cyan", "orange", "purple",
    "pink", "grey", "brown", "olive", "teal", "navy", "gold", "violet",
];

/// giac's line styles (`dashdot_line`, not `dash_dot_line`, which giac
/// leaves a name).
const LINE_STYLES: [&str; 7] = [
    "solid_line",
    "dash_line",
    "dashdot_line",
    "dashdotdot_line",
    "cap_flat_line",
    "cap_round_line",
    "cap_square_line",
];

/// giac's point styles.
const POINT_STYLES: [&str; 8] = [
    "rhombus_point",
    "plus_point",
    "invisible_point",
    "square_point",
    "cross_point",
    "triangle_point",
    "star_point",
    "point_point",
];

/// The attribute options giac and ours read alike on one item: a colour,
/// sums and products of words, `thickness`, `style` (a word or'ed in,
/// `style=point` ignored), `hidden_name` (giac's `--2147483648`), a list
/// of one colour (giac keeps `[1]`), every colour word, line and point
/// width, line and point style, fill and quadrant.
fn attribute_options() -> Vec<String> {
    let mut options: Vec<String> = [
        "color=red",
        "display=red+line_width_3",
        "display=red+2*line_width_2",
        "thickness=3",
        "style=point",
        "display=hidden_name",
        "display=filled",
        "display=[red]",
    ]
    .map(String::from)
    .to_vec();
    options.extend(COLOURS.iter().map(|c| format!("color={c}")));
    for k in 1..=7 {
        options.push(format!("display=line_width_{k}"));
        options.push(format!("display=point_width_{k}"));
    }
    for s in LINE_STYLES {
        options.push(format!("style={s}"));
        options.push(format!("display={s}"));
    }
    options.extend(POINT_STYLES.iter().map(|p| format!("display={p}")));
    options.extend((1..=6).map(|k| format!("display=filled_{k}")));
    options.extend((1..=4).map(|k| format!("display=quadrant{k}")));
    options
}

/// Attribute options (CAS-723, CAS-DOC-63 §1; probes proto/plot/t5/c3
/// p1.cas, p5.cas, t5/c1/q1.cas), the word compared as an integer: each
/// of [`attribute_options`] on `plotfunc`, `plotparam`, `plotlist` and
/// `plotpolar` (three samples each); `legend` on `plotfunc` and `plotlist`
/// (giac drops it on `plotparam` and `plotpolar`, a departure); over two
/// curves giac's `A + k` rule (`display=red`: 1, 2; `thickness=3`: 131128,
/// 131129), a list per curve and 56 past it, `legend=["a","b"]`; the
/// papers, `plotwav` and `plotspectrum` under a colour or `thickness`
/// (giac honours them there). In 3D (CAS-739, probe
/// proto/plot/s3d5.cas): each option on plotparam's space curve (giac
/// drops `display=[red]`'s list there, 56: a departure) and on plotfunc's
/// surface, word, legend and samples.
#[test]
fn attributes() {
    const ONE: &[&[usize]] = &[&[3]];
    const TWO: &[&[usize]] = &[&[3], &[3]];
    let templates = [
        "plotfunc(x^2,x=-1..1,xstep=1,@)",
        "plotparam([t,t^2],t=-1..1,tstep=1,@)",
        "plotlist([1,4,9],@)",
        "plotpolar(t,t=0..1,tstep=0.5,@)",
    ];
    let mut rows: Vec<(String, &[&[usize]])> = Vec::new();
    for t in templates {
        for o in attribute_options() {
            rows.push((t.replace('@', &o), ONE));
        }
    }
    for t in ["plotfunc(x^2,x=-1..1,xstep=1,@)", "plotlist([1,4,9],@)"] {
        for o in [r#"legend="f""#, r#"display=red,legend="f",color=blue"#] {
            rows.push((t.replace('@', o), ONE));
        }
    }
    for o in [
        "color=[red,blue]",
        "display=red",
        "thickness=3",
        "style=dash_line",
        "display=red+line_width_3",
        "color=[red],thickness=2",
        "thickness=2,color=[red]",
        "display=[red,blue],thickness=2",
        "thickness=2,display=[red,blue]",
        r#"legend=["a","b"]"#,
    ] {
        rows.push((format!("plotfunc([x^2,x^3],x=-1..1,xstep=1,{o})"), TWO));
    }
    let others: [(&str, &[&[usize]]); 5] = [
        (
            "plotwav(createwav([0,0.5,1,-0.5],samplerate=4),color=red)",
            &[&[4]],
        ),
        (
            "plotspectrum(createwav([0,0.5,1,-0.5],samplerate=4),color=red)",
            &[&[4], &[4]],
        ),
        ("grid_paper(0.5,3*pi/4,0.5,x=0..1,y=0..1,color=red)", &[]),
        ("dot_paper(1,pi/2,1,x=0..2,y=0..2,color=red)", &[]),
        ("line_paper(0.5,pi/2,x=0..1,y=0..1,thickness=2)", &[]),
    ];
    rows.extend(others.map(|(input, probed)| (input.to_owned(), probed)));
    let mut grids = Vec::new();
    for o in attribute_options() {
        if o != "display=[red]" {
            let t = "plotparam([cos(t),sin(t),t],t=0..1,tstep=0.5,@)";
            rows.push((t.replace('@', &o), &[&[9]]));
        }
        grids.push("plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,@)".replace('@', &o));
    }
    let Some(giac) = giac() else {
        return;
    };
    let mut failures: Vec<(&str, Vec<String>)> = rows
        .iter()
        .map(|(input, probed)| {
            let wrong = compare(giac, input, probed, 0).err().into_iter().collect();
            (input.as_str(), wrong)
        })
        .collect();
    failures.extend(
        grids
            .iter()
            .map(|input| (input.as_str(), surface_row(giac, input, &[(3, 3)]))),
    );
    report(failures);
}

/// T5's small commands (CAS-723; probes proto/plot/t5/p7.cas, c3/p3.cas,
/// p5.cas): `Ox_2d_unit_vector`, `Oy_2d_unit_vector` (giac's `vector`) and
/// `frame_2d` (both, cut by a comma), bare and under options; `legend` at
/// a point (giac's label `[word,"A","A"]`, ours a text; a sum's position,
/// `x, y`, strings joined, a word or `display=` or'ed in); `colormap(…,
/// display)`: 200 filled strips (giac's `group` closed by its first point)
/// and the name, giac's `axes=0`, `gl_ortho=1` against our view.
#[test]
fn small_commands() {
    const ONE: &[&[usize]] = &[&[2]];
    const TWO: &[&[usize]] = &[&[2], &[2]];
    const LABEL: &[&[usize]] = &[&[1]];
    check(&[
        ("Ox_2d_unit_vector()", ONE),
        ("Oy_2d_unit_vector()", ONE),
        ("frame_2d()", TWO),
        ("Ox_2d_unit_vector(color=red)", ONE),
        ("Oy_2d_unit_vector(color=red)", ONE),
        ("Ox_2d_unit_vector(display=red+line_width_2)", ONE),
        ("Ox_2d_unit_vector(thickness=3)", ONE),
        ("Oy_2d_unit_vector(display=filled)", ONE),
        ("Ox_2d_unit_vector(legend=\"a\")", ONE),
        ("frame_2d(display=blue)", TWO),
        ("frame_2d(thickness=3)", TWO),
        ("frame_2d(display=dash_line)", TWO),
        ("frame_2d(legend=\"a\")", TWO),
        ("legend(1+i,\"A\")", LABEL),
        ("legend(1+i,\"A\",quadrant2)", LABEL),
        ("legend(1+i,\"A\",red)", LABEL),
        ("legend(1+i,\"A\",display=red)", LABEL),
        ("legend(2,3,\"B\")", LABEL),
        ("legend(-1.5+2*i,\"x\",\"y\")", LABEL),
        ("colormap(\"viridis\",display)", &[]),
        ("colormap(\"magma\",display)", &[]),
        ("colormap([\"viridis\",\"magma\"],display)", &[]),
    ]);
}

/// `axis(a,b,c,d)` (p3.cas, p5.cas): giac's sequence `gl_x=(a .. b),
/// gl_y=(c .. d)` against our list of the two equations; a fifth bound
/// ignored, six or more `gl_z=(e .. f)` too, the seventh ignored (CAS-739,
/// s3d4.cas:16-18, stats2.cas:5, t5/c3/p5.cas:24).
#[test]
fn axis_bounds() {
    let Some(giac) = giac() else {
        return;
    };
    let rows = [
        "axis(-2,4,-1,6)",
        "axis(0,1.5,-3,3.0)",
        "axis(-2,4,-1,6,-3)",
        "axis(-2,4,-1,6,-3,3)",
        "axis(-2,4,-1,6,-3,3,1)",
        "axis(-1,1,-1,1,-1,1)",
    ];
    let failures = rows
        .iter()
        .map(|&input| {
            let wrong = match (answer(giac, input), ours(input)) {
                (Ok((items, theirs)), Ok(mine)) => {
                    let mut wrong = view_differences(&theirs, &mine);
                    let list = mine.head().and_then(Expr::as_symbol) == Some(Symbol::LIST);
                    if !items.is_empty() || !list || mine.args().len() != theirs.len() {
                        wrong.push(format!("ours {mine:?}, giac's {theirs:?}"));
                    }
                    wrong
                }
                (Err(e), _) => vec![e],
                (_, Err(e)) => vec![format!("ours: {e}")],
            };
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// giac's value and ours alike: lists element by element, integers
/// exactly, decimals within 1e-9 relative, anything else the same
/// expression.
fn close(g: &Expr, o: &Expr) -> bool {
    if let (Some(a), Some(b)) = (g.as_i64(), o.as_i64()) {
        return a == b;
    }
    if let (View::Ball(a), View::Ball(b)) = (g.view(), o.view()) {
        let (a, b) = (a.mid().to_f64(), b.mid().to_f64());
        return (a - b).abs() <= 1e-9 * a.abs().max(1.0);
    }
    let list = |e: &Expr| e.head().and_then(Expr::as_symbol) == Some(Symbol::LIST);
    if list(g) && list(o) {
        return g.args().len() == o.args().len()
            && g.args().iter().zip(o.args()).all(|(a, b)| close(a, b));
    }
    g == o
}

/// The colour functions (CAS-723, CAS-DOC-63 §6; probes p7.cas,
/// c3/p4.cas), giac's value against ours by [`close`]; giac's
/// colour-subtyped integers compared after `+0`. `rgb`: integers (clamped
/// at 255, 2048 added below 512), the 888 format, doubles, a mix, hex
/// strings (short, long, empty: 56), one integer (FLTK-free indices kept,
/// 383 .. 511 `undef`, from 512 its bytes); `hsv` of integers (hue mod 360)
/// and reals; `rgb2hsv` (an integer through `rgb`, then decoded:
/// `rgb2hsv(63488)` is `[120,100,97]`), `hsv2rgb`, `rgb2xyz`, `xyz2rgb`;
/// `colormap` by name, index and colour word, `(name, t)`, `(name, n)`,
/// `inv` and `reverse` after the name, `"default"` and `"rainbow"` (giac's
/// rainbow indices), `"discrete"` by itself, a name, a word, a list and
/// indices mod 36. Not a row: `rgb2hsv(rgb(0,255,0))`, where giac's
/// colour-subtyped 2016 answers `undef`.
#[test]
fn colour_values() {
    let Some(giac) = giac() else {
        return;
    };
    let rows = [
        "rgb(255,0,0)",
        "rgb(255,0,0)+0",
        "rgb(0,128,255)+0",
        "rgb([10,20,30])+0",
        "rgb(1,2,3)+0",
        "rgb(0,0,8)+0",
        "rgb(255,128,0,888)+0",
        "rgb(1,0,0,888)+0",
        "rgb(0.5,0.25,1.0)+0",
        "rgb(1.0,0.0,0.0)+0",
        "rgb(0.2,128,0.7)+0",
        "rgb(\"#ff8000\")+0",
        "rgb(\"#000000\")+0",
        "rgb(\"#abc\")+0",
        "rgb(\"#1234567\")+0",
        "rgb(\"\")+0",
        "rgb(1000)+0",
        "rgb(1000)",
        "rgb(5)+0",
        "rgb(300)+0",
        "rgb(511)",
        "rgb(512)+0",
        "rgb(16777215)+0",
        "rgb(70000)+0",
        "hsv(120,100,100)+0",
        "hsv(0,100,100)+0",
        "hsv(400,50,50)+0",
        "hsv([240,100,50])+0",
        "hsv(0.5,0.5,0.5)+0",
        "hsv(0.0,1.0,1.0)+0",
        "rgb2hsv([255,128,0])",
        "rgb2hsv([0.2,0.4,0.6])",
        "rgb2hsv([0,0,0])",
        "rgb2hsv([255,255,255])",
        "rgb2hsv(63488)",
        "hsv2rgb([200,50,80])",
        "hsv2rgb([0.3,0.5,0.7])",
        "hsv2rgb([0,0,50])",
        "hsv2rgb([360,100,100])",
        "hsv2rgb([120,100,100])",
        "rgb2xyz([255,0,0])",
        "rgb2xyz([0.2,0.4,0.6])",
        "rgb2xyz([0,0,0])",
        "rgb2xyz([255,255,255])",
        "rgb2xyz([10,200,30])",
        "xyz2rgb([0.3,0.4,0.5])",
        "xyz2rgb([0.0,0.0,0.0])",
        "xyz2rgb([1.0,1.0,1.0])",
        "xyz2rgb([0.1,0.05,0.2])",
        "colormap(\"viridis\")",
        "colormap(\"magma\")",
        "colormap(\"default\")",
        "colormap(\"rainbow\")",
        "colormap(5)",
        "colormap(red)",
        "colormap(blue)",
        "colormap(grey)",
        "colormap(\"viridis\",0.5)+0",
        "colormap(\"viridis\",0.0)+0",
        "colormap(\"viridis\",1.0)+0",
        "colormap(\"magma\",0.3)+0",
        "colormap(\"viridis\",4)",
        "colormap(\"jet\",5)",
        "colormap(red,4)",
        "colormap(green,3)",
        "colormap(\"viridis\",inv)",
        "colormap(\"viridis\",reverse,4)",
        "colormap(\"viridis\",inv,4)",
        "colormap(\"viridis\",inv,reverse,3)",
        "colormap(\"viridis\",reverse,0.25)+0",
        "colormap(\"discrete\")",
        "colormap(\"discrete\",\"vivid red\")",
        "colormap(\"discrete\",\"red\")",
        "colormap(\"discrete\",[0,1,2])",
        "colormap(\"discrete\",3,40)",
        "colormap(\"default\",0.5)+0",
        "colormap(\"rainbow\",3)",
    ];
    let failures = rows
        .iter()
        .map(|&input| {
            let wrong = match (giac.value(input), ours(input)) {
                (Ok(g), Ok(o)) if close(&g, &o) => Vec::new(),
                (Ok(g), Ok(o)) => vec![format!("ours {o:?}, giac's {g:?}")],
                (Err(e), _) => vec![format!("giac: {e}")],
                (_, Err(e)) => vec![format!("ours: {e}")],
            };
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Calls left as they are, by their head. Where giac errors too (p4.cas,
/// p3.cas): `rgb` of a negative channel, `colormap` with a modifier first
/// or `"discrete"` drawn, `axis` of two bounds. (`axis` with `gl_z`'s
/// bounds, refused before CAS-739, is an [`axis_bounds`] row.)
#[test]
fn colour_refusals() {
    let rows = [
        ("rgb(300,-5,7)", Symbol::RGB),
        ("colormap(inv,\"viridis\")", Symbol::COLORMAP),
        ("colormap(reverse,\"viridis\")", Symbol::COLORMAP),
        ("colormap(\"discrete\",display)", Symbol::COLORMAP),
        ("axis(-2,4)", Symbol::AXIS),
    ];
    let failures = rows
        .iter()
        .map(|&(input, head)| {
            let wrong = match ours(input) {
                Err(e) => vec![format!("ours: {e}")],
                Ok(e) if e.head().and_then(Expr::as_symbol) == Some(head) => Vec::new(),
                Ok(e) => vec![format!("answered {e:?}")],
            };
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// A departure row: the input, our items' attribute words and legends.
type Drawn = (&'static str, &'static [i64], &'static [&'static str]);

/// Each row's items against its attribute words and legends, ours only.
fn drawn(rows: &[Drawn]) {
    report(drawn_failures(rows));
}

/// What differs in each row of [`drawn`]: items through [`graphic`], or
/// surfaces through [`surfaces`] (CAS-739).
fn drawn_failures(rows: &[Drawn]) -> Vec<(&'static str, Vec<String>)> {
    rows.iter()
        .map(|&(input, attrs, legends)| {
            let items = graphic(input).map(|(_, items)| items).or_else(|e| {
                surfaces(input)
                    .map(|s| s.into_iter().map(|(_, item)| item).collect())
                    .map_err(|_| e)
            });
            let wrong = match items {
                Err(e) => vec![e],
                Ok(items) => {
                    let a: Vec<i64> = items.iter().map(|i| i.attr).collect();
                    let l: Vec<&str> = items.iter().map(|i| i.legend.as_str()).collect();
                    if a == attrs && l == legends {
                        Vec::new()
                    } else {
                        vec![format!("attributes {a:?}, legends {l:?}")]
                    }
                }
            };
            (input, wrong)
        })
        .collect()
}

/// Option departures, class 5 (§9, display settings; probes p1.cas,
/// p3.cas, p5.cas, p6.cas), ours checked only (C0044). A bare word is
/// read as `display=` it (giac ignores it, `plotlist` errors). A scalar
/// `legend` over several curves gives each one (giac drops it), and
/// `plotparam`, `plotpolar`, `bezier` keep a legend (giac drops it). A
/// legend list gives item `k` the `k`-th, a colour list item `k` its
/// `k`-th (giac keeps the list on every item). `Line`, `LineHorz`,
/// `LineVert` honour colour and thickness (giac keeps 56); `plotwav` and
/// `plotspectrum` honour `thickness` (giac errors). `legend`'s sum of
/// words is or'ed in (giac prints it into the text: `"A4194305"`).
#[test]
fn option_departures() {
    drawn(&[
        ("plotfunc(x^2,x=-1..1,xstep=1,red)", &[1], &[""]),
        (
            "plotfunc(x^2,x=-1..1,xstep=1,dash_line+red)",
            &[4_194_305],
            &[""],
        ),
        ("plotparam([t,t^2],t=-1..1,tstep=1,red)", &[1], &[""]),
        ("plotlist([1,4,9],red)", &[1], &[""]),
        ("plotpolar(t,t=0..1,tstep=0.5,red)", &[1], &[""]),
        (
            "plotfunc([x^2,x^3],x=-1..1,xstep=1,legend=\"a\")",
            &[56, 57],
            &["a", "a"],
        ),
        (
            "plotparam([t,t^2],t=-1..1,tstep=1,legend=\"f\")",
            &[56],
            &["f"],
        ),
        (
            "plotparam([t,t^2],t=-1..1,tstep=1,display=red,legend=\"f\",color=blue)",
            &[4],
            &["f"],
        ),
        ("plotpolar(t,t=0..1,tstep=0.5,legend=\"f\")", &[56], &["f"]),
        ("bezier(0,1,plot,legend=\"a\")", &[56], &["a"]),
        (
            "plotfunc(x^2,x=-1..1,xstep=1,legend=[\"a\",\"b\"])",
            &[56],
            &["a"],
        ),
        ("plotlist([1,4,9],legend=[\"a\",\"b\"])", &[56], &["a"]),
        ("frame_2d(legend=[\"a\",\"b\"])", &[56, 56], &["a", "b"]),
        ("frame_2d(color=[red,blue])", &[1, 4], &["", ""]),
        ("LineHorz(1,color=red)", &[1], &[""]),
        ("LineVert(1,color=red)", &[1], &[""]),
        ("Line(-1,-2,1,2,color=red)", &[1], &[""]),
        ("LineVert(1,thickness=3)", &[131_128], &[""]),
        ("LineHorz(1,display=red+dash_line)", &[4_194_305], &[""]),
        (
            "plotwav(createwav([0,0.5,1,-0.5],samplerate=4),thickness=2)",
            &[65_752],
            &[""],
        ),
        (
            "plotspectrum(createwav([0,0.5,1,-0.5],samplerate=4),thickness=2)",
            &[1_073_807_579, 1_073_807_579],
            &["", ""],
        ),
        ("legend(1+i,\"A\",red+dash_line)", &[239_075_329], &["A"]),
    ]);
}

/// View settings, class 5 (§9): giac keeps them outside the object
/// (`string(…)` unchanged, p3.cas, p6.cas); ours holds each as given, by
/// name (`gl_showaxes` as `axes`), compared with the value read alone.
#[test]
fn view_settings() {
    type Row = (&'static str, &'static [(&'static str, &'static str)]);
    let rows: [Row; 4] = [
        (
            "plotfunc(x^2,x=-1..1,xstep=1,title=\"T\",axes=0,labels=[\"a\",\"b\"],gl_ortho=true)",
            &[
                ("title", "\"T\""),
                ("axes", "0"),
                ("labels", "[\"a\",\"b\"]"),
                ("gl_ortho", "true"),
            ],
        ),
        (
            "plotfunc(x^2,x=-1..1,xstep=1,gl_xtick=0.5,gl_ytick=1,gl_shownames=true,\
             gl_x_axis_name=\"u\",gl_y_axis_unit=\"m\")",
            &[
                ("gl_xtick", "0.5"),
                ("gl_ytick", "1"),
                ("gl_shownames", "true"),
                ("gl_x_axis_name", "\"u\""),
                ("gl_y_axis_unit", "\"m\""),
            ],
        ),
        (
            "plotparam([t,t^2],t=-1..1,tstep=1,gl_showaxes=false,gl_x_axis_color=red,\
             gl_y_axis_name=\"v\",gl_x_axis_unit=2,gl_y_axis_color=blue)",
            &[
                ("gl_showaxes", "false"),
                ("gl_x_axis_color", "red"),
                ("gl_y_axis_name", "\"v\""),
                ("gl_x_axis_unit", "2"),
                ("gl_y_axis_color", "blue"),
            ],
        ),
        (
            "plotfunc(x^2,x=-1..1,xstep=1,gl_x=-2..2,gl_y=-1..3)",
            &[("gl_x", "-2..2"), ("gl_y", "-1..3")],
        ),
    ];
    let failures = rows
        .iter()
        .map(|&(input, settings)| {
            let mut wrong = Vec::new();
            match graphic(input) {
                Err(e) => wrong.push(e),
                Ok((view, _)) => {
                    for &(name, value) in settings {
                        let expected = ours(value).map_err(|e| e.to_string());
                        match (view_entry(&view, name), expected) {
                            (Some(mine), Ok(v)) if *mine == v => {}
                            (mine, v) => wrong.push(format!("{name}: {mine:?}, given {v:?}")),
                        }
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// libgiac has no FLTK colormap (§9 class 6: giac's answer is wrong where
/// Xcas answers): `rgb(red)`, `hsv(red)` `undef`, `rgb2xyz(red)` an error,
/// `rgb2hsv(5)` `[0,0,0]` (p6.cas). Ours decodes the index by FLTK 1.3's
/// table: against the value read alone by [`close`].
#[test]
fn fltk_colours() {
    let rows = [
        ("rgb(red)", "[255,0,0]"),
        ("hsv(red)", "[360,100,100]"),
        ("rgb2hsv(5)", "[300,100,100]"),
        (
            "rgb2xyz(red)",
            "[0.43849582859,0.222853758543,0.0173208088957]",
        ),
    ];
    let failures = rows
        .iter()
        .map(|&(input, expected)| {
            let wrong = match (ours(input), ours(expected)) {
                (Ok(o), Ok(e)) if close(&e, &o) => Vec::new(),
                (o, e) => vec![format!("ours {o:?}, expected {e:?}")],
            };
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Our lattice answer (CAS-724, §3): the crossing segments (each pair of
/// consecutive samples of a curve's run), the proven and undecided cells
/// `[x0, x1, y0, y1]` of every `GraphicCells`, the attribute words in
/// order, and the view.
struct Lattice {
    segments: Vec<[(f64, f64); 2]>,
    proven: Vec<Vec<[f64; 4]>>,
    undecided: Vec<[f64; 4]>,
    attrs: Vec<i64>,
    view: Expr,
}

/// A list of rectangles `{x0, x1, y0, y1}`.
fn rectangles(cells: &Expr) -> Result<Vec<[f64; 4]>, String> {
    cells
        .args()
        .iter()
        .map(|r| match &points(r.args())?[..] {
            [a, b, c, d] => Ok([a.0.mid, b.0.mid, c.0.mid, d.0.mid]),
            _ => Err(format!("not a cell: {r:?}")),
        })
        .collect()
}

/// Our `plotimplicit` or `plotinequation` read as a [`Lattice`].
fn lattice(input: &str) -> Result<Lattice, String> {
    let g = ours(input).map_err(|e| format!("ours: {e}"))?;
    if g.head().and_then(Expr::as_symbol) != Some(Symbol::GRAPHIC) || g.args().len() != 3 {
        return Err(format!("not a graphic: {g:?}"));
    }
    let mut l = Lattice {
        segments: Vec::new(),
        proven: Vec::new(),
        undecided: Vec::new(),
        attrs: Vec::new(),
        view: g.args()[1].clone(),
    };
    for item in g.args()[2].args() {
        let args = item.args();
        let attr = args.first().and_then(Expr::as_i64);
        let attr = attr.ok_or_else(|| format!("attribute: {item:?}"))?;
        l.attrs.push(attr);
        match item.head().and_then(Expr::as_symbol) {
            Some(Symbol::GRAPHIC_CURVE) if args.len() == 3 => {
                for run in args[2].args() {
                    let run = points(run.args())?;
                    for w in run.windows(2) {
                        l.segments
                            .push([(w[0].0.mid, w[0].1.mid), (w[1].0.mid, w[1].1.mid)]);
                    }
                }
            }
            Some(Symbol::GRAPHIC_CELLS) if args.len() == 5 => {
                l.proven.push(rectangles(&args[2])?);
                l.undecided.extend(rectangles(&args[3])?);
            }
            _ => return Err(format!("not a lattice item: {item:?}")),
        }
    }
    Ok(l)
}

/// Whether `p` lies in the closed rectangle `r`.
fn inside(p: (f64, f64), r: &[f64; 4]) -> bool {
    r[0] <= p.0 && p.0 <= r[1] && r[2] <= p.1 && p.1 <= r[3]
}

/// The distance from `p` to the segment `s`.
#[allow(clippy::many_single_char_names, reason = "x, y, p, s, t of §3")]
fn distance(p: (f64, f64), s: &[(f64, f64); 2]) -> f64 {
    let (a, b) = (s[0], s[1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// An interval of doubles, for the test's own enclosure of `f` over a cell
/// (natural interval extension, widened by a relative 1e-12).
#[derive(Clone, Copy, Debug)]
struct Interval(f64, f64);

impl Interval {
    fn add(self, o: Self) -> Self {
        Self(self.0 + o.0, self.1 + o.1)
    }
    fn mul(self, o: Self) -> Self {
        let p = [self.0 * o.0, self.0 * o.1, self.1 * o.0, self.1 * o.1];
        Self(
            p.iter().copied().fold(f64::INFINITY, f64::min),
            p.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        )
    }
    fn pow(self, n: i32) -> Self {
        let (a, b) = (self.0.powi(n), self.1.powi(n));
        if n % 2 == 0 && self.0 <= 0.0 && 0.0 <= self.1 {
            Self(0.0, a.max(b))
        } else {
            Self(a.min(b), a.max(b))
        }
    }
    fn constant(c: f64) -> Self {
        Self(c, c)
    }
    fn holds(self, v: f64) -> bool {
        let m = 1e-12 * self.0.abs().max(self.1.abs()).max(1.0);
        self.0 - m <= v && v <= self.1 + m
    }
}

/// A closed-form curve: `f` on doubles and on intervals, and points on it.
struct Closed {
    f: fn(f64, f64) -> f64,
    enclosure: fn(Interval, Interval) -> Interval,
    points: fn() -> Vec<(f64, f64)>,
}

fn circle() -> Closed {
    Closed {
        f: |x, y| x * x + y * y - 1.0,
        enclosure: |x, y| x.pow(2).add(y.pow(2)).add(Interval::constant(-1.0)),
        points: || {
            (0..400)
                .map(|k| {
                    let t = f64::from(k) * std::f64::consts::TAU / 400.0;
                    (t.cos(), t.sin())
                })
                .collect()
        },
    }
}

/// The folium of Descartes `x^3 + y^3 = 3xy`: `(3t/(1+t^3), 3t^2/(1+t^3))`.
fn folium() -> Closed {
    Closed {
        f: |x, y| x.powi(3) + y.powi(3) - 3.0 * x * y,
        enclosure: |x, y| {
            x.pow(3)
                .add(y.pow(3))
                .add(x.mul(y).mul(Interval::constant(-3.0)))
        },
        points: || {
            (-400..=400)
                .map(|k| f64::from(k) / 40.0)
                .filter(|t| (1.0 + t.powi(3)).abs() > 1e-3)
                .map(|t| {
                    let d = 1.0 + t.powi(3);
                    (3.0 * t / d, 3.0 * t * t / d)
                })
                .collect()
        },
    }
}

/// `x^4 + y^4 = 1`: `(sgn(c)·sqrt|c|, sgn(s)·sqrt|s|)`, `c, s` the cosine
/// and sine.
fn quartic() -> Closed {
    Closed {
        f: |x, y| x.powi(4) + y.powi(4) - 1.0,
        enclosure: |x, y| x.pow(4).add(y.pow(4)).add(Interval::constant(-1.0)),
        points: || {
            (0..400)
                .map(|k| {
                    let t = f64::from(k) * std::f64::consts::TAU / 400.0;
                    let r = |v: f64| v.signum() * v.abs().sqrt();
                    (r(t.cos()), r(t.sin()))
                })
                .collect()
        },
    }
}

/// A curve row: input, window `[x0, x1, y0, y1]`, finest cells per axis.
type CurveRow = (&'static str, [f64; 4], [f64; 2], fn() -> Closed);

/// Class 3 checks of a curve row (§9, C0006): every closed-form point in
/// the window lies in an undecided cell or within one finest cell's
/// diagonal of a crossing segment; every segment endpoint's `f` lies in the
/// test's enclosure of `f` over a finest cell holding it.
#[allow(clippy::many_single_char_names, reason = "x, y, p, s, t of §3")]
fn curve_rows(rows: &[CurveRow]) {
    let failures = rows
        .iter()
        .map(|&(input, w, n, closed)| {
            let mut wrong = Vec::new();
            let c = closed();
            match lattice(input) {
                Err(e) => wrong.push(e),
                Ok(l) => {
                    let (dx, dy) = ((w[1] - w[0]) / n[0], (w[3] - w[2]) / n[1]);
                    let diagonal = dx.hypot(dy) * (1.0 + 1e-9);
                    let window = |p: (f64, f64)| inside(p, &w);
                    let mut missed = 0;
                    for p in (c.points)().into_iter().filter(|&p| window(p)) {
                        let drawn = l.undecided.iter().any(|r| inside(p, r))
                            || l.segments.iter().any(|s| distance(p, s) <= diagonal);
                        if !drawn {
                            missed += 1;
                            if missed <= 3 {
                                wrong.push(format!("{p:?} not drawn"));
                            }
                        }
                    }
                    let cell = |v: f64, lo: f64, d: f64, count: f64| {
                        ((v - lo) / d).floor().clamp(0.0, count - 1.0)
                    };
                    for p in l.segments.iter().flatten() {
                        let (i, j) = (cell(p.0, w[0], dx, n[0]), cell(p.1, w[2], dy, n[1]));
                        let x = Interval(w[0] + i * dx, w[0] + (i + 1.0) * dx);
                        let y = Interval(w[2] + j * dy, w[2] + (j + 1.0) * dy);
                        if !(c.enclosure)(x, y).holds((c.f)(p.0, p.1)) {
                            wrong.push(format!("endpoint {p:?}: f outside its cell's"));
                            break;
                        }
                    }
                    if l.segments.is_empty() && l.undecided.is_empty() {
                        wrong.push("nothing drawn".to_owned());
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Class 3, curves against closed forms (§3, §9, C0006): the circle, the
/// folium of Descartes and `x^4 + y^4 = 1` on `-2 .. 2` (256 cells per
/// axis), `f = g` read as `f - g`.
#[test]
fn implicit_curves() {
    let w = [-2.0, 2.0, -2.0, 2.0];
    curve_rows(&[
        (
            "plotimplicit(x^2+y^2=1,[x=-2..2,y=-2..2])",
            w,
            [256.0, 256.0],
            circle,
        ),
        (
            "plotimplicit(x^3+y^3-3*x*y,x=-2..2,y=-2..2)",
            w,
            [256.0, 256.0],
            folium,
        ),
        (
            "plotimplicit(x^4+y^4-1,x=-2..2,y=-2..2)",
            w,
            [256.0, 256.0],
            quartic,
        ),
    ]);
}

/// Class 3 departures, curves (§3, §9), ours checked (C0044): giac answers
/// `x^2+y^2-1` as a circle (`circle(pnt[group[-1,1],0,2*pi])`, p7.out:1),
/// ours subdivides `-5 .. 5`; giac answers `[]` for `x^4+y^4-1` at steps 1
/// (proto/plot/p2.out:9), ours draws it on 4 x 4 cells.
#[test]
fn implicit_departures() {
    curve_rows(&[
        (
            "plotimplicit(x^2+y^2-1,x,y)",
            [-5.0, 5.0, -5.0, 5.0],
            [256.0, 256.0],
            circle,
        ),
        (
            "plotimplicit(x^4+y^4-1,x=-2..2,y=-2..2,xstep=1,ystep=1)",
            [-2.0, 2.0, -2.0, 2.0],
            [4.0, 4.0],
            quartic,
        ),
    ]);
}

/// Class 3 (§9): giac's own points (its `group`s) inside the window lie in
/// our drawn cells (undecided, or holding a crossing segment's midpoint)
/// widened by one cell: `x^4+y^4-1` on `-2 .. 2` (p7.out:3; ours 256 cells
/// per axis) and the folium at steps 1 (p2.out:10; ours 4 x 4 cells).
#[test]
#[allow(clippy::many_single_char_names, reason = "x, y, p, s, t of §3")]
fn implicit_giac_points() {
    let Some(giac) = giac() else {
        return;
    };
    let w = [-2.0, 2.0, -2.0, 2.0];
    let rows: [(&str, usize); 2] = [
        ("plotimplicit(x^4+y^4-1,x=-2..2,y=-2..2)", 256),
        (
            "plotimplicit(x^3+y^3-3*x*y,x=-2..2,y=-2..2,xstep=1,ystep=1)",
            4,
        ),
    ];
    let failures = rows
        .iter()
        .map(|&(input, n)| {
            let mut wrong = Vec::new();
            match (answer(giac, input), lattice(input)) {
                (Err(e), _) | (_, Err(e)) => wrong.push(e),
                (Ok((theirs, _)), Ok(l)) => {
                    #[allow(clippy::cast_precision_loss, reason = "n ≤ 256")]
                    let (d, top) = ((w[1] - w[0]) / n as f64, (n - 1) as f64);
                    #[allow(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "clamped to 0 .. n"
                    )]
                    let index = |v: f64, lo: f64| ((v - lo) / d).floor().clamp(0.0, top) as usize;
                    let mut drawn = vec![vec![false; n]; n];
                    for r in &l.undecided {
                        let (i0, i1) = (index(r[0] + d / 4.0, w[0]), index(r[1] - d / 4.0, w[0]));
                        let (j0, j1) = (index(r[2] + d / 4.0, w[2]), index(r[3] - d / 4.0, w[2]));
                        for row in &mut drawn[i0..=i1] {
                            for c in &mut row[j0..=j1] {
                                *c = true;
                            }
                        }
                    }
                    for s in &l.segments {
                        let m = (f64::midpoint(s[0].0, s[1].0), f64::midpoint(s[0].1, s[1].1));
                        drawn[index(m.0, w[0])][index(m.1, w[2])] = true;
                    }
                    let points: Vec<Sample> = theirs
                        .iter()
                        .flat_map(|p| p.runs.iter().flatten().copied())
                        .filter(|&p| inside(p, &w))
                        .collect();
                    if points.is_empty() {
                        wrong.push("giac's points: none in the window".to_owned());
                    }
                    for p in points {
                        let (i, j) = (index(p.0, w[0]), index(p.1, w[2]));
                        let near = (i.saturating_sub(1)..=(i + 1).min(n - 1)).any(|a| {
                            (j.saturating_sub(1)..=(j + 1).min(n - 1)).any(|b| drawn[a][b])
                        });
                        if !near {
                            wrong.push(format!("giac's {p:?} not near a drawn cell"));
                            break;
                        }
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Three-valued, with a margin: `Some(true)` when `a < b` clearly,
/// `Some(false)` when `a > b` clearly, `None` near the boundary.
fn less(a: f64, b: f64) -> Option<bool> {
    let m = 1e-9 * a.abs().max(b.abs()).max(1.0);
    if a < b - m {
        Some(true)
    } else if a > b + m {
        Some(false)
    } else {
        None
    }
}

fn and(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}

fn or(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// An inequation row: input, window `[x0, x1, y0, y1]`, each entry's
/// inequation (three-valued, [`less`]).
type InequationRow = (
    &'static str,
    [f64; 4],
    &'static [fn(f64, f64) -> Option<bool>],
);

/// Class 3 checks of inequation rows (§9): one item per entry, attribute
/// `(56 + k) | FILL`, `gl_ortho = 1` in the view; on a 50 x 50 grid of the
/// window every point in a true cell satisfies the inequation, and every
/// point that satisfies it lies in a true or undecided cell (points within
/// 1e-9 of the boundary skipped).
fn inequation_rows(rows: &[InequationRow]) {
    let failures = rows
        .iter()
        .map(|&(input, w, tests)| {
            let mut wrong = Vec::new();
            match lattice(input) {
                Err(e) => wrong.push(e),
                Ok(l) => {
                    let attrs: Vec<i64> = (0..tests.len())
                        .map(|k| (56 + i64::try_from(k).unwrap_or(0)) | FILL)
                        .collect();
                    if l.attrs != attrs {
                        wrong.push(format!("attributes {:?}", l.attrs));
                    }
                    if view_entry(&l.view, "gl_ortho").and_then(Expr::as_i64) != Some(1) {
                        wrong.push(format!("view {:?}", l.view));
                    }
                    if l.proven.len() == tests.len() {
                        for (k, (proven, test)) in l.proven.iter().zip(tests).enumerate() {
                            let all: Vec<[f64; 4]> =
                                proven.iter().chain(&l.undecided).copied().collect();
                            for a in 0..50 {
                                for b in 0..50 {
                                    let p = (
                                        w[0] + (f64::from(a) + 0.5) * (w[1] - w[0]) / 50.0,
                                        w[2] + (f64::from(b) + 0.5) * (w[3] - w[2]) / 50.0,
                                    );
                                    match test(p.0, p.1) {
                                        Some(false) if proven.iter().any(|r| inside(p, r)) => {
                                            wrong.push(format!("entry {k}: {p:?} true, fails"));
                                        }
                                        Some(true) if !all.iter().any(|r| inside(p, r)) => {
                                            wrong
                                                .push(format!("entry {k}: {p:?} holds, not drawn"));
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                    } else {
                        wrong.push(format!("{} cell items", l.proven.len()));
                    }
                }
            }
            wrong.truncate(5);
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Class 3, inequations against their definitions (§3, §9, C0006): a half
/// plane, a disc, a list (giac's p7.cas:5, 56 and 57 with the fill bit),
/// an `and`/`or`; and the departures, ours checked (C0044): `x+y<1` on the
/// default window (giac a filled polygon with `gl_y=-7.5..7.5`,
/// `gl_ortho=1`, p7.out:7), the bare `1-x-y` read as `1-x-y >= 0` (giac a
/// line, p7.out:6).
#[test]
fn inequations() {
    let unit = [-1.0, 1.0, -1.0, 1.0];
    let two = [-2.0, 2.0, -2.0, 2.0];
    inequation_rows(&[
        (
            "plotinequation(x+y<1,[x=-1..1,y=-1..1])",
            unit,
            &[|x, y| less(x + y, 1.0)],
        ),
        (
            "plotinequation(x^2+y^2<1,x=-2..2,y=-2..2)",
            two,
            &[|x, y| less(x * x + y * y, 1.0)],
        ),
        (
            "plotinequation([x+y>1,x<y],[x=-1..1,y=-1..1],xstep=1,ystep=1)",
            unit,
            &[|x, y| less(1.0, x + y), |x, y| less(x, y)],
        ),
        (
            "plotinequation((x>0 and y>0) or x^2+y^2<1,x=-2..2,y=-2..2)",
            two,
            &[|x, y| or(and(less(0.0, x), less(0.0, y)), less(x * x + y * y, 1.0))],
        ),
        (
            "plotinequation(x+y<1)",
            [-5.0, 5.0, -5.0, 5.0],
            &[|x, y| less(x + y, 1.0)],
        ),
        (
            "plotinequation(1-x-y,[x=-1..1,y=-1..1],xstep=1,ystep=1)",
            unit,
            &[|x, y| less(x + y, 1.0)],
        ),
    ]);
}

/// `imfplot` and `plotimf` (CAS-724, p8.cas, p7.cas:8-10; answers in the
/// `.out` beside them): per drawn row giac's label (`[word, "IMF k", "IMF
/// k"]`, our text), the range label (`%.3g` of `1.11*max|row|`), the
/// curve (a `group`, our one-run curve) and the frame (a closed `group` of
/// five points, our polygon of four); `count`, `index` (a list, a range),
/// `residue`, `input`, `max=false`, `display`/`color`, the positional
/// count; `axes=0` against our view.
#[test]
fn imf_plots() {
    const ROW: &[&[usize]] = &[&[1], &[1], &[3], &[5]];
    const PAIR: &[&[usize]] = &[&[1], &[1], &[3], &[5], &[1], &[1], &[3], &[5]];
    check(&[
        ("imfplot([[100,-1234.5,3]])", ROW),
        ("imfplot([[0.001,0.0002,-0.00005]])", ROW),
        (
            "imfplot([[1,2,3],[0,-1,0.5]],residue=[1,1,1])",
            &[
                &[1],
                &[1],
                &[3],
                &[5],
                &[1],
                &[1],
                &[3],
                &[5],
                &[1],
                &[3],
                &[5],
            ],
        ),
        (
            "imfplot([[1,2,3],[0,-1,0.5]],max=false)",
            &[&[1], &[3], &[5], &[1], &[3], &[5]],
        ),
        ("imfplot([[1,2,3],[0,-1,0.5],[2,2,2]],index=[0,2])", PAIR),
        (
            "imfplot([[1,2,3],[0,-1,0.5]],input=[3,3,3],count=1)",
            &[&[1], &[3], &[5], &[1], &[1], &[3], &[5]],
        ),
        (
            "imfplot([[1,2,3],[0,-1,0.5]],index=1..1,color=red+line_width_2)",
            ROW,
        ),
        ("imfplot([[1,2,3],[0,-1,0.5]])", PAIR),
        ("imfplot([[1,2,3],[0,-1,0.5]],1)", ROW),
        (
            "plotimf([[1,-2],[3,4]],display=red)",
            &[&[1], &[1], &[2], &[5], &[1], &[1], &[2], &[5]],
        ),
    ]);
}

/// Departure, ours checked only (C0044), class 6: a row of zeros, giac's
/// curve `undef-undef*i` (p8.out:7); ours its label, the range label `0`,
/// the flat line at `y - 0.5 = 0.65` and the frame.
#[test]
fn imf_zero_row() {
    let (_, items) = graphic("imfplot([[0,0,0]])").expect("a graphic");
    let kinds: Vec<&str> = items.iter().map(|i| i.kind).collect();
    assert_eq!(kinds, ["text", "text", "curve", "polygon"]);
    assert_eq!(items[1].legend, "0");
    let line: Vec<(f64, f64)> = items[2].runs[0]
        .iter()
        .map(|p| (p.0.mid, p.1.mid))
        .collect();
    let y = 1.15 - 0.5;
    assert_eq!(line, [(0.0, y), (1.0, y), (2.0, y)]);
}

/// `plotarea` and `areaplot` (CAS-725, misc.cc:6332-6476; p9.cas, p2.cas:12,
/// answers in the `.out` beside them): the filled polygon (giac's plain
/// list or `group`, `b, a, …, b`; ours without the repeated `b`), its
/// attribute (`color =` on it only) and legend (`%.3g` of the value), then
/// `f`'s curve twice as `nstep = 401`, 56 and 4325377, sample by sample.
#[test]
fn plot_areas() {
    const CURVES: [&[usize]; 2] = [&[402], &[402]];
    check(&[
        (
            "plotarea(x^2,x=0..1,2,trapezoid)",
            &[&[5], CURVES[0], CURVES[1]],
        ),
        (
            "plotarea(x^2,x=0..1,5,trapezoid)",
            &[&[8], CURVES[0], CURVES[1]],
        ),
        (
            "plotarea(x^2,x=0..1,5,middle_point)",
            &[&[12], CURVES[0], CURVES[1]],
        ),
        (
            "plotarea(x^2,x=0..1,4,left_rectangle)",
            &[&[10], CURVES[0], CURVES[1]],
        ),
        (
            "plotarea(x^2,x=0..1,4,right_rectangle)",
            &[&[10], CURVES[0], CURVES[1]],
        ),
        ("plotarea(x^2,x=0..1,4)", &[&[7], CURVES[0], CURVES[1]]),
        (
            "plotarea(sin(x),x=0..pi,3,trapezoid)",
            &[&[6], CURVES[0], CURVES[1]],
        ),
        (
            "plotarea(x^2,x=0..1,2,trapezoid,color=red)",
            &[&[5], CURVES[0], CURVES[1]],
        ),
        (
            "plotarea(x^2-1,x=-1..2,3,trapezoid)",
            &[&[6], CURVES[0], CURVES[1]],
        ),
        (
            "areaplot(exp(x),x=0..1,3,middle_point)",
            &[&[8], CURVES[0], CURVES[1]],
        ),
        ("plotarea(x^2,x=0..1)", &[&[404]]),
    ]);
}

/// Departures, ours checked (C0044). `simpson` (p9.out:6: giac draws no
/// vertex and labels it `0`): ours refused, the call stays. Class 2, a
/// linear `f` (p9.out:12: giac's curves are two-point segments): our
/// polygon as giac's, our curves one run of 402 samples on giac's grid and
/// on the line.
#[test]
fn plot_area_departures() {
    let mut failures = Vec::new();
    let input = "plotarea(x^2,x=0..1,4,simpson)";
    let wrong = match ours(input) {
        Err(e) => vec![format!("ours: {e}")],
        Ok(e) if e.head().and_then(Expr::as_symbol) == Some(Symbol::GRAPHIC) => {
            vec!["drawn".to_owned()]
        }
        Ok(_) => Vec::new(),
    };
    failures.push((input, wrong));
    let input = "plotarea(1/3*x,x=0..1,3,trapezoid)";
    let mut wrong = Vec::new();
    match graphic(input) {
        Err(e) => wrong.push(e),
        Ok((_, items)) if items.len() != 3 => wrong.push(format!("{} items", items.len())),
        Ok((_, items)) => {
            if let Some(giac) = giac() {
                match answer(giac, input) {
                    Ok((theirs, _)) if !theirs.is_empty() => {
                        wrong.extend(differences(&theirs[..1], &items[..1]));
                    }
                    Ok(_) => wrong.push("giac drew nothing".to_owned()),
                    Err(e) => wrong.push(e),
                }
            }
            let xs = grid(0.0, 1.0, 1.0 / 401.0);
            for (curve, attr) in items[1..].iter().zip([56, 4_325_377]) {
                if curve.kind != "curve" || curve.runs.len() != 1 || curve.attr != attr {
                    wrong.push(format!(
                        "{} {} runs, attr {}",
                        curve.kind,
                        curve.runs.len(),
                        curve.attr
                    ));
                }
                on_grid(curve, &xs, |x| x / 3.0, &mut wrong);
            }
        }
    }
    failures.push((input, wrong));
    report(failures);
}

/// One level of our `plotcontour` (CAS-725, §3): its legend, its items'
/// attribute words, crossing segments and undecided cells.
struct Contour {
    legend: String,
    attrs: Vec<i64>,
    segments: Vec<[(f64, f64); 2]>,
    undecided: Vec<[f64; 4]>,
}

/// Our `plotcontour` read per level: a `GraphicCurve` then a
/// `GraphicCells` of the same legend each.
fn contours(input: &str) -> Result<Vec<Contour>, String> {
    let g = ours(input).map_err(|e| format!("ours: {e}"))?;
    if g.head().and_then(Expr::as_symbol) != Some(Symbol::GRAPHIC) || g.args().len() != 3 {
        return Err(format!("not a graphic: {g:?}"));
    }
    let mut levels: Vec<Contour> = Vec::new();
    for item in g.args()[2].args() {
        let args = item.args();
        let (Some(attr), Some(legend)) = (
            args.first().and_then(Expr::as_i64),
            args.get(1).and_then(Expr::as_str),
        ) else {
            return Err(format!("attribute or legend: {item:?}"));
        };
        match item.head().and_then(Expr::as_symbol) {
            Some(Symbol::GRAPHIC_CURVE) if args.len() == 3 => {
                let mut segments = Vec::new();
                for run in args[2].args() {
                    let run = points(run.args())?;
                    for w in run.windows(2) {
                        segments.push([(w[0].0.mid, w[0].1.mid), (w[1].0.mid, w[1].1.mid)]);
                    }
                }
                levels.push(Contour {
                    legend: legend.to_owned(),
                    attrs: vec![attr],
                    segments,
                    undecided: Vec::new(),
                });
            }
            Some(Symbol::GRAPHIC_CELLS) if args.len() == 5 => match levels.last_mut() {
                Some(l) if l.legend == legend && l.attrs.len() == 1 => {
                    if !args[2].args().is_empty() || !args[4].args().is_empty() {
                        return Err(format!("decided cells or values: {item:?}"));
                    }
                    l.attrs.push(attr);
                    l.undecided = rectangles(&args[3])?;
                }
                _ => return Err(format!("cells without their curve: {item:?}")),
            },
            _ => return Err(format!("not a contour item: {item:?}")),
        }
    }
    if levels.iter().any(|l| l.attrs.len() != 2) {
        return Err("a curve without its cells".to_owned());
    }
    Ok(levels)
}

/// 400 points of the circle of radius `r` about 0.
fn ring(r: f64) -> Vec<(f64, f64)> {
    (0..400)
        .map(|k| {
            let t = f64::from(k) * std::f64::consts::TAU / 400.0;
            (r * t.cos(), r * t.sin())
        })
        .collect()
}

/// A contour row: input, window `[x0, x1, y0, y1]`, finest cells per axis,
/// and the levels drawn in order, each its legend and points on its curve.
type ContourRow = (
    &'static str,
    [f64; 4],
    [f64; 2],
    &'static [(&'static str, fn() -> Vec<(f64, f64)>)],
);

/// Class 3, contour lines against closed forms (§3, §9, C0006), on giac's
/// probes p2.cas:11, p9.cas:22-23 (`[-1, 1]`, steps 0.5, 4 x 4 cells): our
/// levels drawn are those listed (a level with nothing omitted: `x + y = 3`
/// leaves the window), in the given order, their legends giac's third slots
/// (`0.25`, `1`, `1/2`, `0`), attributes 56; each level's points in the
/// window lie in one of its undecided cells or within one finest cell's
/// diagonal of its segments, and it has segments.
#[test]
fn contour_curves() {
    const W: [f64; 4] = [-1.0, 1.0, -1.0, 1.0];
    let rows: [ContourRow; 3] = [
        (
            "plotcontour(x^2+y^2,[x=-1..1,y=-1..1],[0.25,1],xstep=0.5,ystep=0.5)",
            W,
            [4.0, 4.0],
            &[("0.25", || ring(0.5)), ("1", || ring(1.0))],
        ),
        (
            "plotcontour(x^2+y^2,[x=-1..1,y=-1..1],[1/2],xstep=0.5,ystep=0.5)",
            W,
            [4.0, 4.0],
            &[("1/2", || ring(std::f64::consts::FRAC_1_SQRT_2))],
        ),
        (
            "plotcontour(x+y,[x=-1..1,y=-1..1],[0,3],xstep=0.5,ystep=0.5)",
            W,
            [4.0, 4.0],
            &[("0", || {
                (-100..=100)
                    .map(|k| f64::from(k) / 100.0)
                    .map(|t| (t, -t))
                    .collect()
            })],
        ),
    ];
    let failures = rows
        .iter()
        .map(|&(input, w, n, expected)| {
            let mut wrong = Vec::new();
            match contours(input) {
                Err(e) => wrong.push(e),
                Ok(levels) => {
                    let legends: Vec<&str> = levels.iter().map(|l| l.legend.as_str()).collect();
                    let want: Vec<&str> = expected.iter().map(|e| e.0).collect();
                    if legends != want {
                        wrong.push(format!("levels {legends:?}, expected {want:?}"));
                    }
                    let diagonal =
                        ((w[1] - w[0]) / n[0]).hypot((w[3] - w[2]) / n[1]) * (1.0 + 1e-9);
                    for (level, &(legend, points)) in levels.iter().zip(expected) {
                        if level.attrs != [56, 56] {
                            wrong.push(format!("{legend}: attributes {:?}", level.attrs));
                        }
                        if level.segments.is_empty() {
                            wrong.push(format!("{legend}: no segment"));
                        }
                        let missed = points().into_iter().filter(|&p| inside(p, &w)).find(|&p| {
                            !level.undecided.iter().any(|r| inside(p, r))
                                && !level.segments.iter().any(|s| distance(p, s) <= diagonal)
                        });
                        if let Some(p) = missed {
                            wrong.push(format!("{legend}: {p:?} not drawn"));
                        }
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Class 3 (§9): giac's contour lines (p9.cas:19-23, p2.cas:11) against
/// ours. The levels giac draws are ours with segments, in order, legends
/// equal (default levels `0 .. 10`: giac draws `1 .. 10` on `-5 .. 5` and
/// `1` on `[-1, 1]`; our level 0 of `x^2 + y^2` and 2 on `[-1, 1]` touch a
/// corner only, undecided cells and no segment); giac's points of each
/// level lie in that level's drawn cells (undecided, or holding a segment's
/// midpoint) widened by one cell (ours 256 cells per axis on `-5 .. 5`, 4
/// on `[-1, 1]` at steps 0.5).
#[test]
#[allow(clippy::many_single_char_names, reason = "x, y, p, s, t of §3")]
fn contour_giac_points() {
    let Some(giac) = giac() else {
        return;
    };
    let wide = [-5.0, 5.0, -5.0, 5.0];
    let unit = [-1.0, 1.0, -1.0, 1.0];
    let rows: [(&str, [f64; 4], usize); 6] = [
        (
            "plotcontour(x^2+y^2,[x=-1..1,y=-1..1],xstep=0.5,ystep=0.5)",
            unit,
            4,
        ),
        ("plotcontour(x^2+y^2)", wide, 256),
        ("plotcontour(x^2+y^2,[x,y],[1])", wide, 256),
        (
            "plotcontour(x+y,[x=-1..1,y=-1..1],[0,3],xstep=0.5,ystep=0.5)",
            unit,
            4,
        ),
        (
            "plotcontour(x^2+y^2,[x=-1..1,y=-1..1],[1/2],xstep=0.5,ystep=0.5)",
            unit,
            4,
        ),
        (
            "plotcontour(x^2+y^2,[x=-1..1,y=-1..1],[0.25,1],xstep=0.5,ystep=0.5)",
            unit,
            4,
        ),
    ];
    let failures = rows
        .iter()
        .map(|&(input, w, n)| {
            let mut wrong = Vec::new();
            match (answer(giac, input), contours(input)) {
                (Err(e), _) | (_, Err(e)) => wrong.push(e),
                (Ok((theirs, _)), Ok(levels)) => {
                    let drawn: Vec<&Contour> =
                        levels.iter().filter(|l| !l.segments.is_empty()).collect();
                    let ours: Vec<&str> = drawn.iter().map(|l| l.legend.as_str()).collect();
                    let giacs: Vec<&str> = theirs.iter().map(|p| p.legend.as_str()).collect();
                    if ours != giacs {
                        wrong.push(format!("levels drawn {ours:?}, giac's {giacs:?}"));
                    }
                    #[allow(clippy::cast_precision_loss, reason = "n ≤ 256")]
                    let (d, top) = ((w[1] - w[0]) / n as f64, (n - 1) as f64);
                    #[allow(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "clamped to 0 .. n"
                    )]
                    let index = |v: f64, lo: f64| ((v - lo) / d).floor().clamp(0.0, top) as usize;
                    for p in &theirs {
                        let Some(level) = levels.iter().find(|l| l.legend == p.legend) else {
                            wrong.push(format!("giac's level {} not ours", p.legend));
                            continue;
                        };
                        let mut cells = vec![vec![false; n]; n];
                        for r in &level.undecided {
                            let (i0, i1) =
                                (index(r[0] + d / 4.0, w[0]), index(r[1] - d / 4.0, w[0]));
                            let (j0, j1) =
                                (index(r[2] + d / 4.0, w[2]), index(r[3] - d / 4.0, w[2]));
                            for row in &mut cells[i0..=i1] {
                                for c in &mut row[j0..=j1] {
                                    *c = true;
                                }
                            }
                        }
                        for s in &level.segments {
                            let m = (f64::midpoint(s[0].0, s[1].0), f64::midpoint(s[0].1, s[1].1));
                            cells[index(m.0, w[0])][index(m.1, w[2])] = true;
                        }
                        let far = p.runs.iter().flatten().copied().find(|&q| {
                            let (i, j) = (index(q.0, w[0]), index(q.1, w[2]));
                            !(i.saturating_sub(1)..=(i + 1).min(n - 1)).any(|a| {
                                (j.saturating_sub(1)..=(j + 1).min(n - 1)).any(|b| cells[a][b])
                            })
                        });
                        if let Some(q) = far {
                            wrong.push(format!("giac's {q:?} (level {}) not near ours", p.legend));
                        }
                    }
                }
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// A density row: input, window `[x0, x1, y0, y1]`, cells per axis, the
/// `z` given, the closed form and the bands `k` derived by hand.
type DensityRow = (
    &'static str,
    [f64; 4],
    usize,
    Option<(f64, f64)>,
    fn(f64, f64) -> f64,
    &'static [i64],
);

/// What is wrong with our answer to a density row.
#[allow(clippy::many_single_char_names, reason = "x, y, w, z, f of §3")]
fn density_row(&(input, w, n, z, f, hand): &DensityRow) -> Vec<String> {
    let mut wrong = Vec::new();
    if let Some(giac) = giac() {
        match giac.eval(&format!("string({input})")) {
            Ok(s) if s.contains("1073742080") => {}
            Ok(s) => wrong.push(format!("giac's frame: {}", &s[..s.len().min(80)])),
            Err(e) => wrong.push(format!("giac: {e}")),
        }
    }
    let g = match ours(input) {
        Ok(g) if g.head().and_then(Expr::as_symbol) == Some(Symbol::GRAPHIC) => g,
        Ok(g) => return vec![format!("not a graphic: {g:?}")],
        Err(e) => return vec![format!("ours: {e}")],
    };
    let items = g.args()[2].args();
    let [item] = items else {
        return vec![format!("{} items", items.len())];
    };
    let args = item.args();
    if item.head().and_then(Expr::as_symbol) != Some(Symbol::GRAPHIC_CELLS)
        || args.len() != 5
        || args[0].as_i64() != Some(FILL | 256)
        || args[1].as_str() != Some("")
        || !args[3].args().is_empty()
    {
        return vec![format!("item {item:?}")];
    }
    let cells = match rectangles(&args[2]) {
        Ok(c) => c,
        Err(e) => return vec![e],
    };
    let words: Vec<Option<i64>> = args[4].args().iter().map(Expr::as_i64).collect();
    #[allow(clippy::cast_precision_loss, reason = "n ≤ 2")]
    let (dx, dy) = ((w[1] - w[0]) / n as f64, (w[3] - w[2]) / n as f64);
    let lattice: Vec<[f64; 4]> = (0..n)
        .flat_map(|j| (0..n).map(move |i| (i, j)))
        .map(|(i, j)| {
            #[allow(clippy::cast_precision_loss, reason = "n ≤ 2")]
            let (i, j) = (i as f64, j as f64);
            [
                w[0] + i * dx,
                w[0] + (i + 1.0) * dx,
                w[2] + j * dy,
                w[2] + (j + 1.0) * dy,
            ]
        })
        .collect();
    if cells != lattice {
        wrong.push(format!("cells {cells:?}, expected {lattice:?}"));
    }
    let values: Vec<f64> = cells
        .iter()
        .map(|c| f(f64::midpoint(c[0], c[1]), f64::midpoint(c[2], c[3])))
        .collect();
    let (zmin, zmax) = z.unwrap_or_else(|| {
        (
            values.iter().copied().fold(f64::INFINITY, f64::min),
            values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        )
    });
    #[allow(clippy::cast_possible_truncation, reason = "clamped to 0 ..= 104")]
    let band = |v: f64| {
        if zmax > zmin {
            ((v - zmin) / (zmax - zmin) * 105.0)
                .floor()
                .clamp(0.0, 104.0) as i64
        } else {
            0
        }
    };
    let expected: Vec<Option<i64>> = values
        .iter()
        .map(|&v| Some(FILL | (257 + band(v))))
        .collect();
    let by_hand: Vec<Option<i64>> = hand.iter().map(|k| Some(FILL | (257 + k))).collect();
    if words != expected || words != by_hand {
        wrong.push(format!("words {words:?}, expected {expected:?}"));
    }
    wrong
}

/// Class 3 departures, density plots (§3, §9), ours checked (C0044), on
/// giac's probes p9.cas:24-25 and p1.cas:22: one `GraphicCells[FILL | 256,
/// "", cells, {}, words]` (giac's frame word, 1073742080, is in its answer
/// too), the cells the lattice (`ceil(width/step)` per axis) in row-major
/// order, each word `FILL | (257 + k)` with `k` the floor of `105 (v -
/// zmin)/(zmax - zmin)` clamped to `0 .. 104` (0 when `zmax == zmin`), `v`
/// the closed form at the cell's centre, `zmin .. zmax` the `z` given or
/// our values' least and greatest. Hand-derived for `x + y` (centre values
/// 0.5, 1, 1, 1.5): `k` 0, 52, 52, 104; with `z = 0 .. 4`: 13, 26, 26, 39.
/// giac fills one polygon per band between its contour lines and adds a
/// colour bar.
#[test]
fn density_departures() {
    let rows: [DensityRow; 3] = [
        (
            "plotdensity(x+y,[x=0..1,y=0..1],xstep=0.5,ystep=0.5)",
            [0.0, 1.0, 0.0, 1.0],
            2,
            None,
            |x, y| x + y,
            &[0, 52, 52, 104],
        ),
        (
            "plotdensity(x+y,[x=0..1,y=0..1],z=0..4,xstep=0.5,ystep=0.5)",
            [0.0, 1.0, 0.0, 1.0],
            2,
            Some((0.0, 4.0)),
            |x, y| x + y,
            &[13, 26, 26, 39],
        ),
        (
            "plotdensity(x^2+y^2,[x=-1..1,y=-1..1],xstep=1,ystep=1)",
            [-1.0, 1.0, -1.0, 1.0],
            2,
            None,
            |x, y| x * x + y * y,
            &[0, 0, 0, 0],
        ),
    ];
    let failures = rows.iter().map(|r| (r.0, density_row(r))).collect();
    report(failures);
}

/// T8's slope fields against giac (CAS-726; probes
/// crates/cas-core/proto/plot/p2.cas:5-6, p10.cas:8-10, 12, 13, 15, 17,
/// 18): one `vector` per grid point where `p` and `q` are finite (giac's
/// `group[pnt(…), …]`), attribute and both ends.
#[test]
fn plot_fields() {
    check(&[
        ("plotfield(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1)", &[]),
        ("plotfield([1,x],[x=-1..1,y=-1..1],xstep=1,ystep=1)", &[]),
        ("plotfield(x*y,[x=-1..1,y=-1..1])", &[]),
        ("plotfield(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=0.5)", &[]),
        (
            "plotfield(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,normalize)",
            &[],
        ),
        (
            "plotfield([-y,x],[x=-1..1,y=-1..1],xstep=1,ystep=1,color=red)",
            &[],
        ),
        ("plotfield(x*y,x=-1..1,y=-1..1,xstep=1,ystep=1)", &[]),
        ("fieldplot(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1)", &[]),
        ("plotfield(1/x,[x=-1..1,y=-1..1],xstep=1,ystep=1)", &[]),
        ("plotfield(x*y,[x=0..1,y=0..1],nstep=3)", &[]),
    ]);
}

/// Our vectors against the field `f(x, y) = (p, q)` on the grid `xs × ys`
/// (`x` outer), `e` giac's `min(hx, hy)/2`.
fn on_field(
    items: &[Item],
    (xs, ys): (&[f64], &[f64]),
    e: f64,
    f: fn(f64, f64) -> (f64, f64),
    wrong: &mut Vec<String>,
) {
    let grid: Vec<(f64, f64)> = xs
        .iter()
        .flat_map(|&x| ys.iter().map(move |&y| (x, y)))
        .collect();
    if items.len() != grid.len() {
        wrong.push(format!("{} vectors, the grid {}", items.len(), grid.len()));
        return;
    }
    for (item, &(x, y)) in items.iter().zip(&grid) {
        let (p, q) = f(x, y);
        let want = [(x, y), (x + e * p, y + e * q)];
        let ok = item.kind == "vector"
            && matches!(&item.runs[..], [run] if run.len() == 2
                && run.iter().zip(want).all(|(o, w)| agrees(w.0, o.0) && agrees(w.1, o.1)));
        if !ok {
            wrong.push(format!("{item:?} at ({x}, {y})"));
        }
    }
}

/// Our one curve's samples: `n` of them from `lo` to `hi`, each `x + i*y`
/// with `y` the closed form at `x`.
fn on_solution(
    item: &Item,
    n: usize,
    (lo, hi): (f64, f64),
    y: fn(f64) -> f64,
    wrong: &mut Vec<String>,
) {
    let samples: Vec<&Point> = item.runs.iter().flatten().collect();
    if item.kind != "curve" || item.runs.len() != 1 || samples.len() != n {
        wrong.push(format!(
            "{} {} runs, {} samples",
            item.kind,
            item.runs.len(),
            samples.len()
        ));
        return;
    }
    if !agrees(lo, samples[0].0) || !agrees(hi, samples[n - 1].0) {
        wrong.push(format!("ends {:?} {:?}", samples[0].0, samples[n - 1].0));
    }
    for &&(x, v) in &samples {
        if !agrees(y(x.mid), v) || x.mid.is_nan() {
            wrong.push(format!("sample {:?}", (x, v)));
        }
    }
}

/// Whether `input` is left as it was (a refusal), or why not.
fn left(input: &str) -> Vec<String> {
    match ours(input) {
        Err(e) => vec![format!("ours: {e}")],
        Ok(e) if e.head().and_then(Expr::as_symbol) == Some(Symbol::GRAPHIC) => {
            vec!["drawn".to_owned()]
        }
        Ok(_) => Vec::new(),
    }
}

/// Departures of `plotfield`, ours checked (C0044). Class 6 `y'=x*y`
/// (p10.out:14: giac reads the difference `y' - x*y` again and draws `q =
/// -x*y`): ours `q = x*y`, written `yp=x*y` (our reader lexes no `y'`;
/// any equation's right side is the field). Class 5 trailing ranges after `[x, y]` (p1.out:16:
/// giac ignores them and draws `-5 .. 5`): ours on `[-1, 1]²`. `plotode =
/// [0, 1]` (p10.out:16): the vectors as giac's, our curve on `e^(x²/2)`
/// over `-1 .. 1` by 100 steps (giac's curve is its own, attribute 0).
/// `plotfield(-y,x,[…])` (p10.out:11, giac "Invalid dimension"): ours
/// refused too.
#[test]
fn plot_field_departures() {
    let unit: &[f64] = &[-1.0, 0.0, 1.0];
    let mut failures = Vec::new();
    for (input, f) in [
        (
            "plotfield(yp=x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1)",
            (|x, y| (1.0, x * y)) as fn(f64, f64) -> (f64, f64),
        ),
        (
            "plotfield(x*y,[x,y],xstep=1,ystep=1,x=-1..1,y=-1..1)",
            |x, y| (1.0, x * y),
        ),
    ] {
        let mut wrong = Vec::new();
        match graphic(input) {
            Ok((_, items)) => on_field(&items, (unit, unit), 0.5, f, &mut wrong),
            Err(e) => wrong.push(e),
        }
        failures.push((input, wrong));
    }
    let input = "plotfield(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,plotode=[0,1])";
    let mut wrong = Vec::new();
    match graphic(input) {
        Ok((_, items)) if items.len() == 10 => {
            on_field(
                &items[..9],
                (unit, unit),
                0.5,
                |x, y| (1.0, x * y),
                &mut wrong,
            );
            if let Some(giac) = giac() {
                match answer(giac, input) {
                    Ok((theirs, _)) if theirs.len() == 10 => {
                        wrong.extend(differences(&theirs[..9], &items[..9]));
                    }
                    Ok((theirs, _)) => wrong.push(format!("giac's {} items", theirs.len())),
                    Err(e) => wrong.push(e),
                }
            }
            on_solution(
                &items[9],
                101,
                (-1.0, 1.0),
                |x| (x * x / 2.0).exp(),
                &mut wrong,
            );
            if items[9].attr != 56 {
                wrong.push(format!("curve attr {}", items[9].attr));
            }
        }
        Ok((_, items)) => wrong.push(format!("{} items", items.len())),
        Err(e) => wrong.push(e),
    }
    failures.push((input, wrong));
    let input = "plotfield(-y,x,[x=-1..1,y=-1..1],xstep=1,ystep=1)";
    failures.push((input, left(input)));
    report(failures);
}

/// A `plotode` row: input, sample count, first and last abscissa, the
/// closed form.
type OdeRow = (&'static str, usize, (f64, f64), fn(f64) -> f64);

/// `plotode`, class 6 (giac's curves repeat `i` and miss the solution,
/// p10.out:2-4, p2.out:7): ours against the closed forms within our balls
/// widened as §9. `y' = y` from `[0, 1]` (`e^x`) over `0 .. 1` by 0.5, as
/// `odeplot` too, over `-1 .. 1` by 0.25; `y' = -y` over `0 .. 2` by 0.5;
/// `color=red` by 100 steps, its word 1 as giac's; class 4 the default
/// `-5 .. 5` (giac integrates 500 steps unbounded, p10.out:1); class 5 the
/// system `[-y, x]` in `[t, x, y]` from `[0, 1, 0]` (`cos t + i sin t`;
/// giac draws it in 3D, p10.out:5).
#[test]
fn plot_ode_departures() {
    let rows: [OdeRow; 6] = [
        (
            "plotode(y,[x,y],[0,1],x=0..1,tstep=0.5)",
            3,
            (0.0, 1.0),
            f64::exp,
        ),
        (
            "odeplot(y,[x,y],[0,1],x=0..1,tstep=0.5)",
            3,
            (0.0, 1.0),
            f64::exp,
        ),
        (
            "plotode(y,[x,y],[0,1],x=-1..1,tstep=0.25)",
            9,
            (-1.0, 1.0),
            f64::exp,
        ),
        (
            "plotode(-y,[x,y],[0,1],x=0..2,tstep=0.5)",
            5,
            (0.0, 2.0),
            |x| (-x).exp(),
        ),
        (
            "plotode(y,[x,y],[0,1],x=0..1,color=red)",
            101,
            (0.0, 1.0),
            f64::exp,
        ),
        ("plotode(y,[x,y],[0,1])", 101, (-5.0, 5.0), f64::exp),
    ];
    let mut failures = Vec::new();
    for (input, n, ends, y) in rows {
        let mut wrong = Vec::new();
        match one_curve(input) {
            Ok((_, curve)) => {
                on_solution(&curve, n, ends, y, &mut wrong);
                let word = if input.contains("color=red") { 1 } else { 56 };
                if curve.attr != word {
                    wrong.push(format!("attr {}", curve.attr));
                }
            }
            Err(e) => wrong.push(e),
        }
        failures.push((input, wrong));
    }
    let input = "plotode(y,[x,y],[0,1],x=0..1,color=red)";
    if let Some(giac) = giac() {
        let wrong = match answer(giac, input) {
            Ok((theirs, _)) if theirs.len() == 1 && theirs[0].attr == 1 => Vec::new(),
            Ok((theirs, _)) => vec![format!("giac's {theirs:?}")],
            Err(e) => vec![e],
        };
        failures.push((input, wrong));
    }
    let input = "plotode([-y,x],[t,x,y],[0,1,0],t=0..1,tstep=0.5)";
    let mut wrong = Vec::new();
    match one_curve(input) {
        Ok((_, curve)) => {
            let samples: Vec<&Point> = curve.runs.iter().flatten().collect();
            let want: Vec<(f64, f64)> = [0.0, 0.5, 1.0_f64]
                .iter()
                .map(|t| (t.cos(), t.sin()))
                .collect();
            if samples.len() != want.len() {
                wrong.push(format!("{} samples", samples.len()));
            }
            for (o, w) in samples.iter().zip(&want) {
                if !agrees(w.0, o.0) || !agrees(w.1, o.1) {
                    wrong.push(format!("sample {o:?}, want {w:?}"));
                }
            }
        }
        Err(e) => wrong.push(e),
    }
    failures.push((input, wrong));
    report(failures);
}

/// T8's Markov graphs against giac (CAS-726, misc.cc:6564-6757; probes
/// crates/cas-core/proto/plot/p4.cas:13, p10.cas:19-24): the view
/// (`axes=0`, `gl_x`, `gl_y`), every state's point (attribute word, label,
/// position by parts), and per transition in giac's order its attribute
/// word and legend. Class 5 (§9): giac's arc `arc(l_i, l_j, 0.6)` is ours a
/// vector between two distinct states' points, checked ours; giac prints a
/// string legend quoted (p10.out:23 `"x":1/2`), ours by its content
/// (`x:1/2`): giac's labels are compared without their quotes.
#[test]
fn plot_probas() {
    let Some(giac) = giac() else {
        return;
    };
    let mut failures = Vec::new();
    for input in [
        "plotproba([[1/2,1/2],[1,0]])",
        "plotproba([[0,1],[1,0]])",
        "plotproba([[1/3,2/3,0],[0,1/2,1/2],[1,0,0]])",
        "plotproba([[0.5,0.5],[0.25,0.75]])",
        "plotproba([[1/2,1/2],[1,0]],[a,b])",
        "plotproba([[1/2,1/2],[1,0],[\"x\",\"y\"]])",
        "plotproba([[1/4,1/4,1/4,1/4],[1,0,0,0],[0,1,0,0],[0,0,1,0]])",
    ] {
        let mut wrong = Vec::new();
        match (answer(giac, input), graphic(input)) {
            (Ok((mut theirs, equations)), Ok((view, mine))) => {
                wrong.extend(view_differences(&equations, &view));
                for t in &mut theirs {
                    t.legend.retain(|c| c != '"');
                }
                let split = |kind: &str| theirs.iter().position(|t| t.kind != kind);
                let n = split("point").unwrap_or(theirs.len());
                let (points, arcs) = theirs.split_at(n);
                let m = mine.iter().take_while(|i| i.kind == "point").count();
                let (states, vectors) = mine.split_at(m);
                wrong.extend(differences(points, states));
                if arcs.len() != vectors.len() || arcs.iter().any(|a| a.kind != "arc") {
                    wrong.push(format!(
                        "{} vectors, giac's {:?}",
                        vectors.len(),
                        arcs.iter().map(|a| a.kind).collect::<Vec<_>>()
                    ));
                }
                let at = |p: &Point| {
                    states.iter().position(|s| {
                        let q = s.runs[0][0];
                        q.0.mid.to_bits() == p.0.mid.to_bits()
                            && q.1.mid.to_bits() == p.1.mid.to_bits()
                    })
                };
                for (k, (a, v)) in arcs.iter().zip(vectors).enumerate() {
                    if v.kind != "vector" || a.attr != v.attr || a.legend != v.legend {
                        wrong.push(format!(
                            "edge {k}: {} {} {:?}, giac's {} {:?}",
                            v.kind, v.attr, v.legend, a.attr, a.legend
                        ));
                    }
                    let ends: Vec<Option<usize>> = v.runs.iter().flatten().map(at).collect();
                    if !matches!(ends[..], [Some(i), Some(j)] if i != j) {
                        wrong.push(format!("edge {k}: ends {ends:?}"));
                    }
                }
            }
            (Err(e), _) | (_, Err(e)) => wrong.push(e),
        }
        failures.push((input, wrong));
    }
    report(failures);
}

/// T2's histograms against giac (CAS-734, CAS-DOC-63 §15.1; probes
/// crates/cas-core/proto/plot/stats.cas:1-7, stats2.cas:18): the view
/// (`gl_y`, `axes=3`) as values, then per class in giac's order its filled
/// polygon (giac's closed `line`, ours without the repeated point), its
/// left edge, top and connectors as segments; data alone, a start and
/// width, `[[value, count]]`, `[[a .. b, count]]`, a class count, a
/// discrete law, `barplot` counts, an empty class.
#[test]
fn histograms() {
    check(&[
        ("histogram([1,2,1,1,2,1,2,4,3,3])", &[]),
        ("histogram([1,2,1,1,2,1,2,4,3,3],0.5,1)", &[]),
        ("histogram([[0,1],[1,4],[2,3],[3,2],[4,1]])", &[]),
        (
            "histogram([[1.5..1.65,50],[1.65..1.7,20],[1.7..1.8,30]])",
            &[],
        ),
        ("histogram([1,2,1,1,2,1,2,4,3,3],3)", &[]),
        ("histogram(binomial,10,0.5)", &[]),
        ("histogram([1,2,1,1,2,1,2,4,3,3],barplot)", &[]),
        ("histogram([1,2,1,1,2,1,2,4,3,3],0,0.5)", &[]),
    ]);
}

/// T2's bar plots against giac (CAS-734, §15.2; probes stats.cas:16-17,
/// stats2.cas:15, :17): `axes=2`, per bar its filled polygon and its label
/// (giac's invisible-style point, ours a text, word and text compared),
/// a matrix's titles below; `barplot` by its name.
#[test]
fn bar_plots() {
    check(&[
        (
            "bar_plot([[\"France\",6],[\"Allemagne\",12],[\"Suisse\",5]])",
            &[],
        ),
        ("bar_plot([3/2,2/3,5/4])", &[]),
        (
            "bar_plot([[2,\"xyz\",\"abc\"],[\"A\",2,5],[\"B\",5,6],[\"C\",7,7]])",
            &[],
        ),
        ("barplot([1,2])", &[]),
    ]);
}

/// T2's pies against giac (CAS-734, §15.3; probes stats.cas:18-19,
/// stats2.cas:14, :16): giac 2.0.0.21 does not register `pie`, so giac's
/// `camembert` against our `pie`. The view (`axes=0`, `gl_ortho=1`), per
/// sector its arc (centre, radius, angles by parts, giac's exact angles
/// through `evalf`) and its label (position, quadrant word, text), a
/// matrix's titles. A negative value is refused on both sides.
#[test]
fn pies() {
    let Some(giac) = giac() else {
        return;
    };
    let mut failures = Vec::new();
    for args in [
        "([[\"France\",6],[\"Allemagne\",12],[\"Suisse\",5]])",
        "([3/2,2/3,5/4])",
        "([[2,\"xyz\",\"abc\"],[\"A\",2,5],[\"B\",5,6],[\"C\",7,7]])",
    ] {
        let mut wrong = Vec::new();
        match (
            answer(giac, &format!("camembert{args}")),
            graphic(&format!("pie{args}")),
        ) {
            (Ok((theirs, equations)), Ok((view, mine))) => {
                wrong.extend(view_differences(&equations, &view));
                wrong.extend(differences(&theirs, &mine));
            }
            (Err(e), _) | (_, Err(e)) => wrong.push(e),
        }
        failures.push((args, wrong));
    }
    let negative = "([1,-2])";
    let mut wrong = Vec::new();
    if answer(giac, &format!("camembert{negative}")).is_ok() {
        wrong.push("giac draws".to_owned());
    }
    match ours(&format!("pie{negative}")) {
        Err(e) => wrong.push(format!("ours: {e}")),
        Ok(e) if e.head().and_then(Expr::as_symbol) == Some(Symbol::GRAPHIC) => {
            wrong.push("drawn".to_owned());
        }
        Ok(_) => {}
    }
    failures.push((negative, wrong));
    report(failures);
}

/// Departure, ours checked only (C0044), class 7 (§9, §15.7):
/// `cumulated_frequencies` answers data, where giac draws a plot
/// (stats.out:30).
#[test]
fn cumulated_frequencies_data() {
    let mine = ours("cumulated_frequencies([1,2,1,1,2,1,2,4,3,3])").expect("an answer");
    let data = ours("[[1,2/5],[2,7/10],[3,9/10],[4,1]]").expect("a list");
    assert_eq!(mine, data);
}

/// T3's scatter family and batons against giac (CAS-735, §15.4; probes
/// stats.cas:11-15, stats2.cas:11-12, stats3.cas:16-20): points
/// (scatterplot), one polyline per y column (polygonplot, giac's bare list
/// against our one-run curve), both (polygonscatterplot), a segment per row
/// (batons); words 56 for one y column, else the column index, a colour
/// replacing them; legends "".
#[test]
fn scatter_plots() {
    check(&[
        ("scatterplot([[1,2,3],[2,0,1],[-1,2,3]])", &[]),
        ("polygonplot([[1,2,3],[2,0,1],[-1,2,3]])", &[]),
        ("polygonscatterplot([[1,2,3],[2,0,1],[-1,2,3]])", &[]),
        ("batons([[1,3],[2,5],[3,2]])", &[]),
        ("batons([1,2,3],[3,5,2])", &[]),
        ("scatterplot([[1,2],[2,3],[0,1]])", &[]),
        ("scatterplot([1,2,0],[2,3,1])", &[]),
        ("polygonplot([1,2,0],[2,3,1])", &[]),
        ("polygonscatterplot([[1,2],[2,3],[0,1]])", &[]),
        ("batons([[1,3,4],[2,5,1]])", &[]),
        ("scatterplot([[1,2],[1,0],[0,1]])", &[]),
        ("scatterplot([[1,2],[2,3]],color=red)", &[]),
    ]);
}

/// T3's box plots against giac where our quartiles equal giac's (CAS-735,
/// §15.4; probes stats2.cas:13, stats3.cas:13-15): `axes=4` (2 with `x=`),
/// per series its whisker, box (giac's closed 5-point group, ours without
/// the repeat), median, whisker, and for the first series the point at max
/// (word 234881024, vertical 503316480); a colour's filled box first.
#[test]
fn box_whiskers() {
    check(&[
        (
            "boxwhisker([[6,0,1,3,4,2,5],[0,1,3,4,2,5,6],[1,3,4,2,5,6,0]])",
            &[],
        ),
        ("boxwhisker([[1,2],[3,4],[5,6]])", &[]),
        ("boxwhisker([[1,2],[3,4],[5,6]],x=0..1)", &[]),
        ("boxwhisker([1,2,3,4,5],color=red)", &[]),
    ]);
}

/// T3's cumulative distribution plots against giac (CAS-735, §15.5; probes
/// stats.cas:26-28, stats2.cas:10, stats3.cas:3-9, :11, :21, :25-26):
/// continuous laws (one curve, 402 samples on giac's support), discrete
/// laws (giac's step polyline, exact on exact parameters), data and
/// `[value, weight]` rows; `cdfplot` by its name.
#[test]
fn cdf_plots() {
    check(&[
        ("plotcdf(binomial,10,0.5)", &[]),
        ("plotcdf(normald,0.0,1.0)", &[]),
        ("plotcdf([1,3,4,3,5,6])", &[]),
        ("plotcdf(geometric,0.5)", &[]),
        ("plotcdf(exponentiald,1)", &[]),
        ("plotcdf(normald,1,2)", &[]),
        ("plotcdf(betad,2,3)", &[]),
        ("plotcdf(studentd,3)", &[]),
        ("cdfplot(binomial,4,1/2)", &[]),
        ("plotcdf(binomial,3,1/2)", &[]),
        ("plotcdf([[1,2],[3,1],[5,3]])", &[]),
        ("plotcdf([3,1,2])", &[]),
        ("plotcdf(geometric,1/2)", &[]),
        ("plotcdf(chisquared,2)", &[]),
        ("plotcdf(cauchyd,0,1)", &[]),
    ]);
}

/// Departures, ours checked against giac (C0044), class 7 (§9, §15.4): our
/// box plot draws our `quartiles`, whose median is the half-sum on an exact
/// half where giac draws the lower middle value (stats2.out:1, :22). Every
/// item and the view agree with giac's except the median segment, which
/// sits at our median: `(input, our median, vertical)` (probes
/// stats.cas:8-10, stats2.cas:24, stats3.cas:12; giac 2.0 against our 2.1
/// for the first).
#[test]
fn box_whisker_medians() {
    let Some(giac) = giac() else {
        return;
    };
    let rows: [(&str, f64, bool); 5] = [
        ("boxwhisker([-1,1,2,2.2,3,4,-2,5])", 2.1, false),
        ("boxwhisker([1,2,3,5,10,4],x=1..2)", 3.5, true),
        ("boxwhisker([1,2,3,5,10,4],[1,2,3,1,2,3])", 3.5, false),
        ("boxwhisker([1,2,3,4])", 2.5, false),
        ("boxwhisker([1,2,3,4],y=-2..2)", 2.5, false),
    ];
    let failures = rows
        .iter()
        .map(|&(input, median, vertical)| {
            let mut wrong = Vec::new();
            match (answer(giac, input), graphic(input)) {
                (Ok((mut theirs, equations)), Ok((view, mine))) => {
                    match theirs.get_mut(2) {
                        Some(segment) => {
                            for s in segment.runs.iter_mut().flatten() {
                                if vertical {
                                    s.1 = median;
                                } else {
                                    s.0 = median;
                                }
                            }
                        }
                        None => wrong.push("giac draws no median".to_owned()),
                    }
                    wrong.extend(view_differences(&equations, &view));
                    wrong.extend(differences(&theirs, &mine));
                }
                (Err(e), _) | (_, Err(e)) => wrong.push(e),
            }
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// Departures of `plotcdf`, ours checked (C0044, §15.5). Class 6: giac's
/// poisson draws F(k-1) on [k, k+1) (stats2.out:9, stats3.out:22) and its
/// negbinomial cdf answers undef (stats3.out:1); ours is the step polyline
/// (k, F(k)), (k+1, F(k)) for k = 0 .. 4, then (5, F(5)), word 56, F from
/// giac's `poisson_cdf` and `negbinomial_cdf`. Class 5: giac refuses `x=`
/// (stats2.out:23) and interval classes (stats3.out:10); ours against giac's
/// `plotfunc` of the cdf on our 401 steps, and against giac's plotcdf at the
/// classes' midpoints. Class 2: giac's uniformd is the segment (0, 0) ->
/// (2, 1) (stats3.out:2); ours the 402 samples on the line y = x/2.
#[test]
fn cdf_departures() {
    let Some(giac) = giac() else {
        return;
    };
    let mut failures = Vec::new();
    for (input, cdf) in [
        ("plotcdf(poisson,2)", "poisson_cdf(2,"),
        ("plotcdf(poisson,1/2)", "poisson_cdf(1/2,"),
        ("plotcdf(negbinomial,3,0.5)", "negbinomial_cdf(3,0.5,"),
    ] {
        let mut wrong = Vec::new();
        let f: Result<Vec<f64>, String> = (0..=5)
            .map(|k| exact(&format!("{cdf}{k})")).map(|z| z.0))
            .collect();
        match (f, one_curve(input)) {
            (Ok(f), Ok((_, curve))) => {
                let mut steps: Vec<Sample> = (0..5)
                    .flat_map(|k| [(float(k), f[k]), (float(k + 1), f[k])])
                    .collect();
                steps.push((5.0, f[5]));
                if curve.attr != 56 || !curve.legend.is_empty() || curve.runs.len() != 1 {
                    wrong.push(format!(
                        "attr {}, legend {:?}, {} runs",
                        curve.attr,
                        curve.legend,
                        curve.runs.len()
                    ));
                }
                let mine: Vec<&Point> = curve.runs.iter().flatten().collect();
                if mine.len() == steps.len() {
                    for (o, g) in mine.iter().zip(&steps) {
                        if !agrees(g.0, o.0) || !agrees(g.1, o.1) {
                            wrong.push(format!("sample {o:?}, F's {g:?}"));
                        }
                    }
                } else {
                    wrong.push(format!("{} samples, the steps {}", mine.len(), steps.len()));
                }
            }
            (Err(e), _) | (_, Err(e)) => wrong.push(e),
        }
        failures.push((input, wrong));
    }
    for (input, theirs) in [
        (
            "plotcdf(normald,0.0,1.0,x=-2..2)",
            "plotfunc(normald_cdf(0.0,1.0,x),x=-2..2,xstep=4/401)",
        ),
        ("plotcdf([[1..2,2],[3..4,1]])", "plotcdf([[3/2,2],[7/2,1]])"),
    ] {
        let mut wrong = Vec::new();
        match (answer(giac, theirs), graphic(input)) {
            (Ok((theirs, _)), Ok((_, mine))) => wrong.extend(differences(&theirs, &mine)),
            (Err(e), _) | (_, Err(e)) => wrong.push(e),
        }
        failures.push((input, wrong));
    }
    let uniform = "plotcdf(uniformd,0,2)";
    let mut wrong = Vec::new();
    match one_curve(uniform) {
        Ok((_, curve)) => {
            if curve.attr != 56 || curve.runs.len() != 1 {
                wrong.push(format!("attr {}, {} runs", curve.attr, curve.runs.len()));
            }
            on_grid(
                &curve,
                &grid(0.0, 2.0, 2.0 / 401.0),
                |x| x / 2.0,
                &mut wrong,
            );
        }
        Err(e) => wrong.push(e),
    }
    failures.push((uniform, wrong));
    report(failures);
}

/// T4's regression plots against giac (CAS-736, §15.6; probes
/// stats.cas:20-24, stats2.cas:6, stats4.cas:1-2, :4, :7, :10, :12-14,
/// :16-19, :29): the data's sorted points (none for the polynomial and
/// logistic plots), then the linear fit's line through `b*i` and `1 +
/// (a+b)*i` or the fit's curve of 402 samples on giac's range; decimal
/// and exact data, both data forms, a colour on every item. giac's
/// polynomial noise (`8.881784197e-15` for 0, stats.out:24) stays inside
/// the tolerance.
#[test]
fn regression_plots() {
    check(&[
        (
            "linear_regression_plot([[0.0,0.0],[1.0,1.0],[2.0,4.0],[3.0,9.0],[4.0,16.0]])",
            &[],
        ),
        (
            "exponential_regression_plot([[1.0,2.0],[2.0,4.1],[3.0,7.9]])",
            &[],
        ),
        (
            "logarithmic_regression_plot([[1.0,2.0],[2.0,4.1],[3.0,7.9]])",
            &[],
        ),
        (
            "power_regression_plot([[1.0,2.0],[2.0,4.1],[3.0,7.9]])",
            &[],
        ),
        (
            "polynomial_regression_plot([[0.0,1.0],[1.0,2.0],[2.0,5.0],[3.0,10.0]],2)",
            &[&[402]],
        ),
        (
            "logistic_regression_plot(evalf([1,2,4,6,8,7,5]),1,2)",
            &[&[402]],
        ),
        ("linear_regression_plot([[2,4],[0,0],[1,1]])", &[]),
        ("linear_regression_plot([0,1,2],[0,1,4])", &[]),
        ("linear_regression_plot([[0,0],[1,1],[2,4]],color=red)", &[]),
        ("exponential_regression_plot([[0,3],[1,6],[2,12]])", &[]),
        ("logarithmic_regression_plot([[1,2],[2,4],[4,6]])", &[]),
        ("power_regression_plot([[1,2],[2,8],[4,32]])", &[]),
        (
            "polynomial_regression_plot([[0,1],[1,2],[2,5],[3,10]],2)",
            &[&[402]],
        ),
        (
            "polynomial_regression_plot([0,1,2,3],[1,2,5,10],2)",
            &[&[402]],
        ),
        (
            "polynomial_regression_plot([[3,10],[0,1],[2,5],[1,2]],2)",
            &[&[402]],
        ),
        ("logistic_regression_plot([1,2,4,6,8,7,5],1,2)", &[&[402]]),
        ("logistic_regression_plot([5,4,3,2,1],0,1)", &[&[402]]),
        ("logistic_regression_plot([1,1,1,1],0,1)", &[&[402]]),
        ("logistic_regression_plot([2,2,2,2],0,0)", &[&[402]]),
    ]);
}

/// Departures of the regression plots, ours checked only (C0044, §15.6).
/// Refused where giac refuses too (stats.out:25, stats4.out:20, :22-24,
/// :26-28: "Data not suited …", "Bad Argument Value"). Class 6, refused
/// where giac answers garbage: constant abscissas (`undef`, stats4.out:6),
/// a non-positive value under a logarithm (complex logarithms or `undef`,
/// :8, :11), a singular polynomial system (giac's `C_0`, `C_1`, :15),
/// logistic data whose quotient line is flat (`[undef, x=…]`, :30) or
/// whose total `U` lies below a cumulated value (`[]`, :31; ours
/// regression.rs leaves `ln(U/C - 1)` of a non-positive number). Class 7:
/// symbolic data (giac's symbolic line, :5) and a third column (giac draws
/// it, :25) are no data of our regression natives. Class 5, the legend
/// rows: [`regression_plot_legends`].
#[test]
fn regression_plot_departures() {
    let refused = [
        (
            "logistic_regression_plot([0.0,1.0,2.0,3.0],0.0,1.0)",
            Symbol::LOGISTIC_REGRESSION_PLOT,
        ),
        (
            "logistic_regression_plot([1,2,4,6,8,7,5],1)",
            Symbol::LOGISTIC_REGRESSION_PLOT,
        ),
        ("linear_regression_plot(5)", Symbol::LINEAR_REGRESSION_PLOT),
        (
            "linear_regression_plot([1,2,3])",
            Symbol::LINEAR_REGRESSION_PLOT,
        ),
        (
            "polynomial_regression_plot([[0,1],[1,2],[2,5]],x)",
            Symbol::POLYNOMIAL_REGRESSION_PLOT,
        ),
        (
            "logistic_regression_plot(5,0,1)",
            Symbol::LOGISTIC_REGRESSION_PLOT,
        ),
        (
            "logistic_regression_plot([1,2,4],a,1)",
            Symbol::LOGISTIC_REGRESSION_PLOT,
        ),
        (
            "linear_regression_plot([[1,1],[1,2]])",
            Symbol::LINEAR_REGRESSION_PLOT,
        ),
        (
            "exponential_regression_plot([[1,-2],[2,3]])",
            Symbol::EXPONENTIAL_REGRESSION_PLOT,
        ),
        (
            "logarithmic_regression_plot([[0,2],[2,4]])",
            Symbol::LOGARITHMIC_REGRESSION_PLOT,
        ),
        (
            "polynomial_regression_plot([[0,1],[1,2]],3)",
            Symbol::POLYNOMIAL_REGRESSION_PLOT,
        ),
        (
            "logistic_regression_plot([1,2,4,8],0,1)",
            Symbol::LOGISTIC_REGRESSION_PLOT,
        ),
        (
            "logistic_regression_plot([0,0,1,-1],0,1)",
            Symbol::LOGISTIC_REGRESSION_PLOT,
        ),
        (
            "linear_regression_plot([[0,a],[1,2]])",
            Symbol::LINEAR_REGRESSION_PLOT,
        ),
        (
            "exponential_regression_plot([[1,2,3],[2,3,4]])",
            Symbol::EXPONENTIAL_REGRESSION_PLOT,
        ),
    ];
    let failures = refused
        .iter()
        .map(|&(input, head)| {
            let wrong = match ours(input) {
                Err(e) => vec![format!("ours: {e}")],
                Ok(e) if e.head().and_then(Expr::as_symbol) == Some(head) => Vec::new(),
                Ok(e) => vec![format!("answered {e:?}")],
            };
            (input, wrong)
        })
        .collect();
    report(failures);
}

/// The class 5 legend rows of [`regression_plot_departures`], ours
/// only: `legend = ` on the first point and the fit, where giac puts it
/// (stats4.out:3, :9, :21), whose attribute `color([56, "L", ""])` the
/// decoder does not read.
#[test]
fn regression_plot_legends() {
    drawn(&[
        (
            "linear_regression_plot([[0,0],[1,1],[2,4]],legend=\"L\")",
            &[56, 56, 56, 56],
            &["L", "", "", "L"],
        ),
        (
            "exponential_regression_plot([[1,2],[2,4.1],[3,7.9]],legend=\"E\")",
            &[56, 56, 56, 56],
            &["E", "", "", "E"],
        ),
        (
            "logistic_regression_plot([1,2,4,6,8,7,5],1,2,legend=\"G\")",
            &[56],
            &["G"],
        ),
    ]);
}

/// Our surfaces of `input` with their views (CAS-DOC-63 §13.1): a graphic,
/// or a list of graphics (a list of functions, s3d.cas:13), each holding one
/// `GraphicSurface[attr, legend, {{u0, u1}, {v0, v1}}, rows, holes]`.
fn surfaces(input: &str) -> Result<Vec<(Expr, Item)>, String> {
    let g = ours(input).map_err(|e| format!("ours: {e}"))?;
    let graphics: Vec<&Expr> = match g.head().and_then(Expr::as_symbol) {
        Some(Symbol::GRAPHIC) => vec![&g],
        Some(Symbol::LIST) => g.args().iter().collect(),
        _ => return Err(format!("not a graphic: {g:?}")),
    };
    let part = |e: &Expr| value(e).ok_or_else(|| format!("not a number: {e:?}"));
    let sample = |s: &Expr| -> Result<Option<[Part; 3]>, String> {
        if s.as_symbol() == Some(Symbol::NULL) {
            return Ok(None);
        }
        match s.args() {
            [x, y, z] => Ok(Some([part(x)?, part(y)?, part(z)?])),
            _ => Err(format!("not a sample: {s:?}")),
        }
    };
    let surface = |g: &Expr| -> Result<(Expr, Item), String> {
        let (Some(Symbol::GRAPHIC), [_, view, items]) =
            (g.head().and_then(Expr::as_symbol), g.args())
        else {
            return Err(format!("not a graphic: {g:?}"));
        };
        let [item] = items.args() else {
            return Err(format!("not one item: {items:?}"));
        };
        let (Some(Symbol::GRAPHIC_SURFACE), [attr, legend, ranges, rows, holes]) =
            (item.head().and_then(Expr::as_symbol), item.args())
        else {
            return Err(format!("not a surface: {item:?}"));
        };
        let ranges = ranges
            .args()
            .iter()
            .flat_map(Expr::args)
            .map(part)
            .collect::<Result<Vec<Part>, String>>()?;
        let rows = rows
            .args()
            .iter()
            .map(|r| r.args().iter().map(sample).collect())
            .collect::<Result<Vec<Vec<_>>, String>>()?;
        let holes = holes
            .args()
            .iter()
            .map(|h| h.as_i64().ok_or_else(|| format!("not a cell index: {h:?}")))
            .collect::<Result<Vec<i64>, String>>()?;
        let item = Item {
            kind: "surface",
            attr: attr
                .as_i64()
                .ok_or_else(|| format!("attribute: {attr:?}"))?,
            legend: legend
                .as_str()
                .ok_or_else(|| format!("legend: {legend:?}"))?
                .to_owned(),
            runs: Vec::new(),
            ranges,
            rows,
            holes,
        };
        Ok((view.clone(), item))
    };
    graphics.into_iter().map(surface).collect()
}

/// What differs between giac's surface and ours: kind, word, legend, the
/// kept ranges, the grid's shape, then sample by sample (x, y, z by parts,
/// C0010; a hole of ours against any sample of giac's is a difference).
fn surface_differences(t: &Primitive, m: &Item) -> Vec<String> {
    if t.kind != "surface" {
        return vec![format!("giac's {}", t.kind)];
    }
    let mut wrong = Vec::new();
    if t.attr != m.attr {
        wrong.push(format!("attr {}, giac's {}", m.attr, t.attr));
    }
    if t.legend != m.legend {
        wrong.push(format!("legend {:?}, giac's {:?}", m.legend, t.legend));
    }
    // giac's `[u0, v0], [u1, v1]` against our `{{u0, u1}, {v0, v1}}`.
    let ranges = match t.ranges[..] {
        [u0, v0, u1, v1] => vec![u0, u1, v0, v1],
        _ => t.ranges.clone(),
    };
    if ranges.len() != m.ranges.len() || !ranges.iter().zip(&m.ranges).all(|(&g, &p)| agrees(g, p))
    {
        wrong.push(format!("ranges {:?}, giac's {:?}", m.ranges, t.ranges));
    }
    let tl: Vec<usize> = t.rows.iter().map(Vec::len).collect();
    let ml: Vec<usize> = m.rows.iter().map(Vec::len).collect();
    if tl != ml {
        wrong.push(format!("rows {ml:?}, giac's {tl:?}"));
        return wrong;
    }
    for (i, (tr, mr)) in t.rows.iter().zip(&m.rows).enumerate() {
        for (j, (g, o)) in tr.iter().zip(mr).enumerate() {
            let agree = o.is_some_and(|o| (0..3).all(|k| g[k].1 == 0.0 && agrees(g[k].0, o[k])));
            if !agree {
                wrong.push(format!("({i}, {j}): {o:?}, giac's {g:?}"));
            }
        }
    }
    wrong
}

/// One surface row against giac: giac's grids `(rows, columns)` as probed,
/// then each surface of ours against giac's, in order.
fn surface_row(giac: &Giac, input: &str, shapes: &[(usize, usize)]) -> Vec<String> {
    let theirs = match answer(giac, input) {
        Ok((theirs, _)) => theirs,
        Err(e) => return vec![e],
    };
    let mut wrong = Vec::new();
    let grids: Vec<(usize, usize)> = theirs
        .iter()
        .map(|p| (p.rows.len(), p.rows.first().map_or(0, Vec::len)))
        .collect();
    if grids != shapes {
        wrong.push(format!("giac's grids {grids:?}, probed {shapes:?}"));
    }
    let mine = match surfaces(input) {
        Ok(mine) => mine,
        Err(e) => {
            wrong.push(e);
            return wrong;
        }
    };
    if mine.len() != theirs.len() {
        wrong.push(format!("{} surfaces, giac's {}", mine.len(), theirs.len()));
        return wrong;
    }
    for (k, (t, (_, m))) in theirs.iter().zip(&mine).enumerate() {
        wrong.extend(
            surface_differences(t, m)
                .into_iter()
                .map(|w| format!("surface {k}: {w}")),
        );
    }
    wrong
}

/// Surfaces (CAS-737, CAS-DOC-63 §13.1, §14.1) sample by sample against
/// giac (x, y and z by parts, C0100, C0010), with the grid's shape as
/// probed, the kept ranges, the word and the legend
/// (crates/cas-core/proto/plot/s3d.cas, s3d2.cas, s3d3.cas): plotfunc's
/// steps (3x3 for `xstep = ystep = 1`, s3d.cas:2; `-5 .. 5` by default,
/// s3d.cas:15; `nstep = 9` 4x4, s3d2.cas:12); a list of two functions, two
/// graphics, words 56 and 57 (s3d.cas:13); without steps giac's 27x27 grid,
/// whose middle abscissa accumulates to -2.77555756156e-16 (s3d3.cas:1-3);
/// plot3d's parametric 11x11 at step 0.1 (s3d3.cas:4); `color = red` 1,
/// `display = filled` 1073741824, `legend = "s"` (s3d3.cas:5-8). Words
/// on surfaces (CAS-739, CAS-DOC-63 §13.3): `gl_quaternion`, `gl_texture`,
/// `gl_ztick` keep 56 (s3d2.cas:6, :8, :9; the texture as giac's
/// `color([56, "", [gl_texture, file]])`, s3d2.out:8), `thickness = 2`
/// 65592, `display = red+filled` 1073741825, `color = [red, blue]` 1, 4, a
/// colour with a texture either side 1 (s3d4.cas:5-9), `gl_quaternion`
/// with `gl_ztick` 56 (s3d4.cas:13). plot3d with steps, the word only
/// (giac 27x27, ours 3x3, class 5): `color = red` 1, `display = filled`
/// 1073741824 (s3d.cas:11-12).
#[test]
fn surface_rows() {
    let rows: [(&str, &[(usize, usize)]); 21] = [
        ("plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1)", &[(3, 3)]),
        (
            "plotfunc([x*y,x+y],[x=-1..1,y=-1..1],xstep=1,ystep=1)",
            &[(3, 3), (3, 3)],
        ),
        ("plotfunc(x*y,[x,y],xstep=5,ystep=5)", &[(3, 3)]),
        ("plotfunc(x*y,[x=-1..1,y=-1..1],nstep=9)", &[(4, 4)]),
        ("plot3d(x*y,x=-1..1,y=-1..1)", &[(27, 27)]),
        ("plotfunc(x^2+y^2,[x,y])", &[(27, 27)]),
        ("plot3d(x*y,x,y)", &[(27, 27)]),
        ("plot3d([u,v,u+v],u=0..1,v=0..1)", &[(11, 11)]),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,color=red)",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,display=filled)",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,legend=\"s\")",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,color=red,legend=\"s\")",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_quaternion=[0,0,0,1])",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_texture=\"a.png\")",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_ztick=0.5)",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,thickness=2)",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,display=red+filled)",
            &[(3, 3)],
        ),
        (
            "plotfunc([x*y,x+y],[x=-1..1,y=-1..1],xstep=1,ystep=1,color=[red,blue])",
            &[(3, 3), (3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,color=red,gl_texture=\"a.png\")",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_texture=\"a.png\",color=red)",
            &[(3, 3)],
        ),
        (
            "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_quaternion=[0.5,0.5,0.5,0.5],gl_ztick=1)",
            &[(3, 3)],
        ),
    ];
    let words = [
        "plot3d(x*y,x=-1..1,y=-1..1,xstep=1,ystep=1,color=red)",
        "plot3d(x*y,x=-1..1,y=-1..1,xstep=1,ystep=1,display=filled)",
    ];
    let Some(giac) = giac() else {
        return;
    };
    let mut failures: Vec<(&str, Vec<String>)> = rows
        .iter()
        .map(|&(input, shapes)| (input, surface_row(giac, input, shapes)))
        .collect();
    failures.extend(
        words
            .iter()
            .map(|&input| (input, surface_words(giac, input))),
    );
    report(failures);
}

/// The words of giac's surfaces against ours, nothing else (class 5 grids).
fn surface_words(giac: &Giac, input: &str) -> Vec<String> {
    let theirs: Vec<i64> = match answer(giac, input) {
        Ok((theirs, _)) => theirs.iter().map(|p| p.attr).collect(),
        Err(e) => return vec![e],
    };
    match surfaces(input) {
        Ok(mine) => {
            let mine: Vec<i64> = mine.iter().map(|(_, m)| m.attr).collect();
            if mine == theirs {
                Vec::new()
            } else {
                vec![format!("words {mine:?}, giac's {theirs:?}")]
            }
        }
        Err(e) => vec![e],
    }
}

/// A surface departure (§9), ours checked only (C0044): the kept ranges
/// `[a, b, c, d]`, the grid's counts `(nu, nv)` (giac's f64 loops, §14.1),
/// `f(x, y)` on the grid (`None`: ours a hole) and the view settings ours
/// holds as given.
struct SurfaceDeparture {
    input: &'static str,
    ranges: [f64; 4],
    counts: (usize, usize),
    f: fn(f64, f64) -> Option<f64>,
    view: &'static [(&'static str, &'static str)],
}

/// giac's grid on `lo .. hi` in `n` steps: from `lo` by `+= (hi - lo)/n`,
/// `n + 1` values.
fn steps(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let d = (hi - lo) / float(n);
    let mut x = lo;
    (0..=n)
        .map(|_| {
            let v = x;
            x += d;
            v
        })
        .collect()
}

/// What differs from a departure's expectation: ranges, grid, samples and
/// holes, `holes` a list of ascending row-major pairs of cells in the grid
/// (the cells dropped are T5.c2's), the view settings.
fn surface_departure(d: &SurfaceDeparture) -> Vec<String> {
    let mine = match surfaces(d.input) {
        Ok(mine) => mine,
        Err(e) => return vec![e],
    };
    let [(view, m)] = &mine[..] else {
        return vec![format!("{} surfaces", mine.len())];
    };
    let mut wrong = Vec::new();
    if m.ranges.len() != 4 || !d.ranges.iter().zip(&m.ranges).all(|(&g, &p)| agrees(g, p)) {
        wrong.push(format!("ranges {:?}, given {:?}", m.ranges, d.ranges));
    }
    let (nu, nv) = d.counts;
    let xs = steps(d.ranges[0], d.ranges[1], nu);
    let ys = steps(d.ranges[2], d.ranges[3], nv);
    let shape: Vec<usize> = m.rows.iter().map(Vec::len).collect();
    if shape == vec![ys.len(); xs.len()] {
        for (i, (row, &x)) in m.rows.iter().zip(&xs).enumerate() {
            for (j, (s, &y)) in row.iter().zip(&ys).enumerate() {
                match (s, (d.f)(x, y)) {
                    (None, None) => {}
                    (Some([px, py, pz]), Some(z))
                        if agrees(x, *px) && agrees(y, *py) && agrees(z, *pz) => {}
                    (s, z) => {
                        wrong.push(format!("({i}, {j}): {s:?}, expected {z:?} at ({x}, {y})"));
                    }
                }
            }
        }
    } else {
        wrong.push(format!(
            "rows {shape:?}, expected {} of {}",
            xs.len(),
            ys.len()
        ));
    }
    let cells: Option<Vec<(usize, usize)>> = m
        .holes
        .chunks(2)
        .map(|c| match c {
            &[i, j] => usize::try_from(i).ok().zip(usize::try_from(j).ok()),
            _ => None,
        })
        .collect();
    let valid = cells.is_some_and(|c| {
        c.windows(2).all(|w| w[0] < w[1]) && c.iter().all(|&(i, j)| i < nu && j < nv)
    });
    if !valid {
        wrong.push(format!("holes {:?}", m.holes));
    }
    wrong.extend(held(view, d.view));
    wrong
}

/// What differs between our view's settings and `entries` (a name, the
/// value as input), ours holding each as given.
fn held(view: &Expr, entries: &[(&str, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for &(name, value) in entries {
        let expected = ours(value).map_err(|e| e.to_string());
        match (view_entry(view, name), expected) {
            (Some(mine), Ok(v)) if *mine == v => {}
            (mine, v) => wrong.push(format!("{name}: {mine:?}, given {v:?}")),
        }
    }
    wrong
}

/// Surface departures (§9), ours checked only (C0044). Class 1: ours a hole
/// where giac keeps `infinity` (`1/x+y` at `x = 0`, s3d2.out:17) or a
/// complex z (`ln(x)+y`, s3d2.out:18; `sqrt(x)`, s3d.out:10), every other
/// sample `f`; `sign(x)*y`'s samples (s3d2.cas:19; the cells across its
/// jump are dropped by the cell rule). Class 5: plot3d honours its steps
/// (s3d.cas:1, :10, :14; giac 27x27); `gl_z` and `z = ` held in our view
/// (s3d.cas:19, :20, s3d2.cas:10; giac keeps no view); `zstep` accepted
/// with no effect (s3d2.cas:13).
#[test]
fn surface_departures() {
    let product: fn(f64, f64) -> Option<f64> = |x, y| Some(x * y);
    let square = [-1.0, 1.0, -1.0, 1.0];
    let rows = [
        SurfaceDeparture {
            input: "plotfunc(1/x+y,[x=-1..1,y=-1..1],xstep=1,ystep=1)",
            ranges: square,
            counts: (2, 2),
            f: |x, y| (x != 0.0).then(|| 1.0 / x + y),
            view: &[],
        },
        SurfaceDeparture {
            input: "plotfunc(ln(x)+y,[x=-1..1,y=-1..1],xstep=1,ystep=1)",
            ranges: square,
            counts: (2, 2),
            f: |x, y| (x > 0.0).then(|| x.ln() + y),
            view: &[],
        },
        SurfaceDeparture {
            input: "plot3d(sqrt(x),x=-1..1,y=-1..1,xstep=1,ystep=1)",
            ranges: square,
            counts: (2, 2),
            f: |x, _| (x >= 0.0).then(|| x.sqrt()),
            view: &[],
        },
        SurfaceDeparture {
            input: "plotfunc(sign(x)*y,[x=-1..1,y=-1..1],xstep=0.5,ystep=1)",
            ranges: square,
            counts: (4, 2),
            f: |x, y| Some(sign(x) * y),
            view: &[],
        },
        SurfaceDeparture {
            input: "plot3d(x*y,x=-1..1,y=-1..1,xstep=1,ystep=1)",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[],
        },
        SurfaceDeparture {
            input: "plot3d(x*y,x=-1..1,y=-1..1,nstep=4)",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[],
        },
        SurfaceDeparture {
            input: "plot3d(x*y,x=-1..1,y=-1..1,xstep=1,ystep=1,gl_z=-1..1)",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[("gl_z", "-1..1")],
        },
        SurfaceDeparture {
            input: "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,z=-2..2)",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[("gl_z", "-2..2")],
        },
        SurfaceDeparture {
            input: "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_x=-2..2,gl_z=-3..3)",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[("gl_x", "-2..2"), ("gl_z", "-3..3")],
        },
        SurfaceDeparture {
            input: "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,zstep=0.5)",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[],
        },
    ];
    report(
        rows.iter()
            .map(|d| (d.input, surface_departure(d)))
            .collect(),
    );
}

/// View departures on surfaces (CAS-739, §13.3), class 5, ours checked only
/// (C0044): `gl_quaternion`, `gl_texture`, `gl_ztick`, `gl_z_axis_unit`,
/// `gl_z_axis_color`, `gl_z_axis_name` held in our view (s3d2.cas:6, :8,
/// :9, s3d4.cas:12, :13; giac keeps none), the grid as given.
#[test]
fn surface_view_departures() {
    let product: fn(f64, f64) -> Option<f64> = |x, y| Some(x * y);
    let square = [-1.0, 1.0, -1.0, 1.0];
    let rows = [
        SurfaceDeparture {
            input: "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_quaternion=[0,0,0,1])",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[("gl_quaternion", "[0,0,0,1]")],
        },
        SurfaceDeparture {
            input: "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_texture=\"a.png\")",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[("gl_texture", "\"a.png\"")],
        },
        SurfaceDeparture {
            input: "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_ztick=0.5)",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[("gl_ztick", "0.5")],
        },
        SurfaceDeparture {
            input: "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_z_axis_unit=2,\
                    gl_z_axis_color=red,gl_z_axis_name=\"h\")",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[
                ("gl_z_axis_unit", "2"),
                ("gl_z_axis_color", "red"),
                ("gl_z_axis_name", "\"h\""),
            ],
        },
        SurfaceDeparture {
            input: "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,\
                    gl_quaternion=[0.5,0.5,0.5,0.5],gl_ztick=1)",
            ranges: square,
            counts: (2, 2),
            f: product,
            view: &[("gl_quaternion", "[0.5,0.5,0.5,0.5]"), ("gl_ztick", "1")],
        },
    ];
    report(
        rows.iter()
            .map(|d| (d.input, surface_departure(d)))
            .collect(),
    );
}

/// Space curves, frames and parametric surfaces (CAS-738, CAS-DOC-63
/// §13.2, §14.1-14.2) against giac, sample by sample (x, y and z by parts,
/// C0010; a 3D point three samples, run lengths three a point): plotparam's
/// curve at `tstep = 0.5`, 3 points (s3d.cas:8); plot3d's curve at giac's
/// step 0.1, 11 points (stats2.cas:20); `frame_3d`'s segment (56) and
/// vector (131073, 131074, 131076, "x", "y", "z") per axis, the one vector
/// (56) of `Ox_3d_unit_vector`, `Oy_3d_unit_vector` and
/// `Oz_3d_unit_vector`, exact 0 and 1 (s3d2.cas:1-4);
/// plotparam's surfaces at `ustep = vstep = 0.5`, 3x3 (s3d.cas:7), and
/// without steps 21x21 on the given ranges (stats2.cas:21) and on -6 .. 6
/// (s3d2.cas:16). Words on space curves (CAS-739, §13.3): `color = red` 1,
/// `display = blue+line_width_2+dash_line` 4259844, `gl_texture` 56 plain
/// (s3d4.cas:1, :3, :11); `Ox_3d_unit_vector(color=red,legend="e")` 1, "e"
/// (s3d4.cas:15).
#[test]
fn space_rows() {
    let curves: [(&str, &[&[usize]]); 10] = [
        ("plotparam([cos(t),sin(t),t],t=0..1,tstep=0.5)", &[&[9]]),
        (
            "plotparam([cos(t),sin(t),t],t=0..1,tstep=0.5,color=red)",
            &[&[9]],
        ),
        (
            "plotparam([cos(t),sin(t),t],t=0..1,tstep=0.5,display=blue+line_width_2+dash_line)",
            &[&[9]],
        ),
        (
            "plotparam([cos(t),sin(t),t],t=0..1,tstep=0.5,gl_texture=\"a.png\")",
            &[&[9]],
        ),
        ("Ox_3d_unit_vector(color=red,legend=\"e\")", &[&[6]]),
        ("plot3d([cos(t),sin(t),t],t=0..1)", &[&[33]]),
        ("frame_3d()", &[&[6], &[6], &[6], &[6], &[6], &[6]]),
        ("Ox_3d_unit_vector()", &[&[6]]),
        ("Oy_3d_unit_vector()", &[&[6]]),
        ("Oz_3d_unit_vector()", &[&[6]]),
    ];
    let grids: [(&str, &[(usize, usize)]); 3] = [
        (
            "plotparam([u,v,u*v],[u=0..1,v=0..1],ustep=0.5,vstep=0.5)",
            &[(3, 3)],
        ),
        ("plotparam([u,v,u*v],[u=0..1,v=0..1])", &[(21, 21)]),
        ("plotparam([u*cos(v),u*sin(v),u],[u,v])", &[(21, 21)]),
    ];
    let Some(giac) = giac() else {
        return;
    };
    let mut failures: Vec<(&str, Vec<String>)> = curves
        .iter()
        .map(|&(input, probed)| {
            (
                input,
                compare(giac, input, probed, 0).err().into_iter().collect(),
            )
        })
        .collect();
    failures.extend(
        grids
            .iter()
            .map(|&(input, shapes)| (input, surface_row(giac, input, shapes))),
    );
    report(failures);
}

/// Our runs of the single space curve of `input`, as points `[x, y, z]`.
fn space_curve(input: &str) -> Result<Vec<Vec<[Part; 3]>>, String> {
    let (_, items) = graphic(input)?;
    let [curve] = &items[..] else {
        return Err(format!("not one space curve: {items:?}"));
    };
    if curve.kind != "curve3d" {
        return Err(format!("not a space curve: {curve:?}"));
    }
    Ok(curve
        .runs
        .iter()
        .map(|run| {
            run.chunks_exact(3)
                .map(|c| [c[0].0, c[1].0, c[2].0])
                .collect()
        })
        .collect())
}

/// Whether our space curve of `input` is one run of `f(t)` at each `t` of
/// `ts`, or why not.
fn space_on(input: &str, ts: &[f64], f: fn(f64) -> [f64; 3]) -> Vec<String> {
    let runs = match space_curve(input) {
        Ok(runs) => runs,
        Err(e) => return vec![e],
    };
    let lengths: Vec<usize> = runs.iter().map(Vec::len).collect();
    if lengths != [ts.len()] {
        return vec![format!("runs {lengths:?}, expected [{}]", ts.len())];
    }
    runs[0]
        .iter()
        .zip(ts)
        .filter(|&(p, &t)| !f(t).iter().zip(p).all(|(&g, &q)| agrees(g, q)))
        .map(|(p, &t)| format!("sample {p:?}, expected {:?} at t = {t}", f(t)))
        .collect()
}

/// Space curve departures (§9), ours checked only (C0044). Class 6:
/// plotparam's surface with `nstep = 4` on 0 .. 1 (giac one point, its
/// steps taken on -6 .. 6, s3d2.cas:14), ours the 3x3 grid at 0, 0.5, 1;
/// a curve with `nstep = 2` (giac 2 samples, `int(sqrt(2))` steps,
/// s3d2.cas:15), ours 3 at t = 0, 0.5, 1. Class 4: the helix without steps
/// (giac 402 uniform samples, s3d.cas:17), ours adaptive: one run on the
/// cylinder from z = -6 to 6. plotlist of 3D points (giac "Invalid
/// dimension", s3d2.cas:11): ours refused. A break (§14.2): `[t, 1/t, t]`
/// at `tstep = 0.1`, ours broken at t = 0: no run crosses it.
#[test]
fn space_departures() {
    let helix: fn(f64) -> [f64; 3] = |t| [t.cos(), t.sin(), t];
    let grid = SurfaceDeparture {
        input: "plotparam([u,v,u*v],[u=0..1,v=0..1],nstep=4)",
        ranges: [0.0, 1.0, 0.0, 1.0],
        counts: (2, 2),
        f: |x, y| Some(x * y),
        view: &[],
    };
    let mut failures = vec![
        (grid.input, surface_departure(&grid)),
        (
            "plotparam([cos(t),sin(t),t],t=0..1,nstep=2)",
            space_on(
                "plotparam([cos(t),sin(t),t],t=0..1,nstep=2)",
                &[0.0, 0.5, 1.0],
                helix,
            ),
        ),
        (
            "plotlist([[1,2,3],[2,3,4],[0,0,1]])",
            left("plotlist([[1,2,3],[2,3,4],[0,0,1]])"),
        ),
    ];
    let input = "plotparam([cos(t),sin(t),t],t)";
    let wrong = match space_curve(input) {
        Err(e) => vec![e],
        Ok(runs) => {
            let mut wrong = Vec::new();
            if runs.len() != 1 {
                wrong.push(format!("{} runs", runs.len()));
            }
            let run: Vec<&[Part; 3]> = runs.iter().flatten().collect();
            let at = |z: f64, p: Option<&&[Part; 3]>| p.is_some_and(|p| agrees(z, p[2]));
            if !at(-6.0, run.first()) || !at(6.0, run.last()) {
                wrong.push(format!("ends {:?}, {:?}", run.first(), run.last()));
            }
            for p in &run {
                let r2 = p[0].mid * p[0].mid + p[1].mid * p[1].mid;
                if (r2 - 1.0).abs() > 1e-9 || !(-6.0..=6.0).contains(&p[2].mid) {
                    wrong.push(format!("off the helix: {p:?}"));
                }
            }
            wrong
        }
    };
    failures.push((input, wrong));
    let input = "plotparam([t,1/t,t],t=-1..1,tstep=0.1)";
    let wrong = match space_curve(input) {
        Err(e) => vec![e],
        Ok(runs) => {
            let mut wrong = Vec::new();
            let lengths: Vec<usize> = runs.iter().map(Vec::len).collect();
            if runs.len() < 2 {
                wrong.push(format!("runs {lengths:?}, expected a break at 0"));
            }
            // The accumulated t near 0 (about -1.4e-16) keeps a finite 1/t:
            // no run may cross from x < 0 to x > 0.
            for (k, run) in runs.iter().enumerate() {
                let neg = run.iter().any(|p| p[0].mid < 0.0);
                let pos = run.iter().any(|p| p[0].mid > 0.0);
                if neg && pos {
                    wrong.push(format!("run {k} crosses t = 0"));
                }
                for p in run {
                    let x = p[0].mid;
                    if !agrees(1.0 / x, p[1]) || !agrees(x, p[2]) {
                        wrong.push(format!("run {k}: sample {p:?}"));
                    }
                }
            }
            wrong
        }
    };
    failures.push((input, wrong));
    report(failures);
}

/// 3D option departures (CAS-739, §13.3), class 5, ours checked only
/// (C0044; probes s3d4.cas, s3d5.cas): `gl_texture` held in our
/// view on a space curve (s3d4.cas:11) and `gl_ztick` on a 2D plotfunc
/// (s3d4.cas:19), giac keeping none; ours keeps a legend where giac drops
/// it, a space curve's "h" and plotparam's surface's "p" (s3d4.cas:2,
/// :10); `frame_3d(color=red)` honoured, each word `(a & 0xcfff0000) | 1`
/// (giac ignores it, s3d4.out:14); plot3d's space curve under `color =
/// green`, word 2 (giac "Invalid dimension", s3d4.cas:4); `display=[red]`
/// on a space curve 1 (giac 56, s3d5.cas); `gl_quaternion=[1,2]` and
/// `gl_texture=3` refused (giac draws, s3d4.cas:20-21).
#[test]
fn option_departures_3d() {
    let mut failures: Vec<(&str, Vec<String>)> = Vec::new();
    for (input, entries) in [
        (
            "plotparam([cos(t),sin(t),t],t=0..1,tstep=0.5,gl_texture=\"a.png\")",
            &[("gl_texture", "\"a.png\"")],
        ),
        (
            "plotfunc(sin(x),x=0..1,xstep=0.5,gl_ztick=0.5)",
            &[("gl_ztick", "0.5")],
        ),
    ] {
        let wrong = match graphic(input) {
            Ok((view, _)) => held(&view, entries),
            Err(e) => vec![e],
        };
        failures.push((input, wrong));
    }
    failures.extend(drawn_failures(&[
        (
            "plotparam([cos(t),sin(t),t],t=0..1,tstep=0.5,thickness=3,legend=\"h\")",
            &[131_128],
            &["h"],
        ),
        (
            "plotparam([u,v,u*v],[u=0..1,v=0..1],ustep=0.5,vstep=0.5,\
             display=magenta+filled,legend=\"p\")",
            &[1_073_741_829],
            &["p"],
        ),
        (
            "frame_3d(color=red)",
            &[1, 131_073, 1, 131_073, 1, 131_073],
            &["", "x", "", "y", "", "z"],
        ),
        ("plot3d([cos(t),sin(t),t],t=0..1,color=green)", &[2], &[""]),
        (
            "plotparam([cos(t),sin(t),t],t=0..1,tstep=0.5,display=[red])",
            &[1],
            &[""],
        ),
    ]));
    for input in [
        "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_quaternion=[1,2])",
        "plotfunc(x*y,[x=-1..1,y=-1..1],xstep=1,ystep=1,gl_texture=3)",
    ] {
        failures.push((input, left(input)));
    }
    report(failures);
}

/// A drawn function of the sweeps (CAS-764): the variable, a polynomial
/// (coefficients from the constant term), a call, a product, a sum.
#[derive(Clone, Debug)]
enum Fun {
    Var,
    Poly(Vec<i32>),
    Call(&'static str, Box<Fun>),
    Mul(Box<Fun>, Box<Fun>),
    Add(Box<Fun>, Box<Fun>),
}

impl Fun {
    fn call(name: &'static str, arg: Fun) -> Fun {
        Fun::Call(name, Box::new(arg))
    }

    /// As giac reads it, in the variable `v`.
    fn text(&self, v: &str) -> String {
        match self {
            Fun::Var => v.to_owned(),
            Fun::Poly(cs) => {
                let mut out = String::new();
                for (k, &c) in cs.iter().enumerate().rev() {
                    let a = c.unsigned_abs();
                    let body = match (k, a) {
                        (_, 0) => continue,
                        (0, _) => a.to_string(),
                        (1, 1) => v.to_owned(),
                        (1, _) => format!("{a}*{v}"),
                        (_, 1) => format!("{v}^{k}"),
                        _ => format!("{a}*{v}^{k}"),
                    };
                    if c < 0 {
                        out.push('-');
                    } else if !out.is_empty() {
                        out.push('+');
                    }
                    out.push_str(&body);
                }
                out
            }
            Fun::Call(name, arg) => format!("{name}({})", arg.text(v)),
            Fun::Mul(a, b) | Fun::Add(a, b) => {
                let wrap = |f: &Fun| match f {
                    Fun::Poly(_) => format!("({})", f.text(v)),
                    _ => f.text(v),
                };
                let op = if matches!(self, Fun::Mul(..)) {
                    '*'
                } else {
                    '+'
                };
                format!("{}{op}{}", wrap(a), wrap(b))
            }
        }
    }

    /// Its `f64` value at `x`: NaN off the reals, `ln(0)` -infinity.
    fn value(&self, x: f64) -> f64 {
        match self {
            Fun::Var => x,
            Fun::Poly(cs) => cs.iter().rev().fold(0.0, |s, &c| s * x + f64::from(c)),
            Fun::Call(name, arg) => {
                let a = arg.value(x);
                match *name {
                    "sin" => a.sin(),
                    "cos" => a.cos(),
                    "exp" => a.exp(),
                    "atan" => a.atan(),
                    "sqrt" => a.sqrt(),
                    _ => a.ln(),
                }
            }
            Fun::Mul(a, b) => a.value(x) * b.value(x),
            Fun::Add(a, b) => a.value(x) + b.value(x),
        }
    }
}

static UNARY: [&str; 6] = ["sin", "cos", "exp", "sqrt", "ln", "atan"];
/// Factors of a product: a non-real factor times 0 or `i` is real to giac.
static REAL: [&str; 4] = ["sin", "cos", "exp", "atan"];
static BOUNDED: [&str; 3] = ["sin", "cos", "atan"];

/// The calls inside `outer`: no `exp` of a polynomial (past `f64`), `ln` and
/// `sqrt` only of monotone arguments (no domain gap between two samples),
/// no `exp(ln)` or `ln(exp)` (giac's `x`, a segment).
fn inner(outer: &str) -> &'static [&'static str] {
    match outer {
        "exp" => &["sin", "cos", "atan"],
        "sqrt" => &["exp", "sqrt", "ln", "atan"],
        "ln" => &["sqrt", "ln", "atan"],
        _ => &["poly", "sin", "cos", "exp", "atan"],
    }
}

/// A polynomial of degree 2 to 4, coefficients in -3..3.
fn poly() -> impl Strategy<Value = Fun> {
    (
        prop::collection::vec(-3..=3i32, 2..=4),
        prop_oneof![-3..=-1i32, 1..=3i32],
    )
        .prop_map(|(mut cs, lead)| {
            cs.push(lead);
            Fun::Poly(cs)
        })
}

/// A polynomial, or one of `names` of the variable.
fn atom(names: &'static [&'static str]) -> impl Strategy<Value = Fun> {
    prop_oneof![
        poly(),
        prop::sample::select(names).prop_map(|n| Fun::call(n, Fun::Var)),
    ]
}

/// `plotfunc`'s functions: an atom, a product, a sum (never of two
/// polynomials: giac's segment when it is linear), a composition.
fn function() -> impl Strategy<Value = Fun> {
    prop_oneof![
        atom(&UNARY),
        (atom(&REAL), atom(&REAL)).prop_map(|(a, b)| Fun::Mul(Box::new(a), Box::new(b))),
        (atom(&UNARY), atom(&UNARY), prop::sample::select(&UNARY[..])).prop_map(|(a, b, n)| {
            let b = if matches!(a, Fun::Poly(_)) {
                Fun::call(n, Fun::Var)
            } else {
                b
            };
            Fun::Add(Box::new(a), Box::new(b))
        }),
        (
            prop::sample::select(&UNARY[..]),
            poly(),
            any::<prop::sample::Index>()
        )
            .prop_map(|(outer, p, k)| {
                let names = inner(outer);
                let arg = match names[k.index(names.len())] {
                    "poly" => p,
                    name => Fun::call(name, Fun::Var),
                };
                Fun::call(outer, arg)
            }),
    ]
}

/// `sin`, `cos` or `atan` of `k*t`, `k` 1 to 3.
fn wave_atom() -> impl Strategy<Value = Fun> {
    (prop::sample::select(&BOUNDED[..]), 1..=3i32).prop_map(|(n, k)| {
        Fun::call(
            n,
            if k > 1 {
                Fun::Poly(vec![0, k])
            } else {
                Fun::Var
            },
        )
    })
}

/// Parametric and polar coordinates: bounded and real, so that giac's jump
/// test rarely fires and the radius is never complex.
fn wave() -> impl Strategy<Value = Fun> {
    prop_oneof![
        wave_atom(),
        (wave_atom(), wave_atom()).prop_map(|(a, b)| Fun::Mul(Box::new(a), Box::new(b))),
        (wave_atom(), wave_atom()).prop_map(|(a, b)| Fun::Add(Box::new(a), Box::new(b))),
    ]
}

/// `(lo, hi)` in tenths, `|ends| <= 5`, `lo < hi`; integers on a coin.
fn range() -> impl Strategy<Value = (i32, i32)> {
    (-50..=50i32, -50..=50i32, any::<bool>())
        .prop_filter("distinct ends", |(a, b, _)| a != b)
        .prop_map(|(a, b, whole)| {
            let (lo, hi) = (a.min(b), a.max(b));
            if whole {
                (lo.div_euclid(10) * 10, -(-hi).div_euclid(10) * 10)
            } else {
                (lo, hi)
            }
        })
}

/// Tenths as giac reads them: `-3`, `-1.5`.
fn tenths(t: i32) -> String {
    if t % 10 == 0 {
        (t / 10).to_string()
    } else {
        let sign = if t < 0 { "-" } else { "" };
        format!("{sign}{}.{}", t.abs() / 10, t.abs() % 10)
    }
}

/// The step option over `lo .. hi` (tenths) for about `n + 1` samples, the
/// step and giac's `nstep`: `nstep=n`, or `name=h`, `h` in hundredths up
/// from `(hi-lo)/n`, moved off a quotient ending in .5 (giac's rounding of
/// `(hi-lo)/h + .5` turns on an ulp there).
fn step(lo: i32, hi: i32, n: i32, count: bool, name: &str) -> (String, f64, i32) {
    let width = f64::from(hi - lo) / 10.0;
    if count {
        return (format!("nstep={n}"), width / f64::from(n), n);
    }
    let w = (hi - lo) * 10;
    let mut k = (w + n - 1) / n;
    if 2 * w % k == 0 && (2 * w / k) % 2 == 1 {
        k += 1;
    }
    let option = format!("{name}={}.{:02}", k / 100, k % 100);
    (option, f64::from(k) / 100.0, (2 * w + k) / (2 * k))
}

/// giac's parameters (C0162): the step kept, `t` accumulated `n + 1` times.
fn parameters(lo: f64, h: f64, n: i32) -> Vec<f64> {
    let mut t = lo;
    (0..=n)
        .map(|_| {
            let here = t;
            t += h;
            here
        })
        .collect()
}

/// Whether two consecutive points are farther apart than 1.5.
fn far(points: &[(f64, f64)]) -> bool {
    points
        .windows(2)
        .any(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1) > 1.5)
}

/// Whether giac's 12-digit print of a part of a point, off by giac's
/// evaluation error (taken as 3e-13 relative; the batch's largest 1e-13),
/// may fall past 5e-12·max(1,|v|): `|v| >= 1`, near a rounding tie, just
/// above a power of ten (`plotpolar(atan(3*t)*sin(3*t),t=-4.9..-2.5,
/// nstep=53)`: true 1.0124411070150947, giac's 1.01244110701).
fn tied(points: &[(f64, f64)]) -> bool {
    let near = |v: f64| {
        let a = v.abs();
        if a < 1.0 || !a.is_finite() {
            return false;
        }
        let unit = 10f64.powf(a.log10().floor() - 11.0);
        let delta = ((a / unit).fract() - 0.5).abs();
        delta * unit + 5e-12 * (a - unit * 1e11) < 3e-13 * a
    };
    points.iter().any(|&(x, y)| near(x) || near(y))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// `plotfunc` of a random function on `xstep` or `nstep`, 11 to 60
    /// samples (giac's jump test splits skipped, class 1):
    /// [`compare`].
    #[test]
    fn random_plotfunc(
        f in function(),
        (lo, hi) in range(),
        n in 10..=59i32,
        count in any::<bool>(),
    ) {
        let Some(giac) = giac() else {
            return Ok(());
        };
        let (option, h, _) = step(lo, hi, n, count, "xstep");
        let xs = grid(f64::from(lo) / 10.0, f64::from(hi) / 10.0, h);
        let ys: Vec<f64> = xs.iter().map(|&x| f.value(x)).collect();
        let text = f.text("x");
        // giac's `[]`: no sample real (95 of 2000 draws).
        if !ys.iter().any(|y| y.is_finite()) {
            return Ok(());
        }
        // Class 1 (CAS-769), giac's jump test (plot.cc:1685-1707): at a real
        // sample after another, when 4|dy| > ymax-ymin (the running range
        // of real samples, from the window [-5,5]) giac evaluates x-step/2
        // and splits the run unless that value lies within [oldj, j]; a
        // continuous but steep or turning function splits on any grid
        // (`(-2*x^2)*(-2*x^4+x^3+3*x^2-2*x-2)`, -1.2..3.4, xstep=0.46: runs
        // [1,10]). Mirrored on giac's step, a near tie skipped too.
        let width = f64::from(hi - lo) / 10.0;
        let s = width / (width / h + 0.5).trunc();
        let mut window = (-5.0f64, 5.0f64);
        let mut prev: Option<f64> = None;
        let mut splits = false;
        for (&x, &y) in xs.iter().zip(&ys) {
            if !y.is_finite() {
                prev = None;
                continue;
            }
            window = (window.0.min(y), window.1.max(y));
            if let Some(p) = prev
                && 4.0 * (p - y).abs() > (window.1 - window.0) * (1.0 - 1e-9)
            {
                let m = f.value(x - s / 2.0);
                let tol = 1e-9 * p.abs().max(y.abs()).max(1.0);
                if !(m.is_finite() && p.min(y) + tol <= m && m <= p.max(y) - tol) {
                    splits = true;
                }
            }
            prev = Some(y);
        }
        if splits {
            return Ok(());
        }
        // A domain edge (0, or 1 under ln) on an accumulated abscissa: giac's
        // reaches it off by an ulp's sign, keeping or dropping the sample
        // against ours (92 of 2000 draws).
        if (text.contains("sqrt") || text.contains("ln"))
            && xs[1..].iter().any(|x| x.abs() < 1e-9 || (x - 1.0).abs() < 1e-9)
        {
            return Ok(());
        }
        // f64 cancellation: giac's evaluation, about 1e-14 relative off
        // (sin(-3*x^3+2*x^2+2*x) at -4.3: 5.4e-12), beyond 5e-12 where
        // |f'(x)|·max(1,|x|) > 50·max(1,|f(x)|) (147 of 2000 draws).
        let steep = xs.iter().zip(&ys).filter(|(_, y)| y.is_finite()).any(|(&x, &y)| {
            let e = 1e-6 * x.abs().max(1.0);
            let d = (f.value(x + e) - f.value(x - e)) / (2.0 * e);
            !d.is_finite() || d.abs() * x.abs().max(1.0) > 50.0 * y.abs().max(1.0)
        });
        let points: Vec<(f64, f64)> =
            xs.iter().zip(&ys).filter(|(_, y)| y.is_finite()).map(|(&x, &y)| (x, y)).collect();
        // giac's print near a tie (29 of 2000 draws).
        if steep || tied(&points) {
            return Ok(());
        }
        let input = format!("plotfunc({text},x={}..{},{option})", tenths(lo), tenths(hi));
        compare(giac, &input, &[], 0).map_err(|e| TestCaseError::fail(format!("{input}: {e}")))?;
    }

    /// `plotparam` of random bounded coordinates, `[x(t),y(t)]` or
    /// `x(t)+i*(y(t))`, on `tstep` or `nstep`, 2 to 60 samples: [`compare`].
    #[test]
    fn random_plotparam(
        x in wave(),
        y in wave(),
        list in any::<bool>(),
        (lo, hi) in range(),
        n in 1..=59i32,
        count in any::<bool>(),
    ) {
        let Some(giac) = giac() else {
            return Ok(());
        };
        let (option, h, n) = step(lo, hi, n, count, "tstep");
        let points: Vec<(f64, f64)> = parameters(f64::from(lo) / 10.0, h, n)
            .iter()
            .map(|&t| (x.value(t), y.value(t)))
            .collect();
        // Class 1: giac's jump test splits runs, seen only past 2 apart
        // (223 of 2000 draws); giac's print near a tie (76).
        if far(&points) || tied(&points) {
            return Ok(());
        }
        let (a, b) = (x.text("t"), y.text("t"));
        let curve = if list { format!("[{a},{b}]") } else { format!("{a}+i*({b})") };
        let input = format!("plotparam({curve},t={}..{},{option})", tenths(lo), tenths(hi));
        compare(giac, &input, &[], 0).map_err(|e| TestCaseError::fail(format!("{input}: {e}")))?;
    }

    /// `plotpolar` of a random bounded radius on `tstep` or `nstep`, 2 to
    /// 60 samples: [`compare`].
    #[test]
    fn random_plotpolar(
        r in wave(),
        (lo, hi) in range(),
        n in 1..=59i32,
        count in any::<bool>(),
    ) {
        let Some(giac) = giac() else {
            return Ok(());
        };
        let (option, h, n) = step(lo, hi, n, count, "tstep");
        let points: Vec<(f64, f64)> = parameters(f64::from(lo) / 10.0, h, n)
            .iter()
            .map(|&t| (r.value(t) * t.cos(), r.value(t) * t.sin()))
            .collect();
        // Class 1, and ties, as `random_plotparam` (95 and 69 of 2000
        // draws).
        if far(&points) || tied(&points) {
            return Ok(());
        }
        let input = format!("plotpolar({},t={}..{},{option})", r.text("t"), tenths(lo), tenths(hi));
        compare(giac, &input, &[], 0).map_err(|e| TestCaseError::fail(format!("{input}: {e}")))?;
    }

    /// `plotseq` of a contracting map from a random start, 2 to 8 terms, with
    /// or without a window, from the second item on (as [`sequences`]). Skip:
    /// `x/k+c` without a window reaching a term `u_j = k`, `j < n` (exact on
    /// tenths), where giac's window stops (as [`sequence_departures`]); 1998 of
    /// 2000 draws agree, the other 2 skipped.
    #[test]
    fn random_plotseq(
        map in 0..6usize,
        c in -3..=3i32,
        k in 2..=5i32,
        p in 1..=5i32,
        u0 in -10..=50i32,
        n in 2..=8i32,
        window in proptest::option::of((-5..=0i32, 1..=6i32)),
    ) {
        let Some(giac) = giac() else {
            return Ok(());
        };
        if map == 3 && window.is_none() {
            // u_j = num/den exactly; u_{j+1} = (num + c·k·den)/(k·den).
            let (mut num, mut den) = (i64::from(u0), 10_i64);
            for _ in 0..n {
                if num == i64::from(k) * den {
                    return Ok(());
                }
                (num, den) = (num + i64::from(c * k) * den, i64::from(k) * den);
            }
        }
        let f = match map {
            0 => "cos(x)".to_owned(),
            1 => format!("sin(x){c:+}"),
            2 => format!("atan(x){c:+}"),
            3 => format!("x/{k}{c:+}"),
            4 => format!("sqrt({p}+x)"),
            _ => format!("cos(x)/{k}{c:+}"),
        };
        let start = match window {
            Some((a, b)) => format!("[{},{a},{b}]", tenths(u0)),
            None => tenths(u0),
        };
        let input = format!("plotseq({f},x={start},{n})");
        compare(giac, &input, &[], 1).map_err(|e| TestCaseError::fail(format!("{input}: {e}")))?;
    }
}
