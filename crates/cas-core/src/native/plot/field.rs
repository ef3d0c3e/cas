//! Slope fields (CAS-726, CAS-DOC-63 §1, §5): giac's `plotfield`
//! (`fieldplot`, plot.cc:11753-11946), as the function plots' inert
//! `Graphic[command, view, items]` ([`super`]).
//!
//! Arguments (giac's `read_plotfield_args`, :11818): `f, [x = a .. b, y = c
//! .. d]`, `f, [x, y]` (both `-5 .. 5`) or `f, x = a .. b, y = c .. d`; `f`
//! is `[p, q]` (the field `x′ = p`, `y′ = q`) or one expression (`p = 1`,
//! `q = f`); `f` an equation `y′ = g` is `g` (giac warns, then reads the
//! difference `y′ - g` as `-g`: class 6, ours checked). Then trailing `x =
//! a .. b`, `y = c .. d` for its variables, honoured after `[x, y]` too
//! (giac ignores them, p1.out:16: class 5); `normalize` (by identity);
//! `plotode = [x0, y0]` or `plotode = [[x0, y0], …]`; `xstep`, `ystep`,
//! `nstep`; the function plots' display options. Another argument or step
//! word is refused; giac's `p, q, [x, y]` (p10.out:11, "Invalid
//! dimension") too.
//!
//! The grid, giac's in `f64`: `nx = int(sqrt(401/2)) = 14`, then in argument
//! order (`read_option`, :2333) `nstep = n` sets `nx`, `xstep = h` sets
//! `nx = int((b - a)/h + .5)` and `ny` likewise unless set, `ystep = h` sets
//! `ny = int((d - c)/h + .5)`; `ny = nx` unless set. `hx = (b - a)/nx`, `hy
//! = (d - c)/ny`; giac passes `hx/2` with `scaling = 2` (:11946), so `x`
//! runs from `a` by `x += 2 (hx/2)` while `x <= b`, outer, and `y` likewise
//! inner; `e = min(hx/2, hy/2)`. At each grid point where `p` and `q` are
//! finite reals (under the caller's `Eval`, as the function plots' samples)
//! one `GraphicVector[attr, legend, z1, z2]`: `z1 = x + i*y`, `z2 = z1 + e
//! p + i e q`; `normalize`: `e = min(hx/2, hy/2)/sqrt(p² + q²)`, `z1 = (x -
//! p e/2) + i (y - q e/2)`, a zero vector skipped. Exact balls of the
//! doubles. `attr` 56 or the options' word.
//!
//! `plotode =`: one curve per initial condition after the vectors
//! ([`ode`]): `y′ = q(x, y)` in `x` for one `f`, `x′ = p`, `y′ = q` in a
//! hidden time from `t0 = x0` (giac's, :11660) for `[p, q]`, the time over
//! the field's `x` range by `nstep = 100` (spanning `x0` when outside it);
//! attribute 56 (giac's 0). The curves share one call's Taylor steps
//! ([`ode::STEP_BUDGET`], CAS-726).
//!
//! Caps (§5): more than 4096 grid points is refused ("plotfield: too many
//! vectors (at most 4096)"); the interrupt is checked between points. The
//! view: `gl_x`, `gl_y` the ranges, unless given.
//!
//! [`ode`]: super::ode

use super::lines::{item, z};
use super::ode::{self, Ode, curve_item, default_window};
use super::options::{self, Options};
use super::{
    COLOUR, Native, Window, at, check_interrupt, equation, finite_real, is_list, list, nested,
    range, refuse, variable, window,
};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::symbol::Symbol;

const BAD: &str = "plot: invalid argument";
const TOO_MANY: &str = "plotfield: too many vectors (at most 4096)";
/// Grid points at most.
const MAX_POINTS: usize = 4096;
/// giac's default count per axis, `int(sqrt(401/2))`.
const NSTEP: i64 = 14;
/// giac's `scaling`.
const SCALING: f64 = 2.0;
/// The curves' default count of steps.
const ODE_STEPS: i64 = 100;

/// What a call asks for.
struct Request {
    p: Expr,
    q: Expr,
    vars: [Expr; 2],
    windows: [Window; 2],
    normalize: bool,
    /// `plotode =`'s initial conditions.
    starts: Vec<Expr>,
    /// `nx`, `ny`.
    counts: (i64, i64),
}

