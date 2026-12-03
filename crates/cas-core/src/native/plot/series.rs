//! Statistics plots of series and laws (CAS-735, CAS-DOC-63 §15.4, §15.5,
//! §15.8, §16): giac's `boxwhisker` (`moustache`, misc.cc:3256-3355),
//! `scatterplot`, `polygonplot`, `polygonscatterplot`, `batons`
//! (misc.cc:5284-5435) and `plotcdf` (`cdfplot`, moyal.cc:3806-3940), as
//! the function plots' inert `Graphic[command, view, items]` ([`super`]),
//! drawn as stats.rs's: a point is exact where both its numbers are
//! rationals, else a machine ball; the view `gl_x`, `gl_y` the items'
//! extent widened by 5% each side (§15.8).
//!
//! boxwhisker: data, data and frequencies, or a matrix (one series per
//! column), then `x = a .. b` (vertical), `y = a .. b` or `a .. b` (the
//! window, `-5 .. 5` by default). The five numbers are our `quartiles`
//! (class 7: the median the half-sum on an exact half, where giac takes the
//! lower middle value). Series `k` of `n` is centred at `c = b - (2k +
//! 1)(b - a)/(2n)` (vertical `a + (2k + 1)(b - a)/(2n)`), half-width `s =
//! (b - a)/(4n)`; its items: the whisker `(min, c) -> (Q1, c)`, the box
//! polygon `(Q3, c - s), (Q1, c - s), (Q1, c + s), (Q3, c + s)` (after a
//! filled copy, word `FILL | colour`, when a colour is given), the median
//! `(med, c - s) -> (med, c + s)`, the whisker `(Q3, c) -> (max, c)`, all
//! at 56; for the first series a `GraphicPoint` at `(max, c)`, word
//! 234881024 (giac's legend, `[234881024, "", ""]`). Vertical maps `(q, c +
//! d)` to `(c - d, q)`, the point's word 503316480. View `axes = 4`
//! (vertical 2). At most 10000 boxes.
//!
//! scatterplot, polygonplot, polygonscatterplot, batons: a matrix of rows
//! `[x, y1, y2, …]` or two lists `x`, `y`, the rows sorted by `x`
//! (stable). Per `y` column, word 56 for one column, else giac's index
//! (`j - 1` for column `j`) or the given colour: points (legend on the
//! first, scatterplot), one `GraphicCurve` of one run (polygonplot),
//! points then the curve (polygonscatterplot), a segment `x -> x + y*i`
//! per row (batons).
//!
//! plotcdf: a continuous law `law, params…` (or its object) draws our
//! `cdf` as one `GraphicCurve` (word 56) of giac's 401 uniform steps over
//! the law's support, each infinite end at -5 or 5 (`x = a .. b` replaces
//! it, ours: giac refuses), runs broken as the function plots' (§2.3); an
//! empty window is refused. A discrete law draws the exact step polyline
//! `(i, F(i)), (i + 1, F(i))` then `(B, F(B))` over giac's window
//! (binomial `0 .. n`, poisson and negbinomial `0 .. 5`, geometric `1 ..
//! 10`, at most 10000 points). Data, a list or a matrix of `[value,
//! weight]` rows (an interval at its midpoint, ours), the open polyline
//! `(D_i, W_i/W), (D_i, W_(i+1)/W)` over the sorted values, `W_i` the
//! weights before.

use super::area::polygon;
use super::lines::item;
use super::options::{self, Options};
use super::stats::{
    Answer, Drawing, FILL, MAX, MAX_SPAN, NESTED, SEGMENT, answer, law_of, matrix, support,
};
use super::{
    Native, Point, Steps, check_interrupt, curve_runs, is_list, list, nested, real, refuse, sample,
    uniform,
};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::native::random::variates::Law;
use crate::native::statistics::quartiles_of;
use crate::native::statistics::random_variables::{arity, equation, range};
use crate::symbol::Symbol;

const BOX: &str = "boxwhisker: a list or a matrix of real data, and frequencies, expected";
const BOXES: &str = "boxwhisker: too many boxes (at most 10000)";
const WINDOW: &str = "boxwhisker: the window's ends should be real numbers";
const SCATTER: &str = "scatterplot: a matrix of rows [x, y, …] or two lists of reals expected";
const POLYGON: &str = "polygonplot: a matrix of rows [x, y, …] or two lists of reals expected";
const BOTH: &str = "polygonscatterplot: a matrix of rows [x, y, …] or two lists of reals expected";
const BATONS: &str = "batons: a matrix of rows [x, y, …] or two lists of reals expected";
const CDF: &str = "plotcdf: a law and its parameters, or real data, expected";
const PARAMETERS: &str = "plotcdf: the law's parameters should be real numbers";
const SUPPORT: &str = "plotcdf: too many support points (at most 10000)";
const EMPTY: &str = "plotcdf: the window is empty";
const RANGE: &str = "plotcdf: x = a .. b is for a continuous law";
/// giac's boxwhisker legend words: `[234881024, "", ""]`, vertical with
/// `_QUADRANT2`.
const MARK: i64 = 234_881_024;
const MARK_VERTICAL: i64 = 503_316_480;
/// giac's steps of a continuous cdf (402 samples, §15).
const STEPS: i64 = 401;

