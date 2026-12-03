//! Function plots (CAS-721, CAS-DOC-63 §5), one call per input: `Plot`,
//! `PlotFunc` or `DrawInv` of a random `f` in `x` (numbers, `x`, `+ - * /
//! ^`, `sin`, `cos`, `tan`, `sqrt`, `ln`, `exp`, `abs`, `floor`, `sign`,
//! poles `1/(x - c)`), or a list of 1 to 3 of them, over a window `a .. b`
//! (finite; small most of the time, else tiny, huge or reversed) given as
//! `x = a .. b`, `x, a, b` or not at all, adaptive or under `xstep` or
//! `nstep` (0, negative and huge ones too), with small limits. The answer
//! is an error, the call left, or a `Graphic` with one curve per function,
//! runs not empty, samples balls of finite radius (no NaN; a midpoint past
//! `f64` is fine), at most 10001 per curve under steps, `min(2001,
//! 40000/curves)` adaptive and 40000 per call, and for `Plot` and
//! `PlotFunc` real parts inside the range (giac's last step may pass `b` by
//! less than half a step) with `gl_x` the range as given. Evaluating the
//! call again gives the same answer.
//!
//! Half the inputs drive T4's curve commands instead (CAS-722):
//! `plotparam` (`[x, y]` or one `z` from the same `f`) and `plotpolar` over
//! the same windows given as `x = a .. b`, `x, a, b` or not at all, under
//! the same steps as `tstep`/`nstep`; `bezier` of 2 to 6 small points
//! (complex or `[x, y]`), `plot` or not, steps or not; `plotlist` of 1 to
//! 50 small numbers or pairs; `plotseq` (`x = [u0, a, b]`, `x = u0`, `u0`
//! or `x, u0`, `n` at most 30 in magnitude); `Line`, `LineHorz`,
//! `LineVert` of small numbers; the four papers (`ux`, `angle`, `uy`, small
//! `x =`/`y =` windows); `plotwav` and `plotspectrum` of a `createwav` of
//! at most 2048 samples in one or two channels at a random sample rate
//! (a range in samples or seconds, `tstep`; a band positional or as
//! `frequencies`, `bins`); `plotimplicit` and `plotinequation` of a random
//! `f` in `x` and `y` (a relation, `and`/`or`, bare; a list), small windows,
//! `xstep`/`ystep` at most 16 cells per axis (CAS-724); `imfplot` of a
//! small matrix and its own options (CAS-724); `plotarea` of a random `f`
//! over the same windows, `n` 0 to 64 and a method word or not, each curve
//! at most 402 samples (CAS-725); `plotfield` of a random `f` in `x` and
//! `y` or a pair, `normalize`, `plotode =`, `xstep`/`ystep`/`nstep` (over
//! the 4096-vector cap sometimes), and `plotode` of a random `y′ = f` or a
//! system from small starts over the same windows, `tstep`/`nstep`, each
//! curve at most 10000 samples (CAS-726); `plotproba` of a small matrix
//! (ragged sometimes), a legend row, names, positions or strings
//! (CAS-726); `histogram`, `bar_plot` and `pie` of small data in every
//! form (CAS-734); `boxwhisker`, `scatterplot`, `polygonplot`,
//! `polygonscatterplot`, `batons` and `plotcdf` of small data, matrices,
//! two lists, laws, windows (CAS-735); the six regression plots of a small
//! matrix (three columns sometimes) or two lists, a degree for the
//! polynomial one, `w, t0, P0` for the logistic one (CAS-736); surfaces
//! (CAS-737): `plotfunc(f, [x, y])` and `plot3d(f, x, y)` or `plot3d(f)` of
//! a random `f` of `x` and `y` (a list sometimes), `plot3d([X, Y, Z], u, v)`
//! or `plotparam([X, Y, Z], [u, v])` (CAS-738),
//! small ranges or none, `xstep`/`ystep`, `ustep`/`vstep` or `nstep` (past
//! the 16384 cap sometimes), `z = a .. b` or `gl_z =`: equal rows, at most
//! 16384 samples a surface and 40000 a call, each `Null` or three finite
//! balls, holes an even list of cells ascending row-major, each in the grid
//! with no `Null` corner; space curves (CAS-738) `plotparam([X, Y, Z], x =
//! a .. b)`, `plotparam([X, Y, Z], x)` or `plot3d([X, Y, Z], x = a .. b)`
//! under `tstep`/`nstep` or none, and `frame_3d`, `Ox_3d_unit_vector`,
//! `Oy_3d_unit_vector`, `Oz_3d_unit_vector`: 3D items only, every point
//! `{x, y, z}`, a space curve's runs non-empty. The answer is an
//! error, the call left, or a `Graphic` of three arguments, at most 40000
//! items, every ball under them
//! finite, and under uniform steps each parametric or Bézier curve at most
//! giac's `n + 1` samples (`n = int((b - a)/h + .5)` or `nstep`).
//!
//! Every call above also draws 0 to 3 options (CAS-723): `display` or
//! `color` of a word, a sum or multiple of words, an integer or a list of
//! them, `thickness` 0 to 8, `style`, `legend` (a string, a list or a
//! number), `title`, `axes`, `labels`, `gl_ortho`, `gl_shownames`,
//! `gl_showaxes`, `gl_xtick`, `gl_ytick`, `gl_x_axis_unit`, a bare word,
//! and for T4's commands `gl_x`/`gl_y` windows; every item's attribute word
//! is an integer in `0 .. 2^32`, the view at least `gl_x` and `gl_y`. One
//! input in 4 instead calls `rgb`, `hsv`, `rgb2hsv`, `hsv2rgb`, `rgb2xyz`,
//! `xyz2rgb` or `colormap` on 0 to 4 random arguments (integers small,
//! edge or huge, doubles, hex and map strings, colour words, triples,
//! `inv`/`reverse`/`display`, lists of map names, counts up to 50): the
//! same answer twice, and a drawing at most 40000 items with finite balls
//! and attribute words in range.
//!
//! Cost: by the caps one call is at most about 200000 evaluations of `f`
//! (a surface call 40000 samples plus 32768 enclosures, CAS-DOC-63 §16);
//! `f` is at most 3 deep and step counts above 64 come from 1 input in 4 at most.
//! A clip is longer than 64 samples in 1 input in 4.
#![no_main]

use arbitrary::{Result, Unstructured};
use cas_core::{Context, Expr, Limits, STACK_PER_LEVEL, Symbol, View};
use cas_num::ball::{Ball, Float};
use cas_num::{Integer, Rational};
use libfuzzer_sys::fuzz_target;

/// What the thread keeps besides its levels, as in the eval target.
const RESERVE: usize = 256 << 10;
const RECURSION: u32 = 64;

fn x() -> Expr {
    Expr::from(Symbol::new("x"))
}

/// The regression plots (CAS-736): 1 to 20 rows of small values, as a
/// matrix of 2 columns (3 sometimes) or two lists; the polynomial one's
/// degree -1 to 4; the logistic one's values, `t0` and `P0`.
fn fits(u: &mut Unstructured<'_>) -> Result<(Symbol, Vec<Expr>)> {
    let heads = [
        Symbol::LINEAR_REGRESSION_PLOT,
        Symbol::EXPONENTIAL_REGRESSION_PLOT,
        Symbol::LOGARITHMIC_REGRESSION_PLOT,
        Symbol::POWER_REGRESSION_PLOT,
        Symbol::POLYNOMIAL_REGRESSION_PLOT,
        Symbol::LOGISTIC_REGRESSION_PLOT,
    ];
    let head = heads[u.choose_index(heads.len())?];
    let n = u.int_in_range(1usize..=20)?;
    let values = |u: &mut Unstructured<'_>| (0..n).map(|_| small(u)).collect::<Result<Vec<_>>>();
    if head == Symbol::LOGISTIC_REGRESSION_PLOT {
        return Ok((head, vec![list(values(u)?), small(u)?, small(u)?]));
    }
    let mut args = if u.ratio(1, 2)? {
        let width = if u.ratio(1, 8)? { 3 } else { 2 };
        let mut rows = Vec::with_capacity(n);
        for _ in 0..n {
            rows.push(list((0..width).map(|_| small(u)).collect::<Result<Vec<_>>>()?));
        }
        vec![list(rows)]
    } else {
        vec![list(values(u)?), list(values(u)?)]
    };
    if head == Symbol::POLYNOMIAL_REGRESSION_PLOT {
        args.push(Expr::from(u.int_in_range(-1i64..=4)?));
    }
    Ok((head, args))
}

fn small(u: &mut Unstructured<'_>) -> Result<Expr> {
    let n = u.int_in_range(-4i64..=4)?;
    Ok(if u.ratio(1, 3)? {
        Expr::from(Rational::new(Integer::from(n), Integer::from(u.int_in_range(2i64..=5)?)))
    } else {
        Expr::from(n)
    })
}

