//! Curves of differential equations (CAS-726, CAS-DOC-63 §1, §5): giac's
//! `plotode` (`odeplot`, plot.cc:11618-11735), as the function plots'
//! inert `Graphic[command, view, items]` ([`super`]), integrated by
//! `NDSolve`'s compiled right side and Taylor integrator ([`ndsolve`]).
//!
//! Arguments: `plotode(f, [x, y], [x0, y0])`, `y′ = f(x, y)`, the curve
//! `x + i*y(x)`; `plotode([f, g], [t, x, y], [t0, x0, y0])`, `x′ = f` and
//! `y′ = g`, the curve `x(t) + i*y(t)` (giac draws it in 3D, class 5).
//! Then `x = a .. b` (`t = a .. b`, the variable of time; also first in
//! the list of variables, `[t = a .. b, x, y]`), default
//! `-5 .. 5` (giac integrates 500 steps unbounded, class 4), `tstep = h` or
//! `nstep = n` (`h = (b - a)/n`, the later wins), default `n = 100`, and
//! the function plots' display options; another argument or step word is
//! refused.
//!
//! Samples: `t0 + k*h` (`f64`, `k*h` not accumulated) forward while below
//! `b`, then `b`; backward likewise down to `a`; `t0` always one, also
//! outside `[a, b]` (the curve then spans `t0`, as giac's). At most 10000
//! samples per curve, else refused. Each segment integrates from the
//! previous sample's balls ([`taylor::integrate`] at 53 bits, 85 inside),
//! the samples rounded to 53 bits: balls that enclose the solution. The
//! segments of one call (both directions, all its curves) share
//! [`STEP_BUDGET`] Taylor steps (CAS-726: a solution oscillating ever
//! faster, `sin(cos(x))` along a growing `x`, took up to 4096 a segment,
//! about 32000 in all). A failed integration (a blow-up, too many steps,
//! the budget spent) ends the run there with a warning, the samples drawn
//! kept; a right side that does not compile, or `t0`, `y0` not numeric,
//! refuses the call (as `NDSolve`, CAS-650). The interrupt is checked
//! between samples.
//!
//! Item: one `GraphicCurve[attr, legend, {run}]`, `attr` 56 (giac's) or the
//! options' word. View: `gl_x` and `gl_y` the given ones, else the
//! samples' extent widened by 5% (±1 when degenerate).
//!
//! Departure (class 6): giac's curves repeat `i` and miss `e^x` for `y′ =
//! y` (p10.out:2-4, p2.out:7); ours follow the closed forms within the
//! balls.
//!
//! [`ndsolve`]: crate::native::ndsolve

use cas_num::ball::{Ball, ComplexBall, Float};

use super::lines::widen;
use super::options::{self, ends};
use super::{
    COLOUR, Native, Steps, TOO_MANY, Window, check_interrupt, equation, is_list, list, nested,
    range, refuse, variable, window,
};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::native::ndsolve::rhs::Node;
use crate::native::ndsolve::{real, taylor};
use crate::symbol::Symbol;
use crate::trace::Warning;

const BAD: &str = "plot: invalid argument";
/// The samples' precision, and the integration's working one above it.
const PREC: u64 = 53;
const GUARD: u64 = 32;
/// Samples per curve at most.
const MAX_SAMPLES: f64 = 10000.0;
/// The default count of steps.
const NSTEP: i64 = 100;

/// The Taylor steps of one call, shared by its curves and both directions
/// (§5, CAS-726): each segment's integration would otherwise take up to
/// `MAX_STEPS` of its own.
pub(super) const STEP_BUDGET: usize = 512;

/// An initial value problem: `vars[0]` the time, the others unknowns with
/// right sides `rhs` and starts `y0`. One unknown draws `t + i*y`, two `x +
/// i*y`.
pub(super) struct Ode {
    pub(super) rhs: Vec<Expr>,
    pub(super) vars: Vec<Expr>,
    pub(super) t0: Expr,
    pub(super) y0: Vec<Expr>,
}

/// The default window `-5 .. 5`.
pub(super) fn default_window() -> Window {
    Window {
        given: (Expr::from(-5), Expr::from(5)),
        lo: -5.0,
        hi: 5.0,
    }
}