/// Whether `e` is the symbol `x`.
fn named_x(e: &Expr) -> bool {
    e.as_symbol().is_some_and(|s| s.name() == "x")
}

/// The window's ends and whether it is `x = a .. b`, taken off the end of
/// `args`; `-5 .. 5` when none is given.
fn box_window(args: &mut Vec<Expr>) -> ((Expr, Expr), bool) {
    let mut found = None;
    if args.len() > 1
        && let Some(last) = args.last()
    {
        let (lhs, rhs) = equation(last).map_or((None, last), |(l, r)| (Some(l), r));
        if let Some((a, b)) = range(rhs) {
            let vertical = lhs.is_some_and(named_x);
            found = Some(((a.clone(), b.clone()), vertical));
        }
    }
    if found.is_some() {
        args.pop();
    }
    found.unwrap_or(((Expr::from(-5), Expr::from(5)), false))
}

/// `BoxWhisker[data, …]`: giac's boxwhisker.
pub(in crate::native) fn box_whisker(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (mut args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let (window, vertical) = box_window(&mut args);
    if real(ev, &window.0).is_none() || real(ev, &window.1).is_none() {
        return refuse(ev, e, WINDOW);
    }
    let (l, f) = match args.as_slice() {
        [l] => (l, None),
        [l, f] => (l, Some(f)),
        _ => return refuse(ev, e, BOX),
    };
    if !is_list(l) || l.args().is_empty() {
        return refuse(ev, e, BOX);
    }
    let columns = matrix(l);
    if columns && l.args()[0].args().len() > MAX {
        return refuse(ev, e, BOXES);
    }
    let Some(q) = quartiles_of(ev, l, f)? else {
        return refuse(ev, e, BOX);
    };
    let rows: Vec<&[Expr]> = if columns {
        q.args().iter().map(Expr::args).collect()
    } else {
        vec![q.args()]
    };
    if rows.iter().any(|r| r.len() != 5) {
        return refuse(ev, e, BOX);
    }
    let r = draw_boxes(ev, &rows, &window, vertical, &o)?.map(|d| {
        let own = [(Symbol::AXES, Expr::from(if vertical { 2 } else { 4 }))];
        d.graphic(e, &o, None, &own)
    });
    answer(ev, e, Ok(r))
}

/// giac's boxes of the five numbers `rows` in the window `(a, b)`.
fn draw_boxes(
    ev: &mut Eval<'_>,
    rows: &[&[Expr]],
    (a, b): &(Expr, Expr),
    vertical: bool,
    o: &Options,
) -> Answer<Drawing> {
    let n = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let s = ev.eval(&((b - a) / (4 * Expr::from(n))))?;
    let mut d = Drawing::new();
    for (k, five) in rows.iter().enumerate() {
        check_interrupt(ev)?;
        let odd = 2 * i64::try_from(k).unwrap_or(0) + 1;
        let shift = odd * (b - a) / (2 * Expr::from(n));
        let c = ev.eval(&if vertical { a + shift } else { b - shift })?;
        let sides = [ev.eval(&(&c - &s))?, c.clone(), ev.eval(&(&c + &s))?];
        let colour = o.attr(k, SEGMENT);
        let drawn = (|| -> Result<(), &'static str> {
            // `(q, c + d)`, `d` the side `-s`, 0 or `s`; vertical `(c - d, q)`.
            let mut at = |q: &Expr, side: usize| {
                if vertical {
                    d.exact(ev, &sides[2 - side], q)
                } else {
                    d.exact(ev, q, &sides[side])
                }
            };
            let (min, q1, median, q3, max) = (&five[0], &five[1], &five[2], &five[3], &five[4]);
            let whisker = vec![at(min, 1)?, at(q1, 1)?];
            let corners = vec![at(q3, 0)?, at(q1, 0)?, at(q1, 2)?, at(q3, 2)?];
            let middle = vec![at(median, 0)?, at(median, 2)?];
            let upper = vec![at(q3, 1)?, at(max, 1)?];
            let mark = at(max, 1)?;
            d.items
                .push(item(Symbol::GRAPHIC_SEGMENT, SEGMENT, "", whisker));
            if colour != SEGMENT {
                d.items.push(polygon(colour | FILL, "", corners.clone()));
            }
            d.items.push(polygon(SEGMENT, "", corners));
            d.items
                .push(item(Symbol::GRAPHIC_SEGMENT, SEGMENT, "", middle));
            d.items
                .push(item(Symbol::GRAPHIC_SEGMENT, SEGMENT, "", upper));
            if k == 0 {
                let word = if vertical { MARK_VERTICAL } else { MARK };
                d.items
                    .push(item(Symbol::GRAPHIC_POINT, word, o.legend(0), vec![mark]));
            }
            Ok(())
        })();
        if let Err(why) = drawn {
            return Ok(Err(why));
        }
    }
    Ok(Ok(d))
}

