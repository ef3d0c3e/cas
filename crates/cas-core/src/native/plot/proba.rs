//! Markov graphs (CAS-726, CAS-DOC-63 §1, §5): giac's `plotproba`
//! (misc.cc:6564-6757), as the function plots' inert `Graphic[command,
//! view, items]` ([`super`]).
//!
//! Arguments: `M`, or `M, [p1, …, pn]`: identifiers name the states,
//! real or complex numbers place them (the list's size must be `M`'s, giac
//! ignores another); a list whose first entry is a string is a legend row
//! appended to a square `M` (giac's `_plotproba`, :6737). `M` square, or
//! with one legend row (giac's `ckmatrix` forms, :6570-6593): `(r + 1) x r`
//! as is, `r x (r + 1)` transposed first; the legend is the first row when
//! its first entry is an identifier or a string, else the last row. The
//! entries real numbers (`Int`, `Rational`, a real ball); a symbolic or
//! complex one is refused, as are fewer than 2 states (giac's dimension
//! error) and more than 7 without positions.
//!
//! The matrix test, giac's (:6596-6604): `g` the sum of the given rows as
//! vectors (the column sums, a legend row included, so the legend forms
//! never pass; vectors of other sizes padded with 0); when `g` is not `n`
//! ones the matrix is transposed and its column sums tested again; failing
//! that a warning "plotproba: not a graph matrix", still drawn. Exact sums
//! of exact entries, `f64` from the first double on.
//!
//! Positions, windows, colours and quadrants exactly giac's (:6609-6656):
//! 2 states `0`, `1`; 3 adds `0.5 + i sqrt(3)/2`; 4 adds `(l1 + l2)/3`;
//! 5 to 7 on `[-0.5, 3.5] x [-0.5, 3]` as listed below. A position given
//! replaces the default point; the quadrant and colour stay (giac's `pnt`
//! colour case has no counterpart: no position here is a point object).
//! `color = [c1, …, cn]` of `n` words replaces the vertex colours; a single
//! colour leaves them (giac, :6687); the other options change nothing but
//! the view (`gl_x`, `gl_y`, settings).
//!
//! Items, giac's order: one `GraphicPoint[pos + col, label, l_i]` per state
//! (`pos` the quadrant bits), the label the legend entry printed (a string
//! by its content, giac prints it quoted: class 5), else the position's
//! identifier, else `'A' + i`, then `":" + m_ii` when `m_ii` is not 0; then
//! one `GraphicVector[col_j, legend, l_i, l_j]` per nonzero `m_ij`, `i ≠ j`,
//! `i` then `j`, the legend `m_ij`'s text. A text: an exact entry as `p/q`,
//! a double rounded to 3 decimals (giac's `round(x, 3)`) as giac prints
//! one (`%.12g`, `.0` added to an integer). Class 5 (§9): giac draws each
//! transition as an arc `arc(l_i, l_j, 0.6)`, ours a vector `l_i -> l_j`;
//! a self-loop is not drawn (giac neither: `m_ii` is in the label).
//!
//! The view `{gl_x = a .. b, gl_y = c .. d, axes = 0}` (giac's, :6690).
//! Caps (§5): at most 40000 items; the interrupt is checked per row.

use cas_num::Rational;
use cas_num::ball::{ComplexBall, Float, Round};

use super::lines::{item, z};
use super::options::{self, Options};
use super::{Native, check_interrupt, complex_ball, is_list, list, nested, refuse};
use crate::eval::Eval;
use crate::expr::{Expr, View};
use crate::native::leftovers_three::printf_g;
use crate::symbol::Symbol;
use crate::trace::Warning;

const BAD: &str = "plotproba: a square matrix, or one with a legend row, expected";
const ENTRY: &str = "plotproba: the entries should be real numbers";
const POSITIONS: &str = "plotproba: one name or position per state expected";
const TOO_MANY: &str = "plotproba: too many items (at most 40000)";
const MAX_ITEMS: usize = 40000;
/// giac's `_QUADRANT1`, `_QUADRANT3`, `_QUADRANT4`.
const QUADRANT1: i64 = 0;
const QUADRANT3: i64 = 2 << 28;
const QUADRANT4: i64 = 3 << 28;
/// giac's `_BLACK`, `_RED`, `_MAGENTA`.
const BLACK: i64 = 0;
const RED: i64 = 1;
const MAGENTA: i64 = 5;
/// Attribute words wrap at 2^32.
const WORDS: i64 = 1 << 32;

