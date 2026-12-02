//! Intrinsic mode function plots (CAS-724, CAS-DOC-63 §1, §5): giac's
//! `imfplot` (`plotimf`), a port of `_imfplot` and `draw_imf_plot`
//! (signalprocessing.cc:5287-5386) in `f64` as giac computes, as the inert
//! `Graphic[command, view, items]` ([`super`]). Probes:
//! crates/cas-core/proto/plot/p8.cas and p7.cas:8-10, giac's answers in the
//! `.out` beside them.
//!
//! Arguments (giac's): a matrix of real numbers (integers, rationals, real
//! balls; rows the IMFs, as `emd` answers), then either one positive integer
//! `n` (the first `n` rows) or options: `count = n`, `index = i` (integers,
//! ranges `a .. b`, lists of them; the rows drawn, ascending, each once),
//! `residue = v` and `input = v` (real vectors of the rows' length, read
//! numerically), `max = true|false` (the range labels, default true),
//! `display = w` or `color = w` (the curves' word, default blue, 4). `index`
//! and `input` are matched by name (`index` reads as `FirstPosition`).
//! Refused, the call left with a warning, where giac errors: no matrix,
//! a non-real entry, a count below 1, an index out of the rows, a residue or
//! input of another length, `max` not a boolean, another option or argument;
//! and where giac reads past the rows: a count above them.
//!
//! The drawing, top to bottom, `m` counting down from the rows drawn: the
//! input as `Signal`, each row as `IMF k`, the residue as `Residue`. Each
//! at `y = 1.15*m` gives a `GraphicText` of its label (attribute 503316480
//! at `y - 0.95` when a range is shown or for the residue, else 771751936
//! at `y`); for a row with its range shown, a `GraphicText` of `1.11*a` in
//! C's `%.3g` (771751936 at `y`), `a` the row's largest magnitude; a
//! one-run `GraphicCurve` of `k + i*(v_k/(a/0.45) + (y - 0.5))`; the
//! unfilled `GraphicPolygon` of corners `(0, y - 1)`, `(len, y - 1)`,
//! `(len, y)`, `(0, y)`, attribute 56. A row of zeros (giac's curve
//! `undef-undef*i`) draws its line at `y - 0.5`, a departure. The view
//! `{gl_x = 0 .. len, gl_y = lo .. hi, axes = 0}`, `lo .. hi` the items'
//! hull.

use super::lines::{item, z};
use super::options::{self, Options, ends};
use super::{MAX_SAMPLES, Native, equation, is, is_list, list, nested, range, real, refuse};
use crate::eval::Eval;
use crate::expr::{Expr, View};
use crate::native::leftovers_three::printf_g;
use crate::symbol::Symbol;

/// giac's `_BLUE`, the curves' default word.
const BLUE: i64 = 4;
/// `_QUADRANT2 | _POINT_POINT`: a label below its point.
const BELOW: i64 = 503_316_480;
/// `_QUADRANT3 | _POINT_POINT`: a label above its point.
const ABOVE: i64 = 771_751_936;
/// The frames' word, giac's default.
const FRAME: i64 = 56;

/// A count or index below 2^53 as a double.
#[allow(
    clippy::cast_precision_loss,
    reason = "row counts and indices below 2^53: exact doubles"
)]
fn float(n: usize) -> f64 {
    n as f64
}

/// What a call asks for.
struct Request {
    imfs: Vec<Vec<f64>>,
    /// The rows drawn, ascending.
    rows: Vec<usize>,
    residue: Option<Vec<f64>>,
    input: Option<Vec<f64>>,
    show_range: bool,
    disp: i64,
}

