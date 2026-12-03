//! Regression plots (CAS-736, CAS-DOC-63 §15.6, §15.8, §16): giac's
//! `linear_regression_plot`, `exponential_regression_plot`,
//! `logarithmic_regression_plot`, `power_regression_plot`,
//! `polynomial_regression_plot` and `logistic_regression_plot`
//! (misc.cc:4139-4470), as the function plots' inert
//! `Graphic[command, view, items]` ([`super`]), drawn as stats.rs's.
//!
//! The fit is our own native's (regression.rs) on the evaluated data:
//! `LinearRegression`, `ExponentialRegression`, `LogarithmicRegression`,
//! `PowerRegression`, `PolynomialRegression`, `LogisticRegression`; data
//! with a decimal reach the native as balls, every one (giac's
//! contagion). A call that stays, or a fit that is not real numbers, refuses the plot with
//! giac's "Bad Argument Value" (the native's own warning, logistic's "Data
//! not suited …", stands beside it).
//!
//! Items: the data's points first (scatterplot's: a matrix of rows `[x, y]`
//! or two lists, sorted by `x`, exact on rationals), except for the
//! polynomial and logistic plots, which draw none; then the fit. Linear: a
//! `GraphicLine` through `b*i` and `1 + (a + b)*i` (giac's `_droite`),
//! exact on exact data. The others: one `GraphicCurve` of giac's 401
//! uniform steps (402 samples), runs broken as the function plots'
//! (§2.3), on giac's range: exponential `[xmin, xmax]`; logarithmic,
//! power and polynomial `[xmin, 2 xmax - xmin]`; logistic, of `w, t0, P0`
//! with `n` values, `[t0, t0 + 2(n - 1)]`, drawing the rate curve, element
//! 2 of `LogisticRegression`'s answer (giac's `res[1]`). Every item has the
//! word 56 or the given colour; the first point and the fit carry
//! `legend = ` (else ""); giac's equation and correlation texts are not
//! built (§10). View: the extent of the points, the line's two points and
//! the samples, widened by 5% each side (§15.8).

use cas_num::ball::Ball;

use super::lines::item;
use super::options::{self, Options};
use super::series::{series_rows, sort_on};
use super::stats::{Answer, Drawing, NESTED, SEGMENT, answer};
use super::{
    Native, Point, Steps, check_interrupt, curve_runs, list, nested, real, refuse, sample, uniform,
};
use crate::eval::Eval;
use crate::expr::{Expr, View};
use crate::symbol::Symbol;

/// giac's message for data it cannot fit (misc.cc `function_regression`).
const BAD: &str = "Bad Argument Value";
/// giac's steps of a regression curve (402 samples, §15.6).
const STEPS: i64 = 401;

/// The fits giac draws.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fit {
    Linear,
    Exponential,
    Logarithmic,
    Power,
    Polynomial,
    Logistic,
}

impl Fit {
    /// Our regression native.
    fn native(self) -> Symbol {
        match self {
            Fit::Linear => Symbol::LINEAR_REGRESSION,
            Fit::Exponential => Symbol::EXPONENTIAL_REGRESSION,
            Fit::Logarithmic => Symbol::LOGARITHMIC_REGRESSION,
            Fit::Power => Symbol::POWER_REGRESSION,
            Fit::Polynomial => Symbol::POLYNOMIAL_REGRESSION,
            Fit::Logistic => Symbol::LOGISTIC_REGRESSION,
        }
    }
}

/// `LinearRegressionPlot[m]`, `LinearRegressionPlot[x, y]`.
pub(in crate::native) fn linear_regression_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    fit_plot(ev, e, Fit::Linear)
}

/// `ExponentialRegressionPlot[m]`, `ExponentialRegressionPlot[x, y]`.
pub(in crate::native) fn exponential_regression_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    fit_plot(ev, e, Fit::Exponential)
}

/// `LogarithmicRegressionPlot[m]`, `LogarithmicRegressionPlot[x, y]`.
pub(in crate::native) fn logarithmic_regression_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    fit_plot(ev, e, Fit::Logarithmic)
}