/// A matrix entry: exact, or a double.
#[derive(Clone, Debug)]
enum Entry {
    Exact(Rational),
    Float(f64),
}

impl Entry {
    fn of(e: &Expr) -> Option<Entry> {
        match e.view() {
            View::Int(_) | View::Integer(_) | View::Rational(_) => {
                e.to_rational().map(Entry::Exact)
            }
            View::Ball(b) if b.is_finite() => Some(Entry::Float(b.mid().to_f64())),
            _ => None,
        }
    }

    fn is_zero(&self) -> bool {
        match self {
            Entry::Exact(q) => q.is_zero(),
            Entry::Float(x) => *x == 0.0,
        }
    }

    fn to_f64(&self) -> f64 {
        match self {
            Entry::Exact(q) => Float::from_rational(q, 53, Round::Nearest).0.to_f64(),
            Entry::Float(x) => *x,
        }
    }

    /// `self + other`, exact while both are.
    fn add(&self, other: &Entry) -> Entry {
        match (self, other) {
            (Entry::Exact(a), Entry::Exact(b)) => Entry::Exact(a + b),
            _ => Entry::Float(self.to_f64() + other.to_f64()),
        }
    }

    /// Whether `self` is `k`.
    fn is(&self, k: i64) -> bool {
        match self {
            Entry::Exact(q) => *q == Rational::from(k),
            #[allow(
                clippy::cast_precision_loss,
                clippy::float_cmp,
                reason = "giac's exact test of a sum against 0 or 1"
            )]
            Entry::Float(x) => *x == k as f64,
        }
    }

    /// giac's `round(x, 3)` of a double.
    fn rounded(&self) -> Entry {
        match self {
            Entry::Exact(q) => Entry::Exact(q.clone()),
            Entry::Float(x) => Entry::Float((x * 1000.0).round() / 1000.0),
        }
    }

    /// As giac prints it: `p/q`, or a double's `%.12g` with `.0` added to
    /// an integer.
    fn text(&self) -> String {
        match self {
            Entry::Exact(q) => q.to_string(),
            Entry::Float(x) => {
                let s = printf_g(*x, 12, false);
                if s.contains(['.', 'e', 'n', 'i']) {
                    s
                } else {
                    s + ".0"
                }
            }
        }
    }
}

/// A legend entry printed: a string by its content, an identifier by its
/// name, a real number as giac prints it.
fn legend_text(e: &Expr) -> Option<String> {
    if let Some(s) = e.as_str() {
        return Some(s.to_owned());
    }
    if let Some(s) = e.as_symbol() {
        return Some(s.name().to_owned());
    }
    Entry::of(e).map(|x| x.text())
}

/// Whether the column sums of `rows` (rows of any size, padded with 0) are
/// `n` ones: giac's `is_zero(_sum(m) - vecteur(n, 1))`.
fn stochastic(rows: &[&[Expr]], n: usize) -> bool {
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0).max(n);
    (0..width).all(|k| {
        let mut sum = Entry::Exact(Rational::from(0));
        for r in rows {
            if let Some(e) = r.get(k) {
                match Entry::of(e) {
                    Some(x) => sum = sum.add(&x),
                    None => return false,
                }
            }
        }
        sum.is(i64::from(k < n))
    })
}

/// The transpose of a rectangular `rows`.
fn transpose<T: Clone>(rows: &[Vec<T>]) -> Vec<Vec<T>> {
    let c = rows.first().map_or(0, Vec::len);
    (0..c)
        .map(|j| rows.iter().map(|r| r[j].clone()).collect())
        .collect()
}

/// What a call asks for.
struct Request {
    /// The square matrix as drawn (after giac's transposes).
    m: Vec<Vec<Entry>>,
    /// The legend row's texts.
    legend: Option<Vec<String>>,
    /// Per state: an identifier's name, a position.
    names: Vec<Option<String>>,
    places: Vec<Option<(f64, f64)>>,
    /// Whether giac's matrix test fails both ways.
    warn: bool,
}

