//! Plot options (CAS-723, CAS-DOC-63 §1): giac's option words, read out of
//! a plot call's arguments ([`read`]) before the command reads its own.
//!
//! The words: giac's attribute values, the `_INT_COLOR` entries of
//! `lexer_tab_int.h` (bits dispatch.h:500-573), as inert builtins, their
//! values in [`WORDS`] (probed, `red + 0`). An attribute value is an
//! integer, a word, or a sum or product of them as integer arithmetic
//! (`display = red + 2*line_width_2` is 131073, as giac's), kept in `0 ..
//! 2^32` (`hidden_name` is 2^31 where giac prints -2^31).
//!
//! Attributes, giac's `read_attributs` (plot.cc:2130-2330), applied in
//! argument order to an item's default word `a`: `display = w` or `color =
//! w` gives `(a & 0xcfff0000) | w`, a list `[w0, w1, …]` gives item `k`
//! that of `w_k` (items past it keep their default); `thickness = n`, an
//! integer 1 .. 7 (else refused), gives `(a & 0xfff8ffff) | (n - 1) << 16`;
//! `style = w` gives `a | w` when `w` is an attribute value, else `a`
//! (`style = point`). After a list, each applies to each of its words.
//! `legend = "s"` (a string, else refused) is each item's legend, `legend =
//! ["a", "b", …]` (strings) item `k`'s the `k`-th (past it none, giac's for
//! a list of functions; giac keeps the list on one curve). A bare
//! attribute value holding a word (`red`, `dash_line + red`) is read as
//! `display = ` it (ours; giac ignores it); a bare integer is the
//! command's. The function plots' curve `k` ([`Options::curve`]) takes
//! giac's word plus `k`, or `w_k` and 56 past a list (probed: `display =
//! red` over two curves gives 1 and 2, `color = [red]` 1 and 56).
//!
//! The view settings, `key = value` as given, go in the graphic's view
//! after `gl_x`, `gl_y` and `gl_z` (CAS-737: a 3D view always, a 2D one
//! when given, giac ignoring it), in argument order (a repeated key keeps its
//! first place, its last value): `title`, `axes`, `labels`, `gl_ortho`,
//! `gl_xtick`, `gl_ytick`, `gl_shownames`, `gl_showaxes` (stored as
//! `axes`), `gl_x_axis_unit`, `gl_y_axis_unit`, `gl_x_axis_color`,
//! `gl_y_axis_color`, `gl_x_axis_name`, `gl_y_axis_name`, `gl_ztick`,
//! `gl_z_axis_unit`, `gl_z_axis_color`, `gl_z_axis_name`, `gl_quaternion`
//! (a list of four reals, else refused) and `gl_texture` (a string, else
//! refused) (CAS-739, CAS-DOC-63 §13.3). Steps (`xstep`,
//! `ystep`, `zstep`, `tstep`, `ustep`, `vstep`, `nstep`) are kept as given
//! and read by the command (the surfaces read `ystep`, `ustep`, `vstep`;
//! `zstep` stored only); `gl_x = a .. b`, `gl_y = c .. d` and `gl_z = e ..
//! f` are windows (refused when empty); `unfactored` a flag. A list made only of option equations is
//! read as its elements. Anything else is the command's.

use super::{COLOUR, Steps, Window, double, equation, is, is_list, list, real, window};
use crate::eval::Eval;
use crate::expr::Expr;
use crate::symbol::Symbol;

const BAD: &str = "plot: invalid argument";