/// Sorts `rows` by `key`, stably: as rationals when every key is one, else
/// as doubles.
pub(super) fn sort_on<T>(ev: &Eval<'_>, rows: &mut [T], key: impl Fn(&T) -> &Expr) {
    if rows.iter().all(|r| key(r).to_rational().is_some()) {
        rows.sort_by_key(|r| key(r).to_rational());
    } else {
        rows.sort_by(|p, q| {
            let (x, y) = (real(ev, key(p)), real(ev, key(q)));
            x.unwrap_or(0.0).total_cmp(&y.unwrap_or(0.0))
        });
    }
}

/// What a series command draws per `y` column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Series {
    Points,
    Polygon,
    Both,
    Batons,
}

/// The rows `[x, y1, …]` of a matrix of at least two columns or of two
/// lists, every entry real; `None` otherwise.
pub(super) fn series_rows(ev: &Eval<'_>, args: &[Expr]) -> Option<Vec<Vec<Expr>>> {
    let rows: Vec<Vec<Expr>> = match args {
        [m] if matrix(m) && m.args()[0].args().len() >= 2 => {
            m.args().iter().map(|r| r.args().to_vec()).collect()
        }
        [x, y]
            if is_list(x)
                && is_list(y)
                && !x.args().is_empty()
                && x.args().len() == y.args().len() =>
        {
            x.args()
                .iter()
                .zip(y.args())
                .map(|(a, b)| vec![a.clone(), b.clone()])
                .collect()
        }
        _ => return None,
    };
    rows.iter()
        .flatten()
        .all(|v| real(ev, v).is_some())
        .then_some(rows)
}

/// giac's `scatterplot` in its modes.
fn series(ev: &mut Eval<'_>, e: &Expr, kind: Series, why: &'static str) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let Some(mut rows) = series_rows(ev, &args) else {
        return refuse(ev, e, why);
    };
    sort_on(ev, &mut rows, |r| &r[0]);
    let columns = rows[0].len() - 1;
    let mut d = Drawing::new();
    for j in 0..columns {
        // giac's `j <= FL_WHITE ? j - 1 : j` for its column `j + 1`.
        let index = if j < 255 { j } else { j + 1 };
        let default = if columns == 1 {
            SEGMENT
        } else {
            i64::try_from(index).unwrap_or(0)
        };
        let word = o.attr(j, default);
        let legend = o.legend(j);
        let mut run = Vec::with_capacity(rows.len());
        for (i, r) in rows.iter().enumerate() {
            check_interrupt(ev)?;
            let p = match d.exact(ev, &r[0], &r[j + 1]) {
                Ok(p) => p,
                Err(why) => return refuse(ev, e, why),
            };
            match kind {
                Series::Batons => {
                    let foot = match d.exact(ev, &r[0], &Expr::from(0)) {
                        Ok(foot) => foot,
                        Err(why) => return refuse(ev, e, why),
                    };
                    d.items.push(item(
                        Symbol::GRAPHIC_SEGMENT,
                        word,
                        legend,
                        vec![foot, p.clone()],
                    ));
                }
                Series::Points | Series::Both => {
                    let first = if kind == Series::Points && i == 0 {
                        legend
                    } else {
                        ""
                    };
                    d.items
                        .push(item(Symbol::GRAPHIC_POINT, word, first, vec![p.clone()]));
                }
                Series::Polygon => {}
            }
            run.push(p);
        }
        if matches!(kind, Series::Polygon | Series::Both) {
            d.items.push(curve(word, legend, run));
        }
    }
    Ok(Some(d.graphic(e, &o, None, &[])))
}

