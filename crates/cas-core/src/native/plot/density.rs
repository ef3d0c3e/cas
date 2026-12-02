//! Density plots (CAS-725, CAS-DOC-63 §1, §3, §5): giac's `plotdensity`
//! (`densityplot`, plot.cc:1251-1356, :14082-14141), as the function plots'
//! inert `Graphic[command, view, items]` ([`super`]).
//!
//! Arguments (giac's forms, aide): `f`, the variables as `plotimplicit`'s
//! (default `x, y`, each over `-5 .. 5`), then `z = zmin .. zmax` (any
//! variable name). Options through [`super::options`]: `xstep`, `ystep`
//! (positive reals), the legend; view settings and `gl_x`, `gl_y` as the
//! function plots'. Refused, the call left with a warning: a list of
//! functions, bad variables or ranges (as `plotimplicit`), `z` not a real
//! increasing range, `xstep` or `ystep` not a positive real, more than 16384
//! cells (the lattice budget, CAS-DOC-63 §5), another argument, a nested
//! plot.
//!
//! The lattice: 64 x 64 cells, or `ceil(width/xstep)` x
//! `ceil(height/ystep)`; side `k` of `n` at `lo + (hi - lo) (k/n)` (`hi`
//! at `n`). `f` is evaluated once at each cell's centre under the caller's
//! `Eval`, rows by `y`, then `x`, ascending, the interrupt checked between
//! cells; a centre whose value is not a finite real is omitted.
//!
//! Colour: giac's 105 bands (`arc_en_ciel_colors`, `_FILL_POLYGON + 257 +
//! k`, plot.cc:1322-1343): `k = floor((v - zmin)/(zmax - zmin) * 105)`,
//! clamped to `0 .. 104` (0 when `zmax == zmin`), `zmin`, `zmax` from `z =`
//! or the least and greatest centre value (giac's `fmin`, `fmax`, :1284).
//! One item: `GraphicCells[FILL | 256, legend, cells, {}, words]`, the cells
//! `{x0, x1, y0, y1}` in machine balls, one word per cell.
//!
//! Departs from giac (class 3, §9): giac samples the lattice's corners and
//! fills one polygon per band between its contour lines (`plot_array`),
//! after a `FILL | 256` frame, and adds a colour bar of `ticks` labels; ours
//! colours each cell by its centre and builds no colour bar.

use super::implicit::variables;
use super::options::{self, Options};
use super::{
    Native, Window, at, check_interrupt, double, equation, finite_real, is_list, list, nested,
    range, real, refuse, variable, window,
};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::symbol::Symbol;

/// Cells per axis by default.
const CELLS: u32 = 64;
/// Cells at most (the lattice budget, CAS-DOC-63 §5).
const MAX_CELLS: u32 = 16384;
/// giac's colour bands (`arc_en_ciel_colors`).
const BANDS: f64 = 105.0;
/// The fill bit of an attribute word.
const FILL: i64 = 1 << 30;
const BAD: &str = "plot: invalid argument";
const TOO_MANY: &str = "plot: too many cells (at most 16384)";

/// One axis: its variable, window and cell count.
struct Axis {
    var: Expr,
    w: Window,
    n: u32,
}

impl Axis {
    /// The side at index `k`.
    fn at(&self, k: u32) -> f64 {
        if k == 0 {
            self.w.lo
        } else if k >= self.n {
            self.w.hi
        } else {
            self.w.lo + (self.w.hi - self.w.lo) * (f64::from(k) / f64::from(self.n))
        }
    }
}