/// giac's attribute words and their values (`lexer_tab_int.h` :96-451, the
/// `_INT_COLOR` entries; bits dispatch.h:500-573), probed with `word + 0`.
pub(super) const WORDS: [(Symbol, i64); 59] = [
    (Symbol::BLACK, 0),
    (Symbol::WHITE, 7),
    (Symbol::RED, 1),
    (Symbol::GREEN, 2),
    (Symbol::BLUE, 4),
    (Symbol::YELLOW, 3),
    (Symbol::MAGENTA, 5),
    (Symbol::CYAN, 6),
    (Symbol::ORANGE, 92),
    (Symbol::PURPLE, 200),
    (Symbol::PINK, 213),
    (Symbol::GREY, 47),
    (Symbol::BROWN, 122),
    (Symbol::OLIVE, 11),
    (Symbol::TEAL, 14),
    (Symbol::NAVY, 15),
    (Symbol::GOLD, 94),
    (Symbol::VIOLET, 232),
    (Symbol::LINE_WIDTH_1, 0),
    (Symbol::LINE_WIDTH_2, 1 << 16),
    (Symbol::LINE_WIDTH_3, 2 << 16),
    (Symbol::LINE_WIDTH_4, 3 << 16),
    (Symbol::LINE_WIDTH_5, 4 << 16),
    (Symbol::LINE_WIDTH_6, 5 << 16),
    (Symbol::LINE_WIDTH_7, 6 << 16),
    (Symbol::POINT_WIDTH_1, 0),
    (Symbol::POINT_WIDTH_2, 1 << 19),
    (Symbol::POINT_WIDTH_3, 2 << 19),
    (Symbol::POINT_WIDTH_4, 3 << 19),
    (Symbol::POINT_WIDTH_5, 4 << 19),
    (Symbol::POINT_WIDTH_6, 5 << 19),
    (Symbol::POINT_WIDTH_7, 6 << 19),
    (Symbol::SOLID_LINE, 0),
    (Symbol::DASH_LINE, 1 << 22),
    (Symbol::DASH_DOT_LINE, 3 << 22),
    (Symbol::DASH_DOT_DOT_LINE, 4 << 22),
    (Symbol::CAP_FLAT_LINE, 5 << 22),
    (Symbol::CAP_ROUND_LINE, 6 << 22),
    (Symbol::CAP_SQUARE_LINE, 7 << 22),
    (Symbol::RHOMBUS_POINT, 1 << 25),
    (Symbol::PLUS_POINT, 1 << 26),
    (Symbol::INVISIBLE_POINT, 1 << 27),
    (Symbol::SQUARE_POINT, 3 << 25),
    (Symbol::CROSS_POINT, 0),
    (Symbol::TRIANGLE_POINT, 5 << 25),
    (Symbol::STAR_POINT, 6 << 25),
    (Symbol::POINT_POINT, 7 << 25),
    (Symbol::FILLED, 1 << 30),
    (Symbol::FILLED_1, (1 << 30) | (6 << 19)),
    (Symbol::FILLED_2, (1 << 30) | (5 << 19)),
    (Symbol::FILLED_3, (1 << 30) | (4 << 19)),
    (Symbol::FILLED_4, (1 << 30) | (3 << 19)),
    (Symbol::FILLED_5, (1 << 30) | (2 << 19)),
    (Symbol::FILLED_6, (1 << 30) | (1 << 19)),
    (Symbol::QUADRANT_1, 0),
    (Symbol::QUADRANT_2, 1 << 28),
    (Symbol::QUADRANT_3, 1 << 29),
    (Symbol::QUADRANT_4, 3 << 28),
    (Symbol::HIDDEN_NAME, 1 << 31),
];

/// The colour bits `display` and `color` keep (plot.cc:2306).
const KEEP_COLOUR: i64 = 0xcfff_0000;
/// The bits `thickness` keeps (plot.cc:2320).
const KEEP_WIDTH: i64 = 0xfff8_ffff;
/// Attribute values lie below this.
const LIMIT: i64 = 1 << 32;

/// What an option key sets.
#[derive(Clone, Copy, Debug)]
enum Key {
    Colour,
    Thickness,
    Style,
    Legend,
    /// A view setting, stored under this key.
    View(Symbol),
    Step(Symbol),
    GlX,
    GlY,
    GlZ,
}

