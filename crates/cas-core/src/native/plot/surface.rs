//! Surfaces (CAS-737, CAS-DOC-63 §13.1, §14.1, §16): giac's `plot3d`
//! (`_plot3d`, plot.cc:17084) and `plotfunc` of two variables (plot.cc:1741-1784,
//! :1880-1922), as `Graphic[command, view, {GraphicSurface[attr, legend,
//! ranges, rows, holes]}]`.
//!
//! Forms: `plotfunc(f, [x, y])`, `plotfunc(f, [x = a .. b, y = c .. d])`
//! (either variable bare or with its range; [`super::plot`] routes here when
//! the argument after `f` is such a 2-list), `f` or a list of functions;
//! `plot3d(f, x, y)`, `plot3d(f, x = a .. b, y = c .. d)`, `plot3d(f)` (`x`
//! and `y`); `plot3d([X, Y, Z], u, v)` with ranges as above, a parametric
//! surface; `plotparam([X, Y, Z], [u, v])` with ranges as `plotfunc`'s
//! (CAS-738, [`plotparam`]). Default ranges: -5 .. 5 for the function forms
//! (plot.cc:170), -6 .. 6 for the parametric ones (`gnuplot_tmin`,
//! `gnuplot_tmax`). plot3d's parametric list with one parameter is a space
//! curve (CAS-738, [`param::space_curve`]). After the variables, a range equation on a user symbol (`z = e ..
//! f`, giac's word, s3d.cas:20) is the view's `gl_z`; `gl_z = e .. f` is an
//! option ([`options`]) and wins.
//!
//! The function grid (plot.cc:1773-1784, :2356-2368), the steps read in
//! argument order: `nstep = n` sets `nstep = n`; `xstep = h` sets `nstep =
//! int((b - a)/h + .5)` and, when no `ystep` came before, `jstep = nstep`;
//! `ystep = k` sets `jstep = int((d - c)/k + .5)`. `nstep` still 401 (none
//! given, or 401 given: giac compares the value) becomes 677 (`nstep *=
//! 1.69`, plot.cc:1741-1742). Then `nu = jstep ? nstep : int(sqrt(nstep))`,
//! `nv = jstep ? jstep : int(sqrt(nstep))`, `dx = (b - a)/nu`, `dy = (d -
//! c)/nv`: 3x3 for xstep = ystep = 1 on -1 .. 1 (s3d.cas:2), 4x4 for nstep =
//! 9 (s3d2.cas:12), 27x27 without steps (s3d.cas:3-4). plot3d's function
//! form uses the same grid; giac ignores its steps there (always 27x27,
//! s3d.cas:1, :14): class 5.
//!
//! The parametric grid (plotparam3d, plot3d.cc:1046-1077): steps `ustep` and
//! `vstep`, 0.1 each by default for plot3d (`gnuplot_tstep`, plot.cc:17119,
//! giac's only choice for plot3d, s3d.cas:6), `(b - a)/sqrt(401)` and `(d -
//! c)/sqrt(401)` for plotparam (plot.cc:9250-9253: 21x21 on `0 .. 1`, the
//! last 0.998752338878); `tstep = h` sets both, `nstep = n` sets
//! `ustep = (b - a)/int(sqrt n)` and `vstep` likewise (plot.cc:9207-9223, on
//! the given ranges); `nu = int((b - a)/ustep + .5)`, `nv` likewise.
//!
//! Both grids are giac's f64 loops: the first parameter from its start by
//! `x += dx`, the second reset to its start at each row and accumulated by
//! `y += dy`, both inclusive (`i = 0 ..= nu`, `j = 0 ..= nv`), so a middle 0
//! may be -2.77555756156e-16 (s3d.cas:9). A step that does not move the
//! window's ends, or `nu` or `nv` below 1, is refused, as a 2D window; so is
//! an empty or reversed range.
//!
//! A sample is `{x, y, z}` of machine balls (`x`, `y` the exact grid
//! doubles for the function forms), or `Null`, a hole, under the sample
//! rule (§14.3 rule 1): a coordinate (`z` for `f`; `X`, `Y`, `Z` for the
//! parametric form) that is not a finite real (non-real, undefined,
//! `Indeterminate`, ±infinity); a finite ball beyond f64 is kept. giac keeps
//! them all (`infinity`, `i`, s3d.cas:9-10, s3d2.cas:17-18).
//!
//! Holes by enclosure (§14.3 rules 2-4; interval arithmetic: Moore; Tupper
//! 2001; the 2D rule is [`super`]'s doc, §2.3). Cell `(i, j)` lies between
//! rows `i`, `i + 1` and columns `j`, `j + 1`; a cell with a `Null` corner is
//! dropped and not listed. The edge rule: each grid edge between two kept
//! samples gets one enclosure, its parameter the ball over the edge shrunk at
//! each end by `max(2^-24 of its length, 4 ulp)` (as the 2D hull), the other
//! parameter its exact grid double, no bisection. It breaks when unbounded,
//! non-real, `Indeterminate` or holding a jump head on a ball, or when an end
//! value lies farther from it than 1/64 of its axis's view height and than
//! its width (`z` for `f`; each of `X`, `Y`, `Z` against `gl_x`, `gl_y`,
//! `gl_z` for the parametric form, a list evaluated once, the worst
//! coordinate deciding); any other value is no information. A breaking edge
//! drops both cells beside it: `sign(x)*y` with xstep 0.5 the cells beside
//! `x = 0` (s3d2.cas:19). The interior rule: a cell whose edges hold gets one
//! enclosure over its box (both balls shrunk so), dropped when bad as above;
//! a wide bounded real keeps it (surfaces never bisect). The budget: 32768
//! enclosures per call (C0173), spent cell by cell in row-major order over
//! the call's surfaces in order, each cell testing its edges not tested yet
//! (cached per edge), then its interior; at the first test past it, that
//! cell and every later one take the sample rule only, so the answer stays
//! deterministic. `holes` lists the dropped cells `{i0, j0, i1, j1, …}`,
//! ascending row-major.
//!
//! The item: `attr` [`options::Options::curve`] (56; color = red 1; display
//! = filled 1073741824, s3d.cas:11-12), `legend` as 2D, `ranges` `{{u0, u1},
//! {v0, v1}}` the ranges as given or default. A list of `k` functions
//! answers a list of `k` graphics, each `Graphic[command, view, {surface
//! k}]`, words 56, 57, … (s3d.cas:13). The view `{gl_x, gl_y, gl_z, …}`:
//! the function forms' sampled `x` and `y` ranges, the parametric form's by
//! the bulk rule (§2.4, weight 1) on its finite samples, `gl_x` and `gl_y`
//! overriding; `gl_z` given, else `z = e .. f`, else the bulk rule on the
//! surface's finite `z`.
//!
//! Safety and caps (§5, §16): each sample evaluated under the caller's
//! `Eval` through [`super::evaluate`] (the interrupt checked per sample, its
//! error returned, never a partial graphic): the first parameter
//! substituted once per row, the second per sample, so a parametric list is
//! evaluated once per grid point, and per enclosure. Nested plots refused
//! first. At most 16384 samples per surface and 40000 per call, checked
//! before sampling: "plot: too many samples (at most 16384 per surface)".

