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
//! Cost: by the caps one call is at most about 200000 evaluations of `f`;
//! `f` is at most 3 deep and step counts above 64 come from 1 input in 4 at most.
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
    assert!(is_head(view, Symbol::LIST) && view.args().len() == 2, "{call:?}: view {view:?}");
    assert!(is_head(items, Symbol::LIST), "{call:?}: items {items:?}");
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