/// A double as an exact ball.
fn double(v: f64) -> Expr {
    Float::from_f64(v).map_or_else(|| Expr::from(0), |f| Expr::from(Ball::exact(f)))
}

/// A random `f`, `depth` deep at most.
fn term(u: &mut Unstructured<'_>, depth: u32) -> Result<Expr> {
    if depth == 0 || u.ratio(1, 4)? {
        return if u.ratio(1, 2)? { Ok(x()) } else { small(u) };
    }
    let g = term(u, depth - 1)?;
    let call = |s: Symbol, g: Expr| Expr::call(s, [g]);
    Ok(match u.int_in_range(0..=14u8)? {
        0 => g + term(u, depth - 1)?,
        1 => g + Expr::from(-1) * term(u, depth - 1)?,
        2 => g * term(u, depth - 1)?,
        3 => g * term(u, depth - 1)?.pow(-1),
        4 => g.pow(small(u)?),
        5 => call(Symbol::SIN, g),
        6 => call(Symbol::COS, g),
        7 => call(Symbol::TAN, g),
        8 => call(Symbol::SQRT, g),
        9 => call(Symbol::LOG, g),
        10 => call(Symbol::EXP, g),
        11 => call(Symbol::ABS, g),
        12 => call(Symbol::FLOOR, g),
        13 => call(Symbol::SIGN, g),
        _ => g * (x() + Expr::from(-1) * small(u)?).pow(-1),
    })
}

/// One end of the window: as given, and as the double plot reads.
fn end(v: f64) -> (Expr, f64) {
    #[allow(clippy::cast_possible_truncation, reason = "checked integral and small")]
    if v.fract() == 0.0 && v.abs() < 1e15 {
        (Expr::from(v as i64), v)
    } else {
        (double(v), v)
    }
}

/// The window's ends `(a, b)`: possibly reversed or empty.
fn window(u: &mut Unstructured<'_>) -> Result<(f64, f64)> {
    let (a, b) = match u.int_in_range(0..=7u8)? {
        // Tiny: `c .. c + 2^-k`.
        0 => {
            let c = f64::from(u.int_in_range(-3i32..=3)?);
            (c, c + (-f64::from(u.int_in_range(10i32..=60)?)).exp2())
        }
        // Huge, its width possibly past `f64`.
        1 => {
            let big = [1e10, 1e100, 1e300, f64::MAX / 2.0, f64::MAX];
            let a = big[u.choose_index(big.len())?];
            let b = big[u.choose_index(big.len())?];
            (-a, b)
        }
        // Reversed or empty.
        2 => {
            let a = f64::from(u.int_in_range(-10i32..=10)?);
            (a, a - f64::from(u.int_in_range(0i32..=10)?))
        }
        _ => {
            let a = f64::from(u.int_in_range(-10i32..=9)?);
            (a, a + f64::from(u.int_in_range(1i32..=10)?))
        }
    };
    Ok((a, b))
}

/// The step option.
#[derive(Clone, Copy, Debug)]
enum Steps {
    Adaptive,
    X(f64),
    N(i64),
}

fn steps(u: &mut Unstructured<'_>, span: f64) -> Result<Steps> {
    Ok(match u.int_in_range(0..=7u8)? {
        0..=2 => Steps::Adaptive,
        3 | 4 => Steps::N(u.int_in_range(1i64..=64)?),
        5 => Steps::X(span / f64::from(u.int_in_range(1i32..=64)?)),
        _ => {
            if u.ratio(1, 2)? {
                let n = [0, -1, 100, 10000, 10001, 1 << 40, i64::MAX];
                Steps::N(n[u.choose_index(n.len())?])
            } else {
                let k = [0.0, 1e-300, -10.0, 100.0, 10000.0, 20000.0];
                let k = k[u.choose_index(k.len())?];
                Steps::X(if k == 0.0 { 0.0 } else { span / k })
            }
        }
    })
}

fn equation(lhs: Expr, rhs: Expr) -> Expr {
    Expr::call(Symbol::EQUATION, [lhs, rhs])
}

fn range(a: Expr, b: Expr) -> Expr {
    Expr::call(Symbol::RANGE, [a, b])
}

fn is_head(e: &Expr, s: Symbol) -> bool {
    e.head().and_then(Expr::as_symbol) == Some(s)
}

/// The samples' bound past `hi` under `steps`, giac's `x < hi + step/2`.
fn last(lo: f64, hi: f64, steps: Steps) -> f64 {
    #[allow(clippy::cast_precision_loss, reason = "at most 10000 when it answers")]
    let step = match steps {
        Steps::Adaptive => 0.0,
        Steps::N(n) => (hi - lo) / n as f64,
        Steps::X(h) => (hi - lo) / ((hi - lo) / h.abs() + 0.5).trunc(),
    };
    hi + step / 2.0
}

fn list(items: Vec<Expr>) -> Expr {
    Expr::call(Symbol::LIST, items)
}

/// A point `[x, y]` or a real `x`.
fn point(u: &mut Unstructured<'_>) -> Result<Expr> {
    Ok(if u.ratio(1, 2)? { list(vec![small(u)?, small(u)?]) } else { small(u)? })
}

/// Pushes `tstep = h` or `nstep = n` under `steps`; giac's sample count
/// `n + 1` over `a .. b` (`n = int((b - a)/h + .5)`), `default` adaptive.
fn uniform(args: &mut Vec<Expr>, steps: Steps, a: f64, b: f64, default: f64) -> f64 {
    #[allow(clippy::cast_precision_loss, reason = "a bound, refused past 10000")]
    match steps {
        Steps::Adaptive => default,
        Steps::N(n) => {
            args.push(equation(Expr::from(Symbol::N_STEP), Expr::from(n)));
            n as f64 + 1.0
        }
        Steps::X(h) => {
            args.push(equation(Expr::from(Symbol::T_STEP), double(h)));
            ((b - a) / h.abs() + 0.5).trunc() + 1.0
        }
    }
}

/// `plotparam`/`plotpolar`: the curve, a window in `x` given three ways or
/// none (`t = -6 .. 6`), steps; the per-curve sample bound when uniform.
fn parametric(u: &mut Unstructured<'_>, head: Symbol) -> Result<(Vec<Expr>, f64)> {
    let mut args = vec![if head == Symbol::PLOT_PARAM && u.ratio(1, 2)? {
        list(vec![term(u, 2)?, term(u, 2)?])
    } else {
        term(u, 3)?
    }];
    let (lo, hi) = window(u)?;
    let ((a, lo), (b, hi)) = (end(lo), end(hi));
    let (lo, hi) = match u.int_in_range(0..=3u8)? {
        0 => (-6.0, 6.0),
        1 => {
            args.extend([x(), a, b]);
            (lo, hi)
        }
        _ => {
            args.push(equation(x(), range(a, b)));
            (lo, hi)
        }
    };
    let steps = steps(u, hi - lo)?;
    let cap = uniform(&mut args, steps, lo, hi, f64::INFINITY);
    // A width past `f64` gives no bound (the call is refused or adaptive).
    Ok((args, if cap.is_nan() { f64::INFINITY } else { cap }))
}

/// `bezier(P0, …, Pn [, plot] [, steps])` over `t = 0 .. 1`.
fn bezier(u: &mut Unstructured<'_>) -> Result<(Vec<Expr>, f64)> {
    let mut args = Vec::new();
    for _ in 0..u.int_in_range(2u8..=6)? {
        args.push(point(u)?);
    }
    if u.ratio(1, 2)? {
        args.push(Expr::from(Symbol::PLOT));
    }
    let steps = steps(u, 1.0)?;
    let cap = uniform(&mut args, steps, 0.0, 1.0, 101.0);
    Ok((args, cap))
}

/// `plotseq(f, …)`: `x = [u0, a, b]`, `x = u0`, `u0` or `x, u0`, `n ≤ 30`.
fn sequence(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let mut args = vec![term(u, 3)?];
    let u0 = small(u)?;
    match u.int_in_range(0..=3u8)? {
        0 => {
            let a = u.int_in_range(-10i64..=9)?;
            let b = a + u.int_in_range(1i64..=10)?;
            args.push(equation(x(), list(vec![u0, Expr::from(a), Expr::from(b)])));
        }
        1 => args.push(equation(x(), u0)),
        2 => args.push(u0),
        _ => args.extend([x(), u0]),
    }
    if u.ratio(3, 4)? {
        args.push(Expr::from(u.int_in_range(-30i64..=30)?));
    }
    Ok(args)
}

/// A paper's `ux`, `angle`, `uy` by position and small windows.
fn paper(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let mut args = Vec::new();
    for k in 0..u.int_in_range(0u8..=3)? {
        args.push(if k == 1 && u.ratio(1, 2)? {
            double(std::f64::consts::PI / f64::from(u.int_in_range(1i32..=8)?))
        } else {
            small(u)?
        });
    }
    for s in ["x", "y"] {
        if u.ratio(1, 2)? {
            let a = u.int_in_range(-5i64..=4)?;
            let b = a + u.int_in_range(-1i64..=5)?;
            args.push(equation(Expr::from(Symbol::new(s)), range(Expr::from(a), Expr::from(b))));
        }
    }
    Ok(args)
}

