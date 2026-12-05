//! Lines, papers and recurrence plots (CAS-722, CAS-DOC-63 §1): giac's
//! `Line`, `LineHorz`, `LineVert`, `dot_paper`, `grid_paper`,
//! `line_paper`, `triangle_paper` and `plotseq` (`seqplot`), as the
//! function plots' inert `Graphic[command, view, items]` ([`super`]),
//! points `x + i*y` as machine balls.
//!
//! `Line(a, b, c, d)`: `GraphicSegment[56, "", a + i*b, c + i*d]`, the
//! view its ends' box widened by 5% each side (±1 when degenerate).
//! `LineHorz(a)`: `GraphicLine[56, "", i*a, 1 + i*a]`, view `-5 .. 5` by
//! `a - 5 .. a + 5`; `LineVert(a)`: `GraphicLine[56, "", a, a + i]`, the
//! mirror. Real numeric arguments only; another count, a symbol or an
//! equation is refused (giac refuses `Line(0, 1)` and `Line(y = 2x + 1)`).
//!
//! Every command here reads giac's display and view options
//! ([`super::options`], CAS-723): each item's attribute word from its
//! default (`k` its place; the papers' items all `k = 0`) and the legend;
//! `gl_x` and `gl_y` replace the view's sides. giac ignores `display` and
//! `legend` on `Line`, `LineHorz`, `LineVert` and the papers; ours honours
//! them. Steps are accepted and ignored on all of them, as giac's.
//!
//! The papers: giac's `papier_lignes` and `Papier_pointe_quadrillage`
//! (plot.cc:14354-14511) in `f64`, the same loops, accumulation (`x +=
//! dx`), order and duplicates: `grid_paper` the horizontal lines then
//! `papier_lignes`, `triangle_paper` those then `papier_lignes` at the
//! second angle, `dot_paper` the frame then the points, `line_paper`
//! `papier_lignes`. A two-point group is `GraphicSegment[attr, "", z1,
//! z2]`, a point `GraphicPoint[attr, "", z]`; `attr` 56, `dot_paper`'s
//! `(56 & 0xffff) | 7 << 25 | 1 << 19`. Arguments: `ux`, `angle`, `uy` by
//! position (the first three; an equation in a slot leaves its default),
//! `x = a .. b`, `y = c .. d` anywhere; defaults the window `-5 .. 5`
//! both ways, `ux = uy = 10/20` (giac's, from its default window, before
//! the ranges are read) and `angle = pi/2`. The angle is reduced mod `pi`
//! and refused within 1e-12 (giac's epsilon) of 0 or `pi`; refused too:
//! `ux` or `uy` 0, a step that does not move an end of the window, a
//! coordinate that is not finite, more than 40000 items (counted while
//! generating). giac reads a lone argument as no argument (it is not a
//! vector), so `grid_paper(1)` keeps `ux = 0.5` there; ours reads it. The
//! view is the window.
//!
//! `plotseq(f, x = [u0, a, b], n)`, `(f, x = u0, n)`, `(f, u0, n)`, `(f,
//! x, u0, n)`, `n` optional in the first three (default 10, at most 10000,
//! its magnitude as giac's), `u0` default 0, variable `x`: `u_{k+1}` is
//! the midpoint of `f`'s ball at `u_k`, a value that is not a finite real
//! refused ("plotseq: bad iteration"). Without `[a, b]` the window is the
//! iterates' hull widened by 10% each side (by `max(|min| + |max|, 1)/10`
//! when narrower than 1e-12), as `find_plotseq_args` (plot.cc:12818); giac's
//! pass substitutes without `evalf` and stops at a term that is no double
//! (`u_j = k` in `x/k + c`: `rdiv(k.0, k)` is the exact 1, gen.cc:8274),
//! ours keeps every term (a departure: `plotseq(x/5, x = 5, 2)`, giac
//! `4 .. 6`, ours `-0.28 .. 5.48`). The
//! items in giac's order (plot.cc:12773): `f`'s curve over `[a, b]` as the
//! function plots' adaptive default (attr 56, their breaks), the diagonal
//! `GraphicLine[56, "", a + i*a, b + i*b]`, the cobweb `GraphicCurve[248,
//! "", {{u0 + i*Y0, u0 + i*u1, u1 + i*u1, …}}]` and `GraphicVector[4194552,
//! "", un + i*un, un + i*Y0]`, `Y0 = a`, 0 when `a < 0 < b`. The view:
//! `gl_x = a .. b`, `gl_y` the curve's bulk window (§2.4, weighted) hulled with
//! the cobweb. Safety (§5): the iterates and samples run under the caller's
//! `Eval`, the interrupt checked between them; a nested plot is refused.
//!
//! The small 2D commands (CAS-723): `axis(a, b, c, d)` is `{gl_x = a .. b,
//! gl_y = c .. d}` as given (giac's sequence as a list, which the plots
//! read as options; a fifth argument ignored as giac's); six or more,
//! `axis(a, b, c, d, e, f)`, is `{gl_x = a .. b, gl_y = c .. d, gl_z = e ..
//! f}` (CAS-739, CAS-DOC-63 §13.3; arguments past the sixth ignored as
//! giac's). `Ox_2d_unit_vector()`, `Oy_2d_unit_vector()` and `frame_2d()`
//! (plot.cc:16968-17012): `GraphicVector[56, "", 0, 1]`, `[56, "", 0, i]`,
//! both, under the options (item `k` the `k`-th vector), the view their box
//! widened as `Line`'s. `frame_3d()` (CAS-738, CAS-DOC-63 §13.2): per axis
//! `GraphicSegment3D[56, "", {0, 0, 0}, u]` then `GraphicVector3D[w, "a",
//! {0, 0, 0}, u]`, `u` the unit point of exact integers, `(w, a)` (131073,
//! "x"), (131074, "y"), (131076, "z") (s3d2.out:1); `Ox_3d_unit_vector()`,
//! `Oy_3d_unit_vector()`, `Oz_3d_unit_vector()` one `GraphicVector3D[56,
//! "", {0, 0, 0}, u]` each (s3d2.out:2-4). Item `k`'s word and legend from
//! these defaults under the options; no other argument. The 3D view: `gl_x`,
//! `gl_y`, `gl_z` each -0.1 .. 1.1, the extent 0 .. 1 widened by 10%, as
//! the doubles (`ends`, as every computed view; not exact `-1/10 .. 11/10`),
//! a given side replacing its own (giac keeps no view).
//! `legend(z, "s", attributes…)` and `legend(x, y,
//! "s")` (plot.cc:11150-11215): `GraphicText[attr, s, z]`, `s` the strings
//! joined, `attr` `point_point` (7 << 25) or'ed with each attribute value
//! ([`options::attribute`]: a word, `display = w`, `color = w`); `z` a
//! number, anything else refused (giac prints it into `s`; a sum of words
//! giac prints, ours ors).

