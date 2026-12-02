//! Implicit curves and inequalities (CAS-724, CAS-DOC-63 §3, §5): giac's
//! `plotimplicit` (`implicitplot`) and `plotinequation` (`inequationplot`),
//! as the function plots' inert `Graphic[command, view, items]`
//! ([`super`]), by interval subdivision of the window: Tupper 2001 (graphing
//! by interval arithmetic), Snyder 1992 (inclusion functions), R2.6-011.
//!
//! Arguments (giac's forms, aide): `f` or a list of `f`, then the
//! variables `x, y`, `[x, y]`, `x = a .. b, y = c .. d` or `[x = a .. b, y
//! = c .. d]` (default `x, y`, each over `-5 .. 5`); `f = g` reads as `f -
//! g`. Options through [`super::options`]: `xstep`, `ystep` (the finest
//! cell, giac's lattice resolution), `unfactored` accepted with no effect
//! (subdivision never factors, giac does, plot.cc:13621-13634), display,
//! colour and legend; entry `k` of a list takes the function plots' word
//! `56 + k` (giac draws each inequality of a list apart, 56 and 57). Refused,
//! the call left with a warning: another argument, one or three variables,
//! a variable twice, an empty range, `xstep` or `ystep` not a nonzero real,
//! a nested plot.
//!
//! The lattice: the window is the root cell; a cell is addressed by integers
//! `(level, i, j)` and its sides come from one function of the side's index
//! at the finest level, so neighbours share their edges bitwise. The finest
//! level is the window over 256 per axis (Tupper's pixel default), or
//! `ceil(log2(width/xstep))` levels (likewise `ystep`); an axis at its finest
//! stops splitting, so a cell has 4 children, or 2. Breadth first, row-major
//! within a level (rows by `y`, then `x`, ascending). Each cell gets `f`'s
//! enclosure over its `x` and `y` balls (substituted at once, evaluated under
//! the caller's `Eval`), bounds rounded outward; a complex ball whose
//! imaginary part excludes 0 is no real value over the cell. Budget: 16384
//! evaluations per call (enclosures and corner samples together, giac's
//! 89 x 89 lattice is 8020 points; the oracle rows take at most 8216, the
//! folium); when it runs out, every cell still waiting is undecided at its
//! size. It was 32768 until fuzz run 46819765652 (T6.c3): a call whose `f`
//! never decides spends it all, and `Trace::verify` evaluates a plot step
//! at each of its points. The interrupt is checked between cells.
//!
//! `plotinequation`: `<`, `<=`, `>`, `>=` (on the enclosure of the sides'
//! difference), `and`, `or`, `not` of them, three-valued; a bare expression
//! is `f >= 0` (giac's, plot.cc:14158). A true cell is kept, a false one
//! dropped, an undecided one split, and undecided at the finest size. Each
//! entry gives `GraphicCells[attr | 1 << 30, legend, true cells, undecided
//! cells, {}]`; the view `{gl_x, gl_y, gl_ortho = 1}` (giac sets `gl_ortho`).
//!
//! `plotimplicit`: a cell whose enclosure leaves out 0 is dropped, else
//! split. At the finest size its four corner samples (cached, shared with
//! the neighbours) decide: strictly opposite signs (by their balls) make a
//! crossing cell, the others stay undecided (an enclosure holding 0 proves
//! nothing; no cell is claimed proven, as without Tupper's continuity
//! tracking). A crossing cell gives a segment by marching squares on its
//! corners' midpoints (two at a saddle, the centre sample deciding), each
//! crossing point computed from its edge alone, left to right or bottom to
//! top, so the segments of neighbours meet at equal endpoints and are joined
//! into runs by that equality. Each entry gives `GraphicCurve[attr, legend,
//! runs]` and `GraphicCells[attr, legend, {}, undecided cells, {}]`. A cell
//! is `{x0, x1, y0, y1}` in machine balls; the view `{gl_x, gl_y}`.

#![allow(
    clippy::many_single_char_names,
    reason = "x, y, f, i, j mirror the notation of CAS-DOC-63 §3"
)]

