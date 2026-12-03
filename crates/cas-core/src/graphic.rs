//! Graphics for clients (CAS-727, CAS-DOC-63 §1, §6, §7): the one place a
//! client reads a plot's `Graphic[command, view, items]`, decoded into plain
//! `f64` data, and rewrites its command for a new window.
//!
//! - [`graphics`]: `Some` when a value is a graphic or a flat non-empty list
//!   of graphics (§6's `graphics`, at most 64 per statement: the caller's).
//! - [`read`]: a well-formed graphic as a [`Graphic`], else `None`. Numbers
//!   are midpoints as `f64`, exact entries and numeric constants
//!   approximated through the context; ±infinity is clamped to
//!   ±`f64::MAX`; a sample that is no number (or not a number in `f64`) is dropped (a curve's
//!   runs keep their order, an emptied run is dropped). The view's ends and
//!   the coordinates of a point, segment, line, vector, polygon, text or
//!   cell must be numbers, else the graphic is not read. Items:
//!   `GraphicCurve[attr, legend, runs]` [`Shape::Curve`],
//!   `GraphicPoint[attr, legend, z]` [`Shape::Point`],
//!   `GraphicSegment`, `GraphicLine`, `GraphicVector[attr, legend, z1, z2]`,
//!   `GraphicPolygon[attr, legend, {z…}]`, `GraphicText[attr, text, z]`
//!   (no legend), `GraphicArc[attr, legend, centre, radius, a0, a1]`
//!   [`Shape::Arc`] (pie's sectors, the centre a number `x + i*y`), `GraphicCells[attr, legend, decided, undecided, words]`
//!   (cells `{x0, x1, y0, y1}`; `colors` the words' colours, `None` when the
//!   word list is empty), `GraphicSurface[attr, legend, {{u0, u1}, {v0,
//!   v1}}, rows, holes]` [`Shape::Surface`] (§13.1: rows of samples `{x, y,
//!   z}`, each a number, `Null` a hole read as `None`, rows of one length,
//!   else not read; `holes` a flat list of cell indices read as pairs), `GraphicCurve3D[attr, legend, runs]`
//!   [`Shape::Curve3D`] (runs of `{x, y, z}`, a sample that is not three
//!   numbers dropped as 2D's), `GraphicSegment3D` and `GraphicVector3D[attr,
//!   legend, p1, p2]` (§13.2, `p` three numbers). `attr` an integer decoded by [`style`] (§6's
//!   `style`, [`Line::name`], [`Cap::name`], [`Mark::name`] its JSON words);
//!   legend `""` is `None`. The view: `gl_x`, `gl_y` the ranges (required);
//!   `gl_z` a range when present (§13.3);
//!   `axes` (default true; `gl_showaxes` is stored as it; an integer other
//!   than 0 and 1, statistics' `axes = 2` or `3`, also as `axes_mode`), `gl_ortho`,
//!   `gl_shownames` booleans (`True`, `False` or a number, nonzero true);
//!   `title` a string; `labels` a list of two strings; `gl_xtick`,
//!   `gl_ytick`, `gl_x_axis_unit`, `gl_y_axis_unit` numbers;
//!   `gl_x_axis_color`, `gl_y_axis_color` attribute values as `"#rrggbb"`;
//!   `gl_x_axis_name`, `gl_y_axis_name` strings; their `z` forms
//!   (`gl_ztick`, `gl_z_axis_unit`, `gl_z_axis_color`, `gl_z_axis_name`)
//!   alike; `gl_quaternion` a list of four numbers, `gl_texture` a string
//!   (CAS-739, §13.3). A setting of another form keeps its default.
//!   [`Graphic::is_3d`]: any surface, space curve, 3D segment or vector.
//! - [`resample`]: the command to evaluate for a new window `x` (and `y`,
//!   and `z`), §7 as built. `z` given: `gl_z = e .. f` appended, replacing
//!   any, after the rules below (never a sampling variable; the caller
//!   gives it for a 3D graphic only). Option lists are read as their elements; ends are exact
//!   balls of the doubles (`x = a .. b`).
//!   - `plotfunc`, `plot`: the variable (`x`, `x = a .. b` or `x, a, b`;
//!     none: `x` inserted after `f`) becomes `x = a .. b`; `gl_x` is
//!     dropped. `y` given: a second range (`y = c .. d`) and `gl_y` are
//!     dropped and `gl_y = c .. d` appended; `None` leaves them.
//!   - `DrawInv`: its variable is the vertical axis (§2's `y + i*x`), so it
//!     takes `y` (as above, `gl_y` and a second range dropped) and `x` is
//!     `gl_x = a .. b`, replacing any (departs from §7, which lists it with
//!     the commands taking `x`).
//!   - `plotarea`: its `x = a .. b` (second argument) rewritten, `gl_x`
//!     dropped; `y` given: `gl_y = c .. d` replacing any.
//!   - `plotimplicit`, `plotinequation`, `plotcontour`, `plotdensity` (the
//!     variables `x, y`, `[x, y]`, ranges or their list; none: `x = a .. b,
//!     y` inserted after `f`): `x` rewritten, `gl_x` dropped; `y` given: the
//!     `y` variable rewritten, `gl_y` dropped.
//!   - Surfaces as the lattice commands: `plotfunc` or `plot` whose
//!     argument after `f` is a 2-list of variables or ranges, and `plot3d`
//!     (`f, x, y`, ranged or bare; none: `x = a .. b, y` inserted). The
//!     parametric `plot3d([X, Y, Z], u, v)` gets the view only (below), as
//!     `plotparam`: `u` and `v` are no window.
//!     `gl_z` and `z = e .. f` are never resampled (§7: the z window is
//!     view only; `z` given sets `gl_z`, which wins over `z = e .. f`).
//!   - `plotfield` (`[x, y]`, `x, y` sides, either a range; trailing ranges
//!     of its variables): the `x` side rewritten and trailing `x` ranges
//!     dropped, `gl_x` dropped; `y` given: likewise for `y` and `gl_y`.
//!   - Steps: `xstep = h` becomes `nstep = Floor[(b0 - a0)/Abs[h] + 1/2]`
//!     in its place (the original count, giac's `int(width/h + .5)`;
//!     evaluated by the caller) for `plotfunc`, `plot`, `DrawInv` and
//!     `plotfield`; the lattice commands, which have no `nstep`, get
//!     `xstep = h (b - a)/(b0 - a0)` (and `ystep` by the heights when `y`
//!     is given; `plotfield`'s `ystep` too), so the cell count stays.
//!     `nstep`, `tstep` and the others stay. `(a0, b0)` are the variable's
//!     ends as given (`-5 .. 5` by default).
//!   - Every other command (`plotparam`, its curves and surfaces, plot3d's
//!     space curve, `frame_3d` and the 3D unit vectors, `plotpolar`, `plotlist`,
//!     `plotseq`, `bezier`, the `Line` and paper commands, `plotwav`,
//!     `plotspectrum`, `imfplot`, `plotproba`, `plotode`, …), and one whose
//!     arguments are not of the forms above, only gets `gl_x = a .. b`
//!     (and `gl_y = c .. d` when given) replacing any.