#![allow(
    clippy::many_single_char_names,
    reason = "x, y, z, a, b, u mirror the notation of CAS-DOC-63 §2"
)]

use std::f64::consts::PI;

use cas_num::ball::{Ball, ComplexBall, Float};

use super::options::{self, Options, ends};
use super::{
    COLOUR, MAX_ADAPTIVE, Native, Request, Window, adaptive, complex_ball, curve_runs, double,
    equation, is_list, list, nested, percentiles, real, refuse, sample, shares, variable, window,
};
use crate::eval::Eval;
use crate::expr::Expr;
use crate::symbol::Symbol;

const NESTED: &str = "plot: a plot inside a plot";
/// Items per paper.
const MAX_ITEMS: usize = 40000;
/// giac's default `epsilon`.
const EPSILON: f64 = 1e-12;
/// `dot_paper`'s attribute word: `(56 & 0xffff) | 7 << 25 | 1 << 19`.
const DOTS: i64 = (COLOUR & 0xffff) | 7 << 25 | 1 << 19;
/// The cobweb's and its arrow's attribute words (giac's `FL_MAGENTA`, and
/// with `_DASH_LINE`).
const COBWEB: i64 = 248;
const ARROW: i64 = 4_194_552;
/// Iterations of `plotseq`.
const MAX_ITERATIONS: u64 = 10000;

/// `x + i*y` as an exact complex ball, when both are finite.
pub(super) fn z(x: f64, y: f64) -> Option<Expr> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let (x, y) = (Float::from_f64(x)?, Float::from_f64(y)?);
    Some(Expr::from(ComplexBall::new(Ball::exact(x), Ball::exact(y))))
}

/// `head[attr, legend, points…]`.
pub(super) fn item(head: Symbol, attr: i64, legend: &str, points: Vec<Expr>) -> Expr {
    let mut args = vec![Expr::from(attr), Expr::string(legend)];
    args.extend(points);
    Expr::call(head, args)
}