/// `createwav` of at most 2048 small samples, one or two channels.
fn clip(u: &mut Unstructured<'_>) -> Result<(Expr, i64)> {
    let len = if u.ratio(3, 4)? {
        u.int_in_range(1usize..=64)?
    } else {
        u.int_in_range(1usize..=2048)?
    };
    let channels = if u.ratio(1, 4)? { 2 } else { 1 };
    let mut rows = Vec::with_capacity(channels);
    for _ in 0..channels {
        let mut row = Vec::with_capacity(len);
        for _ in 0..len {
            row.push(Expr::from(u.int_in_range(-8i64..=8)?));
        }
        rows.push(list(row));
    }
    let data = if channels == 1 { rows.swap_remove(0) } else { list(rows) };
    let rates = [1, 7, 100, 1000, 8000, 44100];
    let sr = rates[u.choose_index(rates.len())?];
    let rate = equation(Expr::from(Symbol::SAMPLE_RATE), Expr::from(sr));
    Ok((Expr::call(Symbol::CREATE_WAV, [data, rate]), sr))
}

/// `plotwav(clip, [range], [tstep])`.
fn wav(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let (clip, _) = clip(u)?;
    let mut args = vec![clip];
    if u.ratio(1, 2)? {
        let a = u.int_in_range(-2i64..=100)?;
        let b = a + u.int_in_range(-2i64..=2000)?;
        let r = if u.ratio(1, 2)? {
            list(vec![Expr::from(a), Expr::from(b)])
        } else {
            range(small(u)?, small(u)?)
        };
        args.push(equation(Expr::from(Symbol::RANGE), r));
    }
    if u.ratio(1, 3)? {
        let h = [0.0, 1e-6, 1e-3, 0.01, 0.5, 2.0, -1.0];
        args.push(equation(Expr::from(Symbol::T_STEP), double(h[u.choose_index(h.len())?])));
    }
    Ok(args)
}

/// `plotspectrum(clip, [[lo, hi] | frequencies = lo .. hi], [bins = 2^k])`.
fn spectrum(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let (clip, sr) = clip(u)?;
    let mut args = vec![clip];
    let lo = u.int_in_range(-10..=sr / 2)?;
    let hi = lo + u.int_in_range(-1..=sr / 2 + 10)?;
    match u.int_in_range(0..=2u8)? {
        0 => {}
        1 => args.push(list(vec![Expr::from(lo), Expr::from(hi)])),
        _ => args.push(equation(
            Expr::from(Symbol::FREQUENCIES),
            range(Expr::from(lo), Expr::from(hi)),
        )),
    }
    if u.ratio(1, 2)? {
        let bins = if u.ratio(1, 8)? {
            u.int_in_range(0i64..=100)?
        } else {
            1 << u.int_in_range(1u32..=11)?
        };
        args.push(equation(Expr::from(Symbol::BINS), Expr::from(bins)));
    }
    Ok(args)
}

/// Attribute words: colours, widths, styles, fill, quadrants, `hidden_name`.
const WORDS: [Symbol; 16] = [
    Symbol::BLACK,
    Symbol::RED,
    Symbol::BLUE,
    Symbol::ORANGE,
    Symbol::VIOLET,
    Symbol::LINE_WIDTH_2,
    Symbol::LINE_WIDTH_7,
    Symbol::POINT_WIDTH_5,
    Symbol::DASH_LINE,
    Symbol::CAP_ROUND_LINE,
    Symbol::STAR_POINT,
    Symbol::FILLED,
    Symbol::FILLED_3,
    Symbol::QUADRANT_2,
    Symbol::QUADRANT_4,
    Symbol::HIDDEN_NAME,
];

fn word(u: &mut Unstructured<'_>) -> Result<Expr> {
    Ok(Expr::from(WORDS[u.choose_index(WORDS.len())?]))
}

/// An attribute value: a word, a sum or a multiple of words, or (`int`)
/// an integer, possibly out of range.
fn attribute(u: &mut Unstructured<'_>, int: bool) -> Result<Expr> {
    Ok(match u.int_in_range(0..=3u8)? {
        0 => word(u)?,
        1 => word(u)? + word(u)?,
        2 => Expr::from(u.int_in_range(1i64..=3)?) * word(u)?,
        _ if int => Expr::from([0i64, 1, 56, 255, -1, 1 << 31, 1 << 32][u.choose_index(7)?]),
        _ => word(u)? + word(u)? + word(u)?,
    })
}

/// 0 to 3 display and view options (the 3D ones of CAS-739 too, a
/// quaternion of 3 or 4 entries); `windows` adds `gl_x`/`gl_y`.
fn options(u: &mut Unstructured<'_>, windows: bool) -> Result<Vec<Expr>> {
    let eq = |s: Symbol, v: Expr| equation(Expr::from(s), v);
    let mut args = Vec::new();
    for _ in 0..u.int_in_range(0u8..=3)? {
        args.push(match u.int_in_range(0..=12u8)? {
            0 => eq([Symbol::DISPLAY, Symbol::COLOR][u.choose_index(2)?], attribute(u, true)?),
            1 => {
                let mut each = Vec::new();
                for _ in 0..u.int_in_range(0u8..=3)? {
                    each.push(attribute(u, true)?);
                }
                eq(Symbol::COLOR, list(each))
            }
            2 => eq(Symbol::THICKNESS, Expr::from(u.int_in_range(0i64..=8)?)),
            3 => eq(Symbol::STYLE, attribute(u, true)?),
            4 => eq(
                Symbol::LEGEND,
                match u.int_in_range(0..=2u8)? {
                    0 => Expr::string("a"),
                    1 => list(vec![Expr::string("a"), Expr::string("b")]),
                    _ => small(u)?,
                },
            ),
            5 => eq(Symbol::TITLE, Expr::string("T")),
            6 => eq(Symbol::AXES, Expr::from(u.int_in_range(0i64..=3)?)),
            7 => eq(Symbol::LABELS, list(vec![Expr::string("x"), Expr::string("y")])),
            8 => {
                let s = [Symbol::GL_ORTHO, Symbol::GL_SHOWNAMES, Symbol::GL_SHOWAXES];
                eq(s[u.choose_index(3)?], Expr::from(Symbol::TRUE))
            }
            9 => {
                let s = [Symbol::GL_XTICK, Symbol::GL_YTICK, Symbol::GL_X_AXIS_UNIT];
                eq(s[u.choose_index(3)?], small(u)?)
            }
            11 => match u.int_in_range(0..=5u8)? {
                0 => eq(Symbol::GL_ZTICK, small(u)?),
                1 => eq(Symbol::GL_Z_AXIS_UNIT, small(u)?),
                2 => eq(Symbol::GL_Z_AXIS_COLOR, attribute(u, true)?),
                3 => eq(Symbol::GL_Z_AXIS_NAME, Expr::string("z")),
                4 => {
                    let mut q = Vec::new();
                    for _ in 0..u.int_in_range(3u8..=4)? {
                        q.push(small(u)?);
                    }
                    eq(Symbol::GL_QUATERNION, list(q))
                }
                _ => eq(
                    Symbol::GL_TEXTURE,
                    if u.ratio(3, 4)? { Expr::string("t") } else { small(u)? },
                ),
            },
            10 if windows => {
                let a = u.int_in_range(-5i64..=4)?;
                let b = a + u.int_in_range(-1i64..=5)?;
                let s = [Symbol::GL_X, Symbol::GL_Y][u.choose_index(2)?];
                eq(s, range(Expr::from(a), Expr::from(b)))
            }
            _ => attribute(u, false)?,
        });
    }
    Ok(args)
}

/// Asserts every item's attribute word an integer in `0 .. 2^32`.
fn attributes(items: &Expr, call: &Expr) {
    for item in items.args() {
        let attr = item.args().first().and_then(Expr::as_i64);
        assert!(attr.is_some_and(|a| (0..1i64 << 32).contains(&a)), "{call:?}: item {item:?}");
    }
}