use std::collections::BTreeMap;

use cas_num::ball::{Ball, Float};

use super::lines::z;
use super::options::{self, Options};
use super::{
    Native, Window, at, ball, check_interrupt, double, equation, finite_real, is_list, list,
    nested, range, real, refuse, variable, window,
};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::{Expr, View};
use crate::symbol::Symbol;

/// Evaluations per call: cell enclosures and corner samples (§3).
pub(super) const BUDGET: usize = 16384; // was 32768
/// Finest level by default: the window over 256 per axis.
const PIXELS: u32 = 8;
/// Levels at most under a step option.
const MAX_LEVELS: u32 = 40;
/// The fill bit of an attribute word.
const FILL: i64 = 1 << 30;
const BAD: &str = "plot: invalid argument";

/// `PlotImplicit[f, …]`: the curves `f = 0`.
pub(in crate::native) fn plot_implicit(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let (r, o) = match prepare(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let mut budget = BUDGET;
    let mut items = Vec::with_capacity(2 * r.functions.len());
    for (k, f) in r.functions.iter().enumerate() {
        let f = difference(f);
        let mut run = Curve::new(&r.lattice, &f, &mut budget);
        let undecided = run.subdivide(ev)?;
        let runs = join(&run.segments);
        let (attr, legend) = (o.curve(k), o.legend(k));
        items.push(Expr::call(
            Symbol::GRAPHIC_CURVE,
            [Expr::from(attr), Expr::string(legend), list(runs)],
        ));
        items.push(cells(attr, legend, &[], &undecided, &r.lattice));
    }
    Ok(Some(drawing(e, &o, &r.lattice, items, false)))
}

/// `PlotInequation[f, …]`: the regions where each `f` holds.
pub(in crate::native) fn plot_inequation(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let (r, o) = match prepare(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let mut budget = BUDGET;
    let mut items = Vec::with_capacity(r.functions.len());
    for (k, f) in r.functions.iter().enumerate() {
        let test = Test::of(f);
        let (proven, undecided) = region(ev, &r.lattice, &test, &mut budget)?;
        items.push(cells(
            o.curve(k) | FILL,
            o.legend(k),
            &proven,
            &undecided,
            &r.lattice,
        ));
    }
    Ok(Some(drawing(e, &o, &r.lattice, items, true)))
}

/// What a call asks for.
struct Request {
    functions: Vec<Expr>,
    lattice: Lattice,
}

/// The nesting check, then the arguments, or the reason to refuse them.
fn prepare(ev: &Eval<'_>, e: &Expr) -> Result<(Request, Options), &'static str> {
    if e.args().iter().any(nested) {
        return Err("plot: a plot inside a plot");
    }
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
    let (x, y, []) = variables(ev, rest)? else {
        return Err(BAD);
    };
    let lattice = lattice(ev, &o, x, y)?;
    Ok((Request { functions, lattice }, o))
}

/// A variable and its window.
pub(super) type Variable = (Expr, Window);

/// The variables at the start of `rest` (`x, y`, `[x, y]`, `x = a .. b, y
/// = c .. d` or their list; none: `x, y`, each over `-5 .. 5`), and the
/// arguments after them (after the list, or the first two).
pub(super) fn variables<'a>(
    ev: &Eval<'_>,
    rest: &'a [Expr],
) -> Result<(Variable, Variable, &'a [Expr]), &'static str> {
    let (rest, after) = match rest {
        [l, after @ ..] if is_list(l) => (l.args(), after),
        _ if rest.len() > 2 => rest.split_at(2),
        _ => (rest, &[][..]),
    };
    let mut vars: Vec<(Expr, Option<Window>)> = Vec::with_capacity(2);
    for a in rest {
        if let Some((lhs, rhs)) = equation(a)
            && variable(lhs)
            && range(rhs).is_some()
        {
            vars.push((
                lhs.clone(),
                Some(window(ev, rhs).ok_or("plot: empty range")?),
            ));
        } else if variable(a) {
            vars.push((a.clone(), None));
        } else {
            return Err(BAD);
        }
    }
    let default = || Window {
        given: (Expr::from(-5), Expr::from(5)),
        lo: -5.0,
        hi: 5.0,
    };
    let (x, y) = match (vars.pop(), vars.pop(), vars.is_empty()) {
        (None, None, _) => (
            (Expr::from(Symbol::new("x")), default()),
            (Expr::from(Symbol::new("y")), default()),
        ),
        (Some((y, wy)), Some((x, wx)), true) if x != y => (
            (x, wx.unwrap_or_else(default)),
            (y, wy.unwrap_or_else(default)),
        ),
        _ => return Err(BAD),
    };
    Ok((x, y, after))
}

/// The lattice of `x` and `y`, their finest levels from `xstep`, `ystep`.
pub(super) fn lattice(
    ev: &Eval<'_>,
    o: &Options,
    x: Variable,
    y: Variable,
) -> Result<Lattice, &'static str> {
    Ok(Lattice {
        x: axis(
            ev,
            o,
            x,
            Symbol::X_STEP,
            "plot: xstep should be a nonzero real",
        )?,
        y: axis(
            ev,
            o,
            y,
            Symbol::Y_STEP,
            "plot: ystep should be a nonzero real",
        )?,
    })
}

/// The axis of `var` over `w`, its finest level from the step `word`.
fn axis(
    ev: &Eval<'_>,
    o: &Options,
    (var, w): (Expr, Window),
    word: Symbol,
    why: &'static str,
) -> Result<Axis, &'static str> {
    let width = w.hi - w.lo;
    if !width.is_finite() {
        return Err("plot: the window is too wide");
    }
    let bits = match o.given(word).last() {
        None => PIXELS,
        Some(h) => {
            let h = real(ev, h).map(f64::abs).filter(|h| *h > 0.0).ok_or(why)?;
            let n = (width / h).log2().ceil().clamp(0.0, f64::from(MAX_LEVELS));
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to 0 ..= MAX_LEVELS"
            )]
            {
                n as u32
            }
        }
    };
    Ok(Axis { var, w, bits })
}