/// `Graphic[e, {gl_x = x0 .. x1, gl_y = y0 .. y1, settings…}, items]`,
/// the given `gl_x` and `gl_y` first.
fn graphic(e: &Expr, o: &Options, x: (f64, f64), y: (f64, f64), items: Vec<Expr>) -> Expr {
    let view = o.view(ends(o.gl_x.as_ref(), x), ends(o.gl_y.as_ref(), y), &[]);
    Expr::call(Symbol::GRAPHIC, [e.clone(), view, list(items)])
}

/// `[lo, hi]` widened by 5% each side, ±1 around a degenerate one.
pub(super) fn widen(a: f64, b: f64) -> (f64, f64) {
    let (lo, hi) = (a.min(b), a.max(b));
    let d = 0.05 * (hi - lo);
    if d > 0.0 && d.is_finite() {
        (lo - d, hi + d)
    } else {
        (lo - 1.0, lo + 1.0)
    }
}

/// The arguments as finite doubles, when each is a real number.
fn reals(ev: &Eval<'_>, args: &[Expr]) -> Option<Vec<f64>> {
    args.iter()
        .map(|a| {
            if equation(a).is_some() {
                None
            } else {
                real(ev, a)
            }
        })
        .collect()
}

/// `Line[a, b, c, d]`: the segment from `a + i*b` to `c + i*d`.
pub(in crate::native) fn line(ev: &mut Eval<'_>, e: &Expr) -> Native {
    const BAD: &str = "Line: four reals expected (x1, y1, x2, y2)";
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let v = match reals(ev, &args) {
        Some(v) if v.len() == 4 => v,
        _ => return refuse(ev, e, BAD),
    };
    let (Some(p), Some(q)) = (z(v[0], v[1]), z(v[2], v[3])) else {
        return refuse(ev, e, BAD);
    };
    let segment = item(
        Symbol::GRAPHIC_SEGMENT,
        o.attr(0, COLOUR),
        o.legend(0),
        vec![p, q],
    );
    let view = (widen(v[0], v[2]), widen(v[1], v[3]));
    Ok(Some(graphic(e, &o, view.0, view.1, vec![segment])))
}

/// `LineHorz[a]` (`LineVert[a]` when `vertical`): the line `y = a` (`x =
/// a`).
fn axis_line(ev: &mut Eval<'_>, e: &Expr, vertical: bool) -> Native {
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let Some(&[a]) = reals(ev, &args).as_deref() else {
        return refuse(ev, e, "Line: one real expected");
    };
    let points = if vertical {
        (z(a, 0.0), z(a, 1.0))
    } else {
        (z(0.0, a), z(1.0, a))
    };
    let (Some(p), Some(q)) = points else {
        return refuse(ev, e, "Line: one real expected");
    };
    let line = item(
        Symbol::GRAPHIC_LINE,
        o.attr(0, COLOUR),
        o.legend(0),
        vec![p, q],
    );
    let (fixed, around) = ((-5.0, 5.0), (a - 5.0, a + 5.0));
    let (x, y) = if vertical {
        (around, fixed)
    } else {
        (fixed, around)
    };
    Ok(Some(graphic(e, &o, x, y, vec![line])))
}

/// `LineHorz[a]`: the line `y = a`.
pub(in crate::native) fn line_horz(ev: &mut Eval<'_>, e: &Expr) -> Native {
    axis_line(ev, e, false)
}

/// `LineVert[a]`: the line `x = a`.
pub(in crate::native) fn line_vert(ev: &mut Eval<'_>, e: &Expr) -> Native {
    axis_line(ev, e, true)
}

/// `Axis[a, b, c, d]`: `{gl_x = a .. b, gl_y = c .. d}`; `Axis[a, b, c, d,
/// e, f, …]`: with `gl_z = e .. f`.
pub(in crate::native) fn axis(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let [a, b, c, d, rest @ ..] = e.args() else {
        return refuse(ev, e, "axis: Bad Argument Value");
    };
    let side = |s: Symbol, lo: &Expr, hi: &Expr| {
        let range = Expr::call(Symbol::RANGE, [lo.clone(), hi.clone()]);
        Expr::call(Symbol::EQUATION, [Expr::from(s), range])
    };
    let mut view = vec![side(Symbol::GL_X, a, b), side(Symbol::GL_Y, c, d)];
    if let [lo, hi, ..] = rest {
        view.push(side(Symbol::GL_Z, lo, hi));
    }
    Ok(Some(list(view)))
}