/// An argument of a colour function.
fn colour_argument(u: &mut Unstructured<'_>) -> Result<Expr> {
    Ok(match u.int_in_range(0..=9u8)? {
        0 => Expr::from(u.int_in_range(-300i64..=300)?),
        1 => {
            let edges: [i64; 12] =
                [255, 382, 383, 511, 512, 1000, 65535, 70000, 16_777_215, 1 << 31, -(1 << 31),
                    1 << 40];
            Expr::from(edges[u.choose_index(edges.len())?])
        }
        2 => double(f64::from(u.int_in_range(-4i32..=12)?) / 8.0),
        3 => {
            let s = [
                "", "#ff8000", "#abc", "#1234567", "-1", "viridis", "magma", "jet", "default",
                "rainbow", "discrete", "polychrome", "red", "vivid red", "nope",
            ];
            Expr::string(s[u.choose_index(s.len())?])
        }
        4 => word(u)?,
        5 => {
            let mut v = Vec::new();
            for _ in 0..u.int_in_range(2u8..=4)? {
                v.push(if u.ratio(1, 2)? {
                    Expr::from(u.int_in_range(-1i64..=400)?)
                } else {
                    double(f64::from(u.int_in_range(-1i32..=9)?) / 8.0)
                });
            }
            list(v)
        }
        6 => Expr::from([Symbol::INVERSE, Symbol::REVERSE, Symbol::DISPLAY][u.choose_index(3)?]),
        7 => {
            let names = ["viridis", "magma", "jet", "discrete", "nope"];
            let mut v = Vec::new();
            for _ in 0..u.int_in_range(0u8..=3)? {
                v.push(Expr::string(names[u.choose_index(names.len())?]));
            }
            list(v)
        }
        8 => Expr::from(u.int_in_range(0i64..=50)?),
        _ => small(u)?,
    })
}

/// A colour function (CAS-723) of 0 to 4 random arguments: the same
/// answer twice; a drawing at most 40000 items, finite, attributes in range.
fn colours(ctx: &mut Context, u: &mut Unstructured<'_>) -> Result<()> {
    let heads = [
        Symbol::RGB,
        Symbol::HSV,
        Symbol::RGB2HSV,
        Symbol::HSV2RGB,
        Symbol::RGB2XYZ,
        Symbol::XYZ2RGB,
        Symbol::COLORMAP,
    ];
    let head = heads[u.choose_index(heads.len())?];
    let mut args = Vec::new();
    for _ in 0..u.int_in_range(0u8..=4)? {
        args.push(colour_argument(u)?);
    }
    let call = Expr::call(head, args);
    let first = ctx.eval(&call);
    assert_eq!(first, ctx.eval(&call), "{call:?} twice");
    if let Ok(r) = first
        && is_head(&r, Symbol::GRAPHIC)
    {
        let [_, _, items] = r.args() else {
            panic!("{call:?}: malformed {r:?}");
        };
        assert!(items.args().len() <= 40000, "{call:?}: {} items", items.args().len());
        finite(items, &call);
        attributes(items, &call);
    }
    Ok(())
}

/// Asserts every ball under `e` finite.
fn finite(e: &Expr, call: &Expr) {
    match e.view() {
        View::Ball(b) => assert!(b.is_finite(), "{call:?}: {e:?}"),
        View::ComplexBall(z) => {
            assert!(z.re().is_finite() && z.im().is_finite(), "{call:?}: {e:?}");
        }
        _ => {
            for a in e.args() {
                finite(a, call);
            }
        }
    }
}

/// One of T4's curve commands (CAS-722): a refusal, or a `Graphic` of at
/// most 40000 items, finite samples, each curve of at most `cap` samples.
fn curves(ctx: &mut Context, u: &mut Unstructured<'_>) -> Result<()> {
    let (head, args, cap) = match u.int_in_range(0..=24u8)? {
        0 | 1 => {
            let head = [Symbol::PLOT_PARAM, Symbol::PLOT_POLAR][usize::from(u.ratio(1, 3)?)];
            let (args, cap) = parametric(u, head)?;
            (head, args, cap)
        }
        2 => {
            let (args, cap) = bezier(u)?;
            (Symbol::BEZIER, args, cap)
        }
        3 => {
            let mut items = Vec::new();
            for _ in 0..u.int_in_range(1u8..=50)? {
                items.push(if u.ratio(1, 3)? {
                    list(vec![small(u)?, small(u)?])
                } else {
                    small(u)?
                });
            }
            (Symbol::PLOT_LIST, vec![list(items)], f64::INFINITY)
        }
        4 => (Symbol::PLOT_SEQ, sequence(u)?, f64::INFINITY),
        5 => (Symbol::LINE, vec![small(u)?, small(u)?, small(u)?, small(u)?], f64::INFINITY),
        6 => (Symbol::LINE_HORZ, vec![small(u)?], f64::INFINITY),
        7 => (Symbol::LINE_VERT, vec![small(u)?], f64::INFINITY),
        8 => {
            let papers = [
                Symbol::DOT_PAPER,
                Symbol::GRID_PAPER,
                Symbol::LINE_PAPER,
                Symbol::TRIANGLE_PAPER,
            ];
            (papers[u.choose_index(4)?], paper(u)?, f64::INFINITY)
        }
        9 | 10 => (Symbol::PLOT_WAV, wav(u)?, f64::INFINITY),
        11..=13 => (Symbol::PLOT_SPECTRUM, spectrum(u)?, f64::INFINITY),
        14 => (Symbol::IMF_PLOT, imf(u)?, f64::INFINITY),
        16 => (Symbol::PLOT_AREA, area(u)?, 402.0),
        17 | 18 => {
            let (head, args) = contour_density(u)?;
            (head, args, f64::INFINITY)
        }
        19 => (Symbol::PLOT_FIELD, field(u)?, 10000.0),
        20 => (Symbol::PLOT_ODE, ode(u)?, 10000.0),
        21 => (Symbol::PLOT_PROBA, proba(u)?, f64::INFINITY),
        22 => {
            let (head, args) = stats(u)?;
            (head, args, f64::INFINITY)
        }
        23 => return surfaces(ctx, u),
        24 => return space(ctx, u),
        _ => {
            let (head, args) = implicit(u)?;
            (head, args, f64::INFINITY)
        }
    };
    let mut args = args;
    if head != Symbol::IMF_PLOT {
        args.extend(options(u, true)?);
    }
    let call = Expr::call(head, args);
    let Ok(r) = ctx.eval(&call) else {
        return Ok(());
    };
    if !is_head(&r, Symbol::GRAPHIC) {
        return Ok(());
    }
    let [_, _, items] = r.args() else {
        panic!("{call:?}: malformed {r:?}");
    };
    assert!(is_head(items, Symbol::LIST), "{call:?}: items {items:?}");
    assert!(items.args().len() <= 40000, "{call:?}: {} items", items.args().len());
    finite(items, &call);
    attributes(items, &call);
    for curve in items.args().iter().filter(|c| is_head(c, Symbol::GRAPHIC_CURVE)) {
        let [_, _, runs] = curve.args() else {
            panic!("{call:?}: curve {curve:?}");
        };
        let samples: usize = runs.args().iter().map(|run| run.args().len()).sum();
        #[allow(clippy::cast_precision_loss, reason = "at most 40000")]
        let n = samples as f64;
        assert!(n <= cap, "{call:?}: {samples} samples, cap {cap}");
    }
    Ok(())
}

/// `n` small numbers, `n` from 1 to 8 in 1 input in 8, else `len`.
fn imf_row(u: &mut Unstructured<'_>, len: usize) -> Result<Expr> {
    let n = if u.ratio(1, 8)? { u.int_in_range(1usize..=8)? } else { len };
    (0..n).map(|_| small(u)).collect::<Result<Vec<_>>>().map(list)
}

/// `imfplot` (CAS-724): a matrix of 1 to 4 rows of 1 to 8 small numbers
/// (ragged sometimes), then a positional count 0 to 5 (1 input in 4) or 0
/// to 3 of its options: `count` 0 to 5, `index` (an integer, a range or a
/// pair, -1 to 4), `residue`, `input` (rows, sometimes of another length),
/// `max` true or false, `display` of an attribute value.
fn imf(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let len = u.int_in_range(1usize..=8)?;
    let mut rows = Vec::new();
    for _ in 0..u.int_in_range(1u8..=4)? {
        rows.push(imf_row(u, len)?);
    }
    let mut args = vec![list(rows)];
    if u.ratio(1, 4)? {
        args.push(Expr::from(u.int_in_range(0i64..=5)?));
        return Ok(args);
    }
    for _ in 0..u.int_in_range(0u8..=3)? {
        let k = |u: &mut Unstructured<'_>| u.int_in_range(-1i64..=4).map(Expr::from);
        let option = match u.int_in_range(0..=5u8)? {
            0 => equation(Expr::from(Symbol::COUNT), Expr::from(u.int_in_range(0i64..=5)?)),
            1 => {
                let index = match u.int_in_range(0..=2u8)? {
                    0 => k(u)?,
                    1 => range(k(u)?, k(u)?),
                    _ => list(vec![k(u)?, k(u)?]),
                };
                equation(Expr::from(Symbol::FIRST_POSITION), index)
            }
            2 => equation(Expr::from(Symbol::RESIDUE), imf_row(u, len)?),
            3 => equation(Expr::from(Symbol::new("input")), imf_row(u, len)?),
            4 => {
                let b = if u.ratio(1, 2)? { Symbol::TRUE } else { Symbol::FALSE };
                equation(Expr::from(Symbol::MAX), Expr::from(b))
            }
            _ => equation(Expr::from(Symbol::DISPLAY), attribute(u, false)?),
        };
        args.push(option);
    }
    Ok(args)
}