use cas_num::ball::{Ball, Float};

use super::{
    Enclosure, MAX_SAMPLES, Native, Point, SHRINK, Window, at, ball, bounds, classify, equation,
    evaluate, finite_real, is_list, list, nested, options, param, percentiles, range, real, refuse,
    variable, window,
};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::symbol::Symbol;

/// The refusal past the caps (CAS-DOC-63 §16).
const TOO_MANY: &str = "plot: too many samples (at most 16384 per surface)";
const BAD: &str = "plot: invalid argument";
/// Samples per surface (128x128).
const MAX_SURFACE: i64 = 16384;
/// giac's default `nstep` (`gnuplot_pixels_per_eval`), and its surfaces'.
const PIXELS: i64 = 401;
const PIXELS_SURFACE: i64 = 677;
/// giac's default parametric step (`gnuplot_tstep`).
const TSTEP: f64 = 0.1;
/// Enclosures per call (CAS-DOC-63 §14.3 rule 4, §16).
const ENCLOSURES: usize = 32768;

/// A parameter: its variable, and its range when given.
type Parameter = (Expr, Option<Window>);

/// A sample's coordinates, or a hole.
pub(super) type Sample = Option<[Ball; 3]>;

/// Whether `e`'s argument after `f` is a list of two variables or ranges.
pub(super) fn wanted(e: &Expr) -> bool {
    e.args().get(1).is_some_and(wanted_parameters)
}