/// A position: an identifier names, a number places.
#[allow(clippy::type_complexity, reason = "a name or a point")]
fn position(e: &Expr) -> Result<(Option<String>, Option<(f64, f64)>), &'static str> {
    if let Some(s) = e.as_symbol() {
        return Ok((Some(s.name().to_owned()), None));
    }
    let p = complex_ball(e)
        .filter(ComplexBall::is_finite)
        .map(|w| (w.re().mid().to_f64(), w.im().mid().to_f64()))
        .ok_or(POSITIONS)?;
    Ok((None, Some(p)))
}

/// The arguments of `e` and its options, or the reason to refuse them.
fn request(args: &[Expr]) -> Result<Request, &'static str> {
    let (matrix, second) = match args {
        [m] => (m, None),
        [m, p] if is_list(p) => (m, Some(p)),
        _ => return Err(BAD),
    };
    if !is_list(matrix) || matrix.args().is_empty() || !matrix.args().iter().all(is_list) {
        return Err(BAD);
    }
    // giac's `args`: the rows given, a string list appended (`_plotproba`).
    let mut given: Vec<&[Expr]> = matrix.args().iter().map(Expr::args).collect();
    let strings = second.filter(|p| p.args().first().is_some_and(|f| f.as_str().is_some()));
    let r0 = given.len();
    if strings.is_some() && given.iter().any(|row| row.len() != r0) {
        return Err(BAD);
    }
    if let Some(s) = strings {
        given.push(s.args());
    }
    let c0 = given[0].len();
    // Empty rows (c0 = 0) have no entry for the legend test below (CAS-742).
    if c0 == 0 || given.iter().any(|row| row.len() != c0) {
        return Err(BAD);
    }
    let mut rows: Vec<Vec<Expr>> = given.iter().map(|r| r.to_vec()).collect();
    let mut legend = None;
    if rows.len() != c0 {
        if c0 == rows.len() + 1 {
            rows = transpose(&rows);
        } else if rows.len() != c0 + 1 {
            return Err(BAD);
        }
        let first = &rows[0][0];
        let row = if first.as_symbol().is_some() || first.as_str().is_some() {
            rows.remove(0)
        } else {
            rows.pop().unwrap_or_default()
        };
        let texts = row.iter().map(legend_text).collect::<Option<Vec<_>>>();
        legend = Some(texts.ok_or("plotproba: a legend should be strings, names or numbers")?);
    }
    let n = rows.len();
    if n < 2 {
        return Err("plotproba: at least 2 states expected");
    }
    let mut m = rows
        .iter()
        .map(|r| r.iter().map(Entry::of).collect::<Option<Vec<_>>>())
        .collect::<Option<Vec<_>>>()
        .ok_or(ENTRY)?;
    let mut warn = false;
    if !stochastic(&given, n) {
        m = transpose(&m);
        // The column sums of the transpose (the given rows' sums).
        warn = !(0..n).all(|i| {
            let s = m
                .iter()
                .fold(Entry::Exact(Rational::from(0)), |s, row| s.add(&row[i]));
            s.is(1)
        });
    }
    let (mut names, mut places) = (vec![None; n], vec![None; n]);
    if let Some(p) = second.filter(|_| strings.is_none()) {
        if p.args().len() != n {
            return Err(POSITIONS);
        }
        for (i, a) in p.args().iter().enumerate() {
            (names[i], places[i]) = position(a)?;
        }
    } else if n > 7 {
        return Err("plotproba: more than 7 states need positions");
    }
    Ok(Request {
        m,
        legend,
        names,
        places,
        warn,
    })
}

