//! Statistics plots (CAS-734, CAS-DOC-63 §15.1-§15.3, §15.8, §16): giac's
//! `histogram` (misc.cc:4740-5036), `bar_plot` (`barplot`, :5479-5600) and
//! `pie` (giac's `camembert`, :5603-5706), as the function plots' inert
//! `Graphic[command, view, items]` ([`super`]).
//!
//! histogram: every form becomes rows `(a, b, h)`, one bar each, then one
//! drawing routine. Heights and classes are giac's doubles (C0085): data
//! (classes from 0, width 1), `data, a, w`, `data, nc` (from the minimum,
//! width `(max - min)*(1 + 1e-12)/nc`) count the sorted values below each
//! class's end, height `count/(n w)` (the count with the `barplot` word);
//! `[[v, count], …]`, `[[v, count], …], a`, `values, counts` take giac's
//! `centres2intervalles`, `[[a .. b, count], …]` as given, height
//! `1/(b - a)*count/n`; a discrete law `law, params` (or its object:
//! binomial `0 .. n`, poisson and negbinomial `0 .. 5`, geometric
//! `1 .. 10`, giac's supports) bars `k - 0.5 .. k + 0.5` at `P(k)`. Items
//! per drawn bar, giac's order: the filled polygon (giac's `FL_DARK1` 47 or
//! the given colour, with the fill bit), its left edge, its top, and, when
//! the previous bar was higher, the connector (data: `(a, h)` to the
//! previous `(b, h)`; law: `(a, h_prev)` to `(a, h)`), segments at 56; an
//! empty class draws nothing and breaks the connector (not the law's);
//! after the last bar its right edge. View `gl_y = 0 .. 1.15 max h`,
//! `axes = 3`.
//!
//! `bar_plot`: a list, or a matrix read by giac's `read_camembert_args`
//! (names and one row of values, or a names row and one row per group,
//! each may start with a title string). Bar `i` of group `j` a filled
//! rectangle of width 0.75 (`width = w` in `]0, 1]`, or a trailing number)
//! centred at `(s - 0.25) j + i - 1`, word 56 with the fill bit, then its
//! name as text at the right top corner raised by 2% of the largest value
//! (word `_POINT_INVISIBLE | _QUADRANT2`); a numeric name places the bar
//! at its value, unlabelled. A title: text below the group by 10% of the
//! largest value. View `axes = 2` when a name is not a number.
//!
//! pie: the same tables; one pie per row of values at giac's centres.
//! Sector `k` a `GraphicArc[FILL | k mod 7, "", centre, 1, a0, a1]`, the
//! angles doubles of the exact `2 pi (sum before)/S`, `2 pi (sum through
//! k)/S`, then its label `name: p%` (`p` the share at `%.4g`) at the
//! centre plus `exp(i mid)`, word `_POINT_INVISIBLE` and giac's quadrant
//! of the exact middle angle. A zero value draws nothing (its colour index
//! still counts); a negative one is refused. View `axes = 0, gl_ortho =
//! 1`.
//!
//! `gl_x`, and `gl_y` where giac sets none: the extent of every item's points
//! (arcs by their sectors' bounding boxes) widened by 5% each side
//! (§15.8). Caps (§16): at most 10000 classes, support points, bars or
//! sectors per call; the interrupt is checked per bar and sector.

use cas_num::{Complex, Integer, Rational};

use super::area::polygon;
use super::lines::{item, widen, z};
use super::options::{self, Options};
use super::{Native, check_interrupt, double, is, is_list, list, nested, real, refuse};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::native::leftovers_three::printf_g;
use crate::native::random::variates::Law;
use crate::native::statistics::random_variables::{
    Name, Variable, arity, equation, name, range, variable,
};
use crate::symbol::Symbol;