/// The option keys by symbol and giac name (C0008).
const KEYS: [(Symbol, &str, Key); 35] = [
    (Symbol::DISPLAY, "display", Key::Colour),
    (Symbol::COLOR, "color", Key::Colour),
    (Symbol::THICKNESS, "thickness", Key::Thickness),
    (Symbol::STYLE, "style", Key::Style),
    (Symbol::LEGEND, "legend", Key::Legend),
    (Symbol::TITLE, "title", Key::View(Symbol::TITLE)),
    (Symbol::AXES, "axes", Key::View(Symbol::AXES)),
    (Symbol::LABELS, "labels", Key::View(Symbol::LABELS)),
    (Symbol::GL_ORTHO, "gl_ortho", Key::View(Symbol::GL_ORTHO)),
    (Symbol::GL_XTICK, "gl_xtick", Key::View(Symbol::GL_XTICK)),
    (Symbol::GL_YTICK, "gl_ytick", Key::View(Symbol::GL_YTICK)),
    (
        Symbol::GL_SHOWNAMES,
        "gl_shownames",
        Key::View(Symbol::GL_SHOWNAMES),
    ),
    (Symbol::GL_SHOWAXES, "gl_showaxes", Key::View(Symbol::AXES)),
    (
        Symbol::GL_X_AXIS_UNIT,
        "gl_x_axis_unit",
        Key::View(Symbol::GL_X_AXIS_UNIT),
    ),
    (
        Symbol::GL_Y_AXIS_UNIT,
        "gl_y_axis_unit",
        Key::View(Symbol::GL_Y_AXIS_UNIT),
    ),
    (
        Symbol::GL_X_AXIS_COLOR,
        "gl_x_axis_color",
        Key::View(Symbol::GL_X_AXIS_COLOR),
    ),
    (
        Symbol::GL_Y_AXIS_COLOR,
        "gl_y_axis_color",
        Key::View(Symbol::GL_Y_AXIS_COLOR),
    ),
    (
        Symbol::GL_X_AXIS_NAME,
        "gl_x_axis_name",
        Key::View(Symbol::GL_X_AXIS_NAME),
    ),
    (
        Symbol::GL_Y_AXIS_NAME,
        "gl_y_axis_name",
        Key::View(Symbol::GL_Y_AXIS_NAME),
    ),
    (Symbol::GL_ZTICK, "gl_ztick", Key::View(Symbol::GL_ZTICK)),
    (
        Symbol::GL_Z_AXIS_UNIT,
        "gl_z_axis_unit",
        Key::View(Symbol::GL_Z_AXIS_UNIT),
    ),
    (
        Symbol::GL_Z_AXIS_COLOR,
        "gl_z_axis_color",
        Key::View(Symbol::GL_Z_AXIS_COLOR),
    ),
    (
        Symbol::GL_Z_AXIS_NAME,
        "gl_z_axis_name",
        Key::View(Symbol::GL_Z_AXIS_NAME),
    ),
    (
        Symbol::GL_QUATERNION,
        "gl_quaternion",
        Key::View(Symbol::GL_QUATERNION),
    ),
    (
        Symbol::GL_TEXTURE,
        "gl_texture",
        Key::View(Symbol::GL_TEXTURE),
    ),
    (Symbol::X_STEP, "xstep", Key::Step(Symbol::X_STEP)),
    (Symbol::Y_STEP, "ystep", Key::Step(Symbol::Y_STEP)),
    (Symbol::Z_STEP, "zstep", Key::Step(Symbol::Z_STEP)),
    (Symbol::T_STEP, "tstep", Key::Step(Symbol::T_STEP)),
    (Symbol::U_STEP, "ustep", Key::Step(Symbol::U_STEP)),
    (Symbol::V_STEP, "vstep", Key::Step(Symbol::V_STEP)),
    (Symbol::N_STEP, "nstep", Key::Step(Symbol::N_STEP)),
    (Symbol::GL_X, "gl_x", Key::GlX),
    (Symbol::GL_Y, "gl_y", Key::GlY),
    (Symbol::GL_Z, "gl_z", Key::GlZ),
];

/// The key `lhs` names.
fn key(lhs: &Expr) -> Option<Key> {
    KEYS.iter()
        .find(|(s, name, _)| is(lhs, *s, name))
        .map(|k| k.2)
}

/// An option equation.
fn option(e: &Expr) -> bool {
    equation(e).is_some_and(|(lhs, _)| key(lhs).is_some())
}

/// The symbol of the option key `lhs` names (`xstep`, `gl_x`, …), read as
/// [`read`] reads it (C0008).
pub(crate) fn key_symbol(lhs: &Expr) -> Option<Symbol> {
    KEYS.iter()
        .find(|(s, name, _)| is(lhs, *s, name))
        .map(|k| k.0)
}

/// A list [`read`] reads as its elements: option equations only.
pub(crate) fn option_list(a: &Expr) -> bool {
    is_list(a) && !a.args().is_empty() && a.args().iter().all(option)
}

/// Whether [`read`] takes the argument `a` as an option, without
/// evaluating anything (the re-sampling of `crate::graphic`).
pub(crate) fn is_option(a: &Expr) -> bool {
    option_list(a)
        || option(a)
        || is(a, Symbol::UNFACTORED, "unfactored")
        || matches!(value(a), Some((_, true)))
}