/// `lhs - rhs` for `lhs = rhs`, else `f`.
fn difference(f: &Expr) -> Expr {
    match equation(f) {
        Some((lhs, rhs)) => minus(lhs, rhs),
        None => f.clone(),
    }
}

fn minus(a: &Expr, b: &Expr) -> Expr {
    Expr::call(
        Symbol::PLUS,
        [
            a.clone(),
            Expr::call(Symbol::TIMES, [Expr::from(-1), b.clone()]),
        ],
    )
}

/// The graphic: the window as given (or `gl_x`, `gl_y`), `gl_ortho = 1`
/// for an inequation.
pub(super) fn drawing(e: &Expr, o: &Options, l: &Lattice, items: Vec<Expr>, ortho: bool) -> Expr {
    let side = |given: Option<&Window>, a: &Axis| given.unwrap_or(&a.w).given.clone();
    let own = if ortho {
        vec![(Symbol::GL_ORTHO, Expr::from(1))]
    } else {
        Vec::new()
    };
    let view = o.view(
        side(o.gl_x.as_ref(), &l.x),
        side(o.gl_y.as_ref(), &l.y),
        &own,
    );
    Expr::call(Symbol::GRAPHIC, [e.clone(), view, list(items)])
}

/// `GraphicCells[attr, legend, decided, undecided, {}]`.
pub(super) fn cells(
    attr: i64,
    legend: &str,
    decided: &[Cell],
    undecided: &[Cell],
    l: &Lattice,
) -> Expr {
    let rects = |cs: &[Cell]| list(cs.iter().map(|c| l.rect(*c)).collect());
    Expr::call(
        Symbol::GRAPHIC_CELLS,
        [
            Expr::from(attr),
            Expr::string(legend),
            rects(decided),
            rects(undecided),
            list(Vec::new()),
        ],
    )
}

/// One axis: its variable, window and finest level.
struct Axis {
    var: Expr,
    w: Window,
    bits: u32,
}