/// Whether `v` is a list of two variables or ranges, `[u, v]` or `[u = a ..
/// b, v = c .. d]`.
pub(super) fn wanted_parameters(v: &Expr) -> bool {
    is_list(v)
        && v.args().len() == 2
        && v.args().iter().all(|a| {
            variable(a) || equation(a).is_some_and(|(l, r)| variable(l) && range(r).is_some())
        })
}

/// `v` or `v = a .. b` on a user symbol `v`, else `None`.
fn parameter(ev: &Eval<'_>, a: &Expr) -> Result<Option<Parameter>, &'static str> {
    if variable(a) {
        return Ok(Some((a.clone(), None)));
    }
    if let Some((lhs, rhs)) = equation(a)
        && variable(lhs)
        && range(rhs).is_some()
    {
        let w = window(ev, rhs).ok_or("plot: empty range")?;
        return Ok(Some((lhs.clone(), Some(w))));
    }
    Ok(None)
}

/// The window `-d .. d`.
fn default_window(d: i32) -> Window {
    Window {
        given: (Expr::from(i64::from(-d)), Expr::from(i64::from(d))),
        lo: f64::from(-d),
        hi: f64::from(d),
    }
}

/// The positional `z = e .. f` after the variables, if any.
fn z_range(ev: &Eval<'_>, rest: &[Expr]) -> Result<Option<Window>, &'static str> {
    match rest {
        [] => Ok(None),
        [a] => match parameter(ev, a)? {
            Some((_, Some(w))) => Ok(Some(w)),
            _ => Err(BAD),
        },
        _ => Err(BAD),
    }
}

/// What a surface call asks for.
enum Form {
    /// Surfaces `z = f(x, y)`, and whether given as a list.
    Functions(Vec<Expr>, bool),
    /// `[X(u, v), Y(u, v), Z(u, v)]`, and whether plotparam's (its default
    /// steps `(b - a)/sqrt(401)`, else plot3d's 0.1).
    Parametric(Expr, bool),
}

/// `PlotFunc[f, {x, y}, …]` (and `Plot`): the surfaces `z = f(x, y)`.
pub(super) fn plotfunc(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, "plot: a plot inside a plot");
    }
    let request = || -> Result<_, &'static str> {
        let (args, o) = options::read(ev, e.args())?;
        let [f, vars, rest @ ..] = args.as_slice() else {
            return Err(BAD);
        };
        let [a, b] = vars.args() else {
            return Err(BAD);
        };
        let u = parameter(ev, a)?.ok_or(BAD)?;
        let v = parameter(ev, b)?.ok_or(BAD)?;
        let z = z_range(ev, rest)?;
        let form = if is_list(f) {
            Form::Functions(f.args().to_vec(), true)
        } else {
            Form::Functions(vec![f.clone()], false)
        };
        Ok((form, u, v, z, o))
    };
    match request() {
        Ok((form, u, v, z, o)) => surfaces(ev, e, &o, form, u, v, z.as_ref()),
        Err(why) => refuse(ev, e, why),
    }
}

/// plotparam's surface `[X, Y, Z]` over `vars`, `[u = a .. b, v = c .. d]`
/// or `[u, v]` (§14.1); `rest`, the arguments after it, at most a
/// positional `z = e .. f`. `e`'s nesting is checked by the caller.
pub(super) fn plotparam(
    ev: &mut Eval<'_>,
    e: &Expr,
    f: &Expr,
    vars: &Expr,
    rest: &[Expr],
    o: &options::Options,
) -> Native {
    let request = || -> Result<_, &'static str> {
        let [a, b] = vars.args() else {
            return Err(BAD);
        };
        let u = parameter(ev, a)?.ok_or(BAD)?;
        let v = parameter(ev, b)?.ok_or(BAD)?;
        Ok((u, v, z_range(ev, rest)?))
    };
    match request() {
        Ok((u, v, z)) => {
            let form = Form::Parametric(f.clone(), true);
            surfaces(ev, e, o, form, u, v, z.as_ref())
        }
        Err(why) => refuse(ev, e, why),
    }
}