#![allow(
    clippy::many_single_char_names,
    reason = "x, y, a, b, h mirror the notation of CAS-DOC-63 §7"
)]

use cas_num::ball::{Float, Round};

use crate::native::approximation;
use crate::native::plot::options::{attribute_value, is_option, key_symbol, option_list};
use crate::native::plot::{GraphicRef, double, graphic as graphic_ref};
use crate::{Context, Expr, Symbol, View as Form};

pub use crate::native::plot::colour::{Cap, Line, Mark, Style, style};

#[cfg(test)]
mod tests;

/// A graphic decoded.
#[derive(Clone, Debug)]
pub struct Graphic {
    /// The kept command, as evaluated.
    pub command: Expr,
    pub view: View,
    pub items: Vec<Item>,
}

/// The view's window and settings (CAS-DOC-63 §6's `view`).
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub x: (f64, f64),
    pub y: (f64, f64),
    /// `gl_z`: a 3D graphic's (CAS-DOC-63 §13.3), or one given to a 2D
    /// command.
    pub z: Option<(f64, f64)>,
    /// True by default.
    pub axes: bool,
    pub ortho: bool,
    pub title: Option<String>,
    pub labels: Option<(String, String)>,
    pub xtick: Option<f64>,
    pub ytick: Option<f64>,
    pub shownames: bool,
    /// `x`, `y`.
    pub axis_unit: [Option<f64>; 2],
    /// `x`, `y`, as `"#rrggbb"`.
    pub axis_color: [Option<String>; 2],
    /// `x`, `y`.
    pub axis_name: [Option<String>; 2],
    /// `gl_ztick`.
    pub ztick: Option<f64>,
    /// `gl_z_axis_unit`.
    pub z_axis_unit: Option<f64>,
    /// `gl_z_axis_color`, as `"#rrggbb"`.
    pub z_axis_color: Option<String>,
    /// `gl_z_axis_name`.
    pub z_axis_name: Option<String>,
    /// `gl_quaternion`, the 3D view's rotation.
    pub quaternion: Option<[f64; 4]>,
    /// `gl_texture`.
    pub texture: Option<String>,
    /// `axes` when an integer other than 0 and 1 (statistics' 2 and 3).
    pub axes_mode: Option<i64>,
}

/// One primitive.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub style: Style,
    /// `None` for `""` and for text.
    pub legend: Option<String>,
    pub shape: Shape,
}