/// The vectors from 0 to each of `ends`, under the options.
fn unit_vectors(ev: &mut Eval<'_>, e: &Expr, ends: &[(f64, f64)]) -> Native {
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    if !args.is_empty() {
        return refuse(ev, e, "plot: invalid argument");
    }
    let (mut x, mut y) = ((0.0_f64, 0.0_f64), (0.0_f64, 0.0_f64));
    let mut items = Vec::new();
    for (k, &(a, b)) in ends.iter().enumerate() {
        let (Some(p), Some(q)) = (z(0.0, 0.0), z(a, b)) else {
            return refuse(ev, e, "plot: invalid argument");
        };
        items.push(item(
            Symbol::GRAPHIC_VECTOR,
            o.attr(k, COLOUR),
            o.legend(k),
            vec![p, q],
        ));
        x = (x.0.min(a), x.1.max(a));
        y = (y.0.min(b), y.1.max(b));
    }
    let view = (widen(x.0, x.1), widen(y.0, y.1));
    Ok(Some(graphic(e, &o, view.0, view.1, items)))
}

/// `Ox2dUnitVector[]`: the vector from 0 to 1.
pub(in crate::native) fn ox_2d_unit_vector(ev: &mut Eval<'_>, e: &Expr) -> Native {
    unit_vectors(ev, e, &[(1.0, 0.0)])
}

/// `Oy2dUnitVector[]`: the vector from 0 to `i`.
pub(in crate::native) fn oy_2d_unit_vector(ev: &mut Eval<'_>, e: &Expr) -> Native {
    unit_vectors(ev, e, &[(0.0, 1.0)])
}

/// `Frame2d[]`: both unit vectors.
pub(in crate::native) fn frame_2d(ev: &mut Eval<'_>, e: &Expr) -> Native {
    unit_vectors(ev, e, &[(1.0, 0.0), (0.0, 1.0)])
}

/// The 3D unit axes `axes` (0, 1, 2 for x, y, z), each a vector from the
/// origin, preceded by a segment over the same points when `frame`.
fn unit_vectors_3d(ev: &mut Eval<'_>, e: &Expr, axes: &[usize], frame: bool) -> Native {
    /// giac's `frame_3d` vector words and legends (s3d2.out:1).
    const AXES: [(i64, &str); 3] = [(131_073, "x"), (131_074, "y"), (131_076, "z")];
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    if !args.is_empty() {
        return refuse(ev, e, "plot: invalid argument");
    }
    let point = |c: [i64; 3]| list(c.into_iter().map(Expr::from).collect());
    let mut items = Vec::new();
    for &a in axes {
        let mut unit = [0; 3];
        unit[a] = 1;
        let ends = vec![point([0; 3]), point(unit)];
        let (word, name) = if frame { AXES[a] } else { (COLOUR, "") };
        if frame {
            let k = items.len();
            let legend = o.legend(k);
            items.push(item(
                Symbol::GRAPHIC_SEGMENT_3D,
                o.attr(k, COLOUR),
                legend,
                ends.clone(),
            ));
        }
        let k = items.len();
        let legend = if o.has_legend() { o.legend(k) } else { name };
        items.push(item(
            Symbol::GRAPHIC_VECTOR_3D,
            o.attr(k, word),
            legend,
            ends,
        ));
    }
    // The extent 0 .. 1 widened by 10% each side, as f64 (giac keeps none).
    let side = |w: Option<&Window>| ends(w, (-0.1, 1.1));
    let view = o.view_3d(
        side(o.gl_x.as_ref()),
        side(o.gl_y.as_ref()),
        side(o.gl_z.as_ref()),
        &[],
    );
    Ok(Some(Expr::call(
        Symbol::GRAPHIC,
        [e.clone(), view, list(items)],
    )))
}

/// `Ox3dUnitVector[]`: the vector from the origin to `{1, 0, 0}`.
pub(in crate::native) fn ox_3d_unit_vector(ev: &mut Eval<'_>, e: &Expr) -> Native {
    unit_vectors_3d(ev, e, &[0], false)
}