/// `Plot3D[f, x, y]`, `Plot3D[f]`, `Plot3D[{X, Y, Z}, u, v]` and the space
/// curve `Plot3D[{X, Y, Z}, t]` ([`param::space_curve`]).
pub(in crate::native) fn plot3d(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, "plot: a plot inside a plot");
    }
    let request = || -> Result<_, &'static str> {
        let (args, o) = options::read(ev, e.args())?;
        let [f, rest @ ..] = args.as_slice() else {
            return Err(BAD);
        };
        let mut params = Vec::new();
        let mut i = 0;
        while i < rest.len().min(2) {
            match parameter(ev, &rest[i])? {
                Some(p) => params.push(p),
                None => break,
            }
            i += 1;
        }
        let z = z_range(ev, &rest[i..])?;
        let parametric = is_list(f);
        if parametric && f.args().len() != 3 {
            return Err("plot3d: a parametric surface is [x, y, z]");
        }
        let (u, v) = match <[Parameter; 2]>::try_from(params) {
            Ok([u, v]) => (u, v),
            Err(mut p) if p.len() == 1 && parametric => {
                return Ok(Err((f.clone(), p.swap_remove(0), o)));
            }
            Err(p) if p.is_empty() && !parametric && rest.is_empty() => (
                (Expr::from(Symbol::new("x")), None),
                (Expr::from(Symbol::new("y")), None),
            ),
            Err(_) => return Err(BAD),
        };
        let form = if parametric {
            Form::Parametric(f.clone(), false)
        } else {
            Form::Functions(vec![f.clone()], false)
        };
        Ok(Ok((form, u, v, z, o)))
    };
    match request() {
        Ok(Ok((form, u, v, z, o))) => surfaces(ev, e, &o, form, u, v, z.as_ref()),
        Ok(Err((f, t, o))) => param::space_curve(ev, e, &f, t, o),
        Err(why) => refuse(ev, e, why),
    }
}

/// A surface's grid: its parameters, their windows, counts and steps.
struct Grid {
    u: Expr,
    v: Expr,
    ru: Window,
    rv: Window,
    nu: usize,
    nv: usize,
    du: f64,
    dv: f64,
}

impl Grid {
    /// The samples of one surface.
    fn samples(&self) -> usize {
        (self.nu + 1) * (self.nv + 1)
    }

    /// `{{u0, u1}, {v0, v1}}` as given.
    fn ranges(&self) -> Expr {
        let pair = |w: &Window| list(vec![w.given.0.clone(), w.given.1.clone()]);
        list(vec![pair(&self.ru), pair(&self.rv)])
    }
}

/// giac's `int((b - a)/h + .5)` (plot.cc:2359), saturated past the caps.
fn count(w: &Window, h: f64) -> i64 {
    let n = ((w.hi - w.lo) / h + 0.5).trunc();
    if n.is_nan() || n < 0.0 {
        0
    } else if n > 1e9 {
        1_000_000_000
    } else {
        #[allow(clippy::cast_possible_truncation, reason = "0 ≤ n ≤ 1e9")]
        let n = n as i64;
        n
    }
}

/// giac's `int(sqrt(double(n)))`.
fn isqrt(n: i64) -> i64 {
    #[allow(clippy::cast_precision_loss, reason = "a step count")]
    let r = (n as f64).sqrt().trunc();
    #[allow(clippy::cast_possible_truncation, reason = "below 2^32")]
    let r = r as i64;
    r
}

/// The magnitude of the step `v`, nonzero, else `why`.
fn step(ev: &Eval<'_>, v: &Expr, why: &'static str) -> Result<f64, &'static str> {
    real(ev, v).map(f64::abs).filter(|h| *h > 0.0).ok_or(why)
}

/// `nstep = n`, a positive integer.
fn nstep(v: &Expr) -> Result<i64, &'static str> {
    v.as_i64()
        .filter(|n| *n >= 1)
        .ok_or("plot: nstep should be a positive integer")
}