/// A primitive's geometry; points are `(x, y)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// The runs, each drawn as one polyline.
    Curve(Vec<Vec<(f64, f64)>>),
    Point((f64, f64)),
    Segment((f64, f64), (f64, f64)),
    Line((f64, f64), (f64, f64)),
    Vector((f64, f64), (f64, f64)),
    /// Closed implicitly.
    Polygon(Vec<(f64, f64)>),
    Text {
        at: (f64, f64),
        text: String,
    },
    /// Cells `[x0, x1, y0, y1]`; `colors` one per decided cell.
    Cells {
        decided: Vec<[f64; 4]>,
        undecided: Vec<[f64; 4]>,
        colors: Option<Vec<String>>,
    },
    /// A surface (CAS-DOC-63 §13.1): `ranges` `[(u0, u1), (v0, v1)]`;
    /// `rows` the samples `(x, y, z)` row by row, `None` a hole; `holes`
    /// the dropped cells `(i, j)`.
    Surface {
        ranges: [(f64, f64); 2],
        rows: Vec<Vec<Option<(f64, f64, f64)>>>,
        holes: Vec<(usize, usize)>,
    },
    /// A space curve's runs of `(x, y, z)` (CAS-DOC-63 §13.2).
    Curve3D(Vec<Vec<(f64, f64, f64)>>),
    Segment3D((f64, f64, f64), (f64, f64, f64)),
    Vector3D((f64, f64, f64), (f64, f64, f64)),
    /// A sector (pie's): `angles` `(a0, a1)` in radians.
    Arc {
        center: (f64, f64),
        radius: f64,
        angles: (f64, f64),
    },
}

impl Graphic {
    /// Whether any item is a surface, space curve, 3D segment or 3D vector.
    #[must_use]
    pub fn is_3d(&self) -> bool {
        self.items.iter().any(|i| {
            matches!(
                i.shape,
                Shape::Surface { .. }
                    | Shape::Curve3D(_)
                    | Shape::Segment3D(..)
                    | Shape::Vector3D(..)
            )
        })
    }
}

/// `e` when a graphic, or the graphics of a flat non-empty list of them.
#[must_use]
pub fn graphics(e: &Expr) -> Option<Vec<&Expr>> {
    if graphic_ref(e).is_some() {
        return Some(vec![e]);
    }
    let all =
        is_list(e) && !e.args().is_empty() && e.args().iter().all(|g| graphic_ref(g).is_some());
    all.then(|| e.args().iter().collect())
}

/// The graphic `e` decoded, when well formed.
#[must_use]
pub fn read(ctx: &Context, e: &Expr) -> Option<Graphic> {
    let GraphicRef {
        command,
        view,
        items,
    } = graphic_ref(e)?;
    let view = read_view(ctx, view)?;
    let items = items
        .iter()
        .map(|i| item(ctx, i))
        .collect::<Option<Vec<_>>>()?;
    Some(Graphic {
        command: command.clone(),
        view,
        items,
    })
}

fn is_list(e: &Expr) -> bool {
    e.head().and_then(Expr::as_symbol) == Some(Symbol::LIST)
}

fn head(e: &Expr) -> Option<Symbol> {
    e.head().and_then(Expr::as_symbol)
}

/// The sides of an equation.
fn equation(e: &Expr) -> Option<(&Expr, &Expr)> {
    match (head(e), e.args()) {
        (Some(Symbol::EQUATION | Symbol::EQUAL), [l, r]) => Some((l, r)),
        _ => None,
    }
}

/// The ends of `a .. b`.
fn range(e: &Expr) -> Option<(&Expr, &Expr)> {
    match (head(e), e.args()) {
        (Some(Symbol::RANGE), [a, b]) => Some((a, b)),
        _ => None,
    }
}

/// A double clamped to the finite ones; `None` for NaN.
fn clamp(x: f64) -> Option<f64> {
    (!x.is_nan()).then(|| x.clamp(-f64::MAX, f64::MAX))
}

/// `e` as `(re, im)` doubles: midpoints, exact numbers rounded to nearest,
/// other numeric expressions approximated through `ctx`.
fn number(ctx: &Context, e: &Expr) -> Option<(f64, f64)> {
    let (re, im) = match e.view() {
        Form::Int(_) | Form::Integer(_) | Form::Rational(_) => (
            Float::from_rational(&e.to_rational()?, 53, Round::Nearest)
                .0
                .to_f64(),
            0.0,
        ),
        Form::Ball(b) => (b.mid().to_f64(), 0.0),
        Form::ComplexBall(z) => (z.re().mid().to_f64(), z.im().mid().to_f64()),
        _ if e.is_numeric() => {
            let a = approximation(ctx, e, 53).ok()?;
            return match a.view() {
                Form::Ball(_) | Form::ComplexBall(_) => number(ctx, &a),
                _ => None,
            };
        }
        _ => return None,
    };
    Some((clamp(re)?, clamp(im)?))
}

/// `e` as a real double.
fn real(ctx: &Context, e: &Expr) -> Option<f64> {
    number(ctx, e).map(|z| z.0)
}

/// A range's ends as doubles.
fn ends(ctx: &Context, e: &Expr) -> Option<(f64, f64)> {
    let (a, b) = range(e)?;
    Some((real(ctx, a)?, real(ctx, b)?))
}