/// `Oy3dUnitVector[]`: the vector from the origin to `{0, 1, 0}`.
pub(in crate::native) fn oy_3d_unit_vector(ev: &mut Eval<'_>, e: &Expr) -> Native {
    unit_vectors_3d(ev, e, &[1], false)
}

/// `Oz3dUnitVector[]`: the vector from the origin to `{0, 0, 1}`.
pub(in crate::native) fn oz_3d_unit_vector(ev: &mut Eval<'_>, e: &Expr) -> Native {
    unit_vectors_3d(ev, e, &[2], false)
}

/// `Frame3d[]`: per axis a segment and a vector from the origin to its
/// unit point (giac's order, s3d2.out:1).
pub(in crate::native) fn frame_3d(ev: &mut Eval<'_>, e: &Expr) -> Native {
    unit_vectors_3d(ev, e, &[0, 1, 2], true)
}

/// `Legend[z, "s", attributes…]` or `Legend[x, y, "s"]`: the text `s` at
/// `z` (`x + i*y`).
pub(in crate::native) fn legend(ev: &mut Eval<'_>, e: &Expr) -> Native {
    const BAD: &str = "legend: a point, then strings and attributes expected";
    /// giac's `_POINT_POINT`, every legend's.
    const TEXT: i64 = 7 << 25;
    let args = e.args();
    let at = match args {
        [x, y, s] if s.as_str().is_some() => real(ev, x).zip(real(ev, y)).map(|p| (p, &args[2..])),
        _ => None,
    };
    let at = at.or_else(|| match args {
        [p, rest @ ..] if !rest.is_empty() => complex_ball(p)
            .map(|z| (z.re().mid().to_f64(), z.im().mid().to_f64()))
            .map(|p| (p, rest)),
        _ => None,
    });
    let Some(((x, y), rest)) = at else {
        return refuse(ev, e, BAD);
    };
    let (mut attr, mut text) = (TEXT, String::new());
    for a in rest {
        if let Some(s) = a.as_str() {
            text.push_str(s);
        } else if let Some(w) = options::attribute(a) {
            attr |= w;
        } else {
            return refuse(ev, e, BAD);
        }
    }
    let Some(p) = z(x, y) else {
        return refuse(ev, e, BAD);
    };
    let label = item(Symbol::GRAPHIC_TEXT, attr, &text, vec![p]);
    let o = Options::default();
    Ok(Some(graphic(e, &o, widen(x, x), widen(y, y), vec![label])))
}

/// The items of a paper as giac pushes them, at most 40000.
struct Paper<'a> {
    attr: i64,
    legend: &'a str,
    items: Vec<Expr>,
}

impl Paper<'_> {
    fn push(&mut self, head: Symbol, points: &[(f64, f64)]) -> Result<(), &'static str> {
        if self.items.len() >= MAX_ITEMS {
            return Err("paper: too many items (at most 40000)");
        }
        let points = points
            .iter()
            .map(|&(x, y)| z(x, y))
            .collect::<Option<Vec<_>>>()
            .ok_or("paper: a coordinate is not finite")?;
        self.items.push(item(head, self.attr, self.legend, points));
        Ok(())
    }

    /// A two-point group.
    fn segment(&mut self, a: (f64, f64), b: (f64, f64)) -> Result<(), &'static str> {
        self.push(Symbol::GRAPHIC_SEGMENT, &[a, b])
    }

    fn point(&mut self, a: (f64, f64)) -> Result<(), &'static str> {
        self.push(Symbol::GRAPHIC_POINT, &[a])
    }

    /// The window's four sides, giac's order.
    fn frame(&mut self, w: &Sheet) -> Result<(), &'static str> {
        let (xmin, xmax, ymin, ymax) = (w.xmin, w.xmax, w.ymin, w.ymax);
        self.segment((xmin, ymin), (xmin, ymax))?;
        self.segment((xmax, ymax), (xmin, ymax))?;
        self.segment((xmax, ymin), (xmax, ymax))?;
        self.segment((xmax, ymin), (xmin, ymin))
    }
}

/// A paper's window and steps.
#[derive(Clone, Copy, Debug)]
struct Sheet {
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
    dx: f64,
    dy: f64,
}

