//! Contour lines (CAS-725, CAS-DOC-63 §1, §3, §5): giac's `plotcontour`
//! (`contourplot`, `DrwCtour`, plot.cc:14082-14144), as the function plots'
//! inert `Graphic[command, view, items]` ([`super`]), by the interval
//! subdivision of `plotimplicit` ([`super::implicit`]).
//!
//! Arguments (giac's forms, aide): `f`, the variables as `plotimplicit`'s
//! (default `x, y`, each over `-5 .. 5`), then a list of levels (default the
//! integers `0 .. 10`, plot.cc:14108-14113), real numbers. Options through
//! [`super::options`]: `xstep`, `ystep` (the finest cell, as
//! `plotimplicit`'s), display and colour (one word for every level, 56 by
//! default). Refused, the call left with a warning: a list of functions,
//! bad variables or ranges (as `plotimplicit`), an empty level list or an
//! entry not a real number, more than 100 levels (ours: each level holds
//! its own undecided cells), another argument, a nested plot.
//!
//! One quadtree for all levels, breadth first as `plotimplicit`'s, the
//! budget its 16384 evaluations shared: a cell holds the levels its parent's
//! enclosure held (the levels sorted, a range of them), narrowed to those
//! inside its own enclosure; a cell holding none is dropped, else split. At
//! the finest size the four corner samples of `f` (shared by the levels and
//! the neighbours) give each level's marching squares on `f - c`
//! ([`Curve::crossing`]); a cell crossing no corner sign of a level is
//! undecided for that level. When the budget runs out, every cell still
//! waiting is undecided for each level it holds.
//!
//! Items, per level in the given order with anything drawn (a level with
//! neither segments nor undecided cells is omitted): `GraphicCurve[attr,
//! legend, runs]` and `GraphicCells[attr, legend, {}, undecided cells, {}]`,
//! the legend the level's text (giac's third slot): an integer as is, a
//! rational `p/q`, any other real C's `%.12g`. The view as `plotimplicit`'s.
//!
//! Departs from giac (class 3, §9): giac samples a `(n + 1) x (n + 1)` grid
//! (`n` 11 by default, or the steps) and draws marching rectangles per level
//! as polylines (plot.cc:13785-14080); ours subdivides with enclosures, so no
//! crossing of a level is missed between samples.

use std::collections::BTreeMap;

use super::implicit::{
    BUDGET, Cell, Curve, Enclosure, Lattice, drawing, join, lattice, subdivide, variables,
};
use super::options::{self, Options};
use super::{COLOUR, Native, is_list, list, nested, real, refuse};
use crate::eval::Eval;
use crate::expr::{Expr, View};
use crate::native::leftovers_three::printf_g;
use crate::symbol::Symbol;

/// Levels at most.
const MAX_LEVELS: usize = 100;
const BAD: &str = "plot: invalid argument";

/// A level: its value and its legend.
struct Level {
    value: f64,
    legend: String,
}

impl Level {
    /// `e` when a real number: an integer or rational kept exact in the
    /// legend, any other real printed by C's `%.12g`.
    fn of(ev: &Eval<'_>, e: &Expr) -> Option<Level> {
        let value = real(ev, e)?;
        let legend = match e.view() {
            View::Int(_) | View::Integer(_) | View::Rational(_) => e.to_rational()?.to_string(),
            _ => printf_g(value, 12, false),
        };
        Some(Level { value, legend })
    }
}

/// What a call asks for.
struct Request {
    f: Expr,
    lattice: Lattice,
    levels: Vec<Level>,
}