/// giac's window, default points, quadrants and colours for `n` states.
#[allow(clippy::type_complexity, reason = "giac's four tables")]
fn layout(n: usize) -> ([f64; 4], Vec<(f64, f64)>, Vec<i64>, Vec<i64>) {
    let s3 = 3.0_f64.sqrt();
    let mut l = vec![(0.0, 0.0); n];
    let mut pos = vec![0; n];
    let mut col = vec![BLACK; n];
    pos[0] = QUADRANT3;
    pos[1] = QUADRANT4;
    col[1] = 35;
    let window = match n {
        2 => [-0.5, 1.5, -0.5, 0.5],
        3 | 4 => [-0.5, 1.5, -0.5, 1.0],
        _ => [-0.5, 3.5, -0.5, 3.0],
    };
    if n <= 4 {
        l[1] = (1.0, 0.0);
        if n >= 3 {
            l[2] = (0.5, s3 / 2.0);
            pos[2] = QUADRANT1;
            col[2] = 11;
        }
        if n == 4 {
            l[3] = ((1.0 + 0.5) / 3.0, (0.5 * s3) / 3.0);
            col[3] = 58;
        }
    } else {
        l[1] = (3.0, 0.0);
        l[2] = (1.5, 1.5 * s3);
        pos[2] = QUADRANT1;
        col[2] = 11;
        let y = if n == 5 { 0.75 } else { 0.5 };
        l[3] = (1.0, y);
        col[3] = 58;
        l[4] = (2.0, y);
        col[4] = MAGENTA;
        if n >= 6 {
            l[5] = (1.5, 1.366_025_403_78);
            col[5] = 220;
        }
        if n >= 7 {
            l[6] = (1.36, 0.97);
            col[6] = RED;
        }
    }
    (window, l, pos, col)
}

/// The label of state `i`.
fn label(r: &Request, i: usize) -> String {
    let mut s = match (&r.legend, &r.names[i]) {
        (Some(l), _) => l[i].clone(),
        (None, Some(name)) => name.clone(),
        (None, None) => u32::try_from(i)
            .ok()
            .and_then(|i| char::from_u32(u32::from('A') + i))
            .map_or_else(String::new, String::from),
    };
    let mii = r.m[i][i].rounded();
    if !mii.is_zero() {
        s.push(':');
        s.push_str(&mii.text());
    }
    s
}

/// `PlotProba[M, …]`: the graph of a transition matrix.
pub(in crate::native) fn plot_proba(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, "plot: a plot inside a plot");
    }
    let (args, o): (Vec<Expr>, Options) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let r = match request(&args) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let n = r.m.len();
    let edges =
        r.m.iter()
            .enumerate()
            .map(|(i, row)| {
                row.iter()
                    .enumerate()
                    .filter(|(j, x)| *j != i && !x.rounded().is_zero())
                    .count()
            })
            .sum::<usize>();
    if n + edges > MAX_ITEMS {
        return refuse(ev, e, TOO_MANY);
    }
    if r.warn {
        ev.warn(Warning::Native {
            message: "plotproba: not a graph matrix".into(),
            expr: e.clone(),
        });
    }
    let (window, mut l, pos, mut col) = layout(n);
    for (i, p) in r.places.iter().enumerate() {
        if let Some(p) = p {
            l[i] = *p;
        }
    }
    if let Some(words) = o.each(n) {
        col = words;
    }
    let Some(at) = l.iter().map(|&(x, y)| z(x, y)).collect::<Option<Vec<_>>>() else {
        return refuse(ev, e, POSITIONS);
    };
    let mut items = Vec::with_capacity(n + edges);
    for i in 0..n {
        let word = (pos[i] + col[i]).rem_euclid(WORDS);
        items.push(item(
            Symbol::GRAPHIC_POINT,
            word,
            &label(&r, i),
            vec![at[i].clone()],
        ));
    }
    for i in 0..n {
        check_interrupt(ev)?;
        for j in 0..n {
            let mij = r.m[i][j].rounded();
            if i == j || mij.is_zero() {
                continue;
            }
            let points = vec![at[i].clone(), at[j].clone()];
            items.push(item(Symbol::GRAPHIC_VECTOR, col[j], &mij.text(), points));
        }
    }
    let x = options::ends(o.gl_x.as_ref(), (window[0], window[1]));
    let y = options::ends(o.gl_y.as_ref(), (window[2], window[3]));
    let view = o.view(x, y, &[(Symbol::AXES, Expr::from(0))]);
    Ok(Some(Expr::call(
        Symbol::GRAPHIC,
        [e.clone(), view, list(items)],
    )))
}