/// `plotimplicit` or `plotinequation` (CAS-724): `f` of `x` and `y` (a
/// random `f` in `x` plus one in `y`), `f = c`, or for an inequation a
/// relation of `f`, its `and`/`or` with a half plane, or `f` bare; a list of
/// it sometimes. Window `x, y` (`-5 .. 5`) or small ranges, as two
/// arguments or a list; `xstep` and `ystep` at least a sixteenth of the
/// window (0 in 1 input in 8), so at most 16 x 16 finest cells.
fn implicit(u: &mut Unstructured<'_>) -> Result<(Symbol, Vec<Expr>)> {
    let y = Expr::from(Symbol::new("y"));
    let f = term(u, 2)? + term(u, 2)?.substitute(&[(x(), y.clone())]);
    let inequation = u.ratio(1, 2)?;
    let f = if inequation {
        let heads = [Symbol::LESS, Symbol::LESS_EQUAL, Symbol::GREATER, Symbol::GREATER_EQUAL];
        let head = heads[u.choose_index(4)?];
        match u.int_in_range(0..=3u8)? {
            0 => f,
            1 => Expr::call(
                Symbol::AND,
                [Expr::call(head, [f, small(u)?]), Expr::call(Symbol::LESS, [x(), small(u)?])],
            ),
            2 => Expr::call(
                Symbol::OR,
                [
                    Expr::call(head, [f, small(u)?]),
                    Expr::call(Symbol::GREATER, [y.clone(), small(u)?]),
                ],
            ),
            _ => Expr::call(head, [f, small(u)?]),
        }
    } else if u.ratio(1, 3)? {
        equation(f, small(u)?)
    } else {
        f
    };
    let f = if u.ratio(1, 4)? { list(vec![f.clone(), f]) } else { f };
    let mut args = vec![f];
    let mut widths = [10i64, 10];
    if u.ratio(1, 3)? {
        args.extend([x(), y]);
    } else {
        let mut sides = Vec::new();
        for (k, v) in [x(), y].into_iter().enumerate() {
            let a = u.int_in_range(-3i64..=2)?;
            widths[k] = u.int_in_range(1i64..=3)?;
            sides.push(equation(v, range(Expr::from(a), Expr::from(a + widths[k]))));
        }
        if u.ratio(1, 2)? {
            args.push(list(sides));
        } else {
            args.extend(sides);
        }
    }
    for (step, width) in [Symbol::X_STEP, Symbol::Y_STEP].into_iter().zip(widths) {
        let h = if u.ratio(1, 8)? {
            Expr::from(0)
        } else {
            let n = u.int_in_range(1i64..=16)?;
            Expr::from(Rational::new(Integer::from(width), Integer::from(n)))
        };
        args.push(equation(Expr::from(step), h));
    }
    let head = if inequation { Symbol::PLOT_INEQUATION } else { Symbol::PLOT_IMPLICIT };
    Ok((head, args))
}

/// `plotcontour` or `plotdensity` (CAS-725): `f` of `x` and `y` as
/// `implicit`'s, on `x, y` or small ranges (two arguments or a list),
/// `xstep` and `ystep` at least a sixteenth of the window (0 or negative in
/// 1 input in 8); for a contour 0 to 4 small levels in 3 inputs in 4 (an
/// imaginary one sometimes), for a density `z = a .. b` in 1 input in 3
/// (reversed sometimes).
fn contour_density(u: &mut Unstructured<'_>) -> Result<(Symbol, Vec<Expr>)> {
    let y = Expr::from(Symbol::new("y"));
    let f = term(u, 2)? + term(u, 2)?.substitute(&[(x(), y.clone())]);
    let contour = u.ratio(1, 2)?;
    let mut args = vec![f];
    let mut widths = [10i64, 10];
    if u.ratio(1, 3)? {
        args.extend([x(), y]);
    } else {
        let mut sides = Vec::new();
        for (k, v) in [x(), y].into_iter().enumerate() {
            let a = u.int_in_range(-3i64..=2)?;
            widths[k] = u.int_in_range(1i64..=3)?;
            sides.push(equation(v, range(Expr::from(a), Expr::from(a + widths[k]))));
        }
        if u.ratio(1, 2)? {
            args.push(list(sides));
        } else {
            args.extend(sides);
        }
    }
    if contour && u.ratio(3, 4)? {
        let mut levels = Vec::new();
        for _ in 0..u.int_in_range(0u8..=4)? {
            levels.push(if u.ratio(1, 8)? { Expr::from(Symbol::I) } else { small(u)? });
        }
        args.push(list(levels));
    } else if !contour && u.ratio(1, 3)? {
        let (a, b) = (small(u)?, small(u)?);
        args.push(equation(Expr::from(Symbol::new("z")), range(a, b)));
    }
    for (step, width) in [Symbol::X_STEP, Symbol::Y_STEP].into_iter().zip(widths) {
        let h = if u.ratio(1, 8)? {
            Expr::from(u.int_in_range(-1i64..=0)?)
        } else {
            let n = u.int_in_range(1i64..=16)?;
            Expr::from(Rational::new(Integer::from(width), Integer::from(n)))
        };
        args.push(equation(Expr::from(step), h));
    }
    let head = if contour { Symbol::PLOT_CONTOUR } else { Symbol::PLOT_DENSITY };
    Ok((head, args))
}

/// `plotarea` (CAS-725): a random `f` in `x` over a window `x = a .. b`
/// (tiny, huge, reversed sometimes), then in 3 inputs in 4 `n` from 0 to
/// 64 and, in 1 of 2, a method word (`simpson` too); each curve at most
/// 402 samples.
fn area(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let (a, b) = window(u)?;
    let mut args = vec![term(u, 2)?, equation(x(), range(end(a).0, end(b).0))];
    if u.ratio(3, 4)? {
        args.push(Expr::from(u.int_in_range(0i64..=64)?));
        if u.ratio(1, 2)? {
            let methods = [
                Symbol::TRAPEZOID,
                Symbol::LEFT_RECTANGLE,
                Symbol::RIGHT_RECTANGLE,
                Symbol::MIDDLE_POINT,
                Symbol::SIMPSON,
            ];
            args.push(Expr::from(methods[u.choose_index(methods.len())?]));
        }
    }
    Ok(args)
}

/// A random `f` of `x` and `y`, `implicit`'s.
fn of_x_y(u: &mut Unstructured<'_>) -> Result<Expr> {
    let y = Expr::from(Symbol::new("y"));
    Ok(term(u, 2)? + term(u, 2)?.substitute(&[(x(), y)]))
}

/// `plotfield` (CAS-726): `f` of `x` and `y`, or a pair, on `x, y` or small
/// ranges (a list or two arguments); `xstep`/`ystep` a sixteenth of the
/// window at least (0 in 1 input in 8) or `nstep` up to 70 (past the
/// 4096-vector cap); `normalize` and `plotode = [x0, y0]` sometimes; each
/// curve at most 10000 samples (more than 101 when `x0` is outside).
fn field(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let y = Expr::from(Symbol::new("y"));
    let f = of_x_y(u)?;
    let f = if u.ratio(1, 3)? { list(vec![f, of_x_y(u)?]) } else { f };
    let mut args = vec![f];
    let mut widths = [10i64, 10];
    if u.ratio(1, 3)? {
        args.push(list(vec![x(), y]));
    } else {
        let mut sides = Vec::new();
        for (k, v) in [x(), y].into_iter().enumerate() {
            let a = u.int_in_range(-3i64..=2)?;
            widths[k] = u.int_in_range(1i64..=3)?;
            sides.push(equation(v, range(Expr::from(a), Expr::from(a + widths[k]))));
        }
        if u.ratio(1, 2)? {
            args.push(list(sides));
        } else {
            args.extend(sides);
        }
    }
    if u.ratio(1, 3)? {
        args.push(equation(Expr::from(Symbol::N_STEP), Expr::from(u.int_in_range(1i64..=70)?)));
    } else {
        for (step, width) in [Symbol::X_STEP, Symbol::Y_STEP].into_iter().zip(widths) {
            let h = if u.ratio(1, 8)? {
                Expr::from(0)
            } else {
                let n = u.int_in_range(1i64..=16)?;
                Expr::from(Rational::new(Integer::from(width), Integer::from(n)))
            };
            args.push(equation(Expr::from(step), h));
        }
    }
    if u.ratio(1, 4)? {
        args.push(Expr::from(Symbol::NORMALIZE));
    }
    if u.ratio(1, 4)? {
        args.push(equation(Expr::from(Symbol::PLOT_ODE), list(vec![small(u)?, small(u)?])));
    }
    Ok(args)
}