/// The arguments of `e` and its options, or the reason to refuse them.
fn request(ev: &Eval<'_>, e: &Expr) -> Result<(Request, Options), &'static str> {
    if e.args().iter().any(nested) {
        return Err("plot: a plot inside a plot");
    }
    let (args, o) = options::read(ev, e.args())?;
    let [f, rest @ ..] = args.as_slice() else {
        return Err(BAD);
    };
    if is_list(f) {
        return Err(BAD);
    }
    let (x, y, after) = variables(ev, rest)?;
    let levels = match after {
        [] => (0..=10)
            .map(|k| Level {
                value: f64::from(k),
                legend: k.to_string(),
            })
            .collect(),
        [l] if is_list(l) => {
            if l.args().is_empty() {
                return Err("plot: the level list is empty");
            }
            if l.args().len() > MAX_LEVELS {
                return Err("plot: too many levels (at most 100)");
            }
            let levels = l.args().iter().map(|c| Level::of(ev, c));
            levels
                .collect::<Option<_>>()
                .ok_or("plot: a level should be a real number")?
        }
        _ => return Err(BAD),
    };
    let lattice = lattice(ev, &o, x, y)?;
    let r = Request {
        f: f.clone(),
        lattice,
        levels,
    };
    Ok((r, o))
}

/// `PlotContour[f, …]`: the curves `f = c` of each level `c`.
pub(in crate::native) fn plot_contour(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let (r, o) = match request(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let l = &r.lattice;
    let n = r.levels.len();
    // The levels in ascending order (stable): a cell holds a range of them.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| r.levels[a].value.total_cmp(&r.levels[b].value));
    let sorted: Vec<f64> = order.iter().map(|&k| r.levels[k].value).collect();
    let mut budget = BUDGET;
    let mut curve = Curve::new(l, &r.f, &mut budget);
    let mut segments: Vec<Vec<[(f64, f64); 2]>> = (0..n).map(|_| Vec::new()).collect();
    let mut undecided: Vec<Vec<Cell>> = (0..n).map(|_| Vec::new()).collect();
    // The range of `sorted` each waiting cell holds (the root: all).
    let mut held: BTreeMap<Cell, (usize, usize)> = BTreeMap::new();
    let mut waiting = Vec::new();
    subdivide(ev, &mut waiting, |ev, c, next| {
        let (a, b) = held.get(&c).copied().unwrap_or((0, n));
        let Some(enc) = curve.enclose(ev, c)? else {
            return Ok(false);
        };
        held.remove(&c);
        let (a, b) = match enc {
            Enclosure::Real(lo, hi) => (
                a + sorted[a..b].partition_point(|v| *v < lo),
                a + sorted[a..b].partition_point(|v| *v <= hi),
            ),
            Enclosure::Never => return Ok(true),
            Enclosure::Unknown => (a, b),
        };
        if a == b {
            return Ok(true);
        }
        if !l.finest(c) {
            let first = next.len();
            l.split(c, next);
            for child in &next[first..] {
                held.insert(*child, (a, b));
            }
            return Ok(true);
        }
        for &k in &order[a..b] {
            let start = curve.segments.len();
            if curve.crossing(ev, c, r.levels[k].value)? {
                segments[k].extend(curve.segments.drain(start..));
            } else {
                undecided[k].push(c);
            }
        }
        Ok(true)
    })?;
    for c in waiting {
        let (a, b) = held.get(&c).copied().unwrap_or((0, n));
        for &k in &order[a..b] {
            undecided[k].push(c);
        }
    }
    let attr = o.attr(0, COLOUR);
    let mut items = Vec::new();
    // A cell undecided for several levels is one rectangle, shared.
    let mut rects: BTreeMap<Cell, Expr> = BTreeMap::new();
    for (k, level) in r.levels.iter().enumerate() {
        if segments[k].is_empty() && undecided[k].is_empty() {
            continue;
        }
        items.push(Expr::call(
            Symbol::GRAPHIC_CURVE,
            [
                Expr::from(attr),
                Expr::string(&level.legend),
                list(join(&segments[k])),
            ],
        ));
        let cells = undecided[k]
            .iter()
            .map(|c| rects.entry(*c).or_insert_with(|| l.rect(*c)).clone());
        items.push(Expr::call(
            Symbol::GRAPHIC_CELLS,
            [
                Expr::from(attr),
                Expr::string(&level.legend),
                list(Vec::new()),
                list(cells.collect()),
                list(Vec::new()),
            ],
        ));
    }
    Ok(Some(drawing(e, &o, l, items, false)))
}
