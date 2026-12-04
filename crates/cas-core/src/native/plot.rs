//! Function plots (CAS-721, CAS-DOC-63 §1, §2, §5): giac's `plotfunc`
//! (`funcplot`, `DrawFunc`, `Graph`), `plot` and `DrawInv`, as the inert
//! `Graphic[command, view, items]`. Statistics plots (CAS-734) are
//! `plot/stats.rs`: `histogram`, `bar_plot`, `pie`; and (CAS-735)
//! `plot/series.rs`: `boxwhisker`, `scatterplot`, `polygonplot`,
//! `polygonscatterplot`, `batons`, `plotcdf`; and (CAS-736)
//! `plot/fits.rs`: the six giac regression plots. Surfaces (CAS-737) are
//! `plot/surface.rs`: `plot3d` and `plotfunc` of two variables; and
//! (CAS-738) `plotparam`'s; space curves `plot/param.rs` (`plotparam`,
//! plot3d's one-parameter list), `frame_3d` and the 3D unit vectors
//! `plot/lines.rs`. `frame_3d`, `Ox_3d_unit_vector`, `Oy_3d_unit_vector`
//! and `Oz_3d_unit_vector` are in `HEADS` (the nesting check).
//!
//! The object: `command` is the call with its arguments evaluated once,
//! options as given, no defaults written; `view` is `{gl_x = a .. b, gl_y =
//! c .. d}`, the resolved window; `items` holds one `GraphicCurve[attr,
//! legend, runs]` per function, giac's attribute word `56 + k` for the
//! `k`-th function of a list (56, 57, 58, … as giac answers past two
//! curves), legend `""`. A run is a list of samples `x + i*y` (`DrawInv`:
//! `y + i*x`), machine balls (`ComplexBall`, a real `Ball` when `y` is
//! exactly 0); a break is the end of a run. [`graphic`] reads one.
//!
//! Arguments (giac's forms, probed): `f` or a list of `f`, then the
//! variable `x`, `x = a .. b` or `x, a, b` (default `x`, `-5 .. 5`), then
//! `xstep = h` (its magnitude, as giac), `nstep = n` (the later of the two
//! wins, as giac), `y = c .. d` or `gl_y = c .. d` (the view's height) and
//! `gl_x = a .. b`, and giac's display and view options ([`options`],
//! CAS-723): curve `k` takes giac's attribute word plus `k`. Refused, the
//! call left with a warning: an empty range (giac answers `[]`), `xstep =
//! 0`, `nstep` not a positive integer (giac ignores a non-integer one), a
//! step below the window ends' ulp (giac never ends), any other argument.
//! `DrawInv(f, x = a .. b)` samples the range, where giac answers `[]`.
//!
//! Uniform sampling, under `xstep` or `nstep`, is giac's in `f64` (C0085):
//! `nstep = int((xmax - xmin)/xstep + .5)` (plot.cc:2359), `step = (xmax -
//! xmin)/nstep` (:1514), `x` from `xmin` by `x += step`, accumulated, while
//! `x < xmax + step/2` (:1654). Each `x` is the exact double as a radius-0
//! ball, substituted for the variable in `f` and evaluated under the
//! caller's `Eval`.
//!
//! Adaptive sampling, without them: 101 points `xmin + k(xmax - xmin)/100`,
//! then at most 6 levels left to right: an interval is bisected when the
//! bend at its midpoint passes 10 degrees, the angle between the two
//! half-chords in window-normalised coordinates (x over the range, y over
//! the view of the 101 points), or when one end is real and the other not.
//! Maple splits on the same angle test at most 6 times (R2.6-007); SymPy's
//! random split points are rejected, as the samples must be deterministic.
//! At most `min(2001, 40000/curves)` points per curve; a level stops at the
//! interval that reaches it.
//!
//! Breaks: a sample that is not a finite real (±infinity, `ComplexInfinity`,
//! `Indeterminate`, undefined, non-real) is dropped and ends the run
//! (giac's rule, plot.cc:1670-1678); an overflow (`exp(800)`) is a finite
//! ball, kept. Then each interval between two kept neighbours gets an
//! enclosure of `f` (interval arithmetic: Moore; Tupper 2001): the hull of
//! `f` at its two ends and of `f` over the ball holding it shrunk by 2^-24
//! of its width at each end, rounded outward, so the ball never reaches an
//! end. An end's value farther from that ball's enclosure than 1/64 of the
//! view's height and than the enclosure's width is a jump at the end (`sign`
//! at 0); one equal to the one-sided limit is none (`floor` at -2), and a
//! domain's edge at a sample (`sqrt`, `log` at 0) lies outside the ball.
//! Real, finite and no wider than the view's height, no break; otherwise
//! the interval is bisected depth first, at most 8 levels, or 24 while the
//! followed enclosure is a wide real ball, and 72 evaluations per interval:
//! each level evaluates `f` at the midpoint, encloses both halves and
//! follows the worse, a bad one (unbounded, a jump, non-real or
//! `Indeterminate`, as across a pole of `tan`) before a real one wider than
//! 1/64 of the height (the wider first); a level whose halves are narrow or
//! unknown gives no break, as does running out of evaluations before the
//! last level. At the last level the followed sub-interval breaks the run
//! when bad, or when wider than 1/64 of the height and more than 3/4 of its
//! parent's width (it did not shrink: a jump; a steep continuous stretch
//! shrinks, `exp`, `x^9`). The jump rule, ours: `Floor`, `Ceiling`, `Round`,
//! `Sign`, `IntegerPart`, `FractionalPart` and `HeavisideTheta` stay
//! unevaluated on a ball straddling a jump, so an enclosure holding one of
//! them applied to a ball counts as a jump (bad, followed as above); a jump
//! smaller than the view (`floor`, `sign`) breaks so, where giac's
//! `4|dy| > ymax - ymin` test does not. Another enclosure that is not a
//! number, or a complex ball whose imaginary part holds 0, is no
//! information: no break. At most 4 evaluations per sample on average and 64
//! more per curve; past it, the remaining intervals take the point rule
//! only.
//!
//! The view: `gl_x` the range (`DrawInv`: the samples' real parts), `gl_y`
//! the given `y` or `gl_y` range, else the bulk of the finite samples, each
//! weighted by its share of the range (adaptive samples crowded at a pole
//! do not outvote the rest): `m`, `M` the weighted 10th and 90th
//! percentiles, `d = M - m`, `max(min, m - d/2) .. min(max, M + d/2)`,
//! widened by 5% each side (a degenerate one ±1; CAS-755, was the 2nd to
//! 98th percentile).
//!
//! Safety and caps (§5): the interrupt is checked between samples and
//! between enclosures, and its error returned, never a partial graphic. A
//! function holding a `Graphic` (an evaluated inner plot) or a plot head at
//! depth 2 or more ([`holds_nested`]) is refused. At most 10000 steps per
//! curve and 40000 samples per call: more is refused with "plot: too many
//! samples (at most 10000 steps)". A sample that comes back a numeric
//! expression other than a number (a constant `f`, `pi`) is evaluated once
//! more under `N`.