/// `plotode` (CAS-726): `y′ = f(x, y)` from `[x0, y0]`, or the system `[f,
/// g]` in `[t, x, y]` from `[t0, x0, y0]`, small starts (a symbol in 1
/// input in 16); over a window as `x = a .. b` (`t`) in 3 inputs in 4,
/// `tstep` (a fiftieth of it at least, 0 sometimes) or `nstep` up to 50.
fn ode(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let (t, y) = (Expr::from(Symbol::new("t")), Expr::from(Symbol::new("y")));
    let mut start = vec![small(u)?, small(u)?];
    if u.ratio(1, 16)? {
        start[1] = Expr::from(Symbol::new("a"));
    }
    let system = u.ratio(1, 3)?;
    let mut args = if system {
        start.insert(0, small(u)?);
        vec![
            list(vec![of_x_y(u)?, of_x_y(u)?]),
            list(vec![t.clone(), x(), y]),
            list(start),
        ]
    } else {
        vec![of_x_y(u)?, list(vec![x(), y]), list(start)]
    };
    let time = if system { t } else { x() };
    let (mut a, mut b) = (-5.0, 5.0);
    if u.ratio(3, 4)? {
        (a, b) = window(u)?;
        args.push(equation(time, range(end(a).0, end(b).0)));
    }
    match u.int_in_range(0..=3u8)? {
        0 => {}
        1 => args.push(equation(Expr::from(Symbol::N_STEP), Expr::from(u.int_in_range(1i64..=50)?))),
        _ => {
            let h = if u.ratio(1, 8)? {
                0.0
            } else {
                (b - a).abs() / f64::from(u.int_in_range(1i32..=50)?)
            };
            args.push(equation(Expr::from(Symbol::T_STEP), double(h)));
        }
    }
    Ok(args)
}

/// `plotproba` (CAS-726): a matrix of 1 to 9 rows of `n` small numbers
/// (`n` 1 to 9 in 1 input in 8, ragged then sometimes), a legend row of
/// strings or names in 1 input in 4, then nothing, a list of names or small
/// positions (a wrong size in 1 input in 8), or a string list.
fn proba(u: &mut Unstructured<'_>) -> Result<Vec<Expr>> {
    let rows = u.int_in_range(1usize..=9)?;
    let n = if u.ratio(1, 8)? { u.int_in_range(1usize..=9)? } else { rows };
    let mut m = (0..rows).map(|_| imf_row(u, n)).collect::<Result<Vec<_>>>()?;
    let names = |u: &mut Unstructured<'_>, k: usize| -> Result<Vec<Expr>> {
        (0..k)
            .map(|i| {
                Ok(if u.ratio(1, 2)? {
                    Expr::string(&format!("s{i}"))
                } else {
                    Expr::from(Symbol::new(&format!("s{i}")))
                })
            })
            .collect()
    };
    if u.ratio(1, 4)? {
        let row = list(names(u, n)?);
        if u.ratio(1, 2)? { m.insert(0, row) } else { m.push(row) }
    }
    let mut args = vec![list(m)];
    let k = if u.ratio(1, 8)? { u.int_in_range(0usize..=9)? } else { rows };
    match u.int_in_range(0..=3u8)? {
        0 | 1 => {}
        2 => args.push(list((0..k).map(|_| small(u)).collect::<Result<Vec<_>>>()?)),
        _ => {
            let mut v = names(u, k)?;
            if u.ratio(1, 2)? {
                v.iter_mut().for_each(|e| *e = Expr::from(Symbol::new("p")));
            }
            args.push(list(v));
        }
    }
    Ok(args)
}

/// `histogram`, `bar_plot` and `pie` (CAS-734): 1 to 20 small values;
/// histogram's data alone, with `a, w`, with `nc` 0 to 12 or with counts,
/// `[v, count]` or `[a .. b, count]` rows (`a` after them sometimes), a
/// law and its parameters (continuous sometimes), the `barplot` word in 1
/// input in 4; for the others a list, or a matrix of a names row (strings
/// or numbers) and 1 to 3 value rows (a title string first sometimes),
/// transposed sometimes, and for `bar_plot` a width (`width =` or
/// trailing, out of `]0, 1]` sometimes).
fn stats(u: &mut Unstructured<'_>) -> Result<(Symbol, Vec<Expr>)> {
    let n = u.int_in_range(1usize..=20)?;
    let values = |u: &mut Unstructured<'_>| (0..n).map(|_| small(u)).collect::<Result<Vec<_>>>();
    let half = |k: usize| {
        let k = i64::try_from(k).unwrap_or(0);
        Expr::from(Rational::new(Integer::from(k), Integer::from(2)))
    };
    let kind = u.int_in_range(0..=4u8)?;
    if kind == 3 {
        return series(u);
    }
    if kind == 4 {
        return fits(u);
    }
    if kind == 0 {
        let mut args = match u.int_in_range(0..=6u8)? {
            0 => vec![list(values(u)?)],
            1 => vec![list(values(u)?), small(u)?, small(u)?],
            2 => vec![list(values(u)?), Expr::from(u.int_in_range(0i64..=12)?)],
            3 => vec![list(values(u)?), list(values(u)?)],
            4 | 5 => {
                let ranges = u.ratio(1, 2)?;
                let mut rows = Vec::with_capacity(n);
                for k in 0..n {
                    let class = if ranges {
                        Expr::call(Symbol::RANGE, [half(k), half(k + 1)])
                    } else if u.ratio(1, 8)? {
                        small(u)?
                    } else {
                        half(k)
                    };
                    rows.push(list(vec![class, small(u)?]));
                }
                let mut args = vec![list(rows)];
                if u.ratio(1, 4)? {
                    args.push(small(u)?);
                }
                args
            }
            _ => match u.int_in_range(0..=3u8)? {
                0 => vec![
                    Expr::from(Symbol::BINOMIAL),
                    Expr::from(u.int_in_range(-1i64..=12)?),
                    small(u)?,
                ],
                1 => vec![Expr::from(Symbol::POISSON_PDF), small(u)?],
                2 => vec![Expr::from(Symbol::GEOMETRIC_PDF), small(u)?],
                _ => vec![Expr::from(Symbol::NORMAL_PDF), small(u)?, small(u)?],
            },
        };
        if u.ratio(1, 4)? {
            args.push(Expr::from(Symbol::BAR_PLOT));
        }
        return Ok((Symbol::HISTOGRAM, args));
    }
    let head = if kind == 1 { Symbol::BAR_PLOT } else { Symbol::PIE };
    let data = if u.ratio(1, 3)? {
        list(values(u)?)
    } else {
        let titled = u.ratio(1, 3)?;
        let strings = u.ratio(2, 3)?;
        let mut names = Vec::with_capacity(n + 1);
        if titled {
            names.push(Expr::from(0));
        }
        for i in 0..n {
            names.push(if strings { Expr::string(&format!("s{i}")) } else { half(i) });
        }
        let mut rows = vec![names];
        for j in 0..u.int_in_range(1usize..=3)? {
            let mut row = Vec::with_capacity(n + 1);
            if titled {
                row.push(Expr::string(&format!("t{j}")));
            }
            row.extend(values(u)?);
            rows.push(row);
        }
        if u.ratio(1, 2)? {
            let c = rows[0].len();
            rows = (0..c).map(|k| rows.iter().map(|r| r[k].clone()).collect()).collect();
        }
        list(rows.into_iter().map(list).collect())
    };
    let mut args = vec![data];
    if head == Symbol::BAR_PLOT && u.ratio(1, 4)? {
        let w = double(f64::from(u.int_in_range(-1i32..=6)?) / 4.0);
        args.push(if u.ratio(1, 2)? {
            equation(Expr::from(Symbol::new("width")), w)
        } else {
            w
        });
    }
    Ok((head, args))
}

/// `boxwhisker`, `scatterplot`, `polygonplot`, `polygonscatterplot`,
/// `batons` and `plotcdf` (CAS-735): a list of 1 to 20 small values
/// (frequencies after it sometimes), a matrix of 1 to 4 columns (`plotcdf`'s
/// first column intervals sometimes), two lists, or a law and its
/// parameters (continuous sometimes); `x = a .. b` or `y = a .. b` after
/// them in 1 input in 4.
fn series(u: &mut Unstructured<'_>) -> Result<(Symbol, Vec<Expr>)> {
    let heads = [
        Symbol::BOX_WHISKER,
        Symbol::SCATTER_PLOT,
        Symbol::POLYGON_PLOT,
        Symbol::POLYGON_SCATTER_PLOT,
        Symbol::BATONS,
        Symbol::PLOT_CDF,
    ];
    let head = heads[u.choose_index(heads.len())?];
    let n = u.int_in_range(1usize..=20)?;
    let values = |u: &mut Unstructured<'_>| (0..n).map(|_| small(u)).collect::<Result<Vec<_>>>();
    let mut args = match u.int_in_range(0..=4u8)? {
        0 => vec![list(values(u)?)],
        1 => vec![list(values(u)?), list(values(u)?)],
        2 | 3 => {
            let width = u.int_in_range(1usize..=4)?;
            let ranges = head == Symbol::PLOT_CDF && u.ratio(1, 3)?;
            let mut rows = Vec::with_capacity(n);
            for _ in 0..n {
                let mut row = (0..width).map(|_| small(u)).collect::<Result<Vec<_>>>()?;
                if ranges {
                    row[0] = range(row[0].clone(), small(u)?);
                }
                rows.push(list(row));
            }
            vec![list(rows)]
        }
        _ => match u.int_in_range(0..=7u8)? {
            0 => vec![
                Expr::from(Symbol::BINOMIAL),
                Expr::from(u.int_in_range(-1i64..=12)?),
                small(u)?,
            ],
            1 => vec![Expr::from(Symbol::POISSON_PDF), small(u)?],
            2 => vec![Expr::from(Symbol::GEOMETRIC_PDF), small(u)?],
            3 => vec![Expr::from(Symbol::NEGATIVE_BINOMIAL_PDF), small(u)?, small(u)?],
            4 => vec![Expr::from(Symbol::NORMAL_PDF), small(u)?, small(u)?],
            5 => vec![Expr::from(Symbol::EXPONENTIAL_PDF), small(u)?],
            6 => vec![Expr::from(Symbol::UNIFORM_PDF), small(u)?, small(u)?],
            _ => vec![Expr::from(Symbol::BETA_PDF), small(u)?, small(u)?],
        },
    };
    if u.ratio(1, 4)? {
        let lhs = if u.ratio(1, 2)? { x() } else { Expr::from(Symbol::new("y")) };
        args.push(equation(lhs, range(small(u)?, small(u)?)));
    }
    Ok((head, args))
}