/// `e` as an attribute value: an integer, a word, or a sum or product of
/// them, in `0 .. 2^32`.
pub(crate) fn attribute_value(e: &Expr) -> Option<i64> {
    value(e).map(|v| v.0)
}

/// The value of an attribute word.
fn word(s: Symbol) -> Option<i64> {
    WORDS.iter().find(|w| w.0 == s).map(|w| w.1)
}

/// `e` as an attribute value, and whether it holds a word.
fn value(e: &Expr) -> Option<(i64, bool)> {
    fn sum(e: &Expr) -> Option<(i64, bool)> {
        if let Some(n) = e.as_i64() {
            return Some((n, false));
        }
        if let Some(s) = e.as_symbol() {
            return word(s).map(|v| (v, true));
        }
        let plus = match e.head().and_then(Expr::as_symbol) {
            Some(Symbol::PLUS) => true,
            Some(Symbol::TIMES) => false,
            _ => return None,
        };
        let mut v = i64::from(!plus);
        let mut held = false;
        for a in e.args() {
            let (w, h) = sum(a)?;
            v = if plus {
                v.checked_add(w)?
            } else {
                v.checked_mul(w)?
            };
            held |= h;
        }
        Some((v, held))
    }
    let (v, held) = sum(e)?;
    (0..LIMIT).contains(&v).then_some((v, held))
}

/// `e` as a colour word's value, giac's `_INT_COLOR` integer: one word
/// (`red`), not a plain integer.
pub(super) fn colour(e: &Expr) -> Option<i64> {
    e.as_symbol().and_then(word)
}

/// What `e` adds to an attribute word (`legend`'s arguments): an attribute
/// value holding a word, or `display = w` and `color = w`.
pub(super) fn attribute(e: &Expr) -> Option<i64> {
    match equation(e) {
        Some((lhs, rhs)) => match key(lhs) {
            Some(Key::Colour) => value(rhs).map(|v| v.0),
            _ => None,
        },
        None => value(e).filter(|v| v.1).map(|v| v.0),
    }
}

/// A legend: one for every item, or one per item.
#[derive(Clone, Debug)]
enum Legend {
    One(String),
    Each(Vec<String>),
}

/// An attribute: one word, or one per item.
#[derive(Clone, Debug)]
enum Word {
    One(i64),
    Each(Vec<i64>),
}

impl Word {
    fn map(self, f: impl Fn(i64) -> i64) -> Word {
        match self {
            Word::One(a) => Word::One(f(a)),
            Word::Each(v) => Word::Each(v.into_iter().map(f).collect()),
        }
    }
}

/// An attribute option.
#[derive(Clone, Debug)]
enum Op {
    /// `display` or `color`.
    Colour(Word),
    /// `thickness = n`: `n - 1`.
    Thickness(i64),
    /// `style = w`.
    Style(i64),
}

/// The options of a plot call.
#[derive(Clone, Debug, Default)]
pub(super) struct Options {
    /// Attribute options, in argument order.
    ops: Vec<Op>,
    legend: Option<Legend>,
    /// View settings, in argument order.
    view: Vec<(Symbol, Expr)>,
    /// Step options as given, in argument order.
    steps: Vec<(Symbol, Expr)>,
    #[allow(
        dead_code,
        reason = "stored for the implicit plots (giac's `unfactored`)"
    )]
    pub(super) unfactored: bool,
    pub(super) gl_x: Option<Window>,
    pub(super) gl_y: Option<Window>,
    pub(super) gl_z: Option<Window>,
}