fn boolean(ctx: &Context, e: &Expr) -> Option<bool> {
    match e.as_symbol() {
        Some(Symbol::TRUE) => Some(true),
        Some(Symbol::FALSE) => Some(false),
        _ => real(ctx, e).map(|x| x != 0.0),
    }
}

fn string(e: &Expr) -> Option<String> {
    e.as_str().map(str::to_owned)
}

fn read_view(ctx: &Context, view: &[Expr]) -> Option<View> {
    let mut x = None;
    let mut y = None;
    let mut v = View {
        x: (0.0, 0.0),
        y: (0.0, 0.0),
        z: None,
        axes: true,
        ortho: false,
        title: None,
        labels: None,
        xtick: None,
        ytick: None,
        shownames: false,
        axis_unit: [None, None],
        axis_color: [None, None],
        axis_name: [None, None],
        ztick: None,
        z_axis_unit: None,
        z_axis_color: None,
        z_axis_name: None,
        quaternion: None,
        texture: None,
        axes_mode: None,
    };
    let colour = |e: &Expr| attribute_value(e).map(|w| style(w).color);
    for s in view {
        let Some((lhs, rhs)) = equation(s) else {
            continue;
        };
        let Some(key) = lhs.as_symbol() else {
            continue;
        };
        match key {
            Symbol::GL_X => x = Some(ends(ctx, rhs)?),
            Symbol::GL_Y => y = Some(ends(ctx, rhs)?),
            Symbol::GL_Z => v.z = Some(ends(ctx, rhs)?),
            Symbol::AXES => {
                v.axes = boolean(ctx, rhs).unwrap_or(true);
                v.axes_mode = rhs.as_i64().filter(|n| !matches!(n, 0 | 1));
            }
            Symbol::GL_ORTHO => v.ortho = boolean(ctx, rhs).unwrap_or(false),
            Symbol::GL_SHOWNAMES => v.shownames = boolean(ctx, rhs).unwrap_or(false),
            Symbol::TITLE => v.title = string(rhs),
            Symbol::LABELS => {
                v.labels = match rhs.args() {
                    [a, b] if is_list(rhs) => string(a).zip(string(b)),
                    _ => None,
                };
            }
            Symbol::GL_XTICK => v.xtick = real(ctx, rhs),
            Symbol::GL_YTICK => v.ytick = real(ctx, rhs),
            Symbol::GL_X_AXIS_UNIT => v.axis_unit[0] = real(ctx, rhs),
            Symbol::GL_Y_AXIS_UNIT => v.axis_unit[1] = real(ctx, rhs),
            Symbol::GL_X_AXIS_COLOR => v.axis_color[0] = colour(rhs),
            Symbol::GL_Y_AXIS_COLOR => v.axis_color[1] = colour(rhs),
            Symbol::GL_X_AXIS_NAME => v.axis_name[0] = string(rhs),
            Symbol::GL_Y_AXIS_NAME => v.axis_name[1] = string(rhs),
            Symbol::GL_ZTICK => v.ztick = real(ctx, rhs),
            Symbol::GL_Z_AXIS_UNIT => v.z_axis_unit = real(ctx, rhs),
            Symbol::GL_Z_AXIS_COLOR => v.z_axis_color = colour(rhs),
            Symbol::GL_Z_AXIS_NAME => v.z_axis_name = string(rhs),
            Symbol::GL_QUATERNION => {
                let q = rhs.args().iter().map(|q| real(ctx, q));
                v.quaternion = q
                    .collect::<Option<Vec<_>>>()
                    .and_then(|q| q.try_into().ok())
                    .filter(|_| is_list(rhs));
            }
            Symbol::GL_TEXTURE => v.texture = string(rhs),
            _ => {}
        }
    }
    v.x = x?;
    v.y = y?;
    Some(v)
}

/// Samples `z…` as points, those that are no number dropped.
fn samples(ctx: &Context, list: &Expr) -> Option<Vec<(f64, f64)>> {
    is_list(list).then(|| list.args().iter().filter_map(|z| number(ctx, z)).collect())
}

/// Points `z…`, each a number.
fn points(ctx: &Context, list: &Expr) -> Option<Vec<(f64, f64)>> {
    if !is_list(list) {
        return None;
    }
    list.args().iter().map(|z| number(ctx, z)).collect()
}

/// Cells `{x0, x1, y0, y1}…`.
fn cells(ctx: &Context, list: &Expr) -> Option<Vec<[f64; 4]>> {
    if !is_list(list) {
        return None;
    }
    let cell = |c: &Expr| match c.args() {
        [x0, x1, y0, y1] if is_list(c) => Some([
            real(ctx, x0)?,
            real(ctx, x1)?,
            real(ctx, y0)?,
            real(ctx, y1)?,
        ]),
        _ => None,
    };
    list.args().iter().map(cell).collect()
}

