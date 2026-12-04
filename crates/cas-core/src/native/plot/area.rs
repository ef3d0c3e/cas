//! Areas under a curve (CAS-725, CAS-DOC-63 §1, §5): giac's `plotarea`
//! (`areaplot`, misc.cc:6332-6476), as the function plots' inert
//! `Graphic[command, view, items]` ([`super`]).
//!
//! Arguments (giac's forms, misc.cc:6332): `f`, `x = a .. b`, then `n` (an
//! integer 1 .. 10000) and a method word, matched by identity: `Trapezoid`
//! (the default), `LeftRectangle`, `RightRectangle`, `MiddlePoint`
//! (misc.cc:6424-6456). Options through [`super::options`]: display,
//! colour, thickness, style and legend apply to the polygon only (giac's
//! `read_attributs` before `funcplotfunc`, misc.cc:6338, :6386), whose word
//! is the given one with the fill bit (:6344); view settings and `gl_x`,
//! `gl_y` as the function plots'. Refused, the call left with a warning:
//! a list of functions, another form of the range (`x, a, b`, which giac
//! refuses too), a reversed or empty range (giac: "unable to discretize"),
//! `n` not an integer from 1 to 10000 (giac refuses 0 and 2.5), `Simpson`
//! or another word (giac draws nothing and labels it `0`, p9.out:6), a step
//! option, another argument, a nested plot, any sample (of the curve or of
//! the method) not a finite real.
//!
//! With `n`: `dx = (b - a)/n` in `f64`, the abscissas `x_k = a + k dx`
//! (`x_n = b`). Items: `GraphicPolygon[word | fill, legend, {b, a, …}]`,
//! then `f`'s curve twice, `GraphicCurve[56, "", runs]` and
//! `GraphicCurve[4325377, "", runs]` (giac's `_RED + _DASH_LINE +
//! _LINE_WIDTH_3`, :6462), sampled as `plotfunc(f, x = a .. b, nstep =
//! 401)`, giac's default of 402 samples. The polygon's vertices after `b`
//! and `a` (on the real axis): trapezoid `x_k + i f(x_k)`, `k = 0 .. n`;
//! the rectangles per cell `x_k + i f(s)`, `x_(k+1) + i f(s)`, `s` the
//! cell's left end, right end or middle `a + (k + 1/2) dx`. giac repeats `b`
//! last (:6457); ours is closed implicitly, as every `GraphicPolygon`. The
//! legend: giac's 3-digit print of the value (:6458-6461), C's `%.3g` of
//! `dx Σ f(s)` or `dx (f_0/2 + f_1 + … + f_n/2)`, unless `legend =` is given.
//!
//! Without `n`: one `GraphicPolygon[word | fill, legend, {b, a, samples}]`,
//! the 402 samples of the curve (:6398-6404), the legend `%.3g` of
//! `NIntegrate[f, {x, a, b}]` under the caller's `Eval` (giac's
//! `gaussquad`, :6406), refused when that is no real number.
//!
//! The view: `gl_x` the range as given, `gl_y` the given one, else the
//! function plots' bulk rule on the curve's samples, weight 1 (§2.4).

use super::options::{self, Options};
use super::{
    COLOUR, Native, Point, Steps, Window, check_interrupt, curve_runs, double, equation,
    finite_real, is_list, list, nested, percentiles, point_expr, range, refuse, sample, uniform,
    variable, window,
};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::native::leftovers_three::printf_g;
use crate::symbol::Symbol;

/// The fill bit of an attribute word.
const FILL: i64 = 1 << 30;
/// giac's second curve: `_RED + _DASH_LINE + _LINE_WIDTH_3` (misc.cc:6462).
const DASHED: i64 = 4_325_377;
/// giac's default `nstep` of a function plot (402 samples).
const NSTEP: i64 = 401;
/// Cells at most.
const MAX_CELLS: i64 = 10000;
const BAD: &str = "plot: invalid argument";

/// A method of giac's (misc.cc:6333).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Trapezoid,
    Left,
    Right,
    Middle,
}

impl Method {
    /// The method word, by identity.
    fn named(e: &Expr) -> Option<Method> {
        Some(match e.as_symbol()? {
            Symbol::TRAPEZOID => Method::Trapezoid,
            Symbol::LEFT_RECTANGLE => Method::Left,
            Symbol::RIGHT_RECTANGLE => Method::Right,
            Symbol::MIDDLE_POINT => Method::Middle,
            _ => return None,
        })
    }
}

/// What a call asks for.
struct Request {
    f: Expr,
    var: Expr,
    range: Window,
    /// `n` and the method.
    cells: Option<(i64, Method)>,
}