pub(super) const NESTED: &str = "plot: a plot inside a plot";
const HISTOGRAM: &str = "histogram: data, classes or a discrete law expected";
const DATA: &str = "histogram: the data should be real numbers";
const CLASSES: &str = "histogram: too many classes (at most 10000)";
const LAW: &str = "histogram: binomial, negbinomial, poisson or geometric expected";
const PARAMETERS: &str = "histogram: the law's parameters should be numbers";
const BAR_PLOT: &str = "bar_plot: a list or a matrix of names and values expected";
const BARS: &str = "bar_plot: too many bars (at most 10000)";
const WIDTH: &str = "bar_plot: the width should be in ]0, 1]";
const PIE: &str = "pie: a list or a matrix of names and values expected";
const SECTORS: &str = "pie: too many sectors (at most 10000)";
const NEGATIVE: &str = "pie: negative value encountered";
const ZERO: &str = "pie: the values should not all be 0";
pub(super) const POINT: &str = "plot: a point is not finite";
/// Classes, support points, bars and sectors per call (§16).
pub(super) const MAX: usize = 10000;
/// giac's `_FILL_POLYGON`, `_POINT_INVISIBLE` and quadrants.
pub(super) const FILL: i64 = 1 << 30;
const INVISIBLE: i64 = 1 << 27;
const QUADRANT2: i64 = 1 << 28;
const QUADRANT3: i64 = 2 << 28;
const QUADRANT4: i64 = 3 << 28;
/// giac's segment word and `FL_DARK1`.
pub(super) const SEGMENT: i64 = 56;
const DARK: i64 = 47;

/// Bars `(a, b, h)`.
type Rows = Vec<(f64, f64, f64)>;

/// A result, or the reason to refuse the call, or an evaluation error.
pub(super) type Answer<T> = Result<Result<T, &'static str>, EvalError>;

/// Classes `(a, b)` with their counts.
type Classes = Vec<((f64, f64), f64)>;

/// A count as a double.
fn float(k: usize) -> f64 {
    f64::from(u32::try_from(k).unwrap_or(u32::MAX))
}

/// The points drawn and their extent.
pub(super) struct Drawing {
    pub(super) items: Vec<Expr>,
    x: (f64, f64),
    y: (f64, f64),
}

impl Drawing {
    pub(super) fn new() -> Drawing {
        Drawing {
            items: Vec::new(),
            x: (f64::INFINITY, f64::NEG_INFINITY),
            y: (f64::INFINITY, f64::NEG_INFINITY),
        }
    }

    /// `(x, y)` kept in the extent.
    pub(super) fn keep(&mut self, x: f64, y: f64) {
        self.x = (self.x.0.min(x), self.x.1.max(x));
        self.y = (self.y.0.min(y), self.y.1.max(y));
    }

    /// `x + i*y`, kept in the extent.
    pub(super) fn at(&mut self, x: f64, y: f64) -> Result<Expr, &'static str> {
        self.keep(x, y);
        z(x, y).ok_or(POINT)
    }

    /// The numbers `x + i*y`, kept in the extent: exact when both are
    /// rationals, else a machine ball (CAS-735).
    pub(super) fn exact(
        &mut self,
        ev: &Eval<'_>,
        x: &Expr,
        y: &Expr,
    ) -> Result<Expr, &'static str> {
        let (Some(fx), Some(fy)) = (real(ev, x), real(ev, y)) else {
            return Err(POINT);
        };
        if let (Some(qx), Some(qy)) = (x.to_rational(), y.to_rational()) {
            self.keep(fx, fy);
            return Ok(Expr::from(Complex::new(qx, qy)));
        }
        self.at(fx, fy)
    }

    fn segment(&mut self, a: (f64, f64), b: (f64, f64)) -> Result<(), &'static str> {
        let points = vec![self.at(a.0, a.1)?, self.at(b.0, b.1)?];
        self.items
            .push(item(Symbol::GRAPHIC_SEGMENT, SEGMENT, "", points));
        Ok(())
    }

    fn text(&mut self, attr: i64, s: &str, x: f64, y: f64) -> Result<(), &'static str> {
        let p = self.at(x, y)?;
        self.items.push(Expr::call(
            Symbol::GRAPHIC_TEXT,
            [Expr::from(attr), Expr::string(s), p],
        ));
        Ok(())
    }

    /// The extent widened by 5% each side (§15.8).
    fn window(&self) -> ((f64, f64), (f64, f64)) {
        let side = |(a, b): (f64, f64)| if a <= b { widen(a, b) } else { widen(0.0, 0.0) };
        (side(self.x), side(self.y))
    }

    pub(super) fn graphic(
        self,
        e: &Expr,
        o: &Options,
        y: Option<(f64, f64)>,
        own: &[(Symbol, Expr)],
    ) -> Expr {
        let (wx, wy) = self.window();
        let view = o.view(
            options::ends(o.gl_x.as_ref(), wx),
            options::ends(o.gl_y.as_ref(), y.unwrap_or(wy)),
            own,
        );
        Expr::call(Symbol::GRAPHIC, [e.clone(), view, list(self.items)])
    }
}

