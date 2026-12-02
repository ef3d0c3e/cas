//! Parametric and polar curves, Bézier curves and point lists (CAS-722,
//! CAS-DOC-63 §2): giac's `plotparam` (`paramplot`, `DrawParm`),
//! `plotpolar` (`polarplot`, `DrawPol`), `bezier` and `plotlist`
//! (`listplot`), as the function plots' inert `Graphic[command, view,
//! items]` ([`super`]), one `GraphicCurve[56, "", runs]`, samples `x + i*y`.
//!
//! Arguments: the curve, `[x(t), y(t)]` or one `z(t)`, then the variable
//! `t`, `t = a .. b` or `t, a, b` (default `t`, `-6 .. 6`), then `tstep =
//! h` (its magnitude), `nstep = n` (the later of the two wins), `y = c ..
//! d` or `gl_y = c .. d` and `gl_x = a .. b` (the view). Refused, the call
//! left with a warning: an empty or reversed range, `xstep` (giac ignores
//! it), a list of lists or of three (giac answers `[]`), a second parameter
//! (a surface), `nstep` not a positive integer, a step below the range
//! ends' ulp, more than 10000 steps.
//!
//! Uniform sampling is giac's (plot.cc:8986-8990), in `f64`: under `tstep =
//! h`, `n = int((b - a)/h + .5)`; under `nstep = n`, `h = (b - a)/n`; then
//! `n + 1` samples, `t` from `a` by `t += h`, accumulated (`tstep = 0.3`
//! over `0 .. 1`: `0, 0.3, 0.6, 0.9`). Without them, adaptive as the
//! function plots' (§2.2), the bend measured in the plane: `x` over the
//! view's width, `y` over its height.
//!
//! A sample of `[x(t), y(t)]` is kept when both are finite reals; one of
//! `z(t)` when `z` is a finite number, `x = Re z`, `y = Im z` (a real `z`
//! lies on the x axis; `t + i*sqrt(t)` at `-1` is `-2`, as giac's). A
//! dropped sample ends the run. Breaks: the function plots' enclosure rule
//! on each coordinate, `x(t)` and `y(t)`, or `Re z` and `Im z` (the
//! enclosure's part); the run breaks after a sample when either does. The
//! view: `gl_x` and `gl_y` as given, else each the 2nd to 98th percentile
//! of the samples' coordinate, widened by 5% each side (§2.4).
//!
//! `plotpolar(r, …)`: `z = r*exp(i*t)`, giac's form, built after the one
//! evaluation of the arguments. `bezier(P0, …, Pn [, plot] [, tstep |
//! nstep])`: at least 2 points, each a complex number or `[x, y]` of
//! reals; `z(t) = Σ C(n, k) (1 - t)^(n - k) t^k Pk` over `t = 0 .. 1`, by
//! default `tstep = 0.01` (giac's 101 samples, plot.cc:17251); drawn with or
//! without `plot` (giac answers a Bézier object without it). `plotlist`: a
//! list of `y` gives the points `k + i*y_k`, `k` from 0; a list or a
//! sequence of `[x, y]` the points `x + i*y`, in complex arithmetic as
//! giac's (`[1, i, 2]`: `i, 0, 2 + 2i`); one run. Empty, non-numeric, rows
//! not of length 2: refused.
//!
//! Safety (§5), as the function plots': the interrupt checked between
//! samples, a nested plot refused, at most 10000 steps and 40000 samples
//! per call.

#![allow(
    clippy::many_single_char_names,
    reason = "t, x, y, z, h mirror the notation of CAS-DOC-63 §2"
)]

use cas_num::ball::{Ball, ComplexBall, Float};

use super::{
    COLOUR, ENCLOSURES_PER_SAMPLE, ENCLOSURES_SPARE, LEVELS, MAX_ADAPTIVE, MAX_SAMPLES, MAX_STEPS,
    Native, Part, Point, START, Steps, TOO_MANY, Window, approximation, at, check_interrupt,
    double, equation, evaluate, finite_complex, is, is_list, list, nested, percentiles, range,
    real, refuse, sample, splits, variable, window,
};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::{Expr, View};
use crate::symbol::Symbol;