/// The arguments of `e` and its options, or the reason to refuse them.
fn request(ev: &Eval<'_>, e: &Expr) -> Result<(Request, Options), &'static str> {
    let (args, o) = options::read(ev, e.args())?;
    if o.steps(ev, Symbol::X_STEP, BAD)?.is_some() {
        return Err(BAD);
    }
    let [f, r, rest @ ..] = args.as_slice() else {
        return Err(BAD);
    };
    if is_list(f) {
        return Err(BAD);
    }
    let (var, w) = match equation(r) {
        Some((lhs, rhs)) if variable(lhs) && range(rhs).is_some() => {
            (lhs.clone(), window(ev, rhs).ok_or("plot: empty range")?)
        }
        _ => return Err(BAD),
    };
    let cells = match rest {
        [] => None,
        [n, method @ ..] => {
            let n = n.as_i64().filter(|n| (1..=MAX_CELLS).contains(n));
            let n = n.ok_or("plot: n should be an integer from 1 to 10000")?;
            let method = match method {
                [] => Method::Trapezoid,
                [m] => Method::named(m).ok_or(
                    "plot: the method should be trapezoid, left_rectangle, right_rectangle or middle_point",
                )?,
                _ => return Err(BAD),
            };
            Some((n, method))
        }
    };
    let r = Request {
        f: f.clone(),
        var,
        range: w,
        cells,
    };
    Ok((r, o))
}

/// `PlotArea[f, x = a .. b, …]`: the area under `f`, exact or by a rule.
pub(in crate::native) fn plot_area(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, "plot: a plot inside a plot");
    }
    let (r, o) = match request(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let xs = match uniform(r.range.lo, r.range.hi, Steps::N(NSTEP)) {
        Ok(xs) => xs,
        Err(why) => return refuse(ev, e, why),
    };
    let mut curve = Vec::with_capacity(xs.len());
    for &x in &xs {
        let Some(y) = sample(ev, &r.f, &r.var, x)? else {
            return refuse(ev, e, "plot: a sample is not a finite real");
        };
        curve.push(Point { x, y: Some(y) });
    }
    let height = o.gl_y.as_ref().map_or_else(
        || percentiles(curve.iter().map(|p| (p, 1.0))),
        |w| (w.lo, w.hi),
    );
    let attr = o.attr(0, COLOUR) | FILL;
    let mut vertices = vec![double(r.range.hi), double(r.range.lo)];
    let items = if let Some((n, method)) = r.cells {
        let Some((value, points)) = cells(ev, &r, n, method)? else {
            return refuse(ev, e, "plot: a sample is not a finite real");
        };
        vertices.extend(points);
        let legend = legend(&o, value);
        let runs = list(curve_runs(
            ev,
            &r.f,
            &r.var,
            &curve,
            height.1 - height.0,
            false,
        )?);
        let item = |w: i64| {
            Expr::call(
                Symbol::GRAPHIC_CURVE,
                [Expr::from(w), Expr::string(""), runs.clone()],
            )
        };
        vec![polygon(attr, &legend, vertices), item(COLOUR), item(DASHED)]
    } else {
        check_interrupt(ev)?;
        let (a, b) = r.range.given.clone();
        let integral = Expr::call(
            Symbol::NINTEGRATE,
            [r.f.clone(), list(vec![r.var.clone(), a, b])],
        );
        let value = finite_real(&ev.eval(&integral)?).map(|v| v.mid().to_f64());
        let Some(value) = value.filter(|v| v.is_finite()) else {
            return refuse(ev, e, "plot: the area is not a real number");
        };
        vertices.extend(
            curve
                .iter()
                .filter_map(|p| Some(point_expr(p.x, p.y.as_ref()?, false))),
        );
        let legend = legend(&o, value);
        vec![polygon(attr, &legend, vertices)]
    };
    let x_view = o.gl_x.as_ref().unwrap_or(&r.range).given.clone();
    let y_view = o
        .gl_y
        .as_ref()
        .map_or_else(|| (double(height.0), double(height.1)), |w| w.given.clone());
    let view = o.view(x_view, y_view, &[]);
    Ok(Some(Expr::call(
        Symbol::GRAPHIC,
        [e.clone(), view, list(items)],
    )))
}

/// The polygon's legend: the given one, else C's `%.3g` of `value`.
fn legend(o: &Options, value: f64) -> String {
    if o.has_legend() {
        o.legend(0).to_owned()
    } else {
        printf_g(value, 3, false)
    }
}

/// `GraphicPolygon[attr, legend, vertices]`.
pub(super) fn polygon(attr: i64, legend: &str, vertices: Vec<Expr>) -> Expr {
    Expr::call(
        Symbol::GRAPHIC_POLYGON,
        [Expr::from(attr), Expr::string(legend), list(vertices)],
    )
}

/// The value of `method` over `n` cells and its polygon's vertices after
/// `b, a`; `None` when a sample is not a finite real or the value not
/// finite.
fn cells(
    ev: &mut Eval<'_>,
    r: &Request,
    n: i64,
    method: Method,
) -> Result<Option<(f64, Vec<Expr>)>, EvalError> {
    let (lo, hi) = (r.range.lo, r.range.hi);
    #[allow(clippy::cast_precision_loss, reason = "at most 10000")]
    let dx = (hi - lo) / n as f64;
    #[allow(clippy::cast_precision_loss, reason = "at most 10000")]
    let at = |k: i64| if k == n { hi } else { lo + k as f64 * dx };
    let mut points = Vec::new();
    let mut sum = 0.0;
    let f = |ev: &mut Eval<'_>, s: f64| -> Result<Option<_>, EvalError> {
        if !s.is_finite() {
            return Ok(None);
        }
        sample(ev, &r.f, &r.var, s)
    };
    if method == Method::Trapezoid {
        for k in 0..=n {
            let x = at(k);
            let Some(y) = f(ev, x)? else {
                return Ok(None);
            };
            let v = y.mid().to_f64();
            sum += if k == 0 || k == n { v / 2.0 } else { v };
            points.push(point_expr(x, &y, false));
        }
    } else {
        for k in 0..n {
            #[allow(clippy::cast_precision_loss, reason = "at most 10000")]
            let s = match method {
                Method::Left => at(k),
                Method::Right => at(k + 1),
                _ => lo + (k as f64 + 0.5) * dx,
            };
            let Some(y) = f(ev, s)? else {
                return Ok(None);
            };
            sum += y.mid().to_f64();
            points.push(point_expr(at(k), &y, false));
            points.push(point_expr(at(k + 1), &y, false));
        }
    }
    let value = dx * sum;
    Ok(value.is_finite().then_some((value, points)))
}