/// `ImfPlot[imfs, …]`: the rows of `imfs` stacked.
pub(in crate::native) fn imf_plot(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, "plot: a plot inside a plot");
    }
    let r = match request(ev, e) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let len = r.imfs.first().map_or(0, Vec::len);
    let drawn = r.rows.len() + usize::from(r.input.is_some()) + usize::from(r.residue.is_some());
    if drawn.saturating_mul(len) > MAX_SAMPLES {
        return refuse(ev, e, "imfplot: too many samples (at most 40000)");
    }
    let mode = i8::from(r.show_range);
    let mut d = Drawing {
        items: Vec::with_capacity(4 * drawn),
        m: float(r.rows.len()),
        disp: r.disp,
        lo: f64::INFINITY,
        hi: f64::NEG_INFINITY,
    };
    let mut drawn_all = true;
    if let Some(v) = &r.input {
        drawn_all &= d.draw(v, "Signal", 0).is_some();
    }
    for &k in &r.rows {
        drawn_all &= d.draw(&r.imfs[k], &format!("IMF {k}"), mode).is_some();
    }
    if let Some(v) = &r.residue {
        drawn_all &= d
            .draw(v, "Residue", if r.show_range { -1 } else { 0 })
            .is_some();
    }
    if !drawn_all {
        return refuse(ev, e, "imfplot: a coordinate is not finite");
    }
    let view = Options::default().view(
        ends(None, (0.0, float(len))),
        ends(None, (d.lo, d.hi)),
        &[(Symbol::AXES, Expr::from(0))],
    );
    Ok(Some(Expr::call(
        Symbol::GRAPHIC,
        [e.clone(), view, list(d.items)],
    )))
}

/// A real number as a double: an integer, a rational or a real ball.
fn number(ev: &Eval<'_>, x: &Expr) -> Option<f64> {
    match x.view() {
        View::Int(_) | View::Integer(_) | View::Rational(_) | View::Ball(_) => real(ev, x),
        _ => None,
    }
}

/// A list of `len` numeric reals (giac's `evalf`, then `is_numericv`).
fn vector(ev: &Eval<'_>, v: &Expr, len: usize) -> Option<Vec<f64>> {
    if !is_list(v) || v.args().len() != len {
        return None;
    }
    v.args().iter().map(|x| real(ev, x)).collect()
}

/// giac's `_imfplot` argument checks, in its order.
fn request(ev: &Eval<'_>, e: &Expr) -> Result<Request, &'static str> {
    const MATRIX: &str = "imfplot: expected a matrix of real numbers";
    const POSITIVE: &str = "imfplot: expected a positive integer";
    let [m, opts @ ..] = e.args() else {
        return Err(MATRIX);
    };
    if !is_list(m) || m.args().is_empty() {
        return Err(MATRIX);
    }
    let mut imfs = Vec::with_capacity(m.args().len());
    for row in m.args() {
        if !is_list(row) || row.args().is_empty() {
            return Err(MATRIX);
        }
        let v: Option<Vec<f64>> = row.args().iter().map(|x| number(ev, x)).collect();
        imfs.push(v.ok_or(MATRIX)?);
    }
    let (n, len) = (imfs.len(), imfs[0].len());
    if imfs.iter().any(|r| r.len() != len) {
        return Err(MATRIX);
    }
    let mut r = Request {
        imfs,
        rows: Vec::new(),
        residue: None,
        input: None,
        show_range: true,
        disp: BLUE,
    };
    let mut count = n;
    if let [c] = opts
        && let Some(c) = c.as_i64()
    {
        count = usize::try_from(c)
            .ok()
            .filter(|c| *c >= 1)
            .ok_or(POSITIVE)?;
    } else {
        for o in opts {
            r.option(ev, o, n, len, &mut count)?;
        }
    }
    if r.rows.is_empty() {
        if count > n {
            return Err("imfplot: count past the IMFs");
        }
        r.rows = (0..count).collect();
    }
    Ok(r)
}

impl Request {
    /// One option of giac's, checked as giac.
    fn option(
        &mut self,
        ev: &Eval<'_>,
        o: &Expr,
        n: usize,
        len: usize,
        count: &mut usize,
    ) -> Result<(), &'static str> {
        let Some((p, v)) = equation(o) else {
            return Err("imfplot: invalid optional argument");
        };
        if is(p, Symbol::RESIDUE, "residue") {
            let v = vector(ev, v, len).ok_or("imfplot: invalid residue specification")?;
            self.residue = Some(v);
        } else if is(p, Symbol::MAX, "max") {
            self.show_range = match v.as_symbol() {
                Some(Symbol::TRUE) => true,
                Some(Symbol::FALSE) => false,
                _ => return Err("imfplot: expected a boolean value"),
            };
        } else if is(p, Symbol::COUNT, "count") {
            let c = v.as_i64().and_then(|c| usize::try_from(c).ok());
            *count = c
                .filter(|c| *c >= 1)
                .ok_or("imfplot: expected a positive integer")?;
        } else if p.as_symbol().is_some_and(|s| s.name() == "input") {
            let v = vector(ev, v, len).ok_or("imfplot: invalid original signal specification")?;
            self.input = Some(v);
        } else if is(p, Symbol::DISPLAY, "display") || is(p, Symbol::COLOR, "color") {
            self.disp = options::attribute(o).ok_or("imfplot: invalid display")?;
        } else if is(p, Symbol::FIRST_POSITION, "index") {
            let items = if is_list(v) {
                v.args()
            } else {
                std::slice::from_ref(v)
            };
            for i in items {
                self.index(i, n)?;
            }
        } else {
            return Err("imfplot: unknown option");
        }
        Ok(())
    }

    /// An `index` entry: an integer or a range of them, inside `0 .. n`.
    fn index(&mut self, i: &Expr, n: usize) -> Result<(), &'static str> {
        let row = |x: &Expr| {
            x.as_i64()
                .map(|k| usize::try_from(k).ok().filter(|k| *k < n))
        };
        let (lo, hi) = if let Some(k) = row(i) {
            let k = k.ok_or("imfplot: IMF index out of range")?;
            (k, k)
        } else if let Some((a, b)) = range(i) {
            let (Some(a), Some(b)) = (row(a), row(b)) else {
                return Err("imfplot: expected a range of integers");
            };
            match (a, b) {
                (Some(a), Some(b)) if a <= b => (a, b),
                _ => return Err("imfplot: invalid IMF index range"),
            }
        } else {
            return Err("imfplot: invalid IMF index specification");
        };
        for k in lo..=hi {
            if let Err(at) = self.rows.binary_search(&k) {
                self.rows.insert(at, k);
            }
        }
        Ok(())
    }
}