/// The function grid (plot.cc:1741-1784, :2356-2368).
fn function_grid(
    ev: &Eval<'_>,
    o: &options::Options,
    u: Parameter,
    v: Parameter,
) -> Result<Grid, &'static str> {
    let (ru, rv) = (
        u.1.unwrap_or_else(|| default_window(5)),
        v.1.unwrap_or_else(|| default_window(5)),
    );
    let (mut n, mut jstep) = (PIXELS, 0);
    for (s, h) in o.all_steps() {
        match *s {
            Symbol::N_STEP => n = nstep(h)?,
            Symbol::X_STEP => {
                n = count(&ru, step(ev, h, "plot: xstep should be a nonzero real")?);
                if jstep == 0 {
                    jstep = n;
                }
            }
            Symbol::Y_STEP => {
                jstep = count(&rv, step(ev, h, "plot: ystep should be a nonzero real")?);
            }
            _ => {}
        }
    }
    if n == PIXELS {
        n = PIXELS_SURFACE;
    }
    let (nu, nv) = if jstep == 0 {
        (isqrt(n), isqrt(n))
    } else {
        (n, jstep)
    };
    grid((u.0, ru), (v.0, rv), nu, nv, None)
}

/// The parametric grid (plot3d.cc:1046-1077, plot.cc:9207-9223), its
/// default steps plotparam's `(b - a)/sqrt(401)` per axis (plot.cc:9250-9253)
/// when `plotparam`, else 0.1.
fn parametric_grid(
    ev: &Eval<'_>,
    o: &options::Options,
    u: Parameter,
    v: Parameter,
    plotparam: bool,
) -> Result<Grid, &'static str> {
    let (ru, rv) = (
        u.1.unwrap_or_else(|| default_window(6)),
        v.1.unwrap_or_else(|| default_window(6)),
    );
    #[allow(clippy::cast_precision_loss, reason = "401")]
    let root = (PIXELS as f64).sqrt();
    let (mut us, mut vs) = if plotparam {
        ((ru.hi - ru.lo) / root, (rv.hi - rv.lo) / root)
    } else {
        (TSTEP, TSTEP)
    };
    for (s, h) in o.all_steps() {
        match *s {
            Symbol::N_STEP => {
                #[allow(clippy::cast_precision_loss, reason = "a step count")]
                let k = isqrt(nstep(h)?) as f64;
                us = (ru.hi - ru.lo) / k;
                vs = (rv.hi - rv.lo) / k;
            }
            Symbol::T_STEP => {
                us = step(ev, h, "plot: tstep should be a nonzero real")?;
                vs = us;
            }
            Symbol::U_STEP => us = step(ev, h, "plot: ustep should be a nonzero real")?,
            Symbol::V_STEP => vs = step(ev, h, "plot: vstep should be a nonzero real")?,
            _ => {}
        }
    }
    let (nu, nv) = (count(&ru, us), count(&rv, vs));
    grid((u.0, ru), (v.0, rv), nu, nv, Some((us, vs)))
}

/// The grid of `nu` by `nv` steps, `steps` or the windows over the counts;
/// refused below one step, past the cap, or when a step does not move.
fn grid(
    (u, ru): (Expr, Window),
    (v, rv): (Expr, Window),
    nu: i64,
    nv: i64,
    steps: Option<(f64, f64)>,
) -> Result<Grid, &'static str> {
    if u == v {
        return Err(BAD);
    }
    if nu < 1 || nv < 1 {
        return Err("plot: unable to discretize, try a larger xstep");
    }
    if (nu + 1).saturating_mul(nv + 1) > MAX_SURFACE {
        return Err(TOO_MANY);
    }
    #[allow(clippy::cast_precision_loss, reason = "below 16384")]
    let (du, dv) = steps.unwrap_or(((ru.hi - ru.lo) / nu as f64, (rv.hi - rv.lo) / nv as f64));
    for (w, d) in [(&ru, du), (&rv, dv)] {
        if w.lo + d <= w.lo || w.hi - d >= w.hi {
            return Err("plot: the window is too narrow for the step");
        }
    }
    Ok(Grid {
        u,
        v,
        ru,
        rv,
        nu: usize::try_from(nu).map_err(|_| TOO_MANY)?,
        nv: usize::try_from(nv).map_err(|_| TOO_MANY)?,
        du,
        dv,
    })
}

/// giac's accumulated axis: `n + 1` values from `lo` by `x += d`.
fn axis(lo: f64, d: f64, n: usize) -> Vec<f64> {
    let mut x = lo;
    (0..=n)
        .map(|_| {
            let t = x;
            x += d;
            t
        })
        .collect()
}