/// `GraphicCurve[word, legend, {run}]`.
fn curve(word: i64, legend: &str, run: Vec<Expr>) -> Expr {
    Expr::call(
        Symbol::GRAPHIC_CURVE,
        [
            Expr::from(word),
            Expr::string(legend),
            list(vec![list(run)]),
        ],
    )
}

/// `ScatterPlot[m]`, `ScatterPlot[x, y]`: giac's scatterplot.
pub(in crate::native) fn scatter_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    series(ev, e, Series::Points, SCATTER)
}

/// `PolygonPlot[m]`, `PolygonPlot[x, y]`: giac's polygonplot.
pub(in crate::native) fn polygon_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    series(ev, e, Series::Polygon, POLYGON)
}

/// `PolygonScatterPlot[m]`, `PolygonScatterPlot[x, y]`: giac's
/// polygonscatterplot.
pub(in crate::native) fn polygon_scatter_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    series(ev, e, Series::Both, BOTH)
}

/// `Batons[m]`, `Batons[x, y]`: giac's batons.
pub(in crate::native) fn batons(ev: &mut Eval<'_>, e: &Expr) -> Native {
    series(ev, e, Series::Batons, BATONS)
}

/// The support of a continuous law, each infinite end at -5 or 5 (giac's
/// `distrib_support`, truncated); `None` for a discrete law or a uniform
/// law's ends that are not real.
fn continuous_window(ev: &Eval<'_>, law: Law, params: &[Expr]) -> Option<(f64, f64)> {
    match law {
        Law::Normal | Law::StudentT | Law::Cauchy => Some((-5.0, 5.0)),
        Law::Exponential | Law::ChiSquare | Law::Gamma | Law::Fisher | Law::Weibull => {
            Some((0.0, 5.0))
        }
        Law::Beta => Some((0.0, 1.0)),
        Law::Uniform => Some((real(ev, params.first()?)?, real(ev, params.get(1)?)?)),
        Law::Binomial | Law::Poisson | Law::Geometric | Law::NegativeBinomial => None,
    }
}