/// `PowerRegressionPlot[m]`, `PowerRegressionPlot[x, y]`.
pub(in crate::native) fn power_regression_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    fit_plot(ev, e, Fit::Power)
}

/// `PolynomialRegressionPlot[m, n]`, `PolynomialRegressionPlot[x, y, n]`.
pub(in crate::native) fn polynomial_regression_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    fit_plot(ev, e, Fit::Polynomial)
}

/// `LogisticRegressionPlot[w, t0, P0]`.
pub(in crate::native) fn logistic_regression_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    fit_plot(ev, e, Fit::Logistic)
}

/// giac's regression plot of kind `fit`.
fn fit_plot(ev: &mut Eval<'_>, e: &Expr, fit: Fit) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    // The data's rows `[x, y]`; the logistic plot has none.
    let data = match fit {
        Fit::Polynomial => args.split_last().map_or(&[][..], |(_, d)| d),
        _ => &args[..],
    };
    let rows = if fit == Fit::Logistic {
        Vec::new()
    } else {
        match series_rows(ev, data) {
            Some(mut rows) if rows.iter().all(|r| r.len() == 2) => {
                sort_on(ev, &mut rows, |r| &r[0]);
                rows
            }
            _ => return refuse(ev, e, BAD),
        }
    };
    // Decimal data: the native fits balls only, giac's contagion. Exact
    // values beside balls leave `Log[2]` beside balls in the fit, never a
    // real number (CAS-736's `[[1,2],[2,4.1],[3,7.9]]`).
    let call = if rows
        .iter()
        .flatten()
        .any(|v| matches!(v.view(), View::Ball(_)))
    {
        let prec = ev.context().working_precision();
        let ball = |v: &Expr| {
            v.to_rational()
                .map_or_else(|| v.clone(), |q| Expr::from(Ball::from_rational(&q, prec)))
        };
        let m = list(
            rows.iter()
                .map(|r| list(r.iter().map(ball).collect()))
                .collect(),
        );
        let mut call = vec![m];
        if fit == Fit::Polynomial {
            call.extend(args.last().cloned());
        }
        call
    } else {
        args.clone()
    };
    let found = ev.eval(&Expr::call(fit.native(), call))?;
    if found.head().and_then(Expr::as_symbol) != Some(Symbol::LIST) {
        return refuse(ev, e, BAD);
    }
    let r = draw(ev, fit, &args, &rows, &found, &o)?.map(|d: Drawing| d.graphic(e, &o, None, &[]));
    answer(ev, e, Ok(r))
}