/// What a call asks for: the problem, its time window, the step.
fn request(ev: &Eval<'_>, e: &Expr) -> Result<(Ode, Window, f64, options::Options), &'static str> {
    let (args, o) = options::read(ev, e.args())?;
    for word in [
        Symbol::X_STEP,
        Symbol::Y_STEP,
        Symbol::Z_STEP,
        Symbol::U_STEP,
        Symbol::V_STEP,
    ] {
        if o.given(word).next().is_some() {
            return Err(BAD);
        }
    }
    let [f, vars, init, rest @ ..] = args.as_slice() else {
        return Err(BAD);
    };
    if !is_list(vars) || !is_list(init) || !matches!(vars.args().len(), 2 | 3) {
        return Err(BAD);
    }
    if vars.args().len() != init.args().len() {
        return Err(BAD);
    }
    let mut w = default_window();
    let mut vs = vars.args().to_vec();
    // The time `t = a .. b` in the list, giac's form too (plot.cc:11643).
    if let Some((lhs, r)) = equation(&vs[0])
        && range(r).is_some()
    {
        w = window(ev, r).ok_or("plot: empty range")?;
        vs[0] = lhs.clone();
    }
    if !vs.iter().all(variable) || (1..vs.len()).any(|k| vs[..k].contains(&vs[k])) {
        return Err(BAD);
    }
    let rhs = match (vs.len(), is_list(f)) {
        (2, false) => vec![f.clone()],
        (3, true) if f.args().len() == 2 => f.args().to_vec(),
        _ => return Err(BAD),
    };
    for r in rest {
        match equation(r) {
            Some((lhs, rhs)) if *lhs == vs[0] && range(rhs).is_some() => {
                w = window(ev, rhs).ok_or("plot: empty range")?;
            }
            _ => return Err(BAD),
        }
    }
    let h = match o.steps(ev, Symbol::T_STEP, "plot: tstep should be a nonzero number")? {
        Some(Steps::X(h)) => h,
        Some(Steps::N(n)) => step(&w, n),
        None => step(&w, NSTEP),
    };
    let ode = Ode {
        rhs,
        vars: vs,
        t0: init.args()[0].clone(),
        y0: init.args()[1..].to_vec(),
    };
    Ok((ode, w, h, o))
}

/// `(b - a)/n`.
pub(super) fn step(w: &Window, n: i64) -> f64 {
    #[allow(clippy::cast_precision_loss, reason = "a step count")]
    let n = n as f64;
    (w.hi - w.lo) / n
}

/// `PlotOde[…]`: the curve of an initial value problem.
pub(in crate::native) fn plot_ode(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, "plot: a plot inside a plot");
    }
    let (ode, w, h, o) = match request(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let mut budget = STEP_BUDGET;
    let samples = match run(ev, e, &ode, &w, h, &mut budget)? {
        Ok(s) => s,
        Err(why) => return refuse(ev, e, why),
    };
    let extent = |part: fn(&ComplexBall) -> &Ball| {
        let vs = samples.iter().map(|z| part(z).mid().to_f64());
        let (lo, hi) = vs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
        if lo.is_finite() && hi.is_finite() {
            widen(lo, hi)
        } else {
            (-1.0, 1.0)
        }
    };
    let x = ends(o.gl_x.as_ref(), extent(ComplexBall::re));
    let y = ends(o.gl_y.as_ref(), extent(ComplexBall::im));
    let run = list(samples.into_iter().map(Expr::from).collect());
    let item = Expr::call(
        Symbol::GRAPHIC_CURVE,
        [
            Expr::from(o.curve(0)),
            Expr::string(o.legend(0)),
            list(vec![run]),
        ],
    );
    let view = o.view(x, y, &[]);
    Ok(Some(Expr::call(
        Symbol::GRAPHIC,
        [e.clone(), view, list(vec![item])],
    )))
}

/// The curve item of `ode` over `w` by `h` as plotfield's `plotode =`
/// draws it: `GraphicCurve[56, "", {run}]`, its steps taken from `budget`.
pub(super) fn curve_item(
    ev: &mut Eval<'_>,
    e: &Expr,
    ode: &Ode,
    w: &Window,
    h: f64,
    budget: &mut usize,
) -> Result<Result<Expr, &'static str>, EvalError> {
    Ok(run(ev, e, ode, w, h, budget)?.map(|samples| {
        let run = list(samples.into_iter().map(Expr::from).collect());
        Expr::call(
            Symbol::GRAPHIC_CURVE,
            [Expr::from(COLOUR), Expr::string(""), list(vec![run])],
        )
    }))
}