/// The call, refused with `why`, or its answer.
pub(super) fn answer(ev: &mut Eval<'_>, e: &Expr, r: Answer<Expr>) -> Native {
    match r? {
        Ok(g) => Ok(Some(g)),
        Err(why) => refuse(ev, e, why),
    }
}

/// The bars `(a, b, h)` drawn in giac's order; the largest height.
fn bars(
    ev: &Eval<'_>,
    d: &mut Drawing,
    rows: &[(f64, f64, f64)],
    law: bool,
    word: i64,
) -> Answer<f64> {
    let mut highest = 0.0_f64;
    let mut last: Option<(f64, f64)> = None;
    for &(a, b, h) in rows {
        check_interrupt(ev)?;
        if !law && h <= 0.0 {
            last = None;
            continue;
        }
        highest = highest.max(h);
        let corners = [(a, 0.0), (b, 0.0), (b, h), (a, h)];
        let mut vertices = Vec::with_capacity(4);
        for (x, y) in corners {
            match d.at(x, y) {
                Ok(p) => vertices.push(p),
                Err(why) => return Ok(Err(why)),
            }
        }
        d.items.push(polygon(word, "", vertices));
        let mut drawn = d.segment((a, 0.0), (a, h)).and(d.segment((a, h), (b, h)));
        if let Some((pb, ph)) = last
            && ph > h
        {
            drawn = drawn.and(if law {
                d.segment((a, ph), (a, h))
            } else {
                d.segment((a, h), (pb, ph))
            });
        }
        if let Err(why) = drawn {
            return Ok(Err(why));
        }
        last = Some((b, h));
    }
    if let Some((b, h)) = last
        && let Err(why) = d.segment((b, 0.0), (b, h))
    {
        return Ok(Err(why));
    }
    Ok(Ok(highest))
}

/// giac's `centres2intervalles`: the classes around `centres`, from
/// `start` or half a gap before the first.
fn intervals(centres: &[f64], start: Option<f64>) -> Option<Vec<(f64, f64)>> {
    let [d0, d1, ..] = centres else {
        return None;
    };
    let mut from = start
        .filter(|s| *s > -1e307)
        .unwrap_or(d0 + (d0 - d1) / 2.0);
    let mut out = Vec::with_capacity(centres.len());
    for (k, &middle) in centres.iter().enumerate() {
        let to = centres
            .get(k + 1)
            .map_or(middle + (middle - from), |next| (middle + next) / 2.0);
        if to <= from {
            return None;
        }
        out.push((from, to));
        from = to;
    }
    Some(out)
}

/// Rows `[class, count]`: heights `1/(b - a)*count/n` (giac's matrix
/// form).
fn class_rows(classes: &[((f64, f64), f64)]) -> Result<Rows, &'static str> {
    if classes.len() > MAX {
        return Err(CLASSES);
    }
    let n: f64 = classes.iter().map(|c| c.1).sum();
    let (Some(first), Some(last)) = (classes.first(), classes.last()) else {
        return Err(HISTOGRAM);
    };
    if first.0.0 >= last.0.1 || n <= 0.0 {
        return Err(HISTOGRAM);
    }
    Ok(classes
        .iter()
        .map(|&((a, b), c)| (a, b, 1.0 / (b - a) * c / n))
        .collect())
}