#![allow(
    clippy::many_single_char_names,
    reason = "x, y, f, a, b, h mirror the notation of CAS-DOC-63 §2"
)]

use std::sync::atomic::Ordering;

use cas_num::Integer;
use cas_num::ball::{Ball, ComplexBall, Float, Mag, Round};

use super::statistics::random_variables::{equation, range};
use super::{approximation, holds_nested};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::{Expr, View};
use crate::symbol::Symbol;
use crate::trace::Warning;

mod area;
pub(crate) mod colour;
mod contour;
mod density;
mod field;
mod fits;
mod imf;
mod implicit;
mod lines;
mod ode;
pub(crate) mod options;
mod param;
mod proba;
mod series;
mod stats;
mod surface;
#[cfg(test)]
mod tests;
mod wav;

pub(super) use area::plot_area;
pub(super) use colour::{colormap, hsv, hsv2rgb, rgb, rgb2hsv, rgb2xyz, xyz2rgb};
pub(super) use contour::plot_contour;
pub(super) use density::plot_density;
pub(super) use field::plot_field;
pub(super) use fits::{
    exponential_regression_plot, linear_regression_plot, logarithmic_regression_plot,
    logistic_regression_plot, polynomial_regression_plot, power_regression_plot,
};
pub(super) use imf::imf_plot;
pub(super) use implicit::{plot_implicit, plot_inequation};
pub(super) use lines::{
    axis, dot_paper, frame_2d, frame_3d, grid_paper, legend, line, line_horz, line_paper,
    line_vert, ox_2d_unit_vector, ox_3d_unit_vector, oy_2d_unit_vector, oy_3d_unit_vector,
    oz_3d_unit_vector, plot_seq, triangle_paper,
};
pub(super) use ode::plot_ode;
pub(super) use param::{bezier, plot_list, plot_param, plot_polar};
pub(super) use proba::plot_proba;
pub(super) use series::{
    batons, box_whisker, plot_cdf, polygon_plot, polygon_scatter_plot, scatter_plot,
};
pub(super) use stats::{bar_plot, histogram, pie};
pub(super) use surface::plot3d;
pub(super) use wav::{plot_spectrum, plot_wav};

type Native = Result<Option<Expr>, EvalError>;

/// The refusal past the caps (CAS-DOC-63 §5).
const TOO_MANY: &str = "plot: too many samples (at most 10000 steps)";
/// Steps per curve under `xstep` or `nstep`.
const MAX_STEPS: i64 = 10000;
/// Samples per call.
const MAX_SAMPLES: usize = 40000;
/// Points per adaptive curve.
const MAX_ADAPTIVE: usize = 2001;
/// Start points of an adaptive curve.
const START: usize = 101;
/// Refinement levels of an adaptive curve.
const LEVELS: usize = 6;
/// Bisection levels and enclosures of one interval; a wide real enclosure
/// is followed down to `WIDE_LEVELS` (a point and 2 enclosures a level).
const ENCLOSURE_LEVELS: u32 = 8;
const WIDE_LEVELS: u32 = 24;
const ENCLOSURES: usize = 72; // was 48 (2 a level, before the midpoint values)
/// An interval's enclosure is over it shrunk by this fraction of its
/// width at each end (above `Mag`'s 30-bit rounding of the radius).
pub(super) const SHRINK: f64 = 1.0 / 16_777_216.0;
/// Enclosures per sample, on average over a call.
const ENCLOSURES_PER_SAMPLE: usize = 4;
/// Enclosures per curve on top of those.
const ENCLOSURES_SPARE: usize = 64;
/// The most bits of a sample's `N` (Ziv's loop; `number_bits`, up to 1448,
/// before): a sample is a 53-bit ball, and `Exp[x + Cos[-1]]` at `|x|` near
/// `2^1000` ran the loop to the cap on every sample, 66 s a fuzz call (CAS-743).
const SAMPLE_BITS: u64 = 256;
/// giac's default colour word.
const COLOUR: i64 = 56;
/// The heads that stay unevaluated on a ball straddling a jump.
const JUMPS: [Symbol; 7] = [
    Symbol::FLOOR,
    Symbol::CEILING,
    Symbol::ROUND,
    Symbol::SIGN,
    Symbol::INTEGER_PART,
    Symbol::FRACTIONAL_PART,
    Symbol::HEAVISIDE_THETA,
];