/// `x` as an exact ball.
fn exact(x: f64) -> Ball {
    Float::from_f64(x).map_or(Ball::ZERO, Ball::exact)
}

/// The rows of `z = f(x, y)` over the grid.
fn function_rows(
    ev: &mut Eval<'_>,
    f: &Expr,
    g: &Grid,
    xs: &[f64],
    ys: &[f64],
) -> Result<Vec<Vec<Sample>>, EvalError> {
    let mut rows = Vec::with_capacity(xs.len());
    for &x in xs {
        let fx = f.substitute(&[(g.u.clone(), at(x))]);
        let mut row = Vec::with_capacity(ys.len());
        for &y in ys {
            let z = finite_real(&evaluate(ev, &fx, &g.v, at(y))?);
            row.push(z.map(|z| [exact(x), exact(y), z]));
        }
        rows.push(row);
    }
    Ok(rows)
}

/// The rows of `[X, Y, Z](u, v)` over the grid: the list evaluated once per
/// grid point.
fn parametric_rows(
    ev: &mut Eval<'_>,
    f: &Expr,
    g: &Grid,
    us: &[f64],
    vs: &[f64],
) -> Result<Vec<Vec<Sample>>, EvalError> {
    let mut rows = Vec::with_capacity(us.len());
    for &u in us {
        let fu = f.substitute(&[(g.u.clone(), at(u))]);
        let mut row = Vec::with_capacity(vs.len());
        for &v in vs {
            let p = evaluate(ev, &fu, &g.v, at(v))?;
            row.push(coordinates(ev, &p)?);
        }
        rows.push(row);
    }
    Ok(rows)
}

/// The three coordinates of `p` when each is a finite real (a numeric
/// expression evaluated once more under `N`, as [`evaluate`]).
fn coordinates(ev: &mut Eval<'_>, p: &Expr) -> Result<Sample, EvalError> {
    let [x, y, z] = p.args() else {
        return Ok(None);
    };
    if !is_list(p) {
        return Ok(None);
    }
    let mut out = Vec::with_capacity(3);
    for c in [x, y, z] {
        match finite_real(&numeric(ev, c)?) {
            Some(b) => out.push(b),
            None => return Ok(None),
        }
    }
    Ok(<[Ball; 3]>::try_from(out).ok())
}

/// `c`, a numeric expression other than a number evaluated once more under
/// `N`.
fn numeric(ev: &mut Eval<'_>, c: &Expr) -> Result<Expr, EvalError> {
    if c.is_number() || !c.is_numeric() {
        Ok(c.clone())
    } else {
        ev.eval(&Expr::call(Symbol::N, [c.clone()]))
    }
}

/// The ball over `[a, b]` shrunk at each end by the 2D hull's `η`, `None`
/// when that closes it.
fn inner(a: f64, b: f64) -> Option<Ball> {
    let eta = ((b - a) * SHRINK).max(4.0 * f64::EPSILON * a.abs().max(b.abs()));
    if 2.0 * eta >= b - a {
        return None;
    }
    ball(a + eta, b - eta)
}

/// Whether an enclosure breaks whatever its ends (§14.3 rules 2 and 3).
fn bad(e: Enclosure) -> bool {
    matches!(
        e,
        Enclosure::Unbounded | Enclosure::NonReal | Enclosure::Jump
    )
}

/// One surface's hole pass (§14.3 rules 2-4).
pub(super) struct Cells<'a> {
    /// `f`, or the parametric `[X, Y, Z]`.
    pub(super) f: &'a Expr,
    pub(super) parametric: bool,
    pub(super) u: &'a Expr,
    pub(super) v: &'a Expr,
    pub(super) us: &'a [f64],
    pub(super) vs: &'a [f64],
    pub(super) rows: &'a [Vec<Sample>],
    /// 1/64 of the view's height on each axis, `x`, `y`, `z`.
    pub(super) narrow: [f64; 3],
}