/// A point `{x, y, z}` of three numbers.
fn point_3d(ctx: &Context, p: &Expr) -> Option<(f64, f64, f64)> {
    match p.args() {
        [x, y, z] if is_list(p) => Some((real(ctx, x)?, real(ctx, y)?, real(ctx, z)?)),
        _ => None,
    }
}

/// A surface's `{{u0, u1}, {v0, v1}}`, `rows` (samples `{x, y, z}` or
/// `Null`) and flat `holes` `{i0, j0, i1, j1, …}`.
fn surface(ctx: &Context, ranges: &Expr, rows: &Expr, holes: &Expr) -> Option<Shape> {
    let pair = |e: &Expr| match e.args() {
        [a, b] if is_list(e) => Some((real(ctx, a)?, real(ctx, b)?)),
        _ => None,
    };
    let ranges = match ranges.args() {
        [u, v] if is_list(ranges) => [pair(u)?, pair(v)?],
        _ => return None,
    };
    let sample = |s: &Expr| match s.args() {
        _ if s.as_symbol() == Some(Symbol::NULL) => Some(None),
        [x, y, z] if is_list(s) => Some(Some((real(ctx, x)?, real(ctx, y)?, real(ctx, z)?))),
        _ => None,
    };
    let row = |r: &Expr| {
        is_list(r)
            .then(|| r.args().iter().map(sample).collect::<Option<Vec<_>>>())
            .flatten()
    };
    let rows = is_list(rows)
        .then(|| rows.args().iter().map(row).collect::<Option<Vec<_>>>())
        .flatten()?;
    if rows.iter().any(|r| r.len() != rows[0].len()) {
        return None;
    }
    if !is_list(holes) || holes.args().len() % 2 != 0 {
        return None;
    }
    let index = |e: &Expr| e.as_i64().and_then(|n| usize::try_from(n).ok());
    let holes = holes
        .args()
        .chunks(2)
        .map(|c| Some((index(&c[0])?, index(&c[1])?)))
        .collect::<Option<Vec<_>>>()?;
    Some(Shape::Surface {
        ranges,
        rows,
        holes,
    })
}

fn item(ctx: &Context, e: &Expr) -> Option<Item> {
    let kind = head(e)?;
    let [attr, legend, rest @ ..] = e.args() else {
        return None;
    };
    let look = style(attr.as_i64()?);
    let legend = legend.as_str()?;
    let z = |e: &Expr| number(ctx, e);
    let shape = match (kind, rest) {
        (Symbol::GRAPHIC_CURVE, [runs]) if is_list(runs) => {
            let runs = runs
                .args()
                .iter()
                .map(|r| samples(ctx, r))
                .collect::<Option<Vec<_>>>()?;
            Shape::Curve(runs.into_iter().filter(|r| !r.is_empty()).collect())
        }
        (Symbol::GRAPHIC_POINT, [p]) => Shape::Point(z(p)?),
        (Symbol::GRAPHIC_SEGMENT, [a, b]) => Shape::Segment(z(a)?, z(b)?),
        (Symbol::GRAPHIC_LINE, [a, b]) => Shape::Line(z(a)?, z(b)?),
        (Symbol::GRAPHIC_VECTOR, [a, b]) => Shape::Vector(z(a)?, z(b)?),
        (Symbol::GRAPHIC_POLYGON, [ps]) => Shape::Polygon(points(ctx, ps)?),
        (Symbol::GRAPHIC_TEXT, [p]) => {
            return Some(Item {
                style: look,
                legend: None,
                shape: Shape::Text {
                    at: z(p)?,
                    text: legend.to_owned(),
                },
            });
        }
        (Symbol::GRAPHIC_CELLS, [decided, undecided, words]) if is_list(words) => {
            let colors = words
                .args()
                .iter()
                .map(|w| w.as_i64().map(|w| style(w).color))
                .collect::<Option<Vec<_>>>()?;
            Shape::Cells {
                decided: cells(ctx, decided)?,
                undecided: cells(ctx, undecided)?,
                colors: (!colors.is_empty()).then_some(colors),
            }
        }
        (Symbol::GRAPHIC_SURFACE, [ranges, rows, holes]) => surface(ctx, ranges, rows, holes)?,
        (Symbol::GRAPHIC_CURVE_3D, [runs]) if is_list(runs) => {
            let run = |r: &Expr| {
                is_list(r).then(|| r.args().iter().filter_map(|p| point_3d(ctx, p)).collect())
            };
            let runs = runs
                .args()
                .iter()
                .map(run)
                .collect::<Option<Vec<Vec<_>>>>()?;
            Shape::Curve3D(runs.into_iter().filter(|r| !r.is_empty()).collect())
        }
        (Symbol::GRAPHIC_SEGMENT_3D, [a, b]) => {
            Shape::Segment3D(point_3d(ctx, a)?, point_3d(ctx, b)?)
        }
        (Symbol::GRAPHIC_VECTOR_3D, [a, b]) => {
            Shape::Vector3D(point_3d(ctx, a)?, point_3d(ctx, b)?)
        }
        (Symbol::GRAPHIC_ARC, [c, r, a0, a1]) => Shape::Arc {
            center: z(c)?,
            radius: real(ctx, r)?,
            angles: (real(ctx, a0)?, real(ctx, a1)?),
        },
        _ => return None,
    };
    Some(Item {
        style: look,
        legend: (!legend.is_empty()).then(|| legend.to_owned()),
        shape,
    })
}