/// The option arguments of `args` read, the others left in order, or the
/// reason to refuse them.
pub(super) fn read(ev: &Eval<'_>, args: &[Expr]) -> Result<(Vec<Expr>, Options), &'static str> {
    let mut o = Options::default();
    let mut rest = Vec::new();
    for a in args {
        o.take(ev, a, &mut rest)?;
    }
    Ok((rest, o))
}

impl Options {
    /// Reads `a` when it is an option, else pushes it to `rest`.
    fn take(&mut self, ev: &Eval<'_>, a: &Expr, rest: &mut Vec<Expr>) -> Result<(), &'static str> {
        if is_list(a) && !a.args().is_empty() && a.args().iter().all(option) {
            for b in a.args() {
                self.take(ev, b, rest)?;
            }
        } else if let Some((lhs, rhs)) = equation(a)
            && let Some(k) = key(lhs)
        {
            self.set(ev, k, rhs)?;
        } else if is(a, Symbol::UNFACTORED, "unfactored") {
            self.unfactored = true;
        } else if let Some((w, true)) = value(a) {
            self.ops.push(Op::Colour(Word::One(w)));
        } else {
            rest.push(a.clone());
        }
        Ok(())
    }

    fn set(&mut self, ev: &Eval<'_>, k: Key, rhs: &Expr) -> Result<(), &'static str> {
        const COLOUR_VALUE: &str = "plot: display should be an attribute value or a list of them";
        match k {
            Key::Colour => {
                let w = if is_list(rhs) {
                    let v = rhs.args().iter().map(|x| value(x).map(|v| v.0));
                    Word::Each(v.collect::<Option<_>>().ok_or(COLOUR_VALUE)?)
                } else {
                    Word::One(value(rhs).ok_or(COLOUR_VALUE)?.0)
                };
                self.ops.push(Op::Colour(w));
            }
            Key::Thickness => {
                let n = rhs.as_i64().filter(|n| (1..=7).contains(n));
                let n = n.ok_or("plot: thickness should be an integer from 1 to 7")?;
                self.ops.push(Op::Thickness(n - 1));
            }
            Key::Style => {
                if let Some((w, _)) = value(rhs) {
                    self.ops.push(Op::Style(w));
                }
            }
            Key::Legend => {
                const LEGEND: &str = "plot: legend should be a string or a list of strings";
                let legend = if is_list(rhs) {
                    let v = rhs.args().iter().map(|x| x.as_str().map(str::to_owned));
                    Legend::Each(v.collect::<Option<_>>().ok_or(LEGEND)?)
                } else {
                    Legend::One(rhs.as_str().ok_or(LEGEND)?.to_owned())
                };
                self.legend = Some(legend);
            }
            Key::View(s) => {
                if s == Symbol::GL_QUATERNION
                    && !(is_list(rhs)
                        && rhs.args().len() == 4
                        && rhs.args().iter().all(|q| real(ev, q).is_some()))
                {
                    return Err("plot: gl_quaternion should be a list of four reals");
                }
                if s == Symbol::GL_TEXTURE && rhs.as_str().is_none() {
                    return Err("plot: gl_texture should be a string");
                }
                match self.view.iter_mut().find(|v| v.0 == s) {
                    Some(v) => v.1 = rhs.clone(),
                    None => self.view.push((s, rhs.clone())),
                }
            }
            Key::Step(s) => self.steps.push((s, rhs.clone())),
            Key::GlX => self.gl_x = Some(window(ev, rhs).ok_or(BAD)?),
            Key::GlY => self.gl_y = Some(window(ev, rhs).ok_or(BAD)?),
            Key::GlZ => self.gl_z = Some(window(ev, rhs).ok_or(BAD)?),
        }
        Ok(())
    }

    /// The attribute from `default`, an item past a list taking `past`.
    fn word(&self, default: i64, past: i64) -> Word {
        let mut w = Word::One(default);
        for op in &self.ops {
            w = match (op, w) {
                (Op::Colour(Word::One(c)), w) => w.map(|a| (a & KEEP_COLOUR) | c),
                (Op::Colour(Word::Each(cs)), w) => {
                    let base = |i: usize| match &w {
                        Word::One(a) => *a,
                        Word::Each(v) => v.get(i).copied().unwrap_or(past),
                    };
                    let each = cs.iter().enumerate();
                    Word::Each(each.map(|(i, c)| (base(i) & KEEP_COLOUR) | c).collect())
                }
                (Op::Thickness(n), w) => w.map(|a| (a & KEEP_WIDTH) | *n << 16),
                (Op::Style(s), w) => w.map(|a| a | s),
            };
        }
        w
    }

    /// Item `k`'s attribute word, its default `default`.
    pub(super) fn attr(&self, k: usize, default: i64) -> i64 {
        match self.word(default, default) {
            Word::One(a) => a,
            Word::Each(v) => v.get(k).copied().unwrap_or(default),
        }
    }

    /// The function plots' curve `k`: giac's word plus `k`, or that of a
    /// list (56 past it).
    pub(super) fn curve(&self, k: usize) -> i64 {
        match self.word(COLOUR, COLOUR) {
            Word::One(a) => (a + i64::try_from(k).unwrap_or(0)) % LIMIT,
            Word::Each(v) => v.get(k).copied().unwrap_or(COLOUR),
        }
    }

    /// Item `k`'s legend, `""` by default.
    pub(super) fn legend(&self, k: usize) -> &str {
        match &self.legend {
            Some(Legend::One(s)) => s,
            Some(Legend::Each(v)) => v.get(k).map_or("", String::as_str),
            None => "",
        }
    }

    /// The words of a colour list given for exactly `n` items, else `None`
    /// (giac's `attributs[0]` as a list, plotproba's vertex colours).
    pub(super) fn each(&self, n: usize) -> Option<Vec<i64>> {
        match self.word(0, 0) {
            Word::Each(v) if v.len() == n => Some(v),
            Word::One(_) | Word::Each(_) => None,
        }
    }

    /// Whether `legend =` is given.
    pub(super) fn has_legend(&self) -> bool {
        self.legend.is_some()
    }

    /// The values given for the step `word`, in argument order.
    pub(super) fn given(&self, word: Symbol) -> impl Iterator<Item = &Expr> {
        self.steps.iter().filter(move |s| s.0 == word).map(|s| &s.1)
    }

    /// Every step option as given, in argument order.
    pub(super) fn all_steps(&self) -> &[(Symbol, Expr)] {
        &self.steps
    }

    /// The later of `word = h` (its magnitude, nonzero; else `why`) and
    /// `nstep = n` (a positive integer), each given one checked.
    pub(super) fn steps(
        &self,
        ev: &Eval<'_>,
        word: Symbol,
        why: &'static str,
    ) -> Result<Option<Steps>, &'static str> {
        let mut steps = None;
        for (s, v) in &self.steps {
            if *s == word {
                let h = real(ev, v).map(f64::abs).filter(|h| *h > 0.0);
                steps = Some(Steps::X(h.ok_or(why)?));
            } else if *s == Symbol::N_STEP {
                let n = v.as_i64().filter(|n| *n >= 1);
                steps = Some(Steps::N(
                    n.ok_or("plot: nstep should be a positive integer")?,
                ));
            }
        }
        Ok(steps)
    }

    /// The view `{gl_x = x, gl_y = y, …}`: `gl_z` when given, the
    /// command's own settings `own` but those given, then the given
    /// settings.
    pub(super) fn view(&self, x: (Expr, Expr), y: (Expr, Expr), own: &[(Symbol, Expr)]) -> Expr {
        let z = self.gl_z.as_ref().map(|w| w.given.clone());
        self.sides(x, y, z, own)
    }

    /// A 3D view `{gl_x = x, gl_y = y, gl_z = z, …}` (CAS-DOC-63 §13.3), the
    /// rest as [`Options::view`].
    pub(super) fn view_3d(
        &self,
        x: (Expr, Expr),
        y: (Expr, Expr),
        z: (Expr, Expr),
        own: &[(Symbol, Expr)],
    ) -> Expr {
        self.sides(x, y, Some(z), own)
    }

    fn sides(
        &self,
        x: (Expr, Expr),
        y: (Expr, Expr),
        z: Option<(Expr, Expr)>,
        own: &[(Symbol, Expr)],
    ) -> Expr {
        let eq = |s: Symbol, v: Expr| Expr::call(Symbol::EQUATION, [Expr::from(s), v]);
        let side = |s: Symbol, (a, b): (Expr, Expr)| eq(s, Expr::call(Symbol::RANGE, [a, b]));
        let mut view = vec![side(Symbol::GL_X, x), side(Symbol::GL_Y, y)];
        view.extend(z.map(|z| side(Symbol::GL_Z, z)));
        for (s, v) in own {
            if !self.view.iter().any(|g| g.0 == *s) {
                view.push(eq(*s, v.clone()));
            }
        }
        view.extend(self.view.iter().map(|(s, v)| eq(*s, v.clone())));
        list(view)
    }
}

/// The given window's ends, else `v`'s as exact balls.
pub(super) fn ends(given: Option<&Window>, v: (f64, f64)) -> (Expr, Expr) {
    given.map_or_else(|| (double(v.0), double(v.1)), |w| w.given.clone())
}