/// The items so far, giac's `m` and the points' ordinates' hull.
struct Drawing {
    items: Vec<Expr>,
    m: f64,
    disp: i64,
    lo: f64,
    hi: f64,
}

impl Drawing {
    /// The point `x + i*y`, its ordinate kept in the hull.
    fn at(&mut self, x: f64, y: f64) -> Option<Expr> {
        self.lo = self.lo.min(y);
        self.hi = self.hi.max(y);
        z(x, y)
    }

    /// A label `s` at `(0, y)`.
    fn text(&mut self, attr: i64, s: &str, y: f64) -> Option<()> {
        let p = self.at(0.0, y)?;
        self.items.push(Expr::call(
            Symbol::GRAPHIC_TEXT,
            [Expr::from(attr), Expr::string(s), p],
        ));
        Some(())
    }

    /// giac's `draw_imf_plot`: `mode` 1 a row with its range, 0 none, -1
    /// the residue. `None` when a coordinate is not finite.
    fn draw(&mut self, imf: &[f64], label: &str, mode: i8) -> Option<()> {
        let a = imf.iter().fold(0.0_f64, |a, v| a.max(v.abs()));
        let y = 1.15 * self.m;
        let len = float(imf.len());
        if mode == 0 {
            self.text(ABOVE, label, y)?;
        } else {
            self.text(BELOW, label, y - 0.95)?;
        }
        if mode == 1 {
            self.text(ABOVE, &printf_g(1.11 * a, 3, false), y)?;
        }
        // A row of zeros: giac divides by 0 (`undef`); ours keeps the line.
        let mut run = Vec::with_capacity(imf.len());
        for (k, v) in imf.iter().enumerate() {
            let v = if a == 0.0 { 0.0 } else { v / (a / 0.45) };
            run.push(self.at(float(k), v + (y - 0.5))?);
        }
        self.items.push(Expr::call(
            Symbol::GRAPHIC_CURVE,
            [
                Expr::from(self.disp),
                Expr::string(""),
                list(vec![list(run)]),
            ],
        ));
        let mut corners = Vec::with_capacity(4);
        for (x, y) in [(0.0, y - 1.0), (len, y - 1.0), (len, y), (0.0, y)] {
            corners.push(self.at(x, y)?);
        }
        self.items.push(item(
            Symbol::GRAPHIC_POLYGON,
            FRAME,
            "",
            vec![list(corners)],
        ));
        self.m -= 1.0;
        Some(())
    }
}