impl Axis {
    /// The side at index `k` of the finest level: one function, so a side
    /// is the same double in every cell that has it.
    fn at(&self, k: u64) -> f64 {
        let n = 1_u64 << self.bits;
        if k == 0 {
            self.w.lo
        } else if k >= n {
            self.w.hi
        } else {
            #[allow(clippy::cast_precision_loss, reason = "k < n ≤ 2^40, exact")]
            let t = k as f64 / n as f64;
            self.w.lo + (self.w.hi - self.w.lo) * t
        }
    }

    /// The index at the finest level of side `i` at `level`.
    fn side(&self, level: u32, i: u64) -> u64 {
        i << (self.bits - level.min(self.bits))
    }
}

/// The lattice of a call.
pub(super) struct Lattice {
    x: Axis,
    y: Axis,
}

/// A cell: `i`-th column and `j`-th row of its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Cell {
    level: u32,
    i: u64,
    j: u64,
}

impl Lattice {
    /// The cell's sides as indices of the finest level: `(x0, x1, y0, y1)`.
    fn sides(&self, c: Cell) -> (u64, u64, u64, u64) {
        (
            self.x.side(c.level, c.i),
            self.x.side(c.level, c.i + 1),
            self.y.side(c.level, c.j),
            self.y.side(c.level, c.j + 1),
        )
    }

    /// `{x0, x1, y0, y1}`.
    pub(super) fn rect(&self, c: Cell) -> Expr {
        let (x0, x1, y0, y1) = self.sides(c);
        list(vec![
            double(self.x.at(x0)),
            double(self.x.at(x1)),
            double(self.y.at(y0)),
            double(self.y.at(y1)),
        ])
    }

    pub(super) fn finest(&self, c: Cell) -> bool {
        c.level >= self.x.bits && c.level >= self.y.bits
    }

    /// The children of `c`: 4, or 2 when an axis is at its finest.
    pub(super) fn split(&self, c: Cell, next: &mut Vec<Cell>) {
        let halves = |i: u64, bits: u32| {
            if c.level < bits {
                [2 * i, 2 * i + 1].to_vec()
            } else {
                vec![i]
            }
        };
        for j in halves(c.j, self.y.bits) {
            for i in halves(c.i, self.x.bits) {
                next.push(Cell {
                    level: c.level + 1,
                    i,
                    j,
                });
            }
        }
    }

    /// `f` over the cell, when the budget allows.
    fn enclose(
        &self,
        ev: &mut Eval<'_>,
        f: &Expr,
        c: Cell,
        budget: &mut usize,
    ) -> Result<Option<Enclosure>, EvalError> {
        if *budget == 0 {
            return Ok(None);
        }
        *budget -= 1;
        let (x0, x1, y0, y1) = self.sides(c);
        let (Some(bx), Some(by)) = (
            ball(self.x.at(x0), self.x.at(x1)),
            ball(self.y.at(y0), self.y.at(y1)),
        ) else {
            return Ok(Some(Enclosure::Unknown));
        };
        let v = self.evaluate(ev, f, Expr::from(bx), Expr::from(by))?;
        Ok(Some(Enclosure::of(&v)))
    }

    /// `f` at `(x, y)` under the caller's `Eval`, one `N` when numeric but
    /// not a number.
    fn evaluate(&self, ev: &mut Eval<'_>, f: &Expr, x: Expr, y: Expr) -> Result<Expr, EvalError> {
        check_interrupt(ev)?;
        let rules = [(self.x.var.clone(), x), (self.y.var.clone(), y)];
        let v = ev.eval(&f.substitute(&rules))?;
        if v.is_number() || !v.is_numeric() {
            return Ok(v);
        }
        ev.eval(&Expr::call(Symbol::N, [v]))
    }
}

/// What an enclosure over a cell tells.
#[derive(Clone, Copy, Debug)]
pub(super) enum Enclosure {
    /// Real values within these bounds (rounded outward).
    Real(f64, f64),
    /// No real value anywhere in the cell.
    Never,
    /// Nothing.
    Unknown,
}