/// giac's `papier_lignes` (plot.cc:14354): the frame, then the lines at
/// `angle` (slope `pente`) `dx` apart along the x axis.
fn papier_lignes(p: &mut Paper, w: &Sheet, angle: f64, pente: f64) -> Result<(), &'static str> {
    let (xmin, xmax, ymin, ymax, dx) = (w.xmin, w.xmax, w.ymin, w.ymax, w.dx);
    p.frame(w)?;
    #[allow(clippy::float_cmp, reason = "giac's exact test (plot.cc:14361)")]
    let vertical = angle == PI / 2.0;
    if vertical {
        let mut x = xmin;
        while x <= xmax {
            p.segment((x, ymin), (x, ymax))?;
            x += dx;
        }
    }
    let y = (ymax - ymin) / pente;
    if angle < PI / 2.0 {
        let q = (y / dx + 1e-12).floor();
        let mut x = xmin - q * dx;
        while x <= xmin {
            let y1 = pente * (xmax - x) + ymin;
            let y2 = pente * (xmin - x) + ymin;
            let x1 = (ymax - ymin) / pente + x;
            if y1 < ymax {
                p.segment((xmin, y2), (xmax, y1))?;
            }
            if x1 < xmax {
                p.segment((xmin, y2), (x1, ymax))?;
            }
            x += dx;
        }
        let mut x = xmin;
        while x <= xmax {
            let y1 = pente * (xmax - x) + ymin;
            let x1 = (ymax - ymin) / pente + x;
            if y1 < ymax {
                p.segment((x, ymin), (xmax, y1))?;
            }
            if x1 < xmax {
                p.segment((x, ymin), (x1, ymax))?;
            }
            x += dx;
        }
    }
    if angle > PI / 2.0 {
        let mut x = xmin;
        while x <= xmax {
            let y1 = pente * (xmin - x) + ymin;
            let x1 = (ymax - ymin) / pente + x;
            if y1 < ymax {
                p.segment((x, ymin), (xmin, y1))?;
            }
            if x1 > xmin {
                p.segment((x, ymin), (x1, ymax))?;
            }
            x += dx;
        }
        let q = (y / dx - 1e-12).ceil();
        while x <= xmax - q * dx {
            let y1 = pente * (xmin - x) + ymin;
            let y2 = pente * (xmax - x) + ymin;
            let x1 = (ymax - ymin) / pente + x;
            if y1 < ymax {
                p.segment((xmax, y2), (xmin, y1))?;
            }
            if x1 > xmin {
                p.segment((xmax, y2), (x1, ymax))?;
            }
            x += dx;
        }
    }
    Ok(())
}

/// Which paper (giac's `quadrillage`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Grid,
    Triangle,
    Dots,
    Lines,
}

/// The sheet and angle a paper call asks for, or the reason to refuse.
fn sheet(ev: &Eval<'_>, args: &[Expr]) -> Result<(Sheet, f64), &'static str> {
    const BAD: &str = "paper: invalid argument";
    let mut w = Sheet {
        xmin: -5.0,
        xmax: 5.0,
        ymin: -5.0,
        ymax: 5.0,
        dx: 0.5,
        dy: 0.5,
    };
    let mut angle = PI / 2.0;
    for (i, a) in args.iter().enumerate() {
        if let Some((lhs, rhs)) = equation(a) {
            let name = lhs.as_symbol().map(Symbol::name);
            let r = window(ev, rhs).ok_or("paper: empty range")?;
            match name {
                Some("x") => (w.xmin, w.xmax) = (r.lo, r.hi),
                Some("y") => (w.ymin, w.ymax) = (r.lo, r.hi),
                _ => return Err(BAD),
            }
            continue;
        }
        let v = real(ev, a).ok_or(BAD)?;
        match i {
            0 => w.dx = v.abs(),
            1 => {
                angle = v - (v / PI).floor() * PI;
                if angle.abs() < EPSILON || (PI - angle).abs() < EPSILON {
                    return Err("paper: the angle should not be a multiple of pi");
                }
            }
            2 => w.dy = v.abs(),
            _ => return Err(BAD),
        }
    }
    if w.dx <= 0.0 || w.dy <= 0.0 {
        return Err("paper: the steps should be nonzero");
    }
    if w.xmin + w.dx <= w.xmin
        || w.xmax + w.dx <= w.xmax
        || w.ymin + w.dy <= w.ymin
        || w.ymax + w.dy <= w.ymax
    {
        return Err("paper: the step is below the window ends' ulp");
    }
    Ok((w, angle))
}

/// giac's `Papier_pointe_quadrillage` (plot.cc:14424), under the options
/// `o`.
fn paper_items(kind: Kind, w: &Sheet, angle: f64, o: &Options) -> Result<Vec<Expr>, &'static str> {
    let (xmin, xmax, ymin, ymax, dx, dy) = (w.xmin, w.xmax, w.ymin, w.ymax, w.dx, w.dy);
    let attr = if kind == Kind::Dots { DOTS } else { COLOUR };
    let mut p = Paper {
        attr: o.attr(0, attr),
        legend: o.legend(0),
        items: Vec::new(),
    };
    let pente = angle.tan();
    if matches!(kind, Kind::Grid | Kind::Triangle) {
        let mut y = ymin;
        while y <= ymax {
            p.segment((xmin, y), (xmax, y))?;
            y += dy;
        }
        papier_lignes(&mut p, w, angle, pente)?;
    }
    if kind == Kind::Triangle {
        let u1 = dy / pente;
        let mut second = angle;
        #[allow(clippy::float_cmp, reason = "giac's exact test (plot.cc:14488)")]
        let right = u1 - dx == 0.0;
        if right {
            second = PI / 2.0;
        }
        if u1 - dx > 0.0 {
            second = (dy / (u1 - dx)).atan();
        }
        if u1 - dx < 0.0 {
            second = (dy / (u1 - dx)).atan() + PI;
        }
        papier_lignes(&mut p, w, second, second.tan())?;
    }
    if kind == Kind::Dots {
        p.frame(w)?;
        let mut y = ymin;
        while y <= ymax {
            let shift = (y - ymin) / pente;
            let q = (shift / dx + 1e-12).floor();
            let mut x = xmin - q * dx + shift;
            while x < xmax {
                p.point((x, y))?;
                x += dx;
            }
            y += dy;
        }
    }
    if kind == Kind::Lines {
        papier_lignes(&mut p, w, angle, pente)?;
    }
    Ok(p.items)
}