/// A well-formed graphic's parts, borrowed ([`crate::graphic`] decodes them).
#[derive(Clone, Copy, Debug)]
pub(crate) struct GraphicRef<'a> {
    /// The kept command.
    pub(crate) command: &'a Expr,
    /// The view's option equations.
    pub(crate) view: &'a [Expr],
    /// The primitives.
    pub(crate) items: &'a [Expr],
}

/// `Graphic[command, view, items]` when well formed: `view` and `items`
/// lists.
pub(crate) fn graphic(e: &Expr) -> Option<GraphicRef<'_>> {
    if e.head().and_then(Expr::as_symbol) != Some(Symbol::GRAPHIC) {
        return None;
    }
    let [command, view, items] = e.args() else {
        return None;
    };
    if !is_list(view) || !is_list(items) {
        return None;
    }
    Some(GraphicRef {
        command,
        view: view.args(),
        items: items.args(),
    })
}

fn is_list(e: &Expr) -> bool {
    e.head().and_then(Expr::as_symbol) == Some(Symbol::LIST)
}

fn list(items: Vec<Expr>) -> Expr {
    Expr::call(Symbol::LIST, items)
}

/// The call stays, with `why` as a warning.
fn refuse(ev: &mut Eval<'_>, e: &Expr, why: &'static str) -> Native {
    ev.warn(Warning::Native {
        message: why.into(),
        expr: e.clone(),
    });
    Ok(None)
}

/// Whether `e` is the symbol `s` or a symbol named `name` (C0008).
fn is(e: &Expr, s: Symbol, name: &str) -> bool {
    e.as_symbol().is_some_and(|t| t == s || t.name() == name)
}

/// The interrupt error once the session is interrupted.
fn check_interrupt(ev: &Eval<'_>) -> Result<(), EvalError> {
    if ev.context().interrupt_flag().load(Ordering::Relaxed) {
        Err(EvalError::Interrupted)
    } else {
        Ok(())
    }
}

/// `x` as a finite double: exact numbers rounded to nearest, balls by their
/// midpoint, other numeric constants approximated (not a plot argument:
/// nested plots are refused first).
fn real(ev: &Eval<'_>, x: &Expr) -> Option<f64> {
    let f = match x.view() {
        View::Int(_) | View::Integer(_) | View::Rational(_) => {
            Float::from_rational(&x.to_rational()?, 53, Round::Nearest)
                .0
                .to_f64()
        }
        View::Ball(b) if b.is_finite() => b.mid().to_f64(),
        View::Symbol(_) | View::Apply { .. } if x.is_numeric() => {
            match approximation(ev.context(), x, 53).ok()?.view() {
                View::Ball(b) if b.is_finite() => b.mid().to_f64(),
                _ => return None,
            }
        }
        _ => return None,
    };
    f.is_finite().then_some(f)
}

/// The step option, the later one winning.
#[derive(Clone, Copy, Debug)]
enum Steps {
    X(f64),
    N(i64),
}

/// A range: its ends as given and as doubles.
#[derive(Clone, Debug)]
struct Window {
    given: (Expr, Expr),
    lo: f64,
    hi: f64,
}

/// What a plot call asks for.
#[derive(Debug)]
struct Request {
    functions: Vec<Expr>,
    var: Expr,
    range: Window,
    steps: Option<Steps>,
    /// `y = c .. d` or `gl_y = c .. d`.
    gl_y: Option<Window>,
    gl_x: Option<Window>,
}

impl Request {
    /// The given window of the values (`DrawInv`'s are horizontal) and of
    /// the other axis.
    fn windows(&self, inverse: bool) -> (Option<&Window>, Option<&Window>) {
        if inverse {
            (self.gl_x.as_ref(), self.gl_y.as_ref())
        } else {
            (self.gl_y.as_ref(), self.gl_x.as_ref())
        }
    }
}

/// `a .. b` as a window with `a < b`.
fn window(ev: &Eval<'_>, r: &Expr) -> Option<Window> {
    let (a, b) = range(r)?;
    let (lo, hi) = (real(ev, a)?, real(ev, b)?);
    (lo < hi).then(|| Window {
        given: (a.clone(), b.clone()),
        lo,
        hi,
    })
}