/// A parameter `v` bare, or on a small range `a .. a + w`, `w` 1 to 3.
fn side(u: &mut Unstructured<'_>, v: Expr) -> Result<Expr> {
    Ok(if u.ratio(1, 3)? {
        v
    } else {
        let a = u.int_in_range(-3i64..=2)?;
        equation(v, range(Expr::from(a), Expr::from(a + u.int_in_range(1i64..=3)?)))
    })
}

/// A step: `h` a sixteenth of 1 to 3 at least, 0 or negative in 1 input in
/// 8.
fn surface_step(u: &mut Unstructured<'_>, s: Symbol) -> Result<Expr> {
    let h = if u.ratio(1, 8)? {
        Expr::from(u.int_in_range(-1i64..=0)?)
    } else {
        let n = u.int_in_range(1i64..=16)?;
        Expr::from(Rational::new(Integer::from(u.int_in_range(1i64..=3)?), Integer::from(n)))
    };
    Ok(equation(Expr::from(s), h))
}

/// Surfaces (CAS-737): `plotfunc(f, [x, y])` (each bare or on a small
/// range) with `xstep`/`ystep`/`nstep`, `plot3d(f, x, y)` (ranges too) or
/// `plot3d(f)`, `f` of `x` and `y` (a list of 1 to 3 sometimes), or
/// `plot3d([X, Y, Z], u, v)` or `plotparam([X, Y, Z], [u, v])` (CAS-738)
/// with `ustep`/`vstep`/`nstep` or none; `nstep` up to
/// 20000 in 1 input in 8 (past the 16384 cap); `z = a .. b` after the
/// variables or `gl_z =` sometimes, and the generic options. The answer is
/// an error, the call left, a `Graphic` or a list of them, each holding one
/// `GraphicSurface[attr, legend, ranges, rows, holes]`: equal rows, at most
/// 16384 samples a surface and 40000 a call, each `Null` or three finite
/// balls, `holes` an even list of cells ascending row-major, each inside the
/// grid with no `Null` corner.
fn surfaces(ctx: &mut Context, u: &mut Unstructured<'_>) -> Result<()> {
    let (y, v) = (Expr::from(Symbol::new("y")), Expr::from(Symbol::new("v")));
    let parametric = u.ratio(1, 4)?;
    let plotparam = parametric && u.ratio(1, 2)?;
    let mut args = if parametric {
        let w = Expr::from(Symbol::new("u"));
        let at = |f: Expr| f.substitute(&[(x(), w.clone())]).substitute(&[(y.clone(), v.clone())]);
        let f = list(vec![at(of_x_y(u)?), at(of_x_y(u)?), at(of_x_y(u)?)]);
        if plotparam {
            vec![f, list(vec![side(u, w)?, side(u, v)?])]
        } else {
            vec![f, side(u, w)?, side(u, v)?]
        }
    } else {
        let f = if u.ratio(1, 4)? {
            list((0..u.int_in_range(1u8..=3)?).map(|_| of_x_y(u)).collect::<Result<Vec<_>>>()?)
        } else {
            of_x_y(u)?
        };
        match u.int_in_range(0..=3u8)? {
            0 | 1 => vec![f, list(vec![side(u, x())?, side(u, y)?])],
            2 => vec![f, side(u, x())?, side(u, y)?],
            _ => vec![f],
        }
    };
    let head = if plotparam {
        Symbol::PLOT_PARAM
    } else if parametric || args.len() != 2 {
        Symbol::PLOT3D
    } else {
        Symbol::PLOT_FUNC
    };
    let after = args.len();
    let steps = if parametric {
        [Symbol::U_STEP, Symbol::V_STEP]
    } else {
        [Symbol::X_STEP, Symbol::Y_STEP]
    };
    for _ in 0..u.int_in_range(0u8..=2)? {
        args.push(if u.ratio(1, 4)? {
            let n = if u.ratio(1, 8)? { 20000 } else { u.int_in_range(1i64..=400)? };
            equation(Expr::from(Symbol::N_STEP), Expr::from(n))
        } else {
            let s = steps[u.choose_index(2)?];
            surface_step(u, s)?
        });
    }
    if after > 1 && u.ratio(1, 4)? {
        let z = Expr::from(Symbol::new("z"));
        args.insert(after, equation(z, range(small(u)?, small(u)?)));
    }
    if u.ratio(1, 4)? {
        args.push(equation(Expr::from(Symbol::GL_Z), range(small(u)?, small(u)?)));
    }
    args.extend(options(u, true)?);
    let call = Expr::call(head, args);
    let Ok(r) = ctx.eval(&call) else {
        return Ok(());
    };
    let graphics = if is_head(&r, Symbol::LIST) { r.args().to_vec() } else { vec![r] };
    let mut total = 0;
    for g in &graphics {
        if !is_head(g, Symbol::GRAPHIC) {
            assert_eq!(graphics.len(), 1, "{call:?}: {g:?}");
            return Ok(());
        }
        let [_, _, items] = g.args() else {
            panic!("{call:?}: malformed {g:?}");
        };
        assert_eq!(items.args().len(), 1, "{call:?}: items {items:?}");
        finite(items, &call);
        attributes(items, &call);
        let s = &items.args()[0];
        assert!(is_head(s, Symbol::GRAPHIC_SURFACE), "{call:?}: {s:?}");
        let [_, _, _, rows, holes] = s.args() else {
            panic!("{call:?}: surface {s:?}");
        };
        let cols = rows.args().first().map_or(0, |r| r.args().len());
        let kept: Vec<Vec<bool>> = rows
            .args()
            .iter()
            .map(|row| {
                assert_eq!(row.args().len(), cols, "{call:?}: ragged rows");
                row.args()
                    .iter()
                    .map(|p| {
                        let null = p.as_symbol() == Some(Symbol::NULL);
                        assert!(null || p.args().len() == 3, "{call:?}: sample {p:?}");
                        !null
                    })
                    .collect()
            })
            .collect();
        let samples = kept.len() * cols;
        assert!(samples <= 16384, "{call:?}: {samples} samples");
        total += samples;
        let flat: Vec<usize> = holes
            .args()
            .iter()
            .map(|n| n.as_i64().and_then(|n| usize::try_from(n).ok()).expect("a cell index"))
            .collect();
        assert_eq!(flat.len() % 2, 0, "{call:?}: holes {holes:?}");
        let cells: Vec<(usize, usize)> = flat.chunks(2).map(|c| (c[0], c[1])).collect();
        assert!(cells.windows(2).all(|w| w[0] < w[1]), "{call:?}: holes {holes:?}");
        for &(i, j) in &cells {
            assert!(i + 1 < kept.len() && j + 1 < cols, "{call:?}: hole {i}, {j}");
            let corners = [kept[i][j], kept[i + 1][j], kept[i][j + 1], kept[i + 1][j + 1]];
            assert!(corners.iter().all(|k| *k), "{call:?}: hole {i}, {j} at a Null");
        }
    }
    assert!(total <= 40000, "{call:?}: {total} samples");
    Ok(())
}