/// The command `command` to evaluate for the window `x` (and `y`; `None`
/// keeps the command's own rule; `z` given sets `gl_z`), per the module's
/// rules (§7).
#[must_use]
pub fn resample(
    command: &Expr,
    x: (f64, f64),
    y: Option<(f64, f64)>,
    z: Option<(f64, f64)>,
) -> Expr {
    let Some(h) = command.head() else {
        return command.clone();
    };
    // Option lists read as their elements.
    let mut args = Vec::with_capacity(command.args().len());
    for a in command.args() {
        if option_list(a) {
            args.extend(a.args().iter().cloned());
        } else {
            args.push(a.clone());
        }
    }
    let mut c = Call::new(args);
    let done = match h.as_symbol() {
        Some(Symbol::PLOT | Symbol::PLOT_FUNC) if c.surface() => c.lattice(x, y),
        Some(Symbol::PLOT | Symbol::PLOT_FUNC) => c.function(x, y, false),
        Some(Symbol::DRAW_INV) => c.function(x, y, true),
        // A parametric surface's u and v are no window: view only (as plotparam).
        Some(Symbol::PLOT3D) if c.parametric() => None,
        Some(Symbol::PLOT_AREA) => c.area(x, y),
        Some(
            Symbol::PLOT3D
            | Symbol::PLOT_IMPLICIT
            | Symbol::PLOT_INEQUATION
            | Symbol::PLOT_CONTOUR
            | Symbol::PLOT_DENSITY,
        ) => c.lattice(x, y),
        Some(Symbol::PLOT_FIELD) => c.field(x, y),
        _ => None,
    };
    if done.is_none() {
        c = Call::new(c.args);
        c.view_only(x, y);
    }
    if let Some(z) = z {
        c.set_window(Symbol::GL_Z, z);
    }
    Expr::apply(h, &c.finish())
}

/// A command's arguments being rewritten: each original argument becomes
/// its slot's expressions, then `tail` is appended.
struct Call {
    args: Vec<Expr>,
    slots: Vec<Vec<Expr>>,
    tail: Vec<Expr>,
}

/// A window variable: its name, its ends as given (`-5 .. 5` by default).
struct Variable {
    name: Expr,
    ends: (Expr, Expr),
}

fn eq(lhs: Expr, rhs: Expr) -> Expr {
    Expr::call(Symbol::EQUATION, [lhs, rhs])
}

fn span((a, b): (f64, f64)) -> Expr {
    Expr::call(Symbol::RANGE, [double(a), double(b)])
}

fn minus(b: Expr, a: Expr) -> Expr {
    Expr::call(
        Symbol::PLUS,
        [b, Expr::call(Symbol::TIMES, [Expr::from(-1), a])],
    )
}

fn inverse(e: Expr) -> Expr {
    Expr::call(Symbol::POWER, [e, Expr::from(-1)])
}

/// A symbol a user may plot over.
fn is_variable(e: &Expr) -> bool {
    e.as_symbol().is_some_and(|s| !s.is_builtin())
}

/// `v = a .. b` with a user symbol `v`.
fn ranged(e: &Expr) -> Option<(&Expr, (&Expr, &Expr))> {
    let (lhs, rhs) = equation(e)?;
    is_variable(lhs).then_some((lhs, range(rhs)?))
}

/// The default window, `-5 .. 5`.
fn default_ends() -> (Expr, Expr) {
    (Expr::from(-5), Expr::from(5))
}

/// A bare variable or `v = a .. b`.
fn side(e: &Expr) -> Option<Variable> {
    if is_variable(e) {
        return Some(Variable {
            name: e.clone(),
            ends: default_ends(),
        });
    }
    let (name, (a, b)) = ranged(e)?;
    Some(Variable {
        name: name.clone(),
        ends: (a.clone(), b.clone()),
    })
}

impl Call {
    fn new(args: Vec<Expr>) -> Call {
        let slots = args.iter().map(|a| vec![a.clone()]).collect();
        Call {
            args,
            slots,
            tail: Vec::new(),
        }
    }

    fn finish(self) -> Vec<Expr> {
        self.slots.into_iter().flatten().chain(self.tail).collect()
    }

    /// The indices of the arguments that are not options.
    fn positional(&self) -> Vec<usize> {
        (0..self.args.len())
            .filter(|&i| !is_option(&self.args[i]))
            .collect()
    }