/// Sorted data counted in classes `start + k w` (giac's `histogram`).
fn data_rows(w1: &[f64], start: f64, size: f64, normalize: bool) -> Result<Rows, &'static str> {
    let (Some(&lo), Some(&hi)) = (w1.first(), w1.last()) else {
        return Err(DATA);
    };
    if !(size > 0.0 && size.is_finite()) {
        return Err(HISTOGRAM);
    }
    let first = ((lo - start) / size).floor();
    let last = ((hi - start) / size).floor();
    if !first.is_finite() || !last.is_finite() {
        return Err(HISTOGRAM);
    }
    if last - first >= float(MAX) {
        return Err(CLASSES);
    }
    let s = float(w1.len());
    let mut rows = Vec::new();
    let (mut k, mut it) = (first, 0);
    while k <= last {
        let min_class = k * size + start;
        let max_class = min_class + size;
        let mut count = 0.0;
        while it < w1.len() && w1[it] < max_class {
            it += 1;
            count += 1.0;
        }
        if normalize {
            count /= s * size;
        }
        rows.push((min_class, max_class, count));
        k += 1.0;
    }
    Ok(rows)
}

/// The values of a list as sorted doubles; a column matrix read as its
/// column.
fn values(ev: &Eval<'_>, l: &Expr) -> Result<Vec<f64>, &'static str> {
    let mut w = l
        .args()
        .iter()
        .map(|x| match x.args() {
            [y] if is_list(x) => real(ev, y),
            _ => real(ev, x),
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(DATA)?;
    w.sort_by(f64::total_cmp);
    Ok(w)
}

/// Whether `e` is a non-empty list of lists of one length.
pub(super) fn matrix(e: &Expr) -> bool {
    is_list(e)
        && e.args()
            .first()
            .is_some_and(|r| is_list(r) && !r.args().is_empty())
        && e.args()
            .iter()
            .all(|r| is_list(r) && r.args().len() == e.args()[0].args().len())
}

/// `[[v, count], …]` (or `[[a .. b, count], …]` when `intervals_given`)
/// as classes and counts.
fn pairs(
    ev: &Eval<'_>,
    rows: &[(&Expr, &Expr)],
    start: Option<f64>,
) -> Result<Classes, &'static str> {
    let counts = rows
        .iter()
        .map(|r| real(ev, r.1))
        .collect::<Option<Vec<_>>>()
        .ok_or(DATA)?;
    let classes = if range(rows[0].0).is_some() && start.is_none() {
        rows.iter()
            .map(|r| {
                let (a, b) = range(r.0)?;
                Some((real(ev, a)?, real(ev, b)?))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(DATA)?
    } else {
        let centres = rows
            .iter()
            .map(|r| real(ev, r.0))
            .collect::<Option<Vec<_>>>()
            .ok_or(DATA)?;
        intervals(&centres, start).ok_or(HISTOGRAM)?
    };
    Ok(classes.into_iter().zip(counts).collect())
}

/// The rows of a 2-column matrix.
fn two_columns(m: &Expr) -> Result<Vec<(&Expr, &Expr)>, &'static str> {
    m.args()
        .iter()
        .map(|r| match r.args() {
            [a, b] => Ok((a, b)),
            _ => Err(HISTOGRAM),
        })
        .collect()
}

/// A discrete law and its parameters: `law, params…` or its object.
pub(super) fn law_of(args: &[Expr]) -> Option<(Law, Vec<Expr>)> {
    if let [object] = args
        && let Some(Variable::Law(law, ps)) = variable(object)
    {
        return Some((law, ps.to_vec()));
    }
    match name(args.first()?)? {
        Name::Law(law) => Some((law, args[1..].to_vec())),
        Name::Multinomial => None,
    }
}

/// Support points of a discrete law, past its first (§16).
pub(super) const MAX_SPAN: i64 = 10000;

/// giac's window of a discrete law (`distrib_support`, moyal.cc:3791):
/// binomial `0 .. n`, poisson and negbinomial `0 .. 5`, geometric `1 ..
/// 10`; `None` for another law, or a binomial `n` that is not a positive
/// integer.
pub(super) fn support(law: Law, params: &[Expr]) -> Option<(i64, i64)> {
    match law {
        Law::Binomial => params.first()?.as_i64().filter(|n| *n > 0).map(|n| (0, n)),
        Law::NegativeBinomial | Law::Poisson => Some((0, 5)),
        Law::Geometric => Some((1, 10)),
        _ => None,
    }
}

/// giac's law form: bars `k ± 0.5` at `P(k)` over its support.
fn law_rows(ev: &mut Eval<'_>, law: Law, params: &[Expr]) -> Answer<Rows> {
    if params.len() != arity(law) {
        return Ok(Err(HISTOGRAM));
    }
    let mass = match law {
        Law::Binomial => Symbol::BINOMIAL,
        Law::NegativeBinomial => Symbol::NEGATIVE_BINOMIAL_PDF,
        Law::Poisson => Symbol::POISSON_PDF,
        Law::Geometric => Symbol::GEOMETRIC_PDF,
        _ => return Ok(Err(LAW)),
    };
    let Some((first, last)) = support(law, params) else {
        return Ok(Err(HISTOGRAM));
    };
    if last - first >= MAX_SPAN {
        return Ok(Err(CLASSES));
    }
    let mut rows = Vec::new();
    for k in first..=last {
        let k = i32::try_from(k).unwrap_or(0);
        check_interrupt(ev)?;
        let mut args = params.to_vec();
        args.push(Expr::from(i64::from(k)));
        let p = ev.eval(&Expr::call(mass, args))?;
        let Some(p) = real(ev, &p) else {
            return Ok(Err(PARAMETERS));
        };
        let k = f64::from(k);
        rows.push((k - 0.5, k + 0.5, p));
    }
    Ok(Ok(rows))
}

/// The rows of a histogram's arguments.
fn histogram_rows(ev: &mut Eval<'_>, args: &[Expr], normalize: bool) -> Answer<(Rows, bool)> {
    if let Some((law, params)) = law_of(args) {
        return Ok(law_rows(ev, law, &params)?.map(|r| (r, true)));
    }
    let r = (|| {
        let [data, rest @ ..] = args else {
            return Err(HISTOGRAM);
        };
        if !is_list(data) || data.args().is_empty() {
            return Err(HISTOGRAM);
        }
        let a1 = rest.first().and_then(|a| real(ev, a));
        let is_pairs = matrix(data) && data.args()[0].args().len() == 2;
        match rest {
            [] if is_pairs => class_rows(&pairs(ev, &two_columns(data)?, None)?),
            [] => data_rows(&values(ev, data)?, 0.0, 1.0, normalize),
            [_, ..] if is_pairs && a1.is_some() => class_rows(&pairs(ev, &two_columns(data)?, a1)?),
            [_, w] => {
                let (a, w) = (a1.ok_or(HISTOGRAM)?, real(ev, w).ok_or(HISTOGRAM)?);
                data_rows(&values(ev, data)?, a, w, normalize)
            }
            [nc] if nc.as_i64().is_some_and(|n| n > 0) => {
                let w1 = values(ev, data)?;
                let (Some(&lo), Some(&hi)) = (w1.first(), w1.last()) else {
                    return Err(HISTOGRAM);
                };
                if w1.len() < 2 {
                    return Err(HISTOGRAM);
                }
                let nc = nc.as_i64().unwrap_or(1);
                let nc = f64::from(i32::try_from(nc).map_err(|_| CLASSES)?);
                data_rows(&w1, lo, ((hi - lo) * (1.0 + 1e-12)) / nc, normalize)
            }
            [counts] if is_list(counts) && counts.args().len() == data.args().len() => {
                let rows: Vec<(&Expr, &Expr)> = data.args().iter().zip(counts.args()).collect();
                class_rows(&pairs(ev, &rows, None)?)
            }
            _ => Err(HISTOGRAM),
        }
    })();
    Ok(r.map(|r| (r, false)))
}

/// `Histogram[data, …]`: giac's histogram.
pub(in crate::native) fn histogram(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let mut given = e.args().to_vec();
    let counts = given
        .iter()
        .position(|a| is(a, Symbol::BAR_PLOT, "barplot") || is(a, Symbol::BAR_PLOT, "bar_plot"));
    if let Some(k) = counts {
        given.remove(k);
    }
    let (args, o) = match options::read(ev, &given) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let rows = match histogram_rows(ev, &args, counts.is_none())? {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let word = o.attr(0, DARK) | FILL;
    let mut d = Drawing::new();
    let r = bars(ev, &mut d, &rows.0, rows.1, word)?.map(|highest| {
        let own = [(Symbol::AXES, Expr::from(3))];
        d.graphic(e, &o, Some((0.0, 1.15 * highest)), &own)
    });
    answer(ev, e, Ok(r))
}

/// giac's `read_camembert_args`: per group its values (a title string
/// first or not), and the names.
#[derive(Debug)]
struct Table {
    groups: Vec<Vec<Expr>>,
    names: Vec<Expr>,
}

fn table(data: &Expr, why: &'static str) -> Result<Table, &'static str> {
    if !is_list(data) || data.args().is_empty() {
        return Err(why);
    }
    if !data.args().iter().any(is_list) {
        let n = data.args().len();
        return Ok(Table {
            groups: vec![data.args().to_vec()],
            names: vec![Expr::string(""); n],
        });
    }
    if !matrix(data) {
        return Err(why);
    }
    let mut rows: Vec<Vec<Expr>> = data.args().iter().map(|r| r.args().to_vec()).collect();
    if rows.len() != 2 {
        let c = rows[0].len();
        rows = (0..c)
            .map(|j| rows.iter().map(|r| r[j].clone()).collect())
            .collect();
    }
    match rows.len() {
        0 | 1 => Err(why),
        2 => {
            let (mut names, mut values) = (rows[0].clone(), rows[1].clone());
            if values[0].as_str().is_some() {
                std::mem::swap(&mut names, &mut values);
            }
            Ok(Table {
                groups: vec![values],
                names,
            })
        }
        _ => {
            let names = rows.remove(0);
            if names.len() < 2 || names[1].as_str().is_none() {
                return Err(why);
            }
            Ok(Table {
                groups: rows,
                names,
            })
        }
    }
}

/// A name as giac's `gen2string` prints it.
fn text_of(ev: &Eval<'_>, e: &Expr) -> String {
    if let Some(s) = e.as_str() {
        s.to_owned()
    } else if let Some(q) = e.to_rational() {
        q.to_string()
    } else if let Some(x) = real(ev, e) {
        printf_g(x, 12, false)
    } else if let Some(s) = e.as_symbol() {
        s.name().to_owned()
    } else {
        String::new()
    }
}

/// A group's values after its title, as doubles.
fn reals_after(ev: &Eval<'_>, group: &[Expr], why: &'static str) -> Result<Vec<f64>, &'static str> {
    let skip = usize::from(group.first().is_some_and(|g| g.as_str().is_some()));
    group[skip..]
        .iter()
        .map(|x| real(ev, x))
        .collect::<Option<Vec<_>>>()
        .ok_or(why)
}

/// `BarPlot[data]`: giac's `bar_plot`.
pub(in crate::native) fn bar_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (mut args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let mut width = 0.75;
    if args.len() > 1
        && is_list(&args[0])
        && let Some(w) = args
            .last()
            .filter(|a| !is_list(a))
            .and_then(|a| real(ev, a))
    {
        width = w;
        args.pop();
    }
    let mut kept = Vec::with_capacity(args.len());
    for a in args {
        match equation(&a) {
            Some((lhs, rhs))
                if is(lhs, Symbol::LENGTH, "size")
                    || lhs.as_symbol().is_some_and(|s| s.name() == "width") =>
            {
                match real(ev, rhs).filter(|w| *w > 0.0 && *w <= 1.0) {
                    Some(w) => width = w,
                    None => return refuse(ev, e, WIDTH),
                }
            }
            _ => kept.push(a),
        }
    }
    let [data] = kept.as_slice() else {
        return refuse(ev, e, BAR_PLOT);
    };
    let r = draw_bars(ev, data, &o, width / 2.0)?.map(|(d, axes)| {
        let own = if axes {
            vec![(Symbol::AXES, Expr::from(2))]
        } else {
            vec![]
        };
        d.graphic(e, &o, None, &own)
    });
    answer(ev, e, Ok(r))
}

/// giac's bars of a table (its `HAVE_LIBFLTK` layout), and whether a name
/// is not a number.
fn draw_bars(ev: &Eval<'_>, data: &Expr, o: &Options, half: f64) -> Answer<(Drawing, bool)> {
    let t = match table(data, BAR_PLOT) {
        Ok(t) => t,
        Err(why) => return Ok(Err(why)),
    };
    let s = t.groups[0].len();
    if t.groups.len().saturating_mul(s) > MAX {
        return Ok(Err(BARS));
    }
    let numbers = t.names.iter().map(|n| real(ev, n)).collect::<Vec<_>>();
    let axes = numbers.iter().any(Option::is_none);
    let mut all = Vec::new();
    for g in &t.groups {
        match reals_after(ev, g, BAR_PLOT) {
            Ok(v) => all.extend(v),
            Err(why) => return Ok(Err(why)),
        }
    }
    let (dsc, padding) = match all.iter().copied().reduce(f64::max) {
        Some(m) if m >= 0.0 => (m * 0.1, m * 0.02),
        _ => (2.0, 0.0),
    };
    let mut d = Drawing::new();
    for (j, g) in t.groups.iter().enumerate() {
        let xy = (float(s) - 0.25) * float(j);
        let mut i = 0;
        if let Some(title) = g[0].as_str() {
            if let Err(why) = d.text(INVISIBLE, title, xy - half, -dsc) {
                return Ok(Err(why));
            }
            i = 1;
        }
        for (ci, value) in g[i..].iter().enumerate() {
            check_interrupt(ev)?;
            let i = i + ci;
            let Some(v) = real(ev, value) else {
                return Ok(Err(BAR_PLOT));
            };
            let (x, label, k) = match numbers[i] {
                Some(x) => (x, false, i),
                None => (xy + float(i) - 1.0, true, ci),
            };
            let corners = [
                (x + half, v),
                (x + half, 0.0),
                (x - half, 0.0),
                (x - half, v),
            ];
            let mut vertices = Vec::with_capacity(4);
            for (px, py) in corners {
                match d.at(px, py) {
                    Ok(p) => vertices.push(p),
                    Err(why) => return Ok(Err(why)),
                }
            }
            d.items
                .push(polygon(o.attr(k, SEGMENT | FILL) | FILL, "", vertices));
            if label {
                let text = text_of(ev, &t.names[i]);
                if let Err(why) = d.text(INVISIBLE | QUADRANT2, &text, x + half, v + padding) {
                    return Ok(Err(why));
                }
            }
        }
    }
    Ok(Ok((d, axes)))
}

/// giac's quadrant of the middle angle `2 pi t`.
fn quadrant(ev: &Eval<'_>, t: &Expr) -> i64 {
    let within = |k: i32| match t.to_rational() {
        Some(q) => q <= Rational::new(Integer::from(k), Integer::from(4)),
        None => real(ev, t).is_some_and(|x| x <= f64::from(k) / 4.0),
    };
    if within(1) {
        0
    } else if within(2) {
        QUADRANT2
    } else if within(3) {
        QUADRANT3
    } else {
        QUADRANT4
    }
}

/// `Pie[data]`: giac's camembert.
pub(in crate::native) fn pie(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let [data] = args.as_slice() else {
        return refuse(ev, e, PIE);
    };
    let r = draw_pies(ev, data)?.map(|d| {
        let own = [
            (Symbol::AXES, Expr::from(0)),
            (Symbol::GL_ORTHO, Expr::from(1)),
        ];
        d.graphic(e, &o, None, &own)
    });
    answer(ev, e, Ok(r))
}

/// The double of a numeric expression evaluated.
fn value_of(ev: &mut Eval<'_>, x: &Expr) -> Result<Option<f64>, EvalError> {
    let v = ev.eval(x)?;
    Ok(real(ev, &v))
}

/// giac's pies of a table.
fn draw_pies(ev: &mut Eval<'_>, data: &Expr) -> Answer<Drawing> {
    let t = match table(data, PIE) {
        Ok(t) => t,
        Err(why) => return Ok(Err(why)),
    };
    let (m, s) = (t.groups.len(), t.groups[0].len());
    if m.saturating_mul(s) > MAX {
        return Ok(Err(SECTORS));
    }
    let rowlen = match m {
        3 | 5 | 6 => 3,
        _ if m > 6 => 4,
        _ => 2,
    };
    let step = if rowlen == 2 && m == 4 { 8.0 } else { 5.0 };
    let two_pi = Expr::from(2) * Expr::from(Symbol::PI);
    let mut d = Drawing::new();
    for (j, g) in t.groups.iter().enumerate() {
        let (cx, cy) = (step * float(j % rowlen), -4.0 * float(j / rowlen));
        let mut i = 0;
        if let Some(title) = g[0].as_str() {
            if let Err(why) = d.text(INVISIBLE, title, cx - 1.0, cy + 1.5) {
                return Ok(Err(why));
            }
            i = 1;
        }
        let values = &g[i..];
        match reals_after(ev, values, PIE) {
            Ok(v) if v.iter().any(|x| *x < 0.0) => return Ok(Err(NEGATIVE)),
            Ok(v) if !v.iter().any(|x| *x > 0.0) => return Ok(Err(ZERO)),
            Ok(_) => {}
            Err(why) => return Ok(Err(why)),
        }
        let sum = ev.eval(&Expr::call(Symbol::PLUS, values.to_vec()))?;
        let mut before = Expr::from(0);
        for (ci, v) in values.iter().enumerate() {
            check_interrupt(ev)?;
            let share = value_of(ev, &(Expr::from(100) * v.clone() / sum.clone()))?;
            if !share.is_some_and(|p| p > 0.0) {
                continue;
            }
            let through = ev.eval(&(before.clone() + v.clone()))?;
            let middle = ev.eval(&((before.clone() + v.clone() / Expr::from(2)) / sum.clone()))?;
            let a0 = value_of(ev, &(two_pi.clone() * before.clone() / sum.clone()))?;
            let a1 = value_of(ev, &(two_pi.clone() * through.clone() / sum.clone()))?;
            let angle = two_pi.clone() * middle.clone();
            let cos = value_of(ev, &Expr::call(Symbol::COS, [angle.clone()]))?;
            let sin = value_of(ev, &Expr::call(Symbol::SIN, [angle]))?;
            let (Some(a0), Some(a1), Some(cos), Some(sin)) = (a0, a1, cos, sin) else {
                return Ok(Err(PIE));
            };
            // The sector's bounding box: its centre, ends and axis points.
            let r: Result<(), &'static str> = (|| {
                let centre = d.at(cx, cy)?;
                d.at(cx + a0.cos(), cy + a0.sin())?;
                d.at(cx + a1.cos(), cy + a1.sin())?;
                for k in 0..=4 {
                    let a = f64::from(k) * std::f64::consts::FRAC_PI_2;
                    if a0 <= a && a <= a1 {
                        d.at(cx + a.cos(), cy + a.sin())?;
                    }
                }
                let word = i64::try_from(ci % 7).unwrap_or(0) | FILL;
                d.items.push(Expr::call(
                    Symbol::GRAPHIC_ARC,
                    [
                        Expr::from(word),
                        Expr::string(""),
                        centre,
                        double(1.0),
                        double(a0),
                        double(a1),
                    ],
                ));
                Ok(())
            })();
            if let Err(why) = r {
                return Ok(Err(why));
            }
            let mut text = text_of(ev, &t.names[i + ci]);
            if !text.is_empty() {
                text.push_str(": ");
            }
            text.push_str(&printf_g(share.unwrap_or(0.0), 4, false));
            text.push('%');
            let word = INVISIBLE | quadrant(ev, &middle);
            if let Err(why) = d.text(word, &text, cx + cos, cy + sin) {
                return Ok(Err(why));
            }
            before = through;
        }
    }
    Ok(Ok(d))
}