/// `x = a .. b` taken out of `args`, its ends as doubles; `Err` when its
/// ends are not real.
fn x_window(ev: &Eval<'_>, args: &mut Vec<Expr>) -> Result<Option<(f64, f64)>, &'static str> {
    let Some(k) = args
        .iter()
        .position(|a| equation(a).is_some_and(|(l, r)| named_x(l) && range(r).is_some()))
    else {
        return Ok(None);
    };
    let w = args.remove(k);
    let ends = equation(&w).and_then(|(_, r)| range(r));
    match ends.map(|(a, b)| (real(ev, a), real(ev, b))) {
        Some((Some(a), Some(b))) => Ok(Some((a, b))),
        _ => Err(EMPTY),
    }
}

/// `PlotCdf[law, params…]`, `PlotCdf[data]`: giac's plotcdf.
pub(in crate::native) fn plot_cdf(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (mut args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let given = match x_window(ev, &mut args) {
        Ok(w) => w,
        Err(why) => return refuse(ev, e, why),
    };
    let word = o.attr(0, SEGMENT);
    let r = if let Some((law, params)) = law_of(&args) {
        if params.len() != arity(law) {
            return refuse(ev, e, CDF);
        }
        if params.iter().any(|p| real(ev, p).is_none()) {
            return refuse(ev, e, PARAMETERS);
        }
        match continuous_window(ev, law, &params) {
            Some(window) => continuous(ev, law, &params, given.unwrap_or(window))?,
            None if given.is_some() => Err(RANGE),
            None => discrete(ev, law, &params)?,
        }
    } else {
        if given.is_some() {
            return refuse(ev, e, RANGE);
        }
        match args.as_slice() {
            [l] => data_cdf(ev, l)?,
            _ => Err(CDF),
        }
    };
    let r = r.map(|(mut d, run): (Drawing, Vec<Expr>)| {
        d.items.push(Expr::call(
            Symbol::GRAPHIC_CURVE,
            [Expr::from(word), Expr::string(o.legend(0)), list(run)],
        ));
        d.graphic(e, &o, None, &[])
    });
    answer(ev, e, Ok(r))
}

/// A continuous law's cdf on `(lo, hi)`: the drawing and the curve's runs.
fn continuous(
    ev: &mut Eval<'_>,
    law: Law,
    params: &[Expr],
    (lo, hi): (f64, f64),
) -> Answer<(Drawing, Vec<Expr>)> {
    if lo >= hi {
        return Ok(Err(EMPTY));
    }
    let xs = match uniform(lo, hi, Steps::N(STEPS)) {
        Ok(xs) => xs,
        Err(why) => return Ok(Err(why)),
    };
    let var = Expr::symbol("PlotCdf$x");
    let mut call = params.to_vec();
    call.push(var.clone());
    let f = ev.eval(&Expr::call(law.cumulative(), call))?;
    let mut curve = Vec::with_capacity(xs.len());
    for x in xs {
        curve.push(Point {
            x,
            y: sample(ev, &f, &var, x)?,
        });
    }
    let mut d = Drawing::new();
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in &curve {
        if let Some(y) = p.y64() {
            d.keep(p.x, y);
            (low, high) = (low.min(y), high.max(y));
        }
    }
    let height = if high > low { high - low } else { 1.0 };
    let runs = curve_runs(ev, &f, &var, &curve, height, false)?;
    Ok(Ok((d, runs)))
}

/// A discrete law's step polyline over giac's window: one run.
fn discrete(ev: &mut Eval<'_>, law: Law, params: &[Expr]) -> Answer<(Drawing, Vec<Expr>)> {
    let Some((first, last)) = support(law, params) else {
        return Ok(Err(PARAMETERS));
    };
    if last - first >= MAX_SPAN {
        return Ok(Err(SUPPORT));
    }
    let mut d = Drawing::new();
    let mut run = Vec::new();
    let mut previous: Option<Expr> = None;
    for k in first..=last {
        check_interrupt(ev)?;
        let mut call = params.to_vec();
        call.push(Expr::from(k));
        let y = ev.eval(&Expr::call(law.cumulative(), call))?;
        let k = Expr::from(k);
        let points = previous
            .iter()
            .chain([&y])
            .map(|v| d.exact(ev, &k, v))
            .collect::<Result<Vec<_>, _>>();
        match points {
            Ok(p) => run.extend(p),
            Err(_) => return Ok(Err(PARAMETERS)),
        }
        previous = Some(y);
    }
    Ok(Ok((d, vec![list(run)])))
}

/// `[value, weight]` pairs of data: a list (weights 1), or a matrix of
/// two columns (or two rows), an interval at its midpoint; every value
/// real, every weight real and not negative.
fn weighted(ev: &mut Eval<'_>, l: &Expr) -> Result<Option<Vec<(Expr, Expr)>>, EvalError> {
    if !is_list(l) || l.args().is_empty() {
        return Ok(None);
    }
    let pairs: Vec<(Expr, Expr)> = if matrix(l) {
        let rows = l.args();
        if rows[0].args().len() == 2 {
            rows.iter()
                .map(|r| (r.args()[0].clone(), r.args()[1].clone()))
                .collect()
        } else if rows.len() == 2 {
            rows[0]
                .args()
                .iter()
                .cloned()
                .zip(rows[1].args().iter().cloned())
                .collect()
        } else {
            return Ok(None);
        }
    } else if l.args().iter().any(is_list) {
        return Ok(None);
    } else {
        l.args()
            .iter()
            .map(|x| (x.clone(), Expr::from(1)))
            .collect()
    };
    let mut out = Vec::with_capacity(pairs.len());
    for (v, w) in pairs {
        check_interrupt(ev)?;
        let v = match range(&v) {
            Some((a, b)) => ev.eval(&((a + b) / 2))?,
            None => v,
        };
        if real(ev, &v).is_none() || !real(ev, &w).is_some_and(|w| w >= 0.0) {
            return Ok(None);
        }
        out.push((v, w));
    }
    Ok(Some(out))
}

/// The data's cumulated frequencies as an open polyline: one run.
fn data_cdf(ev: &mut Eval<'_>, l: &Expr) -> Answer<(Drawing, Vec<Expr>)> {
    let Some(mut pairs) = weighted(ev, l)? else {
        return Ok(Err(CDF));
    };
    sort_on(ev, &mut pairs, |p| &p.0);
    let total = ev.eval(&Expr::call(
        Symbol::PLUS,
        pairs.iter().map(|p| p.1.clone()).collect::<Vec<_>>(),
    ))?;
    if !real(ev, &total).is_some_and(|t| t > 0.0) {
        return Ok(Err(CDF));
    }
    let mut d = Drawing::new();
    let mut run = Vec::with_capacity(2 * pairs.len());
    let mut before = Expr::from(0);
    for (v, w) in &pairs {
        check_interrupt(ev)?;
        let low = ev.eval(&(&before / &total))?;
        before = ev.eval(&(&before + w))?;
        let high = ev.eval(&(&before / &total))?;
        for y in [&low, &high] {
            match d.exact(ev, v, y) {
                Ok(p) => run.push(p),
                Err(why) => return Ok(Err(why)),
            }
        }
    }
    Ok(Ok((d, vec![list(run)])))
}