impl Enclosure {
    fn of(v: &Expr) -> Self {
        match v.view() {
            View::Int(_) | View::Integer(_) | View::Rational(_) => v
                .to_rational()
                .and_then(|q| outward(&Ball::from_rational(&q, 53)))
                .map_or(Self::Unknown, |(lo, hi)| Self::Real(lo, hi)),
            View::Ball(b) if b.is_finite() => {
                outward(b).map_or(Self::Unknown, |(lo, hi)| Self::Real(lo, hi))
            }
            View::ComplexBall(z) if !z.im().contains(&Float::ZERO) => Self::Never,
            View::Complex(_) => Self::Never,
            _ => Self::Unknown,
        }
    }
}

/// The next double up (`f64::next_up`, past the MSRV).
fn up(v: f64) -> f64 {
    if v.is_nan() || v == f64::INFINITY {
        v
    } else if v == 0.0 {
        f64::from_bits(1)
    } else if v > 0.0 {
        f64::from_bits(v.to_bits() + 1)
    } else {
        f64::from_bits(v.to_bits() - 1)
    }
}

fn down(v: f64) -> f64 {
    -up(-v)
}

/// A real ball's bounds as doubles rounded outward, when finite: the
/// midpoint and radius each within a double of their own, the sum rounded.
fn outward(b: &Ball) -> Option<(f64, f64)> {
    let m = b.mid().to_f64();
    let r = up(b.rad().to_float()?.to_f64());
    let (lo, hi) = (down(down(m) - r), up(up(m) + r));
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

/// A relation of an inequation, on the enclosure of its sides' difference.
#[derive(Clone, Copy, Debug)]
enum Relation {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

/// An inequation, compiled once.
#[derive(Debug)]
enum Test {
    /// `d` against 0.
    Sign(Expr, Relation),
    And(Vec<Test>),
    Or(Vec<Test>),
    Not(Box<Test>),
}

impl Test {
    /// `a < b` and the rest (a chain `a < b < c` as `a < b and b < c`),
    /// `and`, `or`, `not`; `f = g` as `f - g`, anything else `f >= 0`.
    fn of(e: &Expr) -> Self {
        let head = e.head().and_then(Expr::as_symbol);
        let relation = match head {
            Some(Symbol::LESS) => Some(Relation::Less),
            Some(Symbol::LESS_EQUAL) => Some(Relation::LessEqual),
            Some(Symbol::GREATER) => Some(Relation::Greater),
            Some(Symbol::GREATER_EQUAL) => Some(Relation::GreaterEqual),
            _ => None,
        };
        let args = e.args();
        match (head, relation) {
            (_, Some(r)) if args.len() >= 2 => {
                let mut pairs: Vec<Test> = args
                    .windows(2)
                    .map(|p| Self::Sign(minus(&p[0], &p[1]), r))
                    .collect();
                if pairs.len() == 1 {
                    pairs.remove(0)
                } else {
                    Self::And(pairs)
                }
            }
            (Some(Symbol::AND), _) if !args.is_empty() => {
                Self::And(args.iter().map(Self::of).collect())
            }
            (Some(Symbol::OR), _) if !args.is_empty() => {
                Self::Or(args.iter().map(Self::of).collect())
            }
            (Some(Symbol::NOT), _) if args.len() == 1 => Self::Not(Box::new(Self::of(&args[0]))),
            _ => Self::Sign(difference(e), Relation::GreaterEqual),
        }
    }

    /// Over cell `c`: proven, disproven or undecided; `None` the budget
    /// spent.
    fn decide(
        &self,
        ev: &mut Eval<'_>,
        l: &Lattice,
        c: Cell,
        budget: &mut usize,
    ) -> Result<Option<Truth>, EvalError> {
        Ok(Some(match self {
            Self::Sign(d, r) => {
                let Some(enc) = l.enclose(ev, d, c, budget)? else {
                    return Ok(None);
                };
                match (enc, r) {
                    (Enclosure::Real(_, hi), Relation::Less) if hi < 0.0 => Truth::True,
                    (Enclosure::Real(lo, _), Relation::Less) if lo >= 0.0 => Truth::False,
                    (Enclosure::Real(_, hi), Relation::LessEqual) if hi <= 0.0 => Truth::True,
                    (Enclosure::Real(lo, _), Relation::LessEqual) if lo > 0.0 => Truth::False,
                    (Enclosure::Real(lo, _), Relation::Greater) if lo > 0.0 => Truth::True,
                    (Enclosure::Real(_, hi), Relation::Greater) if hi <= 0.0 => Truth::False,
                    (Enclosure::Real(lo, _), Relation::GreaterEqual) if lo >= 0.0 => Truth::True,
                    (Enclosure::Real(_, hi), Relation::GreaterEqual) if hi < 0.0 => Truth::False,
                    (Enclosure::Never, _) => Truth::False,
                    _ => Truth::Undecided,
                }
            }
            Self::And(ts) | Self::Or(ts) => {
                // `and` stops at a false part, `or` at a true one.
                let (stop, other) = if matches!(self, Self::Or(_)) {
                    (Truth::True, Truth::False)
                } else {
                    (Truth::False, Truth::True)
                };
                let mut all = other;
                for t in ts {
                    let Some(v) = t.decide(ev, l, c, budget)? else {
                        return Ok(None);
                    };
                    if v == stop {
                        all = stop;
                        break;
                    } else if v == Truth::Undecided {
                        all = Truth::Undecided;
                    }
                }
                all
            }
            Self::Not(t) => match t.decide(ev, l, c, budget)? {
                Some(Truth::True) => Truth::False,
                Some(Truth::False) => Truth::True,
                Some(Truth::Undecided) => Truth::Undecided,
                None => return Ok(None),
            },
        }))
    }
}

/// A three-valued answer over a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Truth {
    True,
    False,
    Undecided,
}

/// The breadth-first subdivision: `step` decides each cell in row-major
/// order level by level, pushing the cells to split; it answers `false`
/// when the budget ran out before it decided. The cells waiting then are
/// pushed to `undecided` at their size.
pub(super) fn subdivide<F>(
    ev: &mut Eval<'_>,
    undecided: &mut Vec<Cell>,
    mut step: F,
) -> Result<(), EvalError>
where
    F: FnMut(&mut Eval<'_>, Cell, &mut Vec<Cell>) -> Result<bool, EvalError>,
{
    let mut queue = vec![Cell {
        level: 0,
        i: 0,
        j: 0,
    }];
    while !queue.is_empty() {
        let mut next = Vec::new();
        let mut done = 0;
        while done < queue.len() {
            check_interrupt(ev)?;
            if !step(ev, queue[done], &mut next)? {
                break;
            }
            done += 1;
        }
        if done < queue.len() {
            undecided.extend_from_slice(&queue[done..]);
            undecided.extend(next);
            return Ok(());
        }
        next.sort_by_key(|c| (c.j, c.i));
        queue = next;
    }
    Ok(())
}

/// An inequation's true cells and undecided cells.
fn region(
    ev: &mut Eval<'_>,
    l: &Lattice,
    test: &Test,
    budget: &mut usize,
) -> Result<(Vec<Cell>, Vec<Cell>), EvalError> {
    let mut proven = Vec::new();
    let mut undecided = Vec::new();
    let mut finest = Vec::new();
    subdivide(ev, &mut undecided, |ev, c, next| {
        match test.decide(ev, l, c, budget)? {
            None => return Ok(false),
            Some(Truth::True) => proven.push(c),
            Some(Truth::False) => {}
            Some(Truth::Undecided) if l.finest(c) => finest.push(c),
            Some(Truth::Undecided) => l.split(c, next),
        }
        Ok(true)
    })?;
    finest.append(&mut undecided);
    Ok((proven, finest))
}

/// A corner sample: its midpoint and its ball's bounds (rounded outward).
#[derive(Clone, Copy, Debug)]
struct Corner {
    mid: f64,
    lo: f64,
    hi: f64,
}

impl Corner {
    /// The sign of `f - level` by the ball (0: it holds `level`).
    fn sign(self, level: f64) -> i8 {
        if self.lo > level {
            1
        } else if self.hi < level {
            -1
        } else {
            0
        }
    }
}

/// One curve's subdivision; `plotcontour`'s levels share one.
pub(super) struct Curve<'a> {
    lattice: &'a Lattice,
    f: &'a Expr,
    budget: &'a mut usize,
    /// Corner samples by their finest indices (`None`: not a finite real).
    corners: BTreeMap<(u64, u64), Option<Corner>>,
    /// Saddle cells' centre samples, by their lower left corner's indices.
    centres: BTreeMap<(u64, u64), Option<Corner>>,
    pub(super) segments: Vec<[(f64, f64); 2]>,
}

impl<'a> Curve<'a> {
    pub(super) fn new(lattice: &'a Lattice, f: &'a Expr, budget: &'a mut usize) -> Self {
        Curve {
            lattice,
            f,
            budget,
            corners: BTreeMap::new(),
            centres: BTreeMap::new(),
            segments: Vec::new(),
        }
    }

    /// `f` over the cell, when the budget allows.
    pub(super) fn enclose(
        &mut self,
        ev: &mut Eval<'_>,
        c: Cell,
    ) -> Result<Option<Enclosure>, EvalError> {
        self.lattice.enclose(ev, self.f, c, self.budget)
    }

    /// The undecided cells; the crossing segments in `self.segments`.
    fn subdivide(&mut self, ev: &mut Eval<'_>) -> Result<Vec<Cell>, EvalError> {
        let l = self.lattice;
        let mut undecided = Vec::new();
        let mut finest = Vec::new();
        subdivide(ev, &mut undecided, |ev, c, next| {
            let Some(enc) = l.enclose(ev, self.f, c, self.budget)? else {
                return Ok(false);
            };
            let holds = match enc {
                Enclosure::Real(lo, hi) => lo <= 0.0 && 0.0 <= hi,
                Enclosure::Never => false,
                Enclosure::Unknown => true,
            };
            if !holds {
                return Ok(true);
            }
            if !l.finest(c) {
                l.split(c, next);
            } else if !self.crossing(ev, c, 0.0)? {
                finest.push(c);
            }
            Ok(true)
        })?;
        finest.append(&mut undecided);
        Ok(finest)
    }

    /// The sample at finest indices `(kx, ky)`, cached; `None` when not a
    /// finite real or past the budget (not cached then).
    fn corner(&mut self, ev: &mut Eval<'_>, kx: u64, ky: u64) -> Result<Option<Corner>, EvalError> {
        if let Some(c) = self.corners.get(&(kx, ky)) {
            return Ok(*c);
        }
        if *self.budget == 0 {
            return Ok(None);
        }
        let l = self.lattice;
        let c = self.sample(ev, l.x.at(kx), l.y.at(ky))?;
        self.corners.insert((kx, ky), c);
        Ok(c)
    }

    /// `f` at `(x, y)`, one evaluation of the budget (checked by the
    /// caller): `None` when not a finite real.
    fn sample(&mut self, ev: &mut Eval<'_>, x: f64, y: f64) -> Result<Option<Corner>, EvalError> {
        *self.budget -= 1;
        let v = self.lattice.evaluate(ev, self.f, at(x), at(y))?;
        Ok(finite_real(&v).and_then(|b| {
            let (lo, hi) = outward(&b)?;
            let mid = b.mid().to_f64();
            mid.is_finite().then_some(Corner { mid, lo, hi })
        }))
    }

    /// Whether finest cell `c` is a crossing cell of `f = level`, its
    /// segments pushed.
    pub(super) fn crossing(
        &mut self,
        ev: &mut Eval<'_>,
        c: Cell,
        level: f64,
    ) -> Result<bool, EvalError> {
        let l = self.lattice;
        let (x0, x1, y0, y1) = l.sides(c);
        // Counter-clockwise from the lower left.
        let keys = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let mut corners = [Corner {
            mid: 0.0,
            lo: 0.0,
            hi: 0.0,
        }; 4];
        for (k, &(kx, ky)) in keys.iter().enumerate() {
            match self.corner(ev, kx, ky)? {
                Some(s) => corners[k] = s,
                _ => return Ok(false),
            }
        }
        let signs = corners.map(|s| s.sign(level));
        if !(signs.contains(&1) && signs.contains(&-1)) {
            return Ok(false);
        }
        let p = |k: usize| (l.x.at(keys[k].0), l.y.at(keys[k].1), corners[k].mid - level);
        // Edges: bottom (0 → 1), right (1 → 2), top (3 → 2), left (0 → 3),
        // each from its lower or left corner.
        let edges = [(0, 1), (1, 2), (3, 2), (0, 3)];
        let positive = |k: usize| corners[k].mid - level >= 0.0;
        let cut = |e: usize| positive(edges[e].0) != positive(edges[e].1);
        let point = |e: usize| {
            let (a, b) = (p(edges[e].0), p(edges[e].1));
            let t = (a.2 / (a.2 - b.2)).clamp(0.0, 1.0);
            // Edges 0 and 2 are horizontal.
            if e % 2 == 0 {
                (a.0 + t * (b.0 - a.0), a.1)
            } else {
                (a.0, a.1 + t * (b.1 - a.1))
            }
        };
        let cuts: Vec<usize> = (0..4).filter(|&e| cut(e)).collect();
        match cuts[..] {
            [a, b] => self.segments.push([point(a), point(b)]),
            [_, _, _, _] => {
                // A saddle: the corners of the centre's other sign are cut
                // off (corner 1 between edges 0 and 1, corner 3 between 2
                // and 3; corner 0 between 3 and 0, corner 2 between 1 and 2).
                let (cx, cy) = (
                    l.x.at(x0) + (l.x.at(x1) - l.x.at(x0)) / 2.0,
                    l.y.at(y0) + (l.y.at(y1) - l.y.at(y0)) / 2.0,
                );
                let centre = match self.centres.get(&(x0, y0)) {
                    Some(s) => *s,
                    None if *self.budget == 0 => return Ok(false),
                    None => {
                        let s = self.sample(ev, cx, cy)?;
                        self.centres.insert((x0, y0), s);
                        s
                    }
                };
                let with_0 = centre.is_some_and(|s| (s.mid - level >= 0.0) == positive(0));
                if with_0 {
                    self.segments.push([point(0), point(1)]);
                    self.segments.push([point(2), point(3)]);
                } else {
                    self.segments.push([point(3), point(0)]);
                    self.segments.push([point(1), point(2)]);
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// A point's key: its coordinates' bits, `-0` as `0`.
fn key((x, y): (f64, f64)) -> (u64, u64) {
    let bits = |v: f64| if v == 0.0 { 0 } else { v.to_bits() };
    (bits(x), bits(y))
}

/// The segments joined into runs where their endpoints are equal, in the
/// segments' order.
pub(super) fn join(segments: &[[(f64, f64); 2]]) -> Vec<Expr> {
    let mut ends: BTreeMap<(u64, u64), Vec<usize>> = BTreeMap::new();
    for (s, [a, b]) in segments.iter().enumerate() {
        ends.entry(key(*a)).or_default().push(s);
        ends.entry(key(*b)).or_default().push(s);
    }
    let mut used = vec![false; segments.len()];
    let mut runs = Vec::new();
    for s in 0..segments.len() {
        if used[s] {
            continue;
        }
        used[s] = true;
        let mut run = std::collections::VecDeque::from(segments[s].to_vec());
        for back in [true, false] {
            loop {
                let end = if back { run.back() } else { run.front() };
                let Some(&end) = end else { break };
                let next = ends
                    .get(&key(end))
                    .and_then(|v| v.iter().copied().find(|&t| !used[t]));
                let Some(t) = next else { break };
                used[t] = true;
                let [a, b] = segments[t];
                let other = if key(a) == key(end) { b } else { a };
                if back {
                    run.push_back(other);
                } else {
                    run.push_front(other);
                }
            }
        }
        runs.push(list(run.into_iter().filter_map(|(x, y)| z(x, y)).collect()));
    }
    runs
}