const BAD: &str = "plot: invalid argument";
const NESTED: &str = "plot: a plot inside a plot";
const SURFACE: &str = "plot: a parametric surface is not supported";

/// The curve of a parametric call.
enum Curve {
    /// `[x(t), y(t)]`.
    Pair(Expr, Expr),
    /// `z(t)`.
    Complex(Expr),
}

/// One sample: `t` and `(x, y)` when kept.
#[derive(Clone, Debug)]
struct Sample {
    t: f64,
    xy: Option<(Ball, Ball)>,
}

impl Sample {
    /// `(x, y)` as doubles, when finite.
    fn xy64(&self) -> Option<(f64, f64)> {
        let (x, y) = self.xy.as_ref()?;
        let (x, y) = (x.mid().to_f64(), y.mid().to_f64());
        (x.is_finite() && y.is_finite()).then_some((x, y))
    }
}

/// What a parametric call asks for besides its curve.
struct Options {
    var: Expr,
    range: Window,
    steps: Option<Steps>,
    gl_x: Option<Window>,
    gl_y: Option<Window>,
}

/// `lhs = rhs` as a step option, `None` when it is not one.
fn step(ev: &Eval<'_>, lhs: &Expr, rhs: &Expr) -> Option<Result<Steps, &'static str>> {
    if is(lhs, Symbol::T_STEP, "tstep") {
        let h = real(ev, rhs).map(f64::abs).filter(|h| *h > 0.0);
        Some(
            h.map(Steps::X)
                .ok_or("plot: tstep should be a nonzero real"),
        )
    } else if is(lhs, Symbol::N_STEP, "nstep") {
        let n = rhs.as_i64().filter(|n| *n >= 1);
        Some(
            n.map(Steps::N)
                .ok_or("plot: nstep should be a positive integer"),
        )
    } else {
        None
    }
}

/// The arguments after the curve, or the reason to refuse them.
fn options(ev: &Eval<'_>, rest: &[Expr]) -> Result<Options, &'static str> {
    let mut var: Option<Expr> = None;
    let mut win: Option<Window> = None;
    let mut steps = None;
    let (mut y, mut gl_x, mut gl_y) = (None, None, None);
    let mut i = 0;
    while i < rest.len() {
        let a = &rest[i];
        i += 1;
        if let Some((lhs, rhs)) = equation(a) {
            if let Some(s) = step(ev, lhs, rhs) {
                steps = Some(s?);
            } else if is(lhs, Symbol::X_STEP, "xstep") {
                return Err("plot: xstep is not an option of a parametric plot (tstep is)");
            } else if is(lhs, Symbol::GL_X, "gl_x") {
                gl_x = Some(window(ev, rhs).ok_or(BAD)?);
            } else if is(lhs, Symbol::GL_Y, "gl_y") {
                gl_y = Some(window(ev, rhs).ok_or(BAD)?);
            } else if variable(lhs) && range(rhs).is_some() {
                let w = window(ev, rhs).ok_or("plot: empty range")?;
                if var.is_none() {
                    var = Some(lhs.clone());
                    win = Some(w);
                } else if y.is_none() && lhs.as_symbol().is_some_and(|s| s.name() == "y") {
                    y = Some(w);
                } else {
                    return Err(SURFACE);
                }
            } else {
                return Err(BAD);
            }
        } else if is_list(a) {
            return Err(SURFACE);
        } else if variable(a) {
            if var.is_some() {
                return Err(SURFACE);
            }
            var = Some(a.clone());
            // `t, a, b`.
            if let [lo, hi, ..] = &rest[i..]
                && equation(lo).is_none()
                && equation(hi).is_none()
            {
                let r = Expr::call(Symbol::RANGE, [lo.clone(), hi.clone()]);
                win = Some(window(ev, &r).ok_or("plot: empty range")?);
                i += 2;
            }
        } else {
            return Err(BAD);
        }
    }
    Ok(Options {
        var: var.unwrap_or_else(|| Expr::from(Symbol::new("t"))),
        range: win.unwrap_or_else(|| Window {
            given: (Expr::from(-6), Expr::from(6)),
            lo: -6.0,
            hi: 6.0,
        }),
        steps,
        gl_x,
        gl_y: gl_y.or(y),
    })
}

/// giac's parametric samples of `t` (plot.cc:8986-8990), or the reason to
/// refuse them.
fn uniform(lo: f64, hi: f64, steps: Steps) -> Result<Vec<f64>, &'static str> {
    let n = match steps {
        Steps::X(h) => {
            let n = ((hi - lo) / h + 0.5).trunc();
            if !n.is_finite() || n < 1.0 {
                return Err("plot: unable to discretize, try a smaller tstep");
            }
            if n > 1e9 {
                return Err(TOO_MANY);
            }
            #[allow(clippy::cast_possible_truncation, reason = "an integer below 1e9")]
            let n = n as i64;
            n
        }
        Steps::N(n) => n,
    };
    if n > MAX_STEPS {
        return Err(TOO_MANY);
    }
    let h = match steps {
        Steps::X(h) => h,
        #[allow(clippy::cast_precision_loss, reason = "at most 10000")]
        Steps::N(_) => (hi - lo) / n as f64,
    };
    if lo + h <= lo || hi - h >= hi {
        // A step below the ends' ulp never moves `t` (as plot's, CAS-721).
        return Err("plot: the window is too narrow for the step");
    }
    let mut ts = Vec::with_capacity(usize::try_from(n).unwrap_or(0) + 1);
    let mut t = lo;
    for _ in 0..=n {
        ts.push(t);
        t += h;
    }
    Ok(ts)
}

/// The curve at `t`.
fn point(ev: &mut Eval<'_>, curve: &Curve, var: &Expr, t: f64) -> Result<Sample, EvalError> {
    let xy = match curve {
        Curve::Pair(x, y) => match sample(ev, x, var, t)? {
            Some(a) => sample(ev, y, var, t)?.map(|b| (a, b)),
            None => None,
        },
        Curve::Complex(z) => {
            finite_complex(&evaluate(ev, z, var, at(t))?).map(|z| (z.re().clone(), z.im().clone()))
        }
    };
    Ok(Sample { t, xy })
}

/// One coordinate of the samples (`x` when `first`) as the function plots'
/// points over `t`.
fn coordinate(samples: &[Sample], first: bool) -> Vec<Point> {
    samples
        .iter()
        .map(|s| Point {
            x: s.t,
            y: s.xy
                .as_ref()
                .map(|(x, y)| if first { x.clone() } else { y.clone() }),
        })
        .collect()
}

/// A side of the view: the given window, else the percentile rule (§2.4).
fn side(given: Option<&Window>, points: &[Point]) -> (f64, f64) {
    given.map_or_else(|| percentiles(points.iter()), |w| (w.lo, w.hi))
}

/// An adaptive curve (§2.2): 101 samples, then at most 6 levels of
/// bisection by the bend test in the plane, at most 2001 samples.
fn adaptive(ev: &mut Eval<'_>, curve: &Curve, o: &Options) -> Result<Vec<Sample>, EvalError> {
    let (lo, hi) = (o.range.lo, o.range.hi);
    let cap = MAX_ADAPTIVE;
    let mut pts = Vec::with_capacity(cap);
    for k in 0..START {
        #[allow(clippy::cast_precision_loss, reason = "k ≤ 100")]
        let t = if k == START - 1 {
            hi
        } else {
            lo + k as f64 * (hi - lo) / (START - 1) as f64
        };
        pts.push(point(ev, curve, &o.var, t)?);
    }
    let (xlo, xhi) = side(o.gl_x.as_ref(), &coordinate(&pts, true));
    let (ylo, yhi) = side(o.gl_y.as_ref(), &coordinate(&pts, false));
    let (width, height) = (xhi - xlo, yhi - ylo);
    let cos_bend = 10.0_f64.to_radians().cos();
    // Whether the interval after each sample is tested at this level.
    let mut active = vec![true; pts.len() - 1];
    for _ in 0..LEVELS {
        if pts.len() >= cap || !active.contains(&true) {
            break;
        }
        let mut next = Vec::with_capacity(cap);
        let mut next_active = Vec::with_capacity(cap);
        for (i, a) in pts.iter().enumerate() {
            next.push(a.clone());
            let Some(b) = pts.get(i + 1) else {
                break;
            };
            let m = a.t + (b.t - a.t) / 2.0;
            let room = pts.len() - (i + 1) + next.len() < cap;
            if !active[i] || !room || m <= a.t || m >= b.t || (a.xy.is_none() && b.xy.is_none()) {
                next_active.push(false);
                continue;
            }
            let mid = point(ev, curve, &o.var, m)?;
            let split = match (a.xy64(), mid.xy64(), b.xy64()) {
                _ if a.xy.is_some() != b.xy.is_some() || mid.xy.is_none() => true,
                (Some(pa), Some(pm), Some(pb)) => {
                    let u = ((pm.0 - pa.0) / width, (pm.1 - pa.1) / height);
                    let v = ((pb.0 - pm.0) / width, (pb.1 - pm.1) / height);
                    let cos = (u.0 * v.0 + u.1 * v.1) / (u.0.hypot(u.1) * v.0.hypot(v.1));
                    cos < cos_bend
                }
                _ => false,
            };
            if split {
                next.push(mid);
                next_active.extend([true, true]);
            } else {
                next_active.push(false);
            }
        }
        pts = next;
        active = next_active;
    }
    Ok(pts)
}

/// The given window's ends, else `v`'s as exact balls.
fn ends(given: Option<&Window>, v: (f64, f64)) -> (Expr, Expr) {
    given.map_or_else(|| (double(v.0), double(v.1)), |w| w.given.clone())
}

/// `Graphic[e, {gl_x = …, gl_y = …}, {GraphicCurve[56, "", runs]}]`.
fn graphic(e: &Expr, x: (Expr, Expr), y: (Expr, Expr), runs: Vec<Expr>) -> Expr {
    let side = |s: Symbol, (a, b): (Expr, Expr)| {
        Expr::call(
            Symbol::EQUATION,
            [Expr::from(s), Expr::call(Symbol::RANGE, [a, b])],
        )
    };
    let view = list(vec![side(Symbol::GL_X, x), side(Symbol::GL_Y, y)]);
    let curve = Expr::call(
        Symbol::GRAPHIC_CURVE,
        [Expr::from(COLOUR), Expr::string(""), list(runs)],
    );
    Expr::call(Symbol::GRAPHIC, [e.clone(), view, list(vec![curve])])
}

/// The graphic of `curve` under `o`.
fn draw(ev: &mut Eval<'_>, e: &Expr, curve: &Curve, o: &Options) -> Native {
    let samples = match o.steps {
        Some(steps) => {
            let ts = match uniform(o.range.lo, o.range.hi, steps) {
                Ok(ts) if ts.len() <= MAX_SAMPLES => ts,
                Ok(_) => return refuse(ev, e, TOO_MANY),
                Err(why) => return refuse(ev, e, why),
            };
            let mut samples = Vec::with_capacity(ts.len());
            for t in ts {
                samples.push(point(ev, curve, &o.var, t)?);
            }
            samples
        }
        None => adaptive(ev, curve, o)?,
    };
    let (xs, ys) = (coordinate(&samples, true), coordinate(&samples, false));
    let (xv, yv) = (side(o.gl_x.as_ref(), &xs), side(o.gl_y.as_ref(), &ys));
    let (fx, fy, px, py) = match curve {
        Curve::Pair(x, y) => (x, y, Part::Real, Part::Real),
        Curve::Complex(z) => (z, z, Part::Re, Part::Im),
    };
    // The enclosures: 4 per sample on average, and 64 more, per coordinate.
    let mut budget = ENCLOSURES_PER_SAMPLE * samples.len() + ENCLOSURES_SPARE;
    let sx = splits(ev, fx, &o.var, &xs, xv.1 - xv.0, &mut budget, px)?;
    let mut budget = ENCLOSURES_PER_SAMPLE * samples.len() + ENCLOSURES_SPARE;
    let sy = splits(ev, fy, &o.var, &ys, yv.1 - yv.0, &mut budget, py)?;
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (i, s) in samples.iter().enumerate() {
        let Some((x, y)) = &s.xy else {
            if !run.is_empty() {
                runs.push(list(std::mem::take(&mut run)));
            }
            continue;
        };
        run.push(Expr::from(ComplexBall::new(x.clone(), y.clone())));
        if sx[i] || sy[i] {
            runs.push(list(std::mem::take(&mut run)));
        }
    }
    if !run.is_empty() {
        runs.push(list(run));
    }
    let (x, y) = (ends(o.gl_x.as_ref(), xv), ends(o.gl_y.as_ref(), yv));
    Ok(Some(graphic(e, x, y, runs)))
}

/// `PlotParam[[x, y] or z, …]`: the curve of `x(t) + i*y(t)` or `z(t)`.
pub(in crate::native) fn plot_param(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let [f, rest @ ..] = e.args() else {
        return refuse(ev, e, BAD);
    };
    let curve = if is_list(f) {
        match f.args() {
            [x, y] if !is_list(x) && !is_list(y) => Curve::Pair(x.clone(), y.clone()),
            _ => return refuse(ev, e, "plot: a parametric curve is [x(t), y(t)] or z(t)"),
        }
    } else {
        Curve::Complex(f.clone())
    };
    match options(ev, rest) {
        Ok(o) => draw(ev, e, &curve, &o),
        Err(why) => refuse(ev, e, why),
    }
}

/// `PlotPolar[r, …]`: the curve of `r(t)*exp(i*t)`.
pub(in crate::native) fn plot_polar(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let [r, rest @ ..] = e.args() else {
        return refuse(ev, e, BAD);
    };
    if is_list(r) {
        return refuse(ev, e, BAD);
    }
    let o = match options(ev, rest) {
        Ok(o) => o,
        Err(why) => return refuse(ev, e, why),
    };
    let it = Expr::call(Symbol::TIMES, [Expr::from(Symbol::I), o.var.clone()]);
    let z = Expr::call(Symbol::TIMES, [r.clone(), Expr::call(Symbol::EXP, [it])]);
    draw(ev, e, &Curve::Complex(z), &o)
}

/// A number's parts as finite doubles: exact numbers and balls, other
/// numeric constants approximated.
fn complex(ev: &Eval<'_>, x: &Expr) -> Option<(f64, f64)> {
    let z = match x.view() {
        View::Symbol(_) | View::Apply { .. } if x.is_numeric() => {
            approximation(ev.context(), x, 53).ok()?
        }
        _ => x.clone(),
    };
    let z = finite_complex(&z)?;
    let (re, im) = (z.re().mid().to_f64(), z.im().mid().to_f64());
    (re.is_finite() && im.is_finite()).then_some((re, im))
}

/// A Bézier control point: a complex number, or `[x, y]` of reals as
/// `x + i*y`.
fn control(ev: &Eval<'_>, p: &Expr) -> Option<Expr> {
    if is_list(p) {
        let [x, y] = p.args() else {
            return None;
        };
        (real(ev, x).is_some() && real(ev, y).is_some()).then(|| {
            Expr::call(
                Symbol::PLUS,
                [
                    x.clone(),
                    Expr::call(Symbol::TIMES, [Expr::from(Symbol::I), y.clone()]),
                ],
            )
        })
    } else {
        complex(ev, p).map(|_| p.clone())
    }
}

/// `Bezier[P0, …, Pn, …]`: the Bézier curve of the points over `t = 0 .. 1`.
pub(in crate::native) fn bezier(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let mut points = Vec::new();
    let mut steps = None;
    for a in e.args() {
        // The bare word `plot` (giac draws then).
        if a.as_symbol() == Some(Symbol::PLOT) {
            continue;
        }
        if let Some((lhs, rhs)) = equation(a) {
            match step(ev, lhs, rhs) {
                Some(Ok(s)) => steps = Some(s),
                Some(Err(why)) => return refuse(ev, e, why),
                None => return refuse(ev, e, BAD),
            }
            continue;
        }
        match control(ev, a) {
            Some(p) => points.push(p),
            None => {
                return refuse(
                    ev,
                    e,
                    "bezier: a point is a complex number or [x, y] of reals",
                );
            }
        }
    }
    if points.len() < 2 {
        return refuse(ev, e, "bezier: at least 2 points");
    }
    let t = Expr::from(Symbol::new("t"));
    let one_minus_t = Expr::call(
        Symbol::PLUS,
        [
            Expr::from(1),
            Expr::call(Symbol::TIMES, [Expr::from(-1), t.clone()]),
        ],
    );
    let n = i64::try_from(points.len() - 1).unwrap_or(i64::MAX);
    // `C(n, k)` while it fits, else left to `Binomial`.
    let mut c: Option<i64> = Some(1);
    let mut terms = Vec::with_capacity(points.len());
    for (k, p) in (0..).zip(points) {
        let mut factors = vec![c.map_or_else(
            || Expr::call(Symbol::BINOMIAL, [Expr::from(n), Expr::from(k)]),
            Expr::from,
        )];
        // No `0^0` at the ends: a zero power is left out.
        if n > k {
            factors.push(Expr::call(
                Symbol::POWER,
                [one_minus_t.clone(), Expr::from(n - k)],
            ));
        }
        if k > 0 {
            factors.push(Expr::call(Symbol::POWER, [t.clone(), Expr::from(k)]));
        }
        factors.push(p);
        terms.push(Expr::call(Symbol::TIMES, factors));
        c = c.and_then(|c| c.checked_mul(n - k)).map(|c| c / (k + 1));
    }
    let o = Options {
        var: t,
        range: Window {
            given: (Expr::from(0), Expr::from(1)),
            lo: 0.0,
            hi: 1.0,
        },
        // giac's `tstep = 0.01` (plot.cc:17251).
        steps: Some(steps.unwrap_or(Steps::X(0.01))),
        gl_x: None,
        gl_y: None,
    };
    draw(ev, e, &Curve::Complex(Expr::call(Symbol::PLUS, terms)), &o)
}

/// A double as an exact ball (0 past the doubles).
fn exact(x: f64) -> Ball {
    Float::from_f64(x).map_or(Ball::ZERO, Ball::exact)
}

/// `PlotList[ys]`, `PlotList[{{x, y}, …}]`, `PlotList[{x, y}, …]`: the
/// points `k + i*y_k` or `x + i*y`, one run.
pub(in crate::native) fn plot_list(ev: &mut Eval<'_>, e: &Expr) -> Native {
    const ROWS: &str = "plotlist: a list of numbers or of [x, y] pairs";
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let rows: &[Expr] = match e.args() {
        [l] if is_list(l) => l.args(),
        args if args.len() >= 2 && args.iter().all(is_list) => args,
        _ => return refuse(ev, e, ROWS),
    };
    if rows.is_empty() {
        return refuse(ev, e, ROWS);
    }
    if rows.len() > MAX_SAMPLES {
        return refuse(ev, e, TOO_MANY);
    }
    let pairs = rows.iter().any(is_list);
    let mut points = Vec::with_capacity(rows.len());
    for (k, row) in rows.iter().enumerate() {
        check_interrupt(ev)?;
        let (x, y) = if pairs {
            let [x, y] = row.args() else {
                return refuse(ev, e, ROWS);
            };
            if !is_list(row) {
                return refuse(ev, e, ROWS);
            }
            (complex(ev, x), complex(ev, y))
        } else {
            #[allow(clippy::cast_precision_loss, reason = "at most 40000 rows")]
            let k = k as f64;
            (Some((k, 0.0)), complex(ev, row))
        };
        let (Some(x), Some(y)) = (x, y) else {
            return refuse(ev, e, ROWS);
        };
        // `x + i*y`, complex arithmetic.
        let p = (x.0 - y.1, x.1 + y.0);
        if !(p.0.is_finite() && p.1.is_finite()) {
            return refuse(ev, e, ROWS);
        }
        points.push(p);
    }
    let coordinate = |first: bool| -> Vec<Point> {
        points
            .iter()
            .map(|p| Point {
                x: 0.0,
                y: Some(exact(if first { p.0 } else { p.1 })),
            })
            .collect()
    };
    let (xv, yv) = (
        side(None, &coordinate(true)),
        side(None, &coordinate(false)),
    );
    let run = points
        .iter()
        .map(|p| Expr::from(ComplexBall::new(exact(p.0), exact(p.1))))
        .collect();
    Ok(Some(graphic(
        e,
        ends(None, xv),
        ends(None, yv),
        vec![list(run)],
    )))
}