/// The samples of `ode` over `w` by `h`, in order of time, or the reason to
/// refuse the call; a failed integration (or `budget` spent) warns on `e`
/// and ends the run.
fn run(
    ev: &mut Eval<'_>,
    e: &Expr,
    ode: &Ode,
    w: &Window,
    h: f64,
    budget: &mut usize,
) -> Result<Result<Vec<ComplexBall>, &'static str>, EvalError> {
    let q = PREC + GUARD;
    let (Some(t0), Some(y0)) = (
        real(ev, &ode.t0, q),
        ode.y0
            .iter()
            .map(|y| real(ev, y, q))
            .collect::<Option<Vec<_>>>(),
    ) else {
        return Ok(Err("plotode: the initial condition should be real numbers"));
    };
    let Some(f) = ode
        .rhs
        .iter()
        .map(|fi| Node::compile(ev.context(), fi, &ode.vars, q))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(Err(
            "plotode: the right side should be a real function of the variables",
        ));
    };
    let start = t0.mid().to_f64();
    if !start.is_finite() || !h.is_finite() || h <= 0.0 {
        return Ok(Err(BAD));
    }
    let (a, b) = (w.lo, w.hi);
    let ahead = if b > start {
        ((b - start) / h).ceil()
    } else {
        0.0
    };
    let behind = if a < start {
        ((start - a) / h).ceil()
    } else {
        0.0
    };
    let total = ahead + behind;
    if total.is_nan() || total >= MAX_SAMPLES {
        return Ok(Err(TOO_MANY));
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "below 10000"
    )]
    let (ahead, behind) = (ahead as u32, behind as u32);
    let times = |sign: f64, n: u32, end: f64| -> Vec<f64> {
        let mut ts: Vec<f64> = (1..=n)
            .map(|k| start + sign * f64::from(k) * h)
            .take_while(|t| sign * (end - t) > 0.0)
            .collect();
        ts.push(end);
        ts
    };
    let mut samples = Vec::new();
    let mut failed = false;
    if behind > 0 {
        let (mut back, ok) = walk(ev, &f, &t0, &y0, &times(-1.0, behind, a), budget)?;
        failed |= !ok;
        back.reverse();
        samples.extend(back);
    }
    samples.push(sample(&t0, &y0));
    if ahead > 0 {
        let (forth, ok) = walk(ev, &f, &t0, &y0, &times(1.0, ahead, b), budget)?;
        failed |= !ok;
        samples.extend(forth);
    }
    if failed {
        ev.warn(Warning::Native {
            message: "plotode: the integration failed: a solution that blows up, or too many steps; the curve ends there".into(),
            expr: e.clone(),
        });
    }
    Ok(Ok(samples))
}

/// The sample at time `t` of the values `y`: `t + i*y` or `x + i*y`.
fn sample(t: &Ball, y: &[Ball]) -> ComplexBall {
    let kept = |b: &Ball| b.round_to_accuracy(PREC);
    match y {
        [y] => ComplexBall::new(kept(t), kept(y)),
        [x, y, ..] => ComplexBall::new(kept(x), kept(y)),
        [] => ComplexBall::new(kept(t), Ball::ZERO),
    }
}

/// The samples at `ts`, each segment integrated from the previous one's
/// balls, the steps taken from `budget`, and whether every segment
/// succeeded.
fn walk(
    ev: &Eval<'_>,
    f: &[Node],
    t0: &Ball,
    y0: &[Ball],
    ts: &[f64],
    budget: &mut usize,
) -> Result<(Vec<ComplexBall>, bool), EvalError> {
    let (mut t, mut y) = (t0.clone(), y0.to_vec());
    let mut out = Vec::with_capacity(ts.len());
    for &s in ts {
        check_interrupt(ev)?;
        let Some(t1) = Float::from_f64(s).map(Ball::exact) else {
            return Ok((out, false));
        };
        match taylor::integrate_within(f, &t, &y, &t1, PREC, budget) {
            Some((y1, _)) if y1.iter().all(Ball::is_finite) => {
                out.push(sample(&t1, &y1));
                (t, y) = (t1, y1);
            }
            _ => return Ok((out, false)),
        }
    }
    Ok((out, true))
}