/// A variable, or `v = a .. b` with its window.
fn side(ev: &Eval<'_>, e: &Expr) -> Result<(Expr, Option<Window>), &'static str> {
    if variable(e) {
        return Ok((e.clone(), None));
    }
    match equation(e) {
        Some((lhs, rhs)) if variable(lhs) && range(rhs).is_some() => Ok((
            lhs.clone(),
            Some(window(ev, rhs).ok_or("plot: empty range")?),
        )),
        _ => Err(BAD),
    }
}

/// A count `int(span/h + .5)` of a step option, or why not.
fn count(ev: &Eval<'_>, v: &Expr, span: f64) -> Result<i64, &'static str> {
    let h = super::real(ev, v).map(f64::abs).filter(|h| *h > 0.0);
    let h = h.ok_or("plot: a step should be a nonzero number")?;
    let n = (span / h + 0.5).trunc();
    if n.is_nan() || n < 1.0 {
        return Err("plot: unable to discretize, try a smaller step");
    }
    if n > 1e9 {
        return Err(TOO_MANY);
    }
    #[allow(clippy::cast_possible_truncation, reason = "an integer below 1e9")]
    Ok(n as i64)
}

/// giac's `nstep` and `jstep` from the step options in argument order
/// (`read_option`, plot.cc:2333-2370).
fn counts(ev: &Eval<'_>, o: &Options, windows: &[Window; 2]) -> Result<(i64, i64), &'static str> {
    let (mut nstep, mut jstep) = (NSTEP, 0);
    for (s, v) in o.all_steps() {
        match *s {
            Symbol::N_STEP => {
                let n = v.as_i64().filter(|n| *n >= 1);
                nstep = n.ok_or("plot: nstep should be a positive integer")?;
            }
            Symbol::X_STEP => {
                nstep = count(ev, v, windows[0].hi - windows[0].lo)?;
                if jstep == 0 {
                    jstep = nstep;
                }
            }
            Symbol::Y_STEP => jstep = count(ev, v, windows[1].hi - windows[1].lo)?,
            _ => return Err(BAD),
        }
    }
    Ok((nstep, if jstep == 0 { nstep } else { jstep }))
}

/// The arguments of `e` and its options, or the reason to refuse them.
fn request(ev: &Eval<'_>, e: &Expr) -> Result<(Request, Options), &'static str> {
    let (args, o) = options::read(ev, e.args())?;
    let mut normalize = false;
    let mut starts = Vec::new();
    let mut rest = Vec::new();
    for a in args {
        if a.as_symbol() == Some(Symbol::NORMALIZE) {
            normalize = true;
        } else if let Some((lhs, rhs)) = equation(&a)
            && lhs.as_symbol() == Some(Symbol::PLOT_ODE)
        {
            match rhs.args() {
                [first, ..] if is_list(rhs) && is_list(first) => {
                    starts.extend(rhs.args().iter().cloned());
                }
                [_, ..] if is_list(rhs) => starts.push(rhs.clone()),
                _ => return Err(BAD),
            }
        } else {
            rest.push(a);
        }
    }
    let [f, second, tail @ ..] = rest.as_slice() else {
        return Err(BAD);
    };
    let (sides, tail) = if is_list(second) {
        (second.args().iter().collect::<Vec<_>>(), tail)
    } else {
        match tail {
            [third, more @ ..] => (vec![second, third], more),
            [] => return Err(BAD),
        }
    };
    let [x, y] = sides.as_slice() else {
        return Err(BAD);
    };
    let ((x, wx), (y, wy)) = (side(ev, x)?, side(ev, y)?);
    if x == y {
        return Err(BAD);
    }
    let mut windows = [
        wx.unwrap_or_else(default_window),
        wy.unwrap_or_else(default_window),
    ];
    for t in tail {
        match equation(t) {
            Some((lhs, rhs)) if (*lhs == x || *lhs == y) && range(rhs).is_some() => {
                let k = usize::from(*lhs == y);
                windows[k] = window(ev, rhs).ok_or("plot: empty range")?;
            }
            _ => return Err(BAD),
        }
    }
    let f = equation(f).map_or(f, |(_, g)| g);
    let (p, q) = if is_list(f) {
        match f.args() {
            [p, q] => (p.clone(), q.clone()),
            _ => return Err(BAD),
        }
    } else {
        (Expr::from(1), f.clone())
    };
    let counts = counts(ev, &o, &windows)?;
    let r = Request {
        p,
        q,
        vars: [x, y],
        windows,
        normalize,
        starts,
        counts,
    };
    Ok((r, o))
}

/// giac's abscissas from `lo` by `2 (h/2)` while `<= hi`; `None` past the
/// cap.
fn axis(lo: f64, hi: f64, n: i64) -> Option<Vec<f64>> {
    #[allow(clippy::cast_precision_loss, reason = "below 1e9")]
    let h = (hi - lo) / n as f64;
    let mut xs = Vec::new();
    let mut x = lo;
    while x <= hi {
        if xs.len() == MAX_POINTS {
            return None;
        }
        xs.push(x);
        x += SCALING * (h / SCALING);
    }
    Some(xs)
}

/// `f` at `(x, y)` when a finite real, as a double.
fn value(
    ev: &mut Eval<'_>,
    f: &Expr,
    vars: &[Expr; 2],
    x: f64,
    y: f64,
) -> Result<Option<f64>, EvalError> {
    check_interrupt(ev)?;
    let g = f.substitute(&[(vars[0].clone(), at(x)), (vars[1].clone(), at(y))]);
    let mut v = ev.eval(&g)?;
    if !v.is_number() && v.is_numeric() {
        v = ev.eval(&Expr::call(Symbol::N, [v]))?;
    }
    Ok(finite_real(&v)
        .map(|b| b.mid().to_f64())
        .filter(|v| v.is_finite()))
}

/// `PlotField[…]`: the vectors of a slope field, then `plotode =`'s curves.
pub(in crate::native) fn plot_field(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, "plot: a plot inside a plot");
    }
    let (r, o) = match request(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let [wx, wy] = &r.windows;
    let (Some(xs), Some(ys)) = (
        axis(wx.lo, wx.hi, r.counts.0),
        axis(wy.lo, wy.hi, r.counts.1),
    ) else {
        return refuse(ev, e, TOO_MANY);
    };
    if xs.len().saturating_mul(ys.len()) > MAX_POINTS {
        return refuse(ev, e, TOO_MANY);
    }
    #[allow(clippy::cast_precision_loss, reason = "below 1e9")]
    let (hx, hy) = (
        (wx.hi - wx.lo) / r.counts.0 as f64,
        (wy.hi - wy.lo) / r.counts.1 as f64,
    );
    let shortest = (hx / SCALING).min(hy / SCALING);
    let (attr, legend) = (o.attr(0, COLOUR), o.legend(0));
    let mut items = Vec::new();
    for &x in &xs {
        for &y in &ys {
            let Some(p) = value(ev, &r.p, &r.vars, x, y)? else {
                continue;
            };
            let Some(q) = value(ev, &r.q, &r.vars, x, y)? else {
                continue;
            };
            let (e1, z1) = if r.normalize {
                let e1 = shortest / (p * p + q * q).sqrt();
                (e1, (x - p / 2.0 * e1, y - q / 2.0 * e1))
            } else {
                (shortest, (x, y))
            };
            let z2 = (z1.0 + e1 * p, z1.1 + e1 * q);
            let (Some(a), Some(b)) = (z(z1.0, z1.1), z(z2.0, z2.1)) else {
                // A zero vector under `normalize` (giac's NaN).
                continue;
            };
            items.push(item(Symbol::GRAPHIC_VECTOR, attr, legend, vec![a, b]));
        }
    }
    let mut budget = ode::STEP_BUDGET;
    for start in &r.starts {
        let ([x0, y0], true) = (start.args(), is_list(start)) else {
            return refuse(ev, e, BAD);
        };
        let ode = if r.p == Expr::from(1) {
            Ode {
                rhs: vec![r.q.clone()],
                vars: r.vars.to_vec(),
                t0: x0.clone(),
                y0: vec![y0.clone()],
            }
        } else {
            let t = Expr::from(Symbol::new("PlotOde$t"));
            Ode {
                rhs: vec![r.p.clone(), r.q.clone()],
                vars: vec![t, r.vars[0].clone(), r.vars[1].clone()],
                t0: x0.clone(),
                y0: vec![x0.clone(), y0.clone()],
            }
        };
        match curve_item(ev, e, &ode, wx, ode::step(wx, ODE_STEPS), &mut budget)? {
            Ok(c) => items.push(c),
            Err(why) => return refuse(ev, e, why),
        }
    }
    let x_view = o.gl_x.as_ref().unwrap_or(wx).given.clone();
    let y_view = o.gl_y.as_ref().unwrap_or(wy).given.clone();
    let view = o.view(x_view, y_view, &[]);
    Ok(Some(Expr::call(
        Symbol::GRAPHIC,
        [e.clone(), view, list(items)],
    )))
}