/// What a call asks for.
struct Request {
    f: Expr,
    x: Axis,
    y: Axis,
    /// `z = zmin .. zmax`.
    z: Option<Window>,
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
    let z = match after {
        [] => None,
        [a] => match equation(a) {
            Some((lhs, rhs)) if variable(lhs) && range(rhs).is_some() => {
                Some(window(ev, rhs).ok_or("plot: z should be an increasing range of reals")?)
            }
            _ => return Err(BAD),
        },
        _ => return Err(BAD),
    };
    let x = axis(
        ev,
        &o,
        x,
        Symbol::X_STEP,
        "plot: xstep should be a positive real",
    )?;
    let y = axis(
        ev,
        &o,
        y,
        Symbol::Y_STEP,
        "plot: ystep should be a positive real",
    )?;
    if u64::from(x.n) * u64::from(y.n) > u64::from(MAX_CELLS) {
        return Err(TOO_MANY);
    }
    let r = Request {
        f: f.clone(),
        x,
        y,
        z,
    };
    Ok((r, o))
}

/// The axis of `var` over `w`, its cell count from the step `word`.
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
    let n = match o.given(word).last() {
        None => CELLS,
        Some(h) => {
            let h = real(ev, h).filter(|h| *h > 0.0).ok_or(why)?;
            let n = (width / h).ceil().max(1.0);
            if n > f64::from(MAX_CELLS) {
                return Err(TOO_MANY);
            }
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "an integer in 1 ..= MAX_CELLS"
            )]
            {
                n as u32
            }
        }
    };
    Ok(Axis { var, w, n })
}

/// `f` at `(x, y)` under the caller's `Eval`, when a finite real.
fn value(ev: &mut Eval<'_>, r: &Request, x: f64, y: f64) -> Result<Option<f64>, EvalError> {
    check_interrupt(ev)?;
    let rules = [(r.x.var.clone(), at(x)), (r.y.var.clone(), at(y))];
    let mut v = ev.eval(&r.f.substitute(&rules))?;
    if !v.is_number() && v.is_numeric() {
        v = ev.eval(&Expr::call(Symbol::N, [v]))?;
    }
    Ok(finite_real(&v)
        .map(|b| b.mid().to_f64())
        .filter(|v| v.is_finite()))
}

/// The band of `v` on `zmin .. zmax`, `0 ..= 104`.
fn band(v: f64, zmin: f64, zmax: f64) -> i64 {
    if zmax <= zmin {
        return 0;
    }
    let k = ((v - zmin) / (zmax - zmin) * BANDS).floor();
    #[allow(
        clippy::cast_possible_truncation,
        reason = "clamped to 0 ..= 104 (NaN to 0)"
    )]
    {
        k.clamp(0.0, BANDS - 1.0) as i64
    }
}

/// `PlotDensity[f, …]`: each cell coloured by `f` at its centre.
pub(in crate::native) fn plot_density(ev: &mut Eval<'_>, e: &Expr) -> Native {
    let (r, o) = match request(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let mut decided = Vec::new();
    let mut values = Vec::new();
    for j in 0..r.y.n {
        let (y0, y1) = (r.y.at(j), r.y.at(j + 1));
        for i in 0..r.x.n {
            let (x0, x1) = (r.x.at(i), r.x.at(i + 1));
            let centre = (x0 + (x1 - x0) / 2.0, y0 + (y1 - y0) / 2.0);
            if let Some(v) = value(ev, &r, centre.0, centre.1)? {
                decided.push(list(vec![double(x0), double(x1), double(y0), double(y1)]));
                values.push(v);
            }
        }
    }
    let (zmin, zmax) = r.z.as_ref().map_or_else(
        || {
            let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            (lo, hi)
        },
        |w| (w.lo, w.hi),
    );
    let words = values
        .iter()
        .map(|&v| Expr::from(FILL | (257 + band(v, zmin, zmax))))
        .collect();
    let item = Expr::call(
        Symbol::GRAPHIC_CELLS,
        [
            Expr::from(FILL | 256),
            Expr::string(o.legend(0)),
            list(decided),
            list(Vec::new()),
            list(words),
        ],
    );
    let side = |given: Option<&Window>, a: &Axis| given.unwrap_or(&a.w).given.clone();
    let view = o.view(
        side(o.gl_x.as_ref(), &r.x),
        side(o.gl_y.as_ref(), &r.y),
        &[],
    );
    Ok(Some(Expr::call(
        Symbol::GRAPHIC,
        [e.clone(), view, list(vec![item])],
    )))
}