    /// The indices of the options whose key is `key`.
    fn options(&self, key: Symbol) -> Vec<usize> {
        (0..self.args.len())
            .filter(|&i| {
                is_option(&self.args[i])
                    && equation(&self.args[i]).and_then(|(lhs, _)| key_symbol(lhs)) == Some(key)
            })
            .collect()
    }

    fn drop_options(&mut self, key: Symbol) {
        for i in self.options(key) {
            self.slots[i].clear();
        }
    }

    /// `key = c .. d` replacing any.
    fn set_window(&mut self, key: Symbol, w: (f64, f64)) {
        self.drop_options(key);
        self.tail.push(eq(Expr::from(key), span(w)));
    }

    fn view_only(&mut self, x: (f64, f64), y: Option<(f64, f64)>) {
        self.set_window(Symbol::GL_X, x);
        if let Some(y) = y {
            self.set_window(Symbol::GL_Y, y);
        }
    }

    /// Each `xstep = h` as `nstep = Floor[(b0 - a0)/Abs[h] + 1/2]`.
    fn steps_to_count(&mut self, (a0, b0): &(Expr, Expr)) {
        for i in self.options(Symbol::X_STEP) {
            let Some((_, h)) = equation(&self.args[i]) else {
                continue;
            };
            let ratio = Expr::call(
                Symbol::TIMES,
                [
                    minus(b0.clone(), a0.clone()),
                    inverse(Expr::call(Symbol::ABS, [h.clone()])),
                ],
            );
            let half = inverse(Expr::from(2));
            let n = Expr::call(Symbol::FLOOR, [Expr::call(Symbol::PLUS, [ratio, half])]);
            self.slots[i] = vec![eq(Expr::from(Symbol::N_STEP), n)];
        }
    }

    /// Each `word = h` as `word = h (b - a)/(b0 - a0)`.
    fn scale_steps(&mut self, word: Symbol, (a0, b0): &(Expr, Expr), (a, b): (f64, f64)) {
        for i in self.options(word) {
            let Some((lhs, h)) = equation(&self.args[i]) else {
                continue;
            };
            let h = Expr::call(
                Symbol::TIMES,
                [
                    h.clone(),
                    minus(double(b), double(a)),
                    inverse(minus(b0.clone(), a0.clone())),
                ],
            );
            self.slots[i] = vec![eq(lhs.clone(), h)];
        }
    }

    /// Whether the argument after `f` is a 2-list of variables or ranges
    /// (`plotfunc`'s surface form).
    fn surface(&self) -> bool {
        self.positional().get(1).is_some_and(|&i| {
            let l = &self.args[i];
            is_list(l)
                && l.args().len() == 2
                && l.args()
                    .iter()
                    .all(|a| is_variable(a) || ranged(a).is_some())
        })
    }

    /// Whether the first argument is a list (`plot3d`'s `[X, Y, Z]` form).
    fn parametric(&self) -> bool {
        self.positional()
            .first()
            .is_some_and(|&i| is_list(&self.args[i]))
    }

    /// `plotfunc`, `plot`, `DrawInv` (`inverse`).
    fn function(&mut self, x: (f64, f64), y: Option<(f64, f64)>, inverse: bool) -> Option<()> {
        let p = self.positional();
        let (&f, rest) = p.split_first()?;
        // The variable's window, and the second range's slot.
        let new = if inverse { y } else { Some(x) };
        let (ends, second) = match rest {
            [] => {
                if let Some(w) = new {
                    self.slots[f].push(eq(Expr::from(Symbol::new("x")), span(w)));
                }
                (default_ends(), None)
            }
            [i, more @ ..] => {
                let a = &self.args[*i];
                if let Some((name, (lo, hi))) = ranged(a) {
                    let ends = (lo.clone(), hi.clone());
                    if let Some(w) = new {
                        self.slots[*i] = vec![eq(name.clone(), span(w))];
                    }
                    (ends, more.first())
                } else if is_variable(a) {
                    let name = a.clone();
                    let (ends, after) = match more {
                        [j, k, after @ ..]
                            if equation(&self.args[*j]).is_none()
                                && equation(&self.args[*k]).is_none() =>
                        {
                            if new.is_some() {
                                self.slots[*j].clear();
                                self.slots[*k].clear();
                            }
                            ((self.args[*j].clone(), self.args[*k].clone()), after)
                        }
                        _ => (default_ends(), more),
                    };
                    if let Some(w) = new {
                        self.slots[*i] = vec![eq(name, span(w))];
                    }
                    (ends, after.first())
                } else {
                    return None;
                }
            }
        };
        let second = second.copied().filter(|&j| ranged(&self.args[j]).is_some());
        self.steps_to_count(&ends);
        if let Some(y) = y {
            if let Some(j) = second {
                self.slots[j].clear();
            }
            if inverse {
                self.drop_options(Symbol::GL_Y);
            } else {
                self.set_window(Symbol::GL_Y, y);
            }
        }
        if inverse {
            self.set_window(Symbol::GL_X, x);
        } else {
            self.drop_options(Symbol::GL_X);
        }
        Some(())
    }