impl Cells<'_> {
    /// What one enclosure tells per coordinate: `f` over `u` and `v`, one
    /// of them a ball (the list evaluated once for the parametric form).
    fn enclose(&self, ev: &mut Eval<'_>, u: Expr, v: Expr) -> Result<[Enclosure; 3], EvalError> {
        let fv = self.f.substitute(&[(self.v.clone(), v)]);
        let y = evaluate(ev, &fv, self.u, u)?;
        let mut out = [Enclosure::Unknown; 3];
        if !self.parametric {
            out[2] = classify(&y);
        } else if is_list(&y) && y.args().len() == 3 {
            for (o, c) in out.iter_mut().zip(y.args()) {
                *o = classify(&numeric(ev, c)?);
            }
        }
        Ok(out)
    }

    /// The edge from sample `(i, j)` to `(k, l)` (one step along one
    /// parameter): `u` and `v`, one the shrunk ball, the other exact; `None`
    /// when the ball closes (no test).
    fn edge_at(&self, (i, j): (usize, usize), (k, l): (usize, usize)) -> Option<(Expr, Expr)> {
        if k > i {
            inner(self.us[i], self.us[k]).map(|b| (Expr::from(b), at(self.vs[j])))
        } else {
            inner(self.vs[j], self.vs[l]).map(|b| (at(self.us[i]), Expr::from(b)))
        }
    }

    /// Whether the edge from sample `(i, j)` to `(k, l)` breaks, over `u` and
    /// `v` ([`Self::edge_at`]).
    fn edge(
        &self,
        ev: &mut Eval<'_>,
        (u, v): (Expr, Expr),
        (i, j): (usize, usize),
        (k, l): (usize, usize),
    ) -> Result<bool, EvalError> {
        let tells = self.enclose(ev, u, v)?;
        let ends = [&self.rows[i][j], &self.rows[k][l]];
        Ok(tells.iter().enumerate().any(|(c, &e)| match e {
            Enclosure::Real(lo, hi) => ends.iter().flat_map(|s| s.iter()).any(|s| {
                let p = bounds(&s[c]);
                let gap = (lo - p.1).max(p.0 - hi).max(0.0);
                gap > self.narrow[c] && gap > hi - lo
            }),
            e => bad(e),
        }))
    }

    /// The dropped cells `(i, j)`, ascending row-major, spending `budget`.
    pub(super) fn holes(
        &self,
        ev: &mut Eval<'_>,
        budget: &mut usize,
    ) -> Result<Vec<(usize, usize)>, EvalError> {
        let (nu, nv) = (self.us.len() - 1, self.vs.len() - 1);
        // Edge verdicts: along `u` at `i * (nv + 1) + j`, along `v` after them
        // at `nu * (nv + 1) + i * nv + j`.
        let mut tested: Vec<Option<bool>> = vec![None; nu * (nv + 1) + (nu + 1) * nv];
        let mut out = Vec::new();
        for i in 0..nu {
            for j in 0..nv {
                let corners = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
                if corners.iter().any(|&(a, b)| self.rows[a][b].is_none()) {
                    continue;
                }
                let edges = [
                    (i * (nv + 1) + j, (i, j), (i + 1, j)),
                    (i * (nv + 1) + j + 1, (i, j + 1), (i + 1, j + 1)),
                    (nu * (nv + 1) + i * nv + j, (i, j), (i, j + 1)),
                    (nu * (nv + 1) + (i + 1) * nv + j, (i + 1, j), (i + 1, j + 1)),
                ];
                let mut broken = false;
                for (slot, a, b) in edges {
                    let verdict = match (tested[slot], self.edge_at(a, b)) {
                        (Some(t), _) => t,
                        (None, None) => false,
                        (None, Some(uv)) => {
                            if *budget == 0 {
                                return Ok(out);
                            }
                            *budget -= 1;
                            self.edge(ev, uv, a, b)?
                        }
                    };
                    tested[slot] = Some(verdict);
                    broken |= verdict;
                }
                if broken {
                    out.push((i, j));
                    continue;
                }
                let (Some(bu), Some(bv)) = (
                    inner(self.us[i], self.us[i + 1]),
                    inner(self.vs[j], self.vs[j + 1]),
                ) else {
                    continue;
                };
                if *budget == 0 {
                    return Ok(out);
                }
                *budget -= 1;
                if self
                    .enclose(ev, Expr::from(bu), Expr::from(bv))?
                    .into_iter()
                    .any(bad)
                {
                    out.push((i, j));
                }
            }
        }
        Ok(out)
    }
}