fn paper(ev: &mut Eval<'_>, e: &Expr, kind: Kind) -> Native {
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let items = sheet(ev, &args)
        .and_then(|(w, angle)| paper_items(kind, &w, angle, &o).map(|items| (w, items)));
    match items {
        Ok((w, items)) => Ok(Some(graphic(
            e,
            &o,
            (w.xmin, w.xmax),
            (w.ymin, w.ymax),
            items,
        ))),
        Err(why) => refuse(ev, e, why),
    }
}

/// `DotPaper[…]`: dots on a lattice.
pub(in crate::native) fn dot_paper(ev: &mut Eval<'_>, e: &Expr) -> Native {
    paper(ev, e, Kind::Dots)
}

/// `GridPaper[…]`: horizontal and slanted lines.
pub(in crate::native) fn grid_paper(ev: &mut Eval<'_>, e: &Expr) -> Native {
    paper(ev, e, Kind::Grid)
}

/// `LinePaper[…]`: slanted lines.
pub(in crate::native) fn line_paper(ev: &mut Eval<'_>, e: &Expr) -> Native {
    paper(ev, e, Kind::Lines)
}

/// `TrianglePaper[…]`: a grid paper and the lines of its triangles'
/// third side.
pub(in crate::native) fn triangle_paper(ev: &mut Eval<'_>, e: &Expr) -> Native {
    paper(ev, e, Kind::Triangle)
}

/// What a `plotseq` call asks for.
struct Seq {
    var: Expr,
    u0: f64,
    window: Option<(f64, f64)>,
    n: usize,
}

/// `u0` or `[u0, a, b]`.
fn start(ev: &Eval<'_>, v: &Expr) -> Option<(f64, Option<(f64, f64)>)> {
    if is_list(v) {
        match reals(ev, v.args()).as_deref() {
            Some(&[u0, a, b]) => Some((u0, Some((a, b)))),
            _ => None,
        }
    } else if equation(v).is_some() {
        None
    } else {
        real(ev, v).map(|u0| (u0, None))
    }
}