    /// `plotarea`: `f, x = a .. b, …`.
    fn area(&mut self, x: (f64, f64), y: Option<(f64, f64)>) -> Option<()> {
        let p = self.positional();
        let &i = p.get(1)?;
        let (name, _) = ranged(&self.args[i])?;
        self.slots[i] = vec![eq(name.clone(), span(x))];
        self.drop_options(Symbol::GL_X);
        if let Some(y) = y {
            self.set_window(Symbol::GL_Y, y);
        }
        Some(())
    }

    /// `plotimplicit`, `plotinequation`, `plotcontour`, `plotdensity`.
    fn lattice(&mut self, x: (f64, f64), y: Option<(f64, f64)>) -> Option<()> {
        let p = self.positional();
        let (&f, rest) = p.split_first()?;
        let vars: (Variable, Variable) = match rest {
            [] => {
                let x_name = Expr::from(Symbol::new("x"));
                let y_name = Expr::from(Symbol::new("y"));
                self.slots[f].push(eq(x_name.clone(), span(x)));
                self.slots[f].push(match y {
                    Some(w) => eq(y_name.clone(), span(w)),
                    None => y_name.clone(),
                });
                (
                    Variable {
                        name: x_name,
                        ends: default_ends(),
                    },
                    Variable {
                        name: y_name,
                        ends: default_ends(),
                    },
                )
            }
            [l, ..] if is_list(&self.args[*l]) => {
                let [a, b] = self.args[*l].args() else {
                    return None;
                };
                let (vx, vy) = (side(a)?, side(b)?);
                let mut elements = vec![eq(vx.name.clone(), span(x)), b.clone()];
                if let Some(w) = y {
                    elements[1] = eq(vy.name.clone(), span(w));
                }
                self.slots[*l] = vec![Expr::call(Symbol::LIST, elements)];
                (vx, vy)
            }
            [i, j, ..] => {
                let (vx, vy) = (side(&self.args[*i])?, side(&self.args[*j])?);
                self.slots[*i] = vec![eq(vx.name.clone(), span(x))];
                if let Some(w) = y {
                    self.slots[*j] = vec![eq(vy.name.clone(), span(w))];
                }
                (vx, vy)
            }
            [_] => return None,
        };
        self.scale_steps(Symbol::X_STEP, &vars.0.ends, x);
        self.drop_options(Symbol::GL_X);
        if let Some(y) = y {
            self.scale_steps(Symbol::Y_STEP, &vars.1.ends, y);
            self.drop_options(Symbol::GL_Y);
        }
        Some(())
    }

    /// `plotfield`: `f, [x, y]` or `f, x, y` (each side bare or ranged),
    /// then ranges of its variables.
    fn field(&mut self, x: (f64, f64), y: Option<(f64, f64)>) -> Option<()> {
        let p: Vec<usize> = self
            .positional()
            .into_iter()
            .filter(|&i| {
                let a = &self.args[i];
                a.as_symbol() != Some(Symbol::NORMALIZE)
                    && equation(a).is_none_or(|(lhs, _)| lhs.as_symbol() != Some(Symbol::PLOT_ODE))
            })
            .collect();
        let [_, second, after @ ..] = p.as_slice() else {
            return None;
        };
        let (mut vx, mut vy, tail) = if is_list(&self.args[*second]) {
            let [a, b] = self.args[*second].args() else {
                return None;
            };
            let (vx, vy) = (side(a)?, side(b)?);
            let mut elements = vec![eq(vx.name.clone(), span(x)), b.clone()];
            if let Some(w) = y {
                elements[1] = eq(vy.name.clone(), span(w));
            }
            self.slots[*second] = vec![Expr::call(Symbol::LIST, elements)];
            (vx, vy, after)
        } else {
            let [third, tail @ ..] = after else {
                return None;
            };
            let (vx, vy) = (side(&self.args[*second])?, side(&self.args[*third])?);
            self.slots[*second] = vec![eq(vx.name.clone(), span(x))];
            if let Some(w) = y {
                self.slots[*third] = vec![eq(vy.name.clone(), span(w))];
            }
            (vx, vy, tail)
        };
        // Trailing ranges override the sides' (the original window).
        for &t in tail {
            let (lhs, (a, b)) = ranged(&self.args[t])?;
            if *lhs == vx.name {
                vx.ends = (a.clone(), b.clone());
                self.slots[t].clear();
            } else if *lhs == vy.name {
                vy.ends = (a.clone(), b.clone());
                if y.is_some() {
                    self.slots[t].clear();
                }
            } else {
                return None;
            }
        }
        self.steps_to_count(&vx.ends);
        self.drop_options(Symbol::GL_X);
        if let Some(y) = y {
            self.scale_steps(Symbol::Y_STEP, &vy.ends, y);
            self.drop_options(Symbol::GL_Y);
        }
        Some(())
    }
}