/// The bulk window (§2.4, weight 1) of coordinate `k` of the kept samples.
fn spread(rows: &[Vec<Sample>], k: usize) -> (f64, f64) {
    let points: Vec<Point> = rows
        .iter()
        .flatten()
        .flatten()
        .map(|s| Point {
            x: 0.0,
            y: Some(s[k].clone()),
        })
        .collect();
    percentiles(points.iter().map(|p| (p, 1.0)))
}

/// The surfaces of `form` as graphics.
fn surfaces(
    ev: &mut Eval<'_>,
    e: &Expr,
    o: &options::Options,
    form: Form,
    u: Parameter,
    v: Parameter,
    z: Option<&Window>,
) -> Native {
    let g = match &form {
        Form::Functions(..) => function_grid(ev, o, u, v),
        Form::Parametric(_, plotparam) => parametric_grid(ev, o, u, v, *plotparam),
    };
    let g = match g {
        Ok(g) => g,
        Err(why) => return refuse(ev, e, why),
    };
    let parametric = matches!(form, Form::Parametric(..));
    let (functions, as_list) = match form {
        Form::Functions(fs, l) => (fs, l),
        Form::Parametric(f, _) => (vec![f], false),
    };
    if functions.is_empty() {
        return refuse(ev, e, BAD);
    }
    if g.samples().saturating_mul(functions.len()) > MAX_SAMPLES {
        return refuse(ev, e, TOO_MANY);
    }
    let us = axis(g.ru.lo, g.du, g.nu);
    let vs = axis(g.rv.lo, g.dv, g.nv);
    let mut graphics = Vec::with_capacity(functions.len());
    let mut budget = ENCLOSURES;
    for (k, f) in functions.iter().enumerate() {
        let rows = if parametric {
            parametric_rows(ev, f, &g, &us, &vs)?
        } else {
            function_rows(ev, f, &g, &us, &vs)?
        };
        let (sx, sy, sz) = (spread(&rows, 0), spread(&rows, 1), spread(&rows, 2));
        let (x, y) = if parametric {
            (
                options::ends(o.gl_x.as_ref(), sx),
                options::ends(o.gl_y.as_ref(), sy),
            )
        } else {
            (
                o.gl_x.as_ref().unwrap_or(&g.ru).given.clone(),
                o.gl_y.as_ref().unwrap_or(&g.rv).given.clone(),
            )
        };
        let gl_z = o.gl_z.as_ref().or(z);
        let height = |w: Option<&Window>, s: (f64, f64)| {
            let (lo, hi) = w.map_or(s, |w| (w.lo, w.hi));
            (hi - lo).abs() / 64.0
        };
        let cells = Cells {
            f,
            parametric,
            u: &g.u,
            v: &g.v,
            us: &us,
            vs: &vs,
            rows: &rows,
            // `x` and `y` read for the parametric form only.
            narrow: [
                height(o.gl_x.as_ref(), sx),
                height(o.gl_y.as_ref(), sy),
                height(gl_z, sz),
            ],
        };
        let holes = cells.holes(ev, &mut budget)?;
        let holes = holes.into_iter().flat_map(|(i, j)| [i, j]);
        let holes = holes.map(|n| Expr::from(i64::try_from(n).unwrap_or(i64::MAX)));
        let z = options::ends(gl_z, sz);
        let view = o.view_3d(x, y, z, &[]);
        let rows = rows.into_iter().map(|row| {
            list(
                row.into_iter()
                    .map(|s| {
                        s.map_or_else(
                            || Expr::from(Symbol::NULL),
                            |p| list(p.into_iter().map(Expr::from).collect()),
                        )
                    })
                    .collect(),
            )
        });
        let surface = Expr::call(
            Symbol::GRAPHIC_SURFACE,
            [
                Expr::from(o.curve(k)),
                Expr::string(o.legend(k)),
                g.ranges(),
                list(rows.collect()),
                list(holes.collect()),
            ],
        );
        graphics.push(Expr::call(
            Symbol::GRAPHIC,
            [e.clone(), view, list(vec![surface])],
        ));
    }
    Ok(Some(if as_list {
        list(graphics)
    } else {
        graphics.swap_remove(0)
    }))
}