/// The arguments after `f` (plot.cc:12818), or the reason to refuse them.
fn seq_request(ev: &Eval<'_>, rest: &[Expr]) -> Result<Seq, &'static str> {
    const BAD: &str = "plotseq: invalid argument";
    let x = || Expr::from(Symbol::new("x"));
    let count = |n: &Expr| {
        let n = n.as_i64().ok_or(BAD)?.unsigned_abs();
        if n > MAX_ITERATIONS {
            return Err("plotseq: at most 10000 iterations");
        }
        usize::try_from(n).map_err(|_| BAD)
    };
    let (var, init, n) = match rest {
        [] => (x(), Expr::from(0), 10),
        [v] | [v, _] => {
            let n = match rest {
                [_, n] => count(n)?,
                _ => 10,
            };
            match equation(v) {
                Some((lhs, rhs)) if variable(lhs) => (lhs.clone(), rhs.clone(), n),
                Some(_) => return Err(BAD),
                None => (x(), v.clone(), n),
            }
        }
        [var, u0, n] if variable(var) => (var.clone(), u0.clone(), count(n)?),
        _ => return Err(BAD),
    };
    let (u0, window) = start(ev, &init).ok_or(BAD)?;
    Ok(Seq { var, u0, window, n })
}

/// `PlotSeq[f, …]`: the cobweb of `u_{k+1} = f(u_k)` over the curve of `f`.
pub(in crate::native) fn plot_seq(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let [f, rest @ ..] = args.as_slice() else {
        return refuse(ev, e, "plotseq: invalid argument");
    };
    let s = match seq_request(ev, rest) {
        Ok(s) => s,
        Err(why) => return refuse(ev, e, why),
    };
    let mut us = Vec::with_capacity(s.n + 1);
    us.push(s.u0);
    let mut u = s.u0;
    for _ in 0..s.n {
        let next = sample(ev, f, &s.var, u)?.map(|b| b.mid().to_f64());
        match next {
            Some(v) if v.is_finite() => u = v,
            _ => return refuse(ev, e, "plotseq: bad iteration"),
        }
        us.push(u);
    }
    let (a, b) = if let Some((a, b)) = s.window {
        (a.min(b), a.max(b))
    } else {
        let lo = us.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = us.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut d = hi - lo;
        if d < EPSILON {
            d = (hi.abs() + lo.abs()).max(1.0);
        }
        (lo - 0.1 * d, hi + 0.1 * d)
    };
    if a >= b || !(b - a).is_finite() {
        return refuse(ev, e, "plot: empty range");
    }
    let y0 = if a < 0.0 && b > 0.0 { 0.0 } else { a };
    let r = Request {
        functions: vec![f.clone()],
        var: s.var.clone(),
        range: Window {
            given: (double(a), double(b)),
            lo: a,
            hi: b,
        },
        steps: None,
        gl_y: None,
        gl_x: None,
    };
    let points = adaptive(ev, f, &r, false, MAX_ADAPTIVE)?;
    let (plo, phi) = percentiles(shares(&points));
    let runs = curve_runs(ev, f, &s.var, &points, phi - plo, false)?;
    // The cobweb: `u0 + i*Y0`, then `u_k + i*u_{k+1}`, `u_{k+1} + i*u_{k+1}`.
    let mut corners = Vec::with_capacity(2 * s.n + 1);
    corners.push((s.u0, y0));
    for w in us.windows(2) {
        corners.extend([(w[0], w[1]), (w[1], w[1])]);
    }
    let web: Option<Vec<Expr>> = corners.iter().map(|&(x, y)| z(x, y)).collect();
    let (diagonal, arrow) = (z(a, a).zip(z(b, b)), z(u, u).zip(z(u, y0)));
    let (Some(web), Some(diagonal), Some(arrow)) = (web, diagonal, arrow) else {
        return refuse(ev, e, "plotseq: bad iteration");
    };
    let ylo = corners.iter().map(|c| c.1).fold(plo, f64::min);
    let yhi = corners.iter().map(|c| c.1).fold(phi, f64::max);
    let items = vec![
        item(
            Symbol::GRAPHIC_CURVE,
            o.attr(0, COLOUR),
            o.legend(0),
            vec![list(runs)],
        ),
        item(
            Symbol::GRAPHIC_LINE,
            o.attr(1, COLOUR),
            o.legend(1),
            vec![diagonal.0, diagonal.1],
        ),
        item(
            Symbol::GRAPHIC_CURVE,
            o.attr(2, COBWEB),
            o.legend(2),
            vec![list(vec![list(web)])],
        ),
        item(
            Symbol::GRAPHIC_VECTOR,
            o.attr(3, ARROW),
            o.legend(3),
            vec![arrow.0, arrow.1],
        ),
    ];
    Ok(Some(graphic(e, &o, (a, b), (ylo, yhi), items)))
}