/// The points, then the fit `found` (our native's answer).
fn draw(
    ev: &mut Eval<'_>,
    fit: Fit,
    args: &[Expr],
    rows: &[Vec<Expr>],
    found: &Expr,
    o: &Options,
) -> Answer<Drawing> {
    let word = o.attr(0, SEGMENT);
    let legend = o.legend(0);
    let mut d = Drawing::new();
    if !matches!(fit, Fit::Polynomial | Fit::Logistic) {
        for (i, r) in rows.iter().enumerate() {
            check_interrupt(ev)?;
            let p = match d.exact(ev, &r[0], &r[1]) {
                Ok(p) => p,
                Err(why) => return Ok(Err(why)),
            };
            let first = if i == 0 { legend } else { "" };
            d.items
                .push(item(Symbol::GRAPHIC_POINT, word, first, vec![p]));
        }
    }
    let c = found.args();
    let reals = |ev: &Eval<'_>, k: &[usize]| {
        k.iter()
            .all(|&k| c.get(k).is_some_and(|v| real(ev, v).is_some()))
    };
    // The data's abscissas' ends, as giac's doubles.
    let xs: Vec<f64> = rows.iter().filter_map(|r| real(ev, &r[0])).collect();
    let xmin = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let xmax = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // Our own variable: a session's `x` stays out; logistic's answer is in
    // the symbol `x` (regression.rs).
    let var = Expr::symbol(if fit == Fit::Logistic {
        "x"
    } else {
        "RegressionPlot$x"
    });
    let (f, window) = match fit {
        Fit::Linear => {
            if c.len() != 2 || !reals(ev, &[0, 1]) {
                return Ok(Err(BAD));
            }
            let sum = ev.eval(&(&c[0] + &c[1]))?;
            let ends = [(Expr::from(0), c[1].clone()), (Expr::from(1), sum)];
            let mut points = Vec::with_capacity(2);
            for (x, y) in &ends {
                match d.exact(ev, x, y) {
                    Ok(p) => points.push(p),
                    Err(why) => return Ok(Err(why)),
                }
            }
            d.items
                .push(item(Symbol::GRAPHIC_LINE, word, legend, points));
            return Ok(Ok(d));
        }
        Fit::Exponential | Fit::Logarithmic | Fit::Power => {
            if c.len() != 2 || !reals(ev, &[0, 1]) {
                return Ok(Err(BAD));
            }
            let (a, b) = (c[0].clone(), c[1].clone());
            let f = match fit {
                Fit::Exponential => b * Expr::call(Symbol::POWER, [a, var.clone()]),
                Fit::Logarithmic => a * Expr::call(Symbol::LOG, [var.clone()]) + b,
                _ => b * Expr::call(Symbol::POWER, [var.clone(), a]),
            };
            let hi = if fit == Fit::Exponential {
                xmax
            } else {
                xmax + (xmax - xmin)
            };
            (f, (xmin, hi))
        }
        Fit::Polynomial => {
            if c.is_empty() || !reals(ev, &(0..c.len()).collect::<Vec<_>>()) {
                return Ok(Err(BAD));
            }
            // Horner's form, giac's `horner(res, x)`.
            let mut f = Expr::from(0);
            for a in c {
                f = f * &var + a;
            }
            (f, (xmin, xmax + (xmax - xmin)))
        }
        Fit::Logistic => {
            // `{P, P', U, U b/4, t, r}`: U real, the times' start real.
            let (Some(t0), Some(w)) = (args.get(1).and_then(|t| real(ev, t)), args.first()) else {
                return Ok(Err(BAD));
            };
            if c.len() != 6 || !reals(ev, &[2]) {
                return Ok(Err(BAD));
            }
            let n = f64::from(u32::try_from(w.args().len()).unwrap_or(u32::MAX));
            let tend = t0 + (n - 1.0);
            (c[1].clone(), (t0, tend + (tend - t0)))
        }
    };
    let drawn = sampled(ev, &mut d, &f, &var, window, (word, legend))?;
    Ok(drawn.map(|()| d))
}

/// The curve of `f` in `var` on giac's 401 uniform steps over `window`,
/// its finite samples kept in the extent, pushed to `d`.
fn sampled(
    ev: &mut Eval<'_>,
    d: &mut Drawing,
    f: &Expr,
    var: &Expr,
    window: (f64, f64),
    (word, legend): (i64, &str),
) -> Answer<()> {
    let f = ev.eval(f)?;
    let (lo, hi) = window;
    let ordered = lo.is_finite() && hi.is_finite() && lo < hi;
    if !ordered {
        return Ok(Err(BAD));
    }
    let xs = match uniform(lo, hi, Steps::N(STEPS)) {
        Ok(xs) => xs,
        Err(why) => return Ok(Err(why)),
    };
    let mut curve = Vec::with_capacity(xs.len());
    for x in xs {
        curve.push(Point {
            x,
            y: sample(ev, &f, var, x)?,
        });
    }
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in &curve {
        if let Some(y) = p.y64() {
            d.keep(p.x, y);
            (low, high) = (low.min(y), high.max(y));
        }
    }
    let height = if high > low { high - low } else { 1.0 };
    let runs = curve_runs(ev, &f, var, &curve, height, false)?;
    d.items.push(Expr::call(
        Symbol::GRAPHIC_CURVE,
        [Expr::from(word), Expr::string(legend), list(runs)],
    ));
    Ok(Ok(()))
}