/// The arguments of `e` and its options, or the reason to refuse them.
fn request(ev: &Eval<'_>, e: &Expr) -> Result<(Request, options::Options), &'static str> {
    const BAD: &str = "plot: invalid argument";
    let (args, o) = options::read(ev, e.args())?;
    let [f, rest @ ..] = args.as_slice() else {
        return Err(BAD);
    };
    let functions = if is_list(f) {
        f.args().to_vec()
    } else {
        vec![f.clone()]
    };
    if functions.is_empty() {
        return Err(BAD);
    }
    let mut var: Option<Expr> = None;
    let mut win: Option<Window> = None;
    let steps = o.steps(ev, Symbol::X_STEP, "plot: xstep should be a nonzero real")?;
    let mut y = None;
    let mut i = 0;
    while i < rest.len() {
        let a = &rest[i];
        i += 1;
        if let Some((lhs, rhs)) = equation(a) {
            if variable(lhs) && range(rhs).is_some() {
                let w = window(ev, rhs).ok_or("plot: empty range")?;
                if var.is_none() {
                    var = Some(lhs.clone());
                    win = Some(w);
                } else if y.is_none() {
                    y = Some(w);
                } else {
                    return Err(BAD);
                }
            } else {
                return Err(BAD);
            }
        } else if var.is_none() && variable(a) {
            var = Some(a.clone());
            // `x, a, b`.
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
    let range = match win {
        Some(w) => w,
        None => Window {
            given: (Expr::from(-5), Expr::from(5)),
            lo: -5.0,
            hi: 5.0,
        },
    };
    let r = Request {
        functions,
        var: var.unwrap_or_else(|| Expr::from(Symbol::new("x"))),
        range,
        steps,
        gl_y: o.gl_y.clone().or(y),
        gl_x: o.gl_x.clone(),
    };
    Ok((r, o))
}

/// A symbol a user may plot over.
fn variable(e: &Expr) -> bool {
    e.as_symbol().is_some_and(|s| !s.is_builtin())
}

/// `Plot[…]` and `PlotFunc[…]`: the curve of each `f`, samples `x + i*f(x)`.
/// `f` then a list of two variables or ranges is a surface ([`surface`]).
pub(super) fn plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if surface::wanted(e) {
        return surface::plotfunc(ev, e);
    }
    draw(ev, e, false)
}

/// `DrawInv[f, …]`: the curve of `f(x) + i*x`, the inverse's graph.
pub(super) fn draw_inv(ev: &mut Eval<'_>, e: &Expr) -> Native {
    draw(ev, e, true)
}

/// The plot heads: the natives that draw a `Graphic`.
const HEADS: [Symbol; 46] = [
    Symbol::PLOT,
    Symbol::PLOT_FUNC,
    Symbol::DRAW_INV,
    Symbol::PLOT_PARAM,
    Symbol::PLOT_POLAR,
    Symbol::PLOT_LIST,
    Symbol::BEZIER,
    Symbol::PLOT_SEQ,
    Symbol::LINE,
    Symbol::LINE_HORZ,
    Symbol::LINE_VERT,
    Symbol::DOT_PAPER,
    Symbol::GRID_PAPER,
    Symbol::LINE_PAPER,
    Symbol::TRIANGLE_PAPER,
    Symbol::PLOT_WAV,
    Symbol::PLOT_SPECTRUM,
    Symbol::PLOT_IMPLICIT,
    Symbol::PLOT_INEQUATION,
    Symbol::IMF_PLOT,
    Symbol::PLOT_AREA,
    Symbol::PLOT_CONTOUR,
    Symbol::PLOT_DENSITY,
    Symbol::PLOT_FIELD,
    Symbol::PLOT_ODE,
    Symbol::PLOT_PROBA,
    Symbol::HISTOGRAM,
    Symbol::BAR_PLOT,
    Symbol::PIE,
    Symbol::BOX_WHISKER,
    Symbol::SCATTER_PLOT,
    Symbol::POLYGON_PLOT,
    Symbol::POLYGON_SCATTER_PLOT,
    Symbol::BATONS,
    Symbol::PLOT_CDF,
    Symbol::LINEAR_REGRESSION_PLOT,
    Symbol::EXPONENTIAL_REGRESSION_PLOT,
    Symbol::LOGARITHMIC_REGRESSION_PLOT,
    Symbol::POWER_REGRESSION_PLOT,
    Symbol::POLYNOMIAL_REGRESSION_PLOT,
    Symbol::LOGISTIC_REGRESSION_PLOT,
    Symbol::PLOT3D,
    Symbol::FRAME_3D,
    Symbol::OX_3D_UNIT_VECTOR,
    Symbol::OY_3D_UNIT_VECTOR,
    Symbol::OZ_3D_UNIT_VECTOR,
];

/// Whether `e` holds an evaluated graphic or a plot head nested in itself.
fn nested(e: &Expr) -> bool {
    e.contains(&Expr::from(Symbol::GRAPHIC)) || HEADS.into_iter().any(|h| holds_nested(e, h))
}

/// Whether `e` holds a graphic or a plot head: `Trace::verify` leaves
/// such a step unchecked, a plot being of its arguments' form (CAS-732).
pub(crate) fn holds_plot(e: &Expr) -> bool {
    [Symbol::GRAPHIC]
        .iter()
        .chain(&HEADS)
        .any(|&h| e.contains(&Expr::from(h)))
}

fn draw(ev: &mut Eval<'_>, e: &Expr, inverse: bool) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, "plot: a plot inside a plot");
    }
    let (r, o) = match request(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let curves = r.functions.len();
    let mut points: Vec<Vec<Point>> = Vec::with_capacity(curves);
    if let Some(steps) = r.steps {
        let xs = match uniform(r.range.lo, r.range.hi, steps) {
            Ok(xs) if xs.len().saturating_mul(curves) <= MAX_SAMPLES => xs,
            Ok(_) => return refuse(ev, e, TOO_MANY),
            Err(why) => return refuse(ev, e, why),
        };
        for f in &r.functions {
            let mut curve = Vec::with_capacity(xs.len());
            for &x in &xs {
                curve.push(Point {
                    x,
                    y: sample(ev, f, &r.var, x)?,
                });
            }
            points.push(curve);
        }
    } else {
        let cap = MAX_ADAPTIVE.min(MAX_SAMPLES / curves);
        if cap < START {
            return refuse(ev, e, TOO_MANY);
        }
        for f in &r.functions {
            points.push(adaptive(ev, f, &r, inverse, cap)?);
        }
    }
    let (values, other) = r.windows(inverse);
    let height = match values {
        Some(w) => (w.lo, w.hi),
        None if r.steps.is_some() => percentiles(points.iter().flatten().map(|p| (p, 1.0))),
        None => percentiles(points.iter().flat_map(|c| shares(c))),
    };
    let mut items = Vec::with_capacity(curves);
    for (k, (f, curve)) in r.functions.iter().zip(&points).enumerate() {
        let runs = curve_runs(ev, f, &r.var, curve, height.1 - height.0, inverse)?;
        items.push(Expr::call(
            Symbol::GRAPHIC_CURVE,
            [
                Expr::from(o.curve(k)),
                Expr::string(o.legend(k)),
                list(runs),
            ],
        ));
    }
    let values = values.map_or_else(|| (double(height.0), double(height.1)), |w| w.given.clone());
    let other = other.unwrap_or(&r.range).given.clone();
    let (x_view, y_view) = if inverse {
        (values, other)
    } else {
        (other, values)
    };
    let view = o.view(x_view, y_view, &[]);
    Ok(Some(Expr::call(
        Symbol::GRAPHIC,
        [e.clone(), view, list(items)],
    )))
}

/// The runs of `f`'s samples `curve`: a dropped sample ends one, as does a
/// break of the enclosure rule under the view's `height`.
fn curve_runs(
    ev: &mut Eval<'_>,
    f: &Expr,
    var: &Expr,
    curve: &[Point],
    height: f64,
    inverse: bool,
) -> Result<Vec<Expr>, EvalError> {
    // The enclosures: 4 per sample on average, and 64 more, per curve.
    let mut budget = ENCLOSURES_PER_SAMPLE * curve.len() + ENCLOSURES_SPARE;
    let splits = splits(ev, f, var, curve, height, &mut budget, Part::Real)?;
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (i, p) in curve.iter().enumerate() {
        let Some(y) = &p.y else {
            if !run.is_empty() {
                runs.push(list(std::mem::take(&mut run)));
            }
            continue;
        };
        run.push(point_expr(p.x, y, inverse));
        if splits[i] {
            runs.push(list(std::mem::take(&mut run)));
        }
    }
    if !run.is_empty() {
        runs.push(list(run));
    }
    Ok(runs)
}

/// A double as an exact ball.
pub(crate) fn double(x: f64) -> Expr {
    Float::from_f64(x).map_or_else(
        || Expr::from(Symbol::INDETERMINATE),
        |f| Expr::from(Ball::exact(f)),
    )
}

/// A sample `x + i*y` (`y + i*x` for `DrawInv`).
fn point_expr(x: f64, y: &Ball, inverse: bool) -> Expr {
    let x = Float::from_f64(x).map_or(Ball::ZERO, Ball::exact);
    let z = if inverse {
        ComplexBall::new(y.clone(), x)
    } else {
        ComplexBall::new(x, y.clone())
    };
    Expr::from(z)
}

/// One sample: `x` and `f(x)` when a finite real.
#[derive(Clone, Debug)]
struct Point {
    x: f64,
    y: Option<Ball>,
}

impl Point {
    /// `y` as a double, when finite.
    fn y64(&self) -> Option<f64> {
        self.y
            .as_ref()
            .map(|b| b.mid().to_f64())
            .filter(|y| y.is_finite())
    }
}

/// giac's uniform abscissas (plot.cc:2359, :1514, :1654), or the reason to
/// refuse them.
fn uniform(lo: f64, hi: f64, steps: Steps) -> Result<Vec<f64>, &'static str> {
    let n = match steps {
        Steps::X(h) => {
            let n = ((hi - lo) / h + 0.5).trunc();
            if !n.is_finite() || n < 1.0 {
                return Err("plot: unable to discretize, try a larger xstep");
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
    #[allow(clippy::cast_precision_loss, reason = "at most 10000")]
    let step = (hi - lo) / n as f64;
    if lo + step <= lo || hi - step >= hi {
        // A step below the ends' ulp never moves `x` (fuzz plot, CAS-721).
        return Err("plot: the window is too narrow for the step");
    }
    let mut xs = Vec::new();
    let mut x = lo;
    // `n + 1` samples at most, whatever the rounding (§5's cap; was `n + 2`).
    let most = usize::try_from(n).unwrap_or(0) + 1;
    while x < hi + step / 2.0 && xs.len() < most {
        xs.push(x);
        x += step;
    }
    Ok(xs)
}

/// `x` as a radius-0 ball.
fn at(x: f64) -> Expr {
    Float::from_f64(x).map_or_else(
        || Expr::from(Symbol::INDETERMINATE),
        |f| Expr::from(Ball::exact(f)),
    )
}

/// `f` at the ball `x` under the caller's `Eval`.
fn evaluate(ev: &mut Eval<'_>, f: &Expr, var: &Expr, x: Expr) -> Result<Expr, EvalError> {
    check_interrupt(ev)?;
    let y = ev.eval(&f.substitute(&[(var.clone(), x)]))?;
    if y.is_number() || !y.is_numeric() {
        return Ok(y);
    }
    // `N[y]`, its loop stopped at `SAMPLE_BITS` (CAS-743).
    match super::numeric::approximate_within(ev, &y, SAMPLE_BITS)? {
        Some(v) => ev.eval(&v),
        None => Ok(Expr::call(Symbol::N, [y])),
    }
}

/// `f(x)` when a finite real (CAS-DOC-63 §2.3 rule 1).
fn sample(ev: &mut Eval<'_>, f: &Expr, var: &Expr, x: f64) -> Result<Option<Ball>, EvalError> {
    sample_part(ev, f, var, x, Part::Real)
}

/// Which value of `f` the samples and the breaks read: a real one (a
/// non-real value is dropped), or a part of a complex one (the parametric
/// `z(t)`, `x = Re z`, `y = Im z`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Real,
    Re,
    Im,
}

/// `f(x)`'s `part` when finite.
fn sample_part(
    ev: &mut Eval<'_>,
    f: &Expr,
    var: &Expr,
    x: f64,
    part: Part,
) -> Result<Option<Ball>, EvalError> {
    let y = evaluate(ev, f, var, at(x))?;
    Ok(match part {
        Part::Real => finite_real(&y),
        Part::Re => finite_complex(&y).map(|z| z.re().clone()),
        Part::Im => finite_complex(&y).map(|z| z.im().clone()),
    })
}

/// `y` as a ball when a finite real number.
fn finite_real(y: &Expr) -> Option<Ball> {
    match y.view() {
        View::Int(_) | View::Integer(_) | View::Rational(_) => {
            y.to_rational().map(|q| Ball::from_rational(&q, 53))
        }
        View::Ball(b) if b.is_finite() => Some(b.clone()),
        _ => None,
    }
}

/// `y` as a complex ball when a finite number.
fn finite_complex(y: &Expr) -> Option<ComplexBall> {
    complex_ball(y).filter(ComplexBall::is_finite)
}

/// A number `y` as a complex ball.
fn complex_ball(y: &Expr) -> Option<ComplexBall> {
    match y.view() {
        View::Int(_) | View::Integer(_) | View::Rational(_) => y
            .to_rational()
            .map(|q| ComplexBall::from_real(Ball::from_rational(&q, 53))),
        View::Ball(b) => Some(ComplexBall::from_real(b.clone())),
        View::Complex(z) => Some(ComplexBall::from_complex(z, 53)),
        View::ComplexBall(z) => Some(z.clone()),
        _ => None,
    }
}

/// The window of `y` (§2.4), the bulk rule: the finite samples sorted with
/// their weights (CAS-755); `m`, `M` the weighted 10th and 90th
/// percentiles, `d = M - m`; `max(min, m - d/2) .. min(max, M + d/2)`, 5%
/// wider each side; ±1 around a degenerate one, `-1 .. 1` without samples.
/// A sample's place is the weight below its middle, the ends at 0 and 1
/// (equal weights: `k/(n - 1)`), linear between places. Weights: [`shares`]
/// for adaptive samples, 1 for uniform ones. (Was the unweighted 2nd to
/// 98th percentile: a pole's samples set the window.)
fn percentiles<'a>(points: impl Iterator<Item = (&'a Point, f64)>) -> (f64, f64) {
    let mut ys: Vec<(f64, f64)> = points
        .filter_map(|(p, w)| p.y64().map(|y| (y, w)))
        .collect();
    ys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (Some(&first), Some(&last)) = (ys.first(), ys.last()) else {
        return (-1.0, 1.0);
    };
    let total = ys.iter().map(|y| y.1).sum::<f64>() - f64::midpoint(first.1, last.1);
    let mut below = -first.1 / 2.0;
    let places: Vec<f64> = ys
        .iter()
        .map(|&(_, w)| {
            let place = (below + w / 2.0) / total;
            below += w;
            place
        })
        .collect();
    let at = |q: f64| {
        let j = places.partition_point(|&p| p < q);
        if j == 0 {
            return first.0;
        }
        let (Some(&(a, _)), Some(&(b, _))) = (ys.get(j - 1), ys.get(j)) else {
            return last.0;
        };
        let (pa, pb) = (places[j - 1], places[j]);
        let t = if pb > pa { (q - pa) / (pb - pa) } else { 0.0 };
        a + t * (b - a)
    };
    let (m, big_m) = if total > 0.0 {
        (at(0.1), at(0.9))
    } else {
        (first.0, first.0)
    };
    let d = big_m - m;
    let (lo, hi) = (first.0.max(m - d / 2.0), last.0.min(big_m + d / 2.0));
    if hi - lo > 0.0 && (hi - lo).is_finite() {
        let d = 0.05 * (hi - lo);
        (lo - d, hi + d)
    } else {
        (lo - 1.0, lo + 1.0)
    }
}

/// Each sample of a run with its share of the sampled interval: half the
/// gap between its neighbours in the sampling variable (`x`, or `t`), so
/// adaptive samples crowded at a pole do not outvote the rest (CAS-755).
fn shares(points: &[Point]) -> impl Iterator<Item = (&Point, f64)> {
    points.iter().enumerate().map(move |(i, p)| {
        let before = points[i.saturating_sub(1)].x;
        let after = points[(i + 1).min(points.len() - 1)].x;
        (p, (after - before).abs() / 2.0)
    })
}

/// An adaptive curve (§2.2): 101 points, then at most 6 levels of
/// bisection by the bend test, at most `cap` points.
fn adaptive(
    ev: &mut Eval<'_>,
    f: &Expr,
    r: &Request,
    inverse: bool,
    cap: usize,
) -> Result<Vec<Point>, EvalError> {
    let (lo, hi) = (r.range.lo, r.range.hi);
    let mut pts = Vec::with_capacity(cap);
    for k in 0..START {
        #[allow(clippy::cast_precision_loss, reason = "k ≤ 100")]
        let x = if k == START - 1 {
            hi
        } else {
            lo + k as f64 * (hi - lo) / (START - 1) as f64
        };
        pts.push(Point {
            x,
            y: sample(ev, f, &r.var, x)?,
        });
    }
    let (ylo, yhi) = match r.windows(inverse).0 {
        Some(w) => (w.lo, w.hi),
        None => percentiles(pts.iter().map(|p| (p, 1.0))),
    };
    let (width, height) = (hi - lo, yhi - ylo);
    let cos_bend = 10.0_f64.to_radians().cos();
    // Whether the interval after each point is tested at this level.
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
            let m = a.x + (b.x - a.x) / 2.0;
            let room = pts.len() - (i + 1) + next.len() < cap;
            if !active[i] || !room || m <= a.x || m >= b.x || (a.y.is_none() && b.y.is_none()) {
                next_active.push(false);
                continue;
            }
            let mid = Point {
                x: m,
                y: sample(ev, f, &r.var, m)?,
            };
            let split = match (a.y64(), mid.y64(), b.y64()) {
                _ if a.y.is_some() != b.y.is_some() || mid.y.is_none() => true,
                (Some(ya), Some(ym), Some(yb)) => {
                    let u = ((m - a.x) / width, (ym - ya) / height);
                    let v = ((b.x - m) / width, (yb - ym) / height);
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

/// What an enclosure tells.
#[derive(Clone, Copy)]
pub(super) enum Enclosure {
    /// A real ball or number within these bounds.
    Real(f64, f64),
    /// ±infinity, `ComplexInfinity`, an infinite ball.
    Unbounded,
    /// Non-real, or `Indeterminate` (a pole's and a domain edge's alike).
    NonReal,
    /// A jump head applied to a ball ([`JUMPS`]).
    Jump,
    /// Nothing (§2.3 rule 3).
    Unknown,
}

/// The ball holding `[a, b]`, when both are finite.
pub(super) fn ball(a: f64, b: f64) -> Option<Ball> {
    let (a, b) = (
        Ball::exact(Float::from_f64(a)?),
        Ball::exact(Float::from_f64(b)?),
    );
    let half = Integer::from(-1);
    let mid = a.add(&b, 53).mul_2exp(&half);
    let h = b.sub(&a, 53).mul_2exp(&half);
    Some(mid.add_error(&Mag::from_float(h.mid()).add(h.rad())))
}

/// `f`'s `part` over the ball holding `[a, b]`.
fn enclose(
    ev: &mut Eval<'_>,
    f: &Expr,
    var: &Expr,
    a: f64,
    b: f64,
    part: Part,
) -> Result<Enclosure, EvalError> {
    let Some(ball) = ball(a, b) else {
        return Ok(Enclosure::Unknown);
    };
    let y = evaluate(ev, f, var, Expr::from(ball))?;
    // A part of a number is a real ball, classified as one.
    let y = match (part, complex_ball(&y)) {
        (Part::Re, Some(z)) => Expr::from(z.re().clone()),
        (Part::Im, Some(z)) => Expr::from(z.im().clone()),
        _ => y,
    };
    Ok(classify(&y))
}

/// What the value `y` of an enclosure tells.
pub(super) fn classify(y: &Expr) -> Enclosure {
    match y.view() {
        View::Int(_) | View::Integer(_) | View::Rational(_) => {
            y.to_rational().map_or(Enclosure::Unknown, |q| {
                let (lo, hi) = bounds(&Ball::from_rational(&q, 53));
                Enclosure::Real(lo, hi)
            })
        }
        View::Ball(b) if b.is_finite() => {
            let (lo, hi) = bounds(b);
            Enclosure::Real(lo, hi)
        }
        View::ComplexBall(z) if z.im().contains(&Float::ZERO) => Enclosure::Unknown,
        View::Ball(_) | View::Symbol(Symbol::COMPLEX_INFINITY | Symbol::INFINITY) => {
            Enclosure::Unbounded
        }
        View::Complex(_) | View::ComplexBall(_) | View::Symbol(Symbol::INDETERMINATE) => {
            Enclosure::NonReal
        }
        _ if y.head().and_then(Expr::as_symbol) == Some(Symbol::DIRECTED_INFINITY) => {
            Enclosure::Unbounded
        }
        _ if jumps(y) => Enclosure::Jump,
        _ => Enclosure::Unknown,
    }
}

/// A real ball's bounds as doubles.
pub(super) fn bounds(b: &Ball) -> (f64, f64) {
    let m = b.mid().to_f64();
    let r = b.rad().to_float().map_or(f64::INFINITY, |r| r.to_f64());
    (m - r, m + r)
}

/// `f` over `[l, h]`, its values there `fl`, `fh` (`None`: not a finite
/// real): the hull of them and of `f`'s enclosure over `[l + η, h - η]`, so
/// the enclosure's ball never reaches an end. An end's value farther from
/// that enclosure than `narrow` and than its width is a jump at the end.
fn hull(
    ev: &mut Eval<'_>,
    f: &Expr,
    var: &Expr,
    (l, fl): (f64, Option<&Ball>),
    (h, fh): (f64, Option<&Ball>),
    narrow: f64,
    part: Part,
) -> Result<Enclosure, EvalError> {
    let (Some(fl), Some(fh)) = (fl, fh) else {
        return Ok(Enclosure::NonReal);
    };
    let (pl, ph) = (bounds(fl), bounds(fh));
    let points = (pl.0.min(ph.0), pl.1.max(ph.1));
    // Past `Mag`'s rounding of the radius and a few ulps of the midpoint.
    let eta = ((h - l) * SHRINK).max(4.0 * f64::EPSILON * l.abs().max(h.abs()));
    if 2.0 * eta >= h - l {
        return Ok(Enclosure::Real(points.0, points.1));
    }
    Ok(match enclose(ev, f, var, l + eta, h - eta, part)? {
        Enclosure::Real(lo, hi) => {
            let gap = |p: (f64, f64)| (lo - p.1).max(p.0 - hi).max(0.0);
            if [pl, ph]
                .into_iter()
                .any(|p| gap(p) > narrow && gap(p) > hi - lo)
            {
                Enclosure::Jump
            } else {
                Enclosure::Real(lo.min(points.0), hi.max(points.1))
            }
        }
        e => e,
    })
}

/// Whether `e` holds a jump head applied to a ball.
fn jumps(e: &Expr) -> bool {
    let mut stack = vec![e];
    while let Some(n) = stack.pop() {
        if let Some(s) = n.head().and_then(Expr::as_symbol)
            && JUMPS.contains(&s)
            && n.args()
                .iter()
                .any(|a| matches!(a.view(), View::Ball(_) | View::ComplexBall(_)))
        {
            return true;
        }
        stack.extend(n.args());
    }
    false
}

/// Whether the run breaks after each sample of `curve` (§2.3 rule 2), for a
/// view `height` high. The top enclosure of every interval between two
/// finite samples first, then the intervals to follow, the breaking ranks
/// (non-real, unbounded, a jump) before the wide real ones, each in order:
/// the budget is one per curve, and spent left to right it went on steep
/// continuous stretches and hid a later pole (`tan` over `-2 .. 2` kept
/// `-π/2` and lost `π/2`, CI 46745597231).
fn splits(
    ev: &mut Eval<'_>,
    f: &Expr,
    var: &Expr,
    curve: &[Point],
    height: f64,
    budget: &mut usize,
    part: Part,
) -> Result<Vec<bool>, EvalError> {
    let narrow = height / 64.0;
    let mut split = vec![false; curve.len()];
    let mut open = Vec::new();
    for (i, w) in curve.windows(2).enumerate() {
        let (Some(ya), Some(yb)) = (&w[0].y, &w[1].y) else {
            continue;
        };
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let top = hull(
            ev,
            f,
            var,
            (w[0].x, Some(ya)),
            (w[1].x, Some(yb)),
            narrow,
            part,
        )?;
        match top {
            Enclosure::Real(lo, hi) if hi - lo <= height => {}
            Enclosure::Unknown => {}
            _ => open.push((rank(top, narrow), i, top)),
        }
    }
    open.sort_by_key(|&(r, i, _)| (std::cmp::Reverse(r), i));
    for (_, i, top) in open {
        let (Some(ya), Some(yb)) = (&curve[i].y, &curve[i + 1].y) else {
            continue;
        };
        let (a, b) = ((curve[i].x, ya), (curve[i + 1].x, yb));
        split[i] = breaks(ev, f, var, a, b, top, narrow, budget, part)?;
    }
    Ok(split)
}

/// How bad an enclosure is: 2 a break (unbounded, a jump, non-real: never
/// at a kept sample, which the enclosure stops short of), 1 a real ball
/// wider than `narrow`, 0 nothing to follow.
fn rank(e: Enclosure, narrow: f64) -> u8 {
    match e {
        Enclosure::Unbounded | Enclosure::Jump | Enclosure::NonReal => 2,
        Enclosure::Real(lo, hi) if hi - lo > narrow => 1,
        Enclosure::Real(..) | Enclosure::Unknown => 0,
    }
}

/// Whether the run breaks between the kept samples `a` and `b`, `(x,
/// f(x))`, whose enclosure `top` is not a narrow real one (§2.3 rule 2).
#[allow(clippy::too_many_arguments, reason = "the interval's state")]
fn breaks(
    ev: &mut Eval<'_>,
    f: &Expr,
    var: &Expr,
    a: (f64, &Ball),
    b: (f64, &Ball),
    top: Enclosure,
    narrow: f64,
    budget: &mut usize,
    part: Part,
) -> Result<bool, EvalError> {
    let rank = |e: Enclosure| rank(e, narrow);
    let width = |e: Enclosure| match e {
        Enclosure::Real(lo, hi) => hi - lo,
        _ => f64::INFINITY,
    };
    // The last level: a break, or a wide ball that did not shrink (a jump).
    let last = |e: Enclosure, parent: f64| match rank(e) {
        2 => true,
        1 => width(e) > 0.75 * parent,
        _ => false,
    };
    // One more evaluation of this interval, if the budgets allow.
    let mut used = 0;
    let mut spend = |budget: &mut usize| {
        if used >= ENCLOSURES || *budget == 0 {
            return false;
        }
        used += 1;
        *budget -= 1;
        true
    };
    // Depth first: `f` at the midpoint, enclose both halves, follow the worse.
    let (mut lo, mut hi, mut e) = ((a.0, Some(a.1.clone())), (b.0, Some(b.1.clone())), top);
    let mut parent = width(top);
    for level in 0..WIDE_LEVELS {
        if level >= ENCLOSURE_LEVELS && rank(e) != 1 {
            return Ok(last(e, parent));
        }
        let m = lo.0 + (hi.0 - lo.0) / 2.0;
        if m <= lo.0 || m >= hi.0 {
            // No double between: this is the last level.
            return Ok(last(e, parent));
        }
        if !spend(budget) {
            return Ok(false);
        }
        let mid = (m, sample_part(ev, f, var, m, part)?);
        let mut worst: Option<(u8, bool, Enclosure)> = None;
        for (left, (l, h)) in [(true, (&lo, &mid)), (false, (&mid, &hi))] {
            if !spend(budget) {
                return Ok(false);
            }
            let s = hull(
                ev,
                f,
                var,
                (l.0, l.1.as_ref()),
                (h.0, h.1.as_ref()),
                narrow,
                part,
            )?;
            let r = rank(s);
            let follow = match worst {
                None => true,
                Some((rw, _, t)) => r > rw || (r == rw && width(s) > width(t)),
            };
            if follow {
                worst = Some((r, left, s));
            }
        }
        let Some((_, left, s)) = worst.filter(|w| w.0 > 0) else {
            return Ok(false);
        };
        parent = width(e);
        if left {
            hi = mid;
        } else {
            lo = mid;
        }
        e = s;
    }
    Ok(last(e, parent))
}