/// Space curves and frames (CAS-738): `plotparam([X, Y, Z], x = a .. b)`,
/// `plotparam([X, Y, Z], x)` (`-6 .. 6`) or `plot3d([X, Y, Z], x = a .. b)`,
/// `X`, `Y`, `Z` random in `x`, on [`window`]'s windows under
/// `tstep`/`nstep` or none; `frame_3d`, `Ox_3d_unit_vector`,
/// `Oy_3d_unit_vector` or `Oz_3d_unit_vector`; the generic options. The
/// answer is an error, the call left, or a `Graphic` of at most 40000
/// items, every ball finite, attribute words in range, 3D items only:
/// `GraphicCurve3D` of non-empty runs, at most giac's `n + 1` samples under
/// uniform steps, `GraphicSegment3D` or `GraphicVector3D` of two points,
/// every point `{x, y, z}`.
fn space(ctx: &mut Context, u: &mut Unstructured<'_>) -> Result<()> {
    let frames = [
        Symbol::FRAME_3D,
        Symbol::OX_3D_UNIT_VECTOR,
        Symbol::OY_3D_UNIT_VECTOR,
        Symbol::OZ_3D_UNIT_VECTOR,
    ];
    let (head, mut args, cap) = if u.ratio(1, 4)? {
        (frames[u.choose_index(frames.len())?], Vec::new(), f64::INFINITY)
    } else {
        let head = if u.ratio(1, 3)? { Symbol::PLOT3D } else { Symbol::PLOT_PARAM };
        let mut args = vec![list(vec![term(u, 2)?, term(u, 2)?, term(u, 2)?])];
        let (lo, hi) = window(u)?;
        let ((a, lo), (b, hi)) = (end(lo), end(hi));
        let (lo, hi) = if head == Symbol::PLOT_PARAM && u.ratio(1, 4)? {
            args.push(x());
            (-6.0, 6.0)
        } else {
            args.push(equation(x(), range(a, b)));
            (lo, hi)
        };
        let steps = steps(u, hi - lo)?;
        let cap = uniform(&mut args, steps, lo, hi, f64::INFINITY);
        // A width past `f64` gives no bound (the call is refused or adaptive).
        (head, args, if cap.is_nan() { f64::INFINITY } else { cap })
    };
    args.extend(options(u, true)?);
    let call = Expr::call(head, args);
    let Ok(r) = ctx.eval(&call) else {
        return Ok(());
    };
    if !is_head(&r, Symbol::GRAPHIC) {
        return Ok(());
    }
    let [_, _, items] = r.args() else {
        panic!("{call:?}: malformed {r:?}");
    };
    assert!(is_head(items, Symbol::LIST), "{call:?}: items {items:?}");
    assert!(items.args().len() <= 40000, "{call:?}: {} items", items.args().len());
    finite(items, &call);
    attributes(items, &call);
    for item in items.args() {
        let points: Vec<&Expr> = if is_head(item, Symbol::GRAPHIC_CURVE_3D) {
            let [_, _, runs] = item.args() else {
                panic!("{call:?}: curve {item:?}");
            };
            assert!(runs.args().iter().all(|r| !r.args().is_empty()), "{call:?}: empty run");
            let points: Vec<&Expr> = runs.args().iter().flat_map(Expr::args).collect();
            #[allow(clippy::cast_precision_loss, reason = "at most 40000")]
            let n = points.len() as f64;
            assert!(n <= cap, "{call:?}: {} samples, cap {cap}", points.len());
            points
        } else if is_head(item, Symbol::GRAPHIC_SEGMENT_3D)
            || is_head(item, Symbol::GRAPHIC_VECTOR_3D)
        {
            let [_, _, p1, p2] = item.args() else {
                panic!("{call:?}: {item:?}");
            };
            vec![p1, p2]
        } else {
            panic!("{call:?}: not a 3D item {item:?}");
        };
        for p in points {
            assert!(is_head(p, Symbol::LIST) && p.args().len() == 3, "{call:?}: point {p:?}");
        }
    }
    Ok(())
}

fn run(u: &mut Unstructured<'_>) -> Result<()> {
    let mut ctx = Context::new();
    let mut limits: Limits = ctx.limits();
    limits.recursion = RECURSION;
    limits.iterations = 64;
    limits.match_steps = 10_000;
    limits.number_bits = 1 << 10;
    limits.terms = 1 << 8;
    limits.stack = 0;
    ctx.set_limits(limits);
    if u.ratio(1, 4)? {
        colours(&mut ctx, u)
    } else if u.ratio(1, 2)? {
        curves(&mut ctx, u)
    } else {
        functions(&mut ctx, u)
    }
}

/// `Plot`, `PlotFunc` or `DrawInv` (CAS-721).
fn functions(ctx: &mut Context, u: &mut Unstructured<'_>) -> Result<()> {
    let head = [Symbol::PLOT, Symbol::PLOT_FUNC, Symbol::DRAW_INV][u.choose_index(3)?];
    let listed = u.ratio(1, 4)?;
    let count = if listed { u.int_in_range(1usize..=3)? } else { 1 };
    let mut functions = Vec::with_capacity(count);
    for _ in 0..count {
        functions.push(term(u, 3)?);
    }
    let mut args = vec![if listed {
        Expr::call(Symbol::LIST, functions)
    } else {
        functions.swap_remove(0)
    }];
    let (lo, hi) = window(u)?;
    let ((a, lo), (b, hi)) = (end(lo), end(hi));
    let given = match u.int_in_range(0..=5u8)? {
        0 => (Expr::from(-5), Expr::from(5), -5.0, 5.0),
        1 => {
            args.extend([x(), a.clone(), b.clone()]);
            (a, b, lo, hi)
        }
        _ => {
            args.push(equation(x(), range(a.clone(), b.clone())));
            (a, b, lo, hi)
        }
    };
    let (a, b, lo, hi) = given;
    let steps = steps(u, hi - lo)?;
    match steps {
        Steps::Adaptive => {}
        Steps::N(n) => args.push(equation(Expr::from(Symbol::N_STEP), Expr::from(n))),
        Steps::X(h) => args.push(equation(Expr::from(Symbol::X_STEP), double(h))),
    }
    args.extend(options(u, false)?);
    let call = Expr::call(head, args);
    let first = ctx.eval(&call);
    assert_eq!(first, ctx.eval(&call), "{call:?} twice");
    let Ok(r) = first else {
        return Ok(());
    };
    if !is_head(&r, Symbol::GRAPHIC) {
        assert!(is_head(&r, head), "{call:?} gave {r:?}");
        return Ok(());
    }
    let [command, view, items] = r.args() else {
        panic!("{call:?}: malformed {r:?}");
    };
    assert!(is_head(command, head), "{call:?}: command {command:?}");
    assert!(is_head(view, Symbol::LIST) && view.args().len() >= 2, "{call:?}: view {view:?}");
    assert!(is_head(items, Symbol::LIST), "{call:?}: items {items:?}");
    attributes(items, &call);
    let inverse = head == Symbol::DRAW_INV;
    if !inverse {
        let gl_x = equation(Expr::from(Symbol::GL_X), range(a, b));
        assert_eq!(view.args()[0], gl_x, "{call:?}: view {view:?}");
    }
    let curves = items.args();
    assert_eq!(curves.len(), count, "{call:?}: {r:?}");
    let cap = match steps {
        Steps::Adaptive => 2001.min(40000 / count),
        _ => 10001,
    };
    let top = last(lo, hi, steps);
    let tol = 1e-12 * (lo.abs() + hi.abs());
    let mut total = 0;
    for curve in curves {
        assert!(is_head(curve, Symbol::GRAPHIC_CURVE), "{call:?}: curve {curve:?}");
        let [_, _, runs] = curve.args() else {
            panic!("{call:?}: curve {curve:?}");
        };
        assert!(is_head(runs, Symbol::LIST), "{call:?}: runs {runs:?}");
        let mut samples = 0;
        for one in runs.args() {
            assert!(is_head(one, Symbol::LIST) && !one.args().is_empty(), "{call:?}: run {one:?}");
            for s in one.args() {
                samples += 1;
                let re: &Ball = match s.view() {
                    View::Ball(b) => {
                        assert!(b.is_finite(), "{call:?}: sample {s:?}");
                        b
                    }
                    View::ComplexBall(z) => {
                        assert!(z.re().is_finite() && z.im().is_finite(), "{call:?}: sample {s:?}");
                        z.re()
                    }
                    _ => panic!("{call:?}: sample {s:?}"),
                };
                let v = re.mid().to_f64();
                if !inverse && top.is_finite() && tol.is_finite() {
                    let ok = match steps {
                        Steps::Adaptive => lo - tol <= v && v <= hi + tol,
                        _ => lo - tol <= v && v < top + tol,
                    };
                    assert!(ok, "{call:?}: sample {s:?} outside {lo} .. {hi}");
                }
            }
        }
        assert!(samples <= cap, "{call:?}: {samples} samples, cap {cap}");
        total += samples;
    }
    assert!(total <= 40000, "{call:?}: {total} samples");
    Ok(())
}

fuzz_target!(|data: &[u8]| {
    let stack = RESERVE + RECURSION as usize * STACK_PER_LEVEL;
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(stack)
            .spawn_scoped(scope, move || {
                let _ = run(&mut Unstructured::new(data));
            })
            .expect("the thread starts");
        if let Err(panic) = thread.join() {
            std::panic::resume_unwind(panic);
        }
    });
});
