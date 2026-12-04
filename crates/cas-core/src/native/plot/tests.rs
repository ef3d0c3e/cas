//! Tests of the function plots (CAS-721, CAS-DOC-63 §1, §2, §5): the
//! graphic's shape, giac's uniform samples under `xstep` and `nstep`
//! (expected abscissas from giac's answers, crates/cas-core/proto/plot and
//! its T3 probes t3c*.out), the breaks, the caps, the interrupt and nesting.

use super::graphic;
use crate::{Context, EvalError, EvalOptions, Expr, Interrupt, Symbol, View};

fn read(text: &str) -> Expr {
    Expr::parse_full_form(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

fn eval(ctx: &Context, text: &str) -> Expr {
    ctx.eval(&read(text))
        .unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// A sample's parts as doubles: `(re, im)`; exact numbers rounded to
/// nearest (CAS-735's exact points).
fn parts(z: &Expr) -> (f64, f64) {
    let float = |q: &cas_num::Rational| cas_num::ball::Ball::from_rational(q, 53).mid().to_f64();
    match z.view() {
        View::Ball(b) => (b.mid().to_f64(), 0.0),
        View::ComplexBall(z) => (z.re().mid().to_f64(), z.im().mid().to_f64()),
        View::Int(_) | View::Integer(_) | View::Rational(_) => {
            (float(&z.to_rational().expect("a rational")), 0.0)
        }
        View::Complex(c) => (float(c.re()), float(c.im())),
        _ => panic!("not a sample: {z:?}"),
    }
}

/// The runs of the `k`-th curve of a graphic, each a list of `(re, im)`.
fn runs(g: &Expr, k: usize) -> Vec<Vec<(f64, f64)>> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    let curve = &g.items[k];
    assert_eq!(
        curve.head().and_then(Expr::as_symbol),
        Some(Symbol::GRAPHIC_CURVE)
    );
    curve.args()[2]
        .args()
        .iter()
        .map(|run| run.args().iter().map(parts).collect())
        .collect()
}

/// The abscissas of a curve's runs.
fn xs(runs: &[Vec<(f64, f64)>]) -> Vec<Vec<f64>> {
    runs.iter()
        .map(|run| run.iter().map(|p| p.0).collect())
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 5e-12 * b.abs().max(1.0)
}

/// `Graphic[command, {GlX = …, GlY = …}, {GraphicCurve[56, "", runs]}]`,
/// the command the call as evaluated.
#[test]
fn shape() {
    let ctx = Context::new();
    let input = "PlotFunc[Power[x, 2], Equation[x, Range[-1, 1]], Equation[XStep, Power[2, -1]]]";
    let g = eval(&ctx, input);
    assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
    let parts = graphic(&g).unwrap();
    // The call with its arguments evaluated: `xstep = 1/2` as given.
    assert_eq!(parts.command.head(), read(input).head());
    assert_eq!(parts.command.args()[0], read("Power[x, 2]"));
    assert_eq!(parts.command.args().len(), 3);
    let sides: Vec<_> = parts.view.iter().map(|v| v.args()[0].as_symbol()).collect();
    assert_eq!(sides, [Some(Symbol::GL_X), Some(Symbol::GL_Y)]);
    assert_eq!(parts.view[0].args()[1], read("Range[-1, 1]"));
    assert_eq!(parts.items.len(), 1);
    let curve = &parts.items[0];
    assert_eq!(curve.args()[0], Expr::from(56));
    assert_eq!(curve.args()[1].as_str(), Some(""));
    // giac: group[-1.0+i,-0.5+0.25*i,0.0,0.5+0.25*i,1.0+i].
    let r = runs(&g, 0);
    let expected = [
        (-1.0, 1.0),
        (-0.5, 0.25),
        (0.0, 0.0),
        (0.5, 0.25),
        (1.0, 1.0),
    ];
    assert_eq!(r.len(), 1);
    assert_eq!(r[0], expected);
    // A list: one curve each, giac's 56, 57, 58.
    let g = eval(
        &ctx,
        "PlotFunc[List[x, Power[x, 2], Power[x, 3]], Equation[x, Range[-1, 1]], Equation[XStep, 1]]",
    );
    let attrs: Vec<_> = graphic(&g)
        .unwrap()
        .items
        .iter()
        .map(|c| c.args()[0].as_i64())
        .collect();
    assert_eq!(attrs, [Some(56), Some(57), Some(58)]);
    // `plot` and `x, a, b`.
    let g = eval(&ctx, "Plot[Power[x, 2], x, -1, 1, Equation[XStep, 1]]");
    assert_eq!(xs(&runs(&g, 0)), [vec![-1.0, 0.0, 1.0]]);
}

/// giac's counts and abscissas: `xstep = 0.3` over `-1 .. 1` gives
/// `nstep = int(2/0.3 + .5) = 7`, 8 samples; `nstep = 4` 5; the later
/// option wins; `xstep = 5` over the default `-5 .. 5` 3.
#[test]
fn uniform() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotFunc[Power[x, 2], Equation[x, Range[-1, 1]], Equation[XStep, Times[3, Power[10, -1]]]]",
    );
    let giac = [
        -1.0,
        -0.714_285_714_286,
        -0.428_571_428_571,
        -0.142_857_142_857,
        0.142_857_142_857,
        0.428_571_428_571,
        0.714_285_714_286,
        1.0,
    ];
    let found = xs(&runs(&g, 0));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].len(), giac.len(), "{found:?}");
    for (a, b) in found[0].iter().zip(giac) {
        assert!((a - b).abs() < 1e-11, "{a} {b}");
    }
    for (input, n) in [
        (
            "PlotFunc[Power[x, 2], Equation[x, Range[-1, 1]], Equation[NStep, 4]]",
            5,
        ),
        (
            "PlotFunc[Power[x, 2], Equation[x, Range[-1, 1]], Equation[XStep, 1], Equation[NStep, 4]]",
            5,
        ),
        (
            "PlotFunc[Power[x, 2], Equation[x, Range[-1, 1]], Equation[NStep, 4], Equation[XStep, 1]]",
            3,
        ),
        ("PlotFunc[Power[t, 2], t, Equation[XStep, 5]]", 3),
        (
            "PlotFunc[Power[x, 2], Equation[x, Range[-1, 1]], Equation[XStep, -1]]",
            3,
        ),
    ] {
        let found = xs(&runs(&eval(&ctx, input), 0));
        assert_eq!(
            found.iter().map(Vec::len).sum::<usize>(),
            n,
            "{input}: {found:?}"
        );
    }
    // `DrawInv`: `f(x) + i*x`.
    let g = eval(
        &ctx,
        "DrawInv[Power[x, 2], Equation[x, Range[-1, 1]], Equation[XStep, 1]]",
    );
    assert_eq!(runs(&g, 0), [vec![(1.0, -1.0), (0.0, 0.0), (1.0, 1.0)]]);
}

/// `1/x` drops 0 and splits there, as giac's two curves.
#[test]
fn pole_splits() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotFunc[Power[x, -1], Equation[x, Range[-1, 1]], Equation[XStep, Power[2, -1]]]",
    );
    let r = runs(&g, 0);
    assert_eq!(xs(&r), [vec![-1.0, -0.5], vec![0.5, 1.0]]);
    assert!(close(r[0][1].1, -2.0) && close(r[1][0].1, 2.0), "{r:?}");
}

/// The bulk rule (§2.4, CAS-755): adaptive `1/x` on `-2 .. 2` crowds its
/// samples at the pole, weighted by their share of `x` they do not set the
/// window; the prototype's ≈ `-5.5 .. 5.5`.
#[test]
fn pole_window_is_the_bulk() {
    let ctx = Context::new();
    let g = eval(&ctx, "PlotFunc[Power[x, -1], Equation[x, Range[-2, 2]]]");
    let (_, y) = view(&g);
    assert!(y.0 >= -50.0 && y.1 <= 50.0, "{y:?}");
    assert!(y.0 <= -1.0 && y.1 >= 1.0, "{y:?}");
}

/// `sqrt` drops `x < 0`: giac's `0.0, 0.5, 1.0`.
#[test]
fn square_root_drops_negatives() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotFunc[Sqrt[x], Equation[x, Range[-1, 1]], Equation[XStep, Power[2, -1]]]",
    );
    let r = runs(&g, 0);
    let flat: Vec<f64> = r.iter().flatten().map(|p| p.0).collect();
    assert_eq!(flat, [0.0, 0.5, 1.0]);
    assert!(close(r.last().unwrap().last().unwrap().1, 1.0));
}

/// Class 1 (CAS-DOC-63 §9): `sign` and `floor` split exactly at their
/// jumps, every sample finite, no run straddling one; `tan` at its poles,
/// as giac's three curves.
#[test]
fn jumps_split() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotFunc[Sign[x], Equation[x, Range[-1, 1]], Equation[XStep, Power[2, -1]]]",
    );
    assert_eq!(
        xs(&runs(&g, 0)),
        [vec![-1.0, -0.5], vec![0.0], vec![0.5, 1.0]]
    );
    let g = eval(
        &ctx,
        "PlotFunc[Floor[x], Equation[x, Range[-1, 1]], Equation[XStep, Power[2, -1]]]",
    );
    assert_eq!(
        xs(&runs(&g, 0)),
        [vec![-1.0, -0.5], vec![0.0, 0.5], vec![1.0]]
    );
    let g = eval(
        &ctx,
        "PlotFunc[Tan[x], Equation[x, Range[-2, 2]], Equation[XStep, Power[2, -1]]]",
    );
    let r = runs(&g, 0);
    assert_eq!(
        r.iter().map(Vec::len).collect::<Vec<_>>(),
        [1, 7, 1],
        "{r:?}"
    );
    assert!(r.iter().flatten().all(|p| p.1.is_finite()));
    assert!(close(r[1][0].1, -14.101_419_947_2), "{r:?}");
    // One step each side of the jump: still split at 0.
    let g = eval(
        &ctx,
        "PlotFunc[Sign[x], Equation[x, Range[-1, 1]], Equation[XStep, 1]]",
    );
    assert_eq!(xs(&runs(&g, 0)), [vec![-1.0], vec![0.0], vec![1.0]]);
    // A non-dyadic step: giac's accumulated x, -2 + k (4/13) (C0085). `floor`
    // is right-continuous: no split at -2, a split before each integer
    // sample whose value is not the left limit (2.0).
    let g = eval(
        &ctx,
        "PlotFunc[Floor[x], Equation[x, Range[-2, 2]], Equation[XStep, Times[3, Power[10, -1]]]]",
    );
    let r = xs(&runs(&g, 0));
    assert_eq!(r.iter().map(Vec::len).collect::<Vec<_>>(), [4, 3, 3, 3, 1]);
    assert_eq!(
        r.iter().map(|run| run[0]).collect::<Vec<_>>(),
        [
            -2.0,
            -0.769_230_769_230_769_2,
            0.153_846_153_846_153_97,
            1.076_923_076_923_077,
            2.0
        ]
    );
}

/// Every pole in the window splits, whichever side it is on: `tan(-x)`
/// over `-2 .. 2` (the steep stretches before each pole in the other
/// order) and `tan` over `1 .. 5` (poles `π/2`, `3π/2`), giac's three curves.
#[test]
fn poles_split_each_side() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotFunc[Tan[Times[-1, x]], Equation[x, Range[-2, 2]], Equation[XStep, Power[2, -1]]]",
    );
    let r = runs(&g, 0);
    assert_eq!(
        r.iter().map(Vec::len).collect::<Vec<_>>(),
        [1, 7, 1],
        "{r:?}"
    );
    assert!(close(r[1][0].1, 14.101_419_947_2), "{r:?}");
    let g = eval(
        &ctx,
        "PlotFunc[Tan[x], Equation[x, Range[1, 5]], Equation[XStep, Power[2, -1]]]",
    );
    let r = xs(&runs(&g, 0));
    assert_eq!(
        r,
        [
            vec![1.0, 1.5],
            vec![2.0, 2.5, 3.0, 3.5, 4.0, 4.5],
            vec![5.0]
        ],
        "{r:?}"
    );
}

/// Steep continuous stretches and a domain's edge do not split: the
/// enclosures shrink, or the non-real one touches a real sample (giac's
/// one curve each).
#[test]
fn continuous_stays_whole() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotFunc[Exp[x], Equation[x, Range[0, 800]], Equation[XStep, 400]]",
    );
    assert_eq!(xs(&runs(&g, 0)), [vec![0.0, 400.0, 800.0]]);
    // Finite widths: at 8 levels exp's width ratio is about 0.8 (h = 350/256),
    // so the wide case follows on to 24 levels, where it shrinks below the
    // height/64.
    let g = eval(
        &ctx,
        "PlotFunc[Exp[x], Equation[x, Range[0, 700]], Equation[XStep, 350]]",
    );
    assert_eq!(xs(&runs(&g, 0)), [vec![0.0, 350.0, 700.0]]);
    let g = eval(
        &ctx,
        "PlotFunc[Sqrt[x], Equation[x, Range[-2, 2]], Equation[XStep, Power[2, -1]]]",
    );
    assert_eq!(xs(&runs(&g, 0)), [vec![0.0, 0.5, 1.0, 1.5, 2.0]]);
    let g = eval(
        &ctx,
        "PlotFunc[Power[x, 9], Equation[x, Range[-3, 3]], Equation[XStep, 1]]",
    );
    assert_eq!(
        xs(&runs(&g, 0)),
        [vec![-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0]]
    );
}

/// Adaptive: no step option, the default window, at most 2001 points, each
/// on the curve.
#[test]
fn adaptive() {
    let ctx = Context::new();
    let g = eval(&ctx, "PlotFunc[Sin[x], x]");
    let r = runs(&g, 0);
    let n: usize = r.iter().map(Vec::len).sum();
    assert!((101..=2001).contains(&n), "{n}");
    assert_eq!(r.len(), 1);
    assert_eq!((r[0][0].0, r[0][n - 1].0), (-5.0, 5.0));
    assert!(r[0].iter().all(|&(x, y)| (x.sin() - y).abs() < 1e-12));
    assert!(r[0].windows(2).all(|w| w[0].0 < w[1].0));
    assert_eq!(graphic(&g).unwrap().view[0].args()[1], read("Range[-5, 5]"));
}

/// More than 10000 steps, or 40000 samples in a call: refused, the call
/// left with the message.
#[test]
fn caps() {
    let ctx = Context::new();
    for input in [
        "PlotFunc[x, Equation[x, Range[-1, 1]], Equation[NStep, 10001]]",
        "PlotFunc[x, Equation[x, Range[-1, 1]], Equation[XStep, Power[10, -4]]]",
        "PlotFunc[List[x, x, x, x, x], Equation[x, Range[-1, 1]], Equation[NStep, 10000]]",
    ] {
        let e = read(input);
        let (found, report) = ctx.eval_with(&e, &EvalOptions::default());
        assert_eq!(found.unwrap().head(), e.head(), "{input}");
        let shown = format!("{:?}", report.warnings);
        assert!(
            shown.contains("plot: too many samples (at most 10000 steps)"),
            "{input}: {shown}"
        );
    }
    // giac's 10001 samples of xstep=0.001 over -5..5 stay reachable.
    let g = eval(&ctx, "PlotFunc[x, x, Equation[XStep, Power[1000, -1]]]");
    assert_eq!(runs(&g, 0).iter().map(Vec::len).sum::<usize>(), 10001);
}

/// Fuzz plot (Fuzz 46754549290, `Plot[x, x = -3 .. -3 + ulp, nstep = 10000]`
/// gave 10002 samples): a step below the ends' ulp is refused.
#[test]
fn step_below_the_ulp() {
    let ctx = Context::new();
    let e =
        read("Plot[x, Equation[x, Range[-3, Plus[-3, Power[2, -51]]]], Equation[NStep, 10000]]");
    let (found, report) = ctx.eval_with(&e, &EvalOptions::default());
    assert_eq!(found.unwrap().head(), e.head());
    let shown = format!("{:?}", report.warnings);
    assert!(shown.contains("too narrow for the step"), "{shown}");
}

/// The interrupt's error, never a partial graphic.
#[test]
fn interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    let e = read("PlotFunc[Sin[x], x]");
    assert_eq!(ctx.eval(&e), Err(EvalError::Interrupted));
    interrupt.reset();
    assert!(graphic(&ctx.eval(&e).unwrap()).is_some());
}

/// C0118: a plot nested 30 deep is refused at once at each level (the
/// innermost answers a `Graphic`, which every outer level holds), under
/// 2 s; at depth 1 a held plot head in `f` still answers.
#[test]
fn nesting() {
    let mut text = String::from("x");
    for _ in 0..30 {
        text = format!("PlotFunc[{text}]");
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
    let elapsed = start.elapsed();
    assert_eq!(found.unwrap().head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
    // `PlotFunc[]` stays (no function), and the outer plot answers.
    let g = eval(&ctx, "PlotFunc[PlotFunc[], x, Equation[XStep, 1]]");
    assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
}

/// CAS-743 (plot fuzz, 66 s): `x + Cos[-1]` stays a sum, so each sample
/// takes `N`, whose loop at `|x|` near `2^997` never reached 53 bits of
/// `Exp` and ran to the cap on all 10001 samples; `SAMPLE_BITS` stops it.
#[test]
fn huge_window_samples() {
    let ctx = Context::new();
    let e = read(
        "Plot[Exp[Plus[x, Cos[-1]]], Equation[x, Range[Times[-1, Power[10, 300]], \
         10000000000]], Equation[NStep, 10000], Equation[GlZAxisName, \"z\"]]",
    );
    let start = std::time::Instant::now();
    let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
    let elapsed = start.elapsed();
    assert_eq!(
        found.unwrap().head().and_then(Expr::as_symbol),
        Some(Symbol::GRAPHIC)
    );
    // 10001 samples at the 256-bit cap took 3.1 s on CI's test job (CI
    // 47081590838); uncapped, the fuzz target timed out at 66 s (CAS-743).
    assert!(elapsed.as_secs_f64() < 10.0, "{elapsed:?}"); // was 2.0
}

// Parametric and polar curves, Bézier curves, point lists (CAS-722).

/// The samples of a graphic's first curve, all runs.
fn points(g: &Expr) -> Vec<(f64, f64)> {
    runs(g, 0).into_iter().flatten().collect()
}

/// Whether `input` stays, with a warning holding `why`.
fn refused(ctx: &Context, input: &str, why: &str) {
    let e = read(input);
    let (found, report) = ctx.eval_with(&e, &EvalOptions::default());
    assert_eq!(found.unwrap().head(), e.head(), "{input}");
    let shown = format!("{:?}", report.warnings);
    assert!(shown.contains(why), "{input}: {shown}");
}

/// giac's parametric counts (plot.cc:8986-8990): `t` from `a` by `t += h`,
/// `n + 1` samples; `tstep = 0.3` over `0 .. 1` gives `n = int(1/0.3 +
/// .5) = 3`, 4 samples ending at 0.9; `nstep = 4` 5. Both forms: `[x, y]`
/// and `z = x + i*y`; `y = c .. d` is the view's height.
#[test]
fn param_uniform() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotParam[List[t, Power[t, 2]], Equation[t, Range[0, 1]], Equation[TStep, Times[3, Power[10, -1]]]]",
    );
    let found = points(&g);
    assert_eq!(found.len(), 4, "{found:?}");
    for (p, t) in found.iter().zip([0.0, 0.3, 0.6, 0.9]) {
        assert!(close(p.0, t) && close(p.1, t * t), "{found:?}");
    }
    let g = eval(
        &ctx,
        "PlotParam[Plus[t, Times[I, t]], Equation[t, Range[0, 1]], Equation[NStep, 4], Equation[y, Range[-2, 2]]]",
    );
    let found = points(&g);
    assert_eq!(found.len(), 5, "{found:?}");
    for (p, t) in found.iter().zip([0.0, 0.25, 0.5, 0.75, 1.0]) {
        assert!(close(p.0, t) && close(p.1, t), "{found:?}");
    }
    let view = graphic(&g).unwrap().view;
    assert_eq!(view[1], read("Equation[GlY, Range[-2, 2]]"));
    // A real `z` lies on the x axis; `t + i*sqrt(t)` at `-1` is `-2`.
    let g = eval(
        &ctx,
        "PlotParam[Plus[t, Times[I, Sqrt[t]]], Equation[t, Range[-1, 1]], Equation[NStep, 2]]",
    );
    let found = points(&g);
    assert_eq!(found.len(), 3, "{found:?}");
    for (p, q) in found.iter().zip([(-2.0, 0.0), (0.0, 0.0), (1.0, 1.0)]) {
        assert!(close(p.0, q.0) && close(p.1, q.1), "{found:?}");
    }
}

/// `[t, 1/t]` under `tstep = 0.3` over `-1 .. 1`: 8 samples to 1.1 (giac's
/// `n + 1`), none at 0, split between -0.1 and 0.2 by `y`'s enclosure.
#[test]
fn param_pole_splits() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotParam[List[t, Power[t, -1]], Equation[t, Range[-1, 1]], Equation[TStep, Times[3, Power[10, -1]]]]",
    );
    let r = runs(&g, 0);
    assert_eq!(r.iter().map(Vec::len).collect::<Vec<_>>(), [4, 4], "{r:?}");
    assert!(close(r[0][3].0, -0.1) && close(r[1][0].1, 5.0), "{r:?}");
}

/// `[t, sqrt(t)]` drops `t < 0`: the samples at 0, 0.5 and 1.
#[test]
fn param_square_root_drops_negatives() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotParam[List[t, Sqrt[t]], Equation[t, Range[-1, 1]], Equation[NStep, 4]]",
    );
    let xs: Vec<f64> = points(&g).iter().map(|p| p.0).collect();
    assert_eq!(xs, [0.0, 0.5, 1.0]);
}

/// Without a step, adaptive: one run of 101 to 2001 samples (the circle).
#[test]
fn param_adaptive() {
    let ctx = Context::new();
    let g = eval(&ctx, "PlotParam[List[Cos[t], Sin[t]]]");
    let r = runs(&g, 0);
    assert_eq!(r.len(), 1);
    assert!((101..=2001).contains(&r[0].len()), "{}", r[0].len());
}

/// `plotpolar(1, t = 0 .. pi, nstep = 2)`: `exp(i*t)` at 0, pi/2, pi.
#[test]
fn polar() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotPolar[1, Equation[t, Range[0, Pi]], Equation[NStep, 2]]",
    );
    let found = points(&g);
    assert_eq!(found.len(), 3, "{found:?}");
    for (p, q) in found.iter().zip([(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]) {
        assert!(close(p.0, q.0) && close(p.1, q.1), "{found:?}");
    }
}

/// `bezier`: giac's default `tstep = 0.01`, 101 samples, with or without
/// `plot`; `nstep` honoured; fewer than 2 points or 3-lists refused.
#[test]
fn bezier() {
    let ctx = Context::new();
    for input in [
        "Bezier[List[0, 0], List[1, 1], List[2, 0]]",
        "Bezier[0, Plus[1, I], 2, Plot]",
    ] {
        let found = points(&eval(&ctx, input));
        assert_eq!(found.len(), 101, "{input}");
        assert!(close(found[0].0, 0.0) && close(found[0].1, 0.0), "{input}");
        // `z(t) = 2t + 2t(1 - t) i`.
        let (x, y) = found[50];
        assert!(close(x, 1.0) && close(y, 0.5), "{input}: {x} {y}");
    }
    let xs: Vec<f64> = points(&eval(&ctx, "Bezier[0, 1, Equation[NStep, 4]]"))
        .iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(xs, [0.0, 0.25, 0.5, 0.75, 1.0]);
    refused(&ctx, "Bezier[1]", "at least 2 points");
    refused(
        &ctx,
        "Bezier[List[0, 0, 0], List[1, 1, 1]]",
        "a point is a complex number",
    );
}

/// `plotlist`: `k + i*y_k` in complex arithmetic (`[1, i, 2]`: `i, 0, 2 +
/// 2i`), a list or a sequence of pairs; empty, non-numeric, rows not of
/// length 2 refused.
#[test]
fn plot_list() {
    let ctx = Context::new();
    let g = eval(&ctx, "PlotList[List[1, I, 2]]");
    assert_eq!(runs(&g, 0), [vec![(0.0, 1.0), (0.0, 0.0), (2.0, 2.0)]]);
    for input in [
        "PlotList[List[List[1, 2], List[3, 4]]]",
        "PlotList[List[1, 2], List[3, 4]]",
    ] {
        assert_eq!(
            runs(&eval(&ctx, input), 0),
            [vec![(1.0, 2.0), (3.0, 4.0)]],
            "{input}"
        );
    }
    for input in [
        "PlotList[List[]]",
        "PlotList[List[x]]",
        "PlotList[List[List[1, 2, 3]]]",
        "PlotList[List[List[1, 2], 3]]",
    ] {
        refused(&ctx, input, "plotlist: a list of numbers");
    }
}

/// The parametric refusals and caps.
#[test]
fn param_refusals() {
    let ctx = Context::new();
    for (input, why) in [
        ("PlotParam[t, Equation[NStep, 10001]]", "too many samples"),
        (
            "PlotParam[t, Equation[t, Range[0, 1]], Equation[TStep, Power[10, -5]]]",
            "too many samples",
        ),
        (
            "PlotParam[List[List[t, t], List[t, t]]]",
            "a parametric curve",
        ),
        ("PlotParam[List[t, t, t, t]]", "a parametric curve"),
        // A space curve takes no `y = c .. d`, a second range is no surface.
        (
            "PlotParam[List[t, t, t], Equation[t, Range[0, 1]], Equation[y, Range[0, 1]]]",
            "parameters as [u, v]",
        ),
        ("PlotParam[t, Equation[t, Range[1, 0]]]", "empty range"),
        (
            "PlotParam[Plus[u, v], Equation[u, Range[0, 1]], Equation[v, Range[0, 1]]]",
            "surface",
        ),
        ("PlotPolar[t, Equation[NStep, 0]]", "nstep"),
    ] {
        refused(&ctx, input, why);
    }
}

/// The interrupt's error, never a partial graphic.
#[test]
fn param_interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    for input in [
        "PlotParam[List[Cos[t], Sin[t]]]",
        "PlotPolar[1]",
        "Bezier[0, 1]",
        "PlotList[List[1, 2]]",
    ] {
        assert_eq!(
            ctx.eval(&read(input)),
            Err(EvalError::Interrupted),
            "{input}"
        );
    }
    interrupt.reset();
    let e = read("PlotParam[List[Cos[t], Sin[t]]]");
    assert!(graphic(&ctx.eval(&e).unwrap()).is_some());
}

/// C0118: a parametric plot nested 30 deep is refused at once at each
/// level, under 2 s.
#[test]
fn param_nesting() {
    let mut text = String::from("t");
    for _ in 0..30 {
        text = format!("PlotParam[{text}]");
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
    let elapsed = start.elapsed();
    assert_eq!(found.unwrap().head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}

// Lines, papers and recurrence plots (CAS-722).

/// Each item's head and attribute word.
fn kinds(g: &Expr) -> Vec<(Symbol, i64)> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items
        .iter()
        .map(|i| {
            let head = i.head().and_then(Expr::as_symbol).expect("a head");
            (head, i.args()[0].as_i64().expect("an attribute"))
        })
        .collect()
}

/// An item's points, from its third argument on.
fn item_points(g: &Expr, k: usize) -> Vec<(f64, f64)> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items[k].args()[2..].iter().map(parts).collect()
}

/// The view's `gl_x` and `gl_y` ends.
fn view(g: &Expr) -> ((f64, f64), (f64, f64)) {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    let side = |k: usize| {
        let r = g.view[k].args()[1].args();
        (parts(&r[0]).0, parts(&r[1]).0)
    };
    (side(0), side(1))
}

fn near(p: (f64, f64), q: (f64, f64)) -> bool {
    close(p.0, q.0) && close(p.1, q.1)
}

/// `Line`, `LineHorz`, `LineVert` (giac's answers, proto/plot/p4.out,
/// p5.out): their item and view; other arguments refused.
#[test]
fn lines() {
    let ctx = Context::new();
    let g = eval(&ctx, "Line[-1, -2, 1, 2]");
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_SEGMENT, 56)]);
    let found = item_points(&g, 0);
    assert!(near(found[0], (-1.0, -2.0)) && near(found[1], (1.0, 2.0)));
    let (x, y) = view(&g);
    assert!(near(x, (-1.1, 1.1)) && near(y, (-2.2, 2.2)), "{x:?} {y:?}");
    let (x, y) = view(&eval(&ctx, "Line[1, 1, 1, 1]"));
    assert!(near(x, (0.0, 2.0)) && near(y, (0.0, 2.0)), "{x:?} {y:?}");
    let g = eval(&ctx, "LineHorz[-1]");
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_LINE, 56)]);
    let found = item_points(&g, 0);
    assert!(near(found[0], (0.0, -1.0)) && near(found[1], (1.0, -1.0)));
    let (x, y) = view(&g);
    assert!(near(x, (-5.0, 5.0)) && near(y, (-6.0, 4.0)), "{x:?} {y:?}");
    let found = item_points(&eval(&ctx, "LineHorz[Power[2, -1]]"), 0);
    assert!(near(found[0], (0.0, 0.5)) && near(found[1], (1.0, 0.5)));
    let g = eval(&ctx, "LineVert[2]");
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_LINE, 56)]);
    let found = item_points(&g, 0);
    assert!(near(found[0], (2.0, 0.0)) && near(found[1], (2.0, 1.0)));
    let (x, y) = view(&g);
    assert!(near(x, (-3.0, 7.0)) && near(y, (-5.0, 5.0)), "{x:?} {y:?}");
    for input in [
        "Line[0, 1]",
        "Line[Equation[y, Plus[Times[2, x], 1]]]",
        "Line[0, 0, 1, 1, c]",
        "Line[0, 0, 1, x]",
    ] {
        refused(&ctx, input, "four reals");
    }
    for input in ["LineHorz[x]", "LineHorz[1, c]", "LineVert[]"] {
        refused(&ctx, input, "one real");
    }
}

/// The segments and points of a paper, its attribute words.
fn counts(g: &Expr) -> (usize, usize, Vec<i64>) {
    let k = kinds(g);
    let segments = k.iter().filter(|i| i.0 == Symbol::GRAPHIC_SEGMENT).count();
    let points = k.iter().filter(|i| i.0 == Symbol::GRAPHIC_POINT).count();
    let mut attrs: Vec<i64> = k.iter().map(|i| i.1).collect();
    attrs.dedup();
    (segments, points, attrs)
}

/// giac's papers (proto/plot/p4.out, p5.out, p6.out): their items' kinds
/// and counts, order and duplicates kept. The dots at `pi/2` sit at
/// `y/tan(pi/2)` (giac's own `pi` puts them at 5.4e-15 per unit of `y`).
#[test]
fn papers() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "DotPaper[1, Times[Pi, Power[2, -1]], 1, Equation[x, Range[0, 2]], Equation[y, Range[0, 2]]]",
    );
    assert_eq!(counts(&g), (4, 6, vec![235_405_368]));
    let dots: Vec<(f64, f64)> = (4..10).map(|k| item_points(&g, k)[0]).collect();
    let want = [
        (0.0, 0.0),
        (1.0, 0.0),
        (0.0, 1.0),
        (1.0, 1.0),
        (0.0, 2.0),
        (1.0, 2.0),
    ];
    for (p, q) in dots.iter().zip(want) {
        assert!((p.0 - q.0).abs() < 1e-12 && close(p.1, q.1), "{dots:?}");
    }
    let (x, y) = view(&g);
    assert!(near(x, (0.0, 2.0)) && near(y, (0.0, 2.0)), "{x:?} {y:?}");
    let g = eval(
        &ctx,
        "DotPaper[1, Times[Pi, Power[3, -1]], 1, Equation[x, Range[0, 1]], Equation[y, Range[0, 1]]]",
    );
    assert_eq!(counts(&g), (4, 2, vec![235_405_368]));
    assert!(near(item_points(&g, 5)[0], (0.577_350_269_189_625_8, 1.0)));
    let g = eval(&ctx, "DotPaper[]");
    assert_eq!(counts(&g), (4, 420, vec![235_405_368]));
    assert!(near(item_points(&g, 5)[0], (-4.5, -5.0)));
    let third = "1, Times[Pi, Power[3, -1]], Times[Sqrt[3], Power[2, -1]], \
                 Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]";
    let g = eval(&ctx, &format!("GridPaper[{third}]"));
    assert_eq!(counts(&g), (12, 0, vec![56]));
    let horizontal = item_points(&g, 1);
    assert!(near(horizontal[0], (-1.0, -0.133_974_596_215_561_4)));
    let g = eval(&ctx, &format!("TrianglePaper[{third}]"));
    assert_eq!(counts(&g), (20, 0, vec![56]));
    let g = eval(
        &ctx,
        "GridPaper[Power[2, -1], Times[3, Pi, Power[4, -1]], Power[2, -1], \
         Equation[x, Range[0, 1]], Equation[y, Range[0, 1]]]",
    );
    assert_eq!(counts(&g), (12, 0, vec![56]));
    let g = eval(
        &ctx,
        "LinePaper[Power[2, -1], Times[Pi, Power[2, -1]], \
         Equation[x, Range[0, 1]], Equation[y, Range[0, 1]]]",
    );
    assert_eq!(counts(&g), (7, 0, vec![56]));
    for (k, x) in [(4, 0.0), (5, 0.5), (6, 1.0)] {
        let found = item_points(&g, k);
        assert!(
            near(found[0], (x, 0.0)) && near(found[1], (x, 1.0)),
            "{found:?}"
        );
    }
}

/// The angle mod `pi` near 0 refused (giac: `line_paper(1, pi)`), zero
/// steps, extra arguments, more than 40000 items.
#[test]
fn paper_refusals() {
    let ctx = Context::new();
    for (input, why) in [
        ("LinePaper[1, Pi]", "multiple of pi"),
        ("GridPaper[1, 0]", "multiple of pi"),
        ("TrianglePaper[1, Times[-2, Pi]]", "multiple of pi"),
        ("DotPaper[0]", "nonzero"),
        ("DotPaper[1, 1, 0]", "nonzero"),
        ("GridPaper[1, 1, 1, c]", "invalid argument"),
        ("GridPaper[Equation[z, Range[0, 1]]]", "invalid argument"),
        ("GridPaper[Equation[x, Range[1, 0]]]", "empty range"),
        (
            "LinePaper[Power[10, -3], Times[Pi, Power[2, -1]], Equation[x, Range[0, 100]]]",
            "too many items",
        ),
        (
            "DotPaper[Power[10, -3], Times[Pi, Power[2, -1]], Power[10, -3]]",
            "too many items",
        ),
    ] {
        refused(&ctx, input, why);
    }
}

/// `plotseq` (proto/plot/p5.out, p6.out): the curve, the diagonal, the
/// cobweb from `u0 + i*Y0` and the arrow back to `Y0`, giac's attribute
/// words; `cos` from 0: `u1 = 1`, `u2 = cos 1`, the default window the
/// iterates' hull widened by 10%, `Y0 = 0` inside it.
#[test]
fn plot_seq() {
    let ctx = Context::new();
    let g = eval(&ctx, "PlotSeq[Cos[x], x, 0, 3]");
    assert_eq!(
        kinds(&g),
        [
            (Symbol::GRAPHIC_CURVE, 56),
            (Symbol::GRAPHIC_LINE, 56),
            (Symbol::GRAPHIC_CURVE, 248),
            (Symbol::GRAPHIC_VECTOR, 4_194_552),
        ]
    );
    let (c1, c2) = (1.0_f64.cos(), 1.0_f64.cos().cos());
    let web = &runs(&g, 2)[0];
    let want = [
        (0.0, 0.0),
        (0.0, 1.0),
        (1.0, 1.0),
        (1.0, c1),
        (c1, c1),
        (c1, c2),
        (c2, c2),
    ];
    assert_eq!(web.len(), want.len(), "{web:?}");
    for (p, q) in web.iter().zip(want) {
        assert!(near(*p, q), "{web:?}");
    }
    let arrow = item_points(&g, 3);
    assert!(
        near(arrow[0], (c2, c2)) && near(arrow[1], (c2, 0.0)),
        "{arrow:?}"
    );
    let diagonal = item_points(&g, 1);
    assert!(near(diagonal[0], (-0.1, -0.1)) && near(diagonal[1], (1.1, 1.1)));
    let (x, y) = view(&g);
    assert!(near(x, (-0.1, 1.1)), "{x:?}");
    assert!(y.0 <= 0.0 && y.1 >= 1.0, "{y:?}");
    let curve = points(&g);
    assert!(close(curve[0].0, -0.1) && close(curve[curve.len() - 1].0, 1.1));
    // The same with `x = u0` and the default count.
    let g = eval(&ctx, "PlotSeq[Cos[x], Equation[x, 0]]");
    assert_eq!(runs(&g, 2)[0].len(), 21);
    // giac's window for `x^2` from 2, 3 iterations: -23.4 .. 281.4.
    let (x, _) = view(&eval(&ctx, "PlotSeq[Power[x, 2], Equation[x, 2], 3]"));
    assert!(near(x, (-23.4, 281.4)), "{x:?}");
}

/// `Y0`: 0 when the window holds 0 inside, else its lower end; a reversed
/// window swapped.
#[test]
fn plot_seq_y0() {
    let ctx = Context::new();
    for input in [
        "PlotSeq[Times[x, Power[2, -1]], Equation[x, List[1, -1, 2]], 2]",
        "PlotSeq[Times[x, Power[2, -1]], Equation[x, List[1, 2, -1]], 2]",
    ] {
        let g = eval(&ctx, input);
        let web = &runs(&g, 2)[0];
        let want = [
            (1.0, 0.0),
            (1.0, 0.5),
            (0.5, 0.5),
            (0.5, 0.25),
            (0.25, 0.25),
        ];
        assert_eq!(web.len(), want.len(), "{web:?}");
        for (p, q) in web.iter().zip(want) {
            assert!(near(*p, q), "{web:?}");
        }
        let arrow = item_points(&g, 3);
        assert!(near(arrow[1], (0.25, 0.0)), "{arrow:?}");
        let (x, _) = view(&g);
        assert!(near(x, (-1.0, 2.0)), "{x:?}");
    }
    let g = eval(
        &ctx,
        "PlotSeq[Times[x, Power[2, -1]], Equation[x, List[1, Power[5, -1], 2]], 1]",
    );
    assert!(near(runs(&g, 2)[0][0], (1.0, 0.2)));
    assert!(near(item_points(&g, 3)[1], (0.5, 0.2)));
}

#[test]
fn plot_seq_refusals() {
    let ctx = Context::new();
    for (input, why) in [
        ("PlotSeq[Log[x], 0]", "bad iteration"),
        ("PlotSeq[Sqrt[x], -1, 2]", "bad iteration"),
        ("PlotSeq[Cos[x], x, 0, Power[2, -1]]", "invalid argument"),
        ("PlotSeq[Cos[x], 0, 10001]", "at most 10000"),
        ("PlotSeq[Cos[x], x]", "invalid argument"),
        ("PlotSeq[Cos[x], Equation[x, List[0, 1, 1]]]", "empty range"),
        ("PlotSeq[Cos[x], 0, 3, 4, 5]", "invalid argument"),
    ] {
        refused(&ctx, input, why);
    }
}

/// The interrupt's error, never a partial graphic.
#[test]
fn plot_seq_interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    let e = read("PlotSeq[Cos[x], 0]");
    assert_eq!(ctx.eval(&e), Err(EvalError::Interrupted));
    interrupt.reset();
    assert!(graphic(&ctx.eval(&e).unwrap()).is_some());
}

/// C0118: a `plotseq` nested 30 deep is refused at once at each level,
/// under 2 s.
#[test]
fn plot_seq_nesting() {
    let mut text = String::from("x");
    for _ in 0..30 {
        text = format!("PlotSeq[{text}]");
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
    let elapsed = start.elapsed();
    assert_eq!(found.unwrap().head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}

// Sound clip plots (CAS-722).

/// `createwav([0, 0.5, 1, -0.5], samplerate = 4)` as giac encodes it (the
/// peak at −1 dBFS: codes 14602, 29204), the stereo pair with `[1, 0, 0,
/// 1]`, and the six samples `[0, 0.5, 1, -0.5, 0, 0.25]` (p5.cas, p6.cas).
const MONO: &str = "SoundClip[4, 16, List[0, 14602, 29204, -14602]]";
const STEREO: &str = "SoundClip[4, 16, List[0, 14602, 29204, -14602], List[29204, 0, 0, 29204]]";
const SIX: &str = "SoundClip[4, 16, List[0, 14602, 29204, -14602, 0, 7301]]";

/// The sample of a 16-bit code.
fn s16(k: i32) -> f64 {
    f64::from(k) / 32768.0
}

/// The view's `axes` value.
fn axes(g: &Expr) -> i64 {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    let [lhs, rhs] = g.view[2].args() else {
        panic!("not an equation: {:?}", g.view[2]);
    };
    assert_eq!(lhs.as_symbol(), Some(Symbol::AXES));
    rhs.as_i64().expect("an integer")
}

/// The vertices of the `k`-th item, a polygon.
fn vertices(g: &Expr, k: usize) -> Vec<(f64, f64)> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items[k].args()[2].args().iter().map(parts).collect()
}

fn all_near(found: &[(f64, f64)], expected: &[(f64, f64)]) -> bool {
    found.len() == expected.len() && found.iter().zip(expected).all(|(p, q)| near(*p, *q))
}

/// A sawtooth of `n` 16-bit codes `1000·(7k mod 20) − 9500` at `sr` Hz.
fn saw(n: usize, sr: u32) -> String {
    let codes: Vec<String> = (0_i64..)
        .take(n)
        .map(|k| (1000 * ((k * 7) % 20) - 9500).to_string())
        .collect();
    format!("SoundClip[{sr}, 16, List[{}]]", codes.join(", "))
}

/// giac's mono `plotwav` (p5.out): one curve, samples at `k/4` s, view
/// `0 .. 1` by `-1 .. 1`, `axes = 3`.
#[test]
fn wav_mono() {
    let ctx = Context::new();
    let g = eval(&ctx, &format!("PlotWav[{MONO}]"));
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_CURVE, 216)]);
    let expected = [
        (0.0, 0.0),
        (0.25, s16(14602)),
        (0.5, s16(29204)),
        (0.75, s16(-14602)),
    ];
    let found = runs(&g, 0);
    assert_eq!(found.len(), 1);
    assert!(all_near(&found[0], &expected), "{found:?}");
    assert!(near(expected[1], (0.25, 0.445_617_675_781)));
    let (x, y) = view(&g);
    assert!(near(x, (0.0, 1.0)) && near(y, (-1.0, 1.0)), "{x:?} {y:?}");
    assert_eq!(axes(&g), 3);
}

/// giac's stereo `plotwav` (p5.out): left at `y + 1`, the separator, right
/// at `y - 1`, the labels; view `-2 .. 2`, `axes = 4`.
#[test]
fn wav_stereo() {
    let ctx = Context::new();
    let g = eval(&ctx, &format!("PlotWav[{STEREO}]"));
    assert_eq!(
        kinds(&g),
        [
            (Symbol::GRAPHIC_CURVE, 216),
            (Symbol::GRAPHIC_SEGMENT, 4_194_349),
            (Symbol::GRAPHIC_CURVE, 216),
            (Symbol::GRAPHIC_TEXT, 1_040_187_392),
            (Symbol::GRAPHIC_TEXT, 1_040_187_392),
        ]
    );
    let left = [
        (0.0, 1.0),
        (0.25, 1.0 + s16(14602)),
        (0.5, 1.0 + s16(29204)),
        (0.75, 1.0 + s16(-14602)),
    ];
    assert!(all_near(&runs(&g, 0)[0], &left));
    assert!(all_near(&item_points(&g, 1), &[(0.0, 0.0), (1.0, 0.0)]));
    let right = [
        (0.0, s16(29204) - 1.0),
        (0.25, -1.0),
        (0.5, -1.0),
        (0.75, s16(29204) - 1.0),
    ];
    assert!(all_near(&runs(&g, 2)[0], &right));
    assert!(near(right[0], (0.0, -0.108_764_648_438)));
    let items = graphic(&g).unwrap().items;
    for (k, text, at) in [(3, "L", 1.95), (4, "R", -0.05)] {
        assert_eq!(items[k].args()[1], Expr::string(text));
        assert!(near(parts(&items[k].args()[2]), (0.0, at)));
    }
    let (x, y) = view(&g);
    assert!(near(x, (0.0, 1.0)) && near(y, (-2.0, 2.0)), "{x:?} {y:?}");
    assert_eq!(axes(&g), 4);
}

/// `range = [a, b]` in samples and `range = a .. b` in seconds (p5.out).
#[test]
fn wav_ranges() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        &format!("PlotWav[{SIX}, Equation[range, List[1, 3]]]"),
    );
    let expected = [(0.25, s16(14602)), (0.5, s16(29204))];
    assert!(all_near(&runs(&g, 0)[0], &expected));
    let (x, y) = view(&g);
    assert!(near(x, (0.25, 0.75)) && near(y, (-1.0, 1.0)), "{x:?} {y:?}");
    let g = eval(
        &ctx,
        &format!("PlotWav[{SIX}, Equation[range, Range[Power[4, -1], 1]]]"),
    );
    let expected = [(0.25, s16(14602)), (0.5, s16(29204)), (0.75, s16(-14602))];
    assert!(all_near(&runs(&g, 0)[0], &expected));
    let (x, _) = view(&g);
    assert!(near(x, (0.25, 1.0)), "{x:?}");
}

/// `tstep = 0.5` over 1.5 s: 3 columns of 2 samples, longer than the
/// width, so one envelope polygon per channel: the columns' maxima left
/// to right, then their minima right to left.
#[test]
fn wav_envelope() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        &format!("PlotWav[{SIX}, Equation[TStep, Power[2, -1]]]"),
    );
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_POLYGON, 1_073_742_040)]);
    let expected = [
        (0.0, s16(14602)),
        (0.5, s16(29204)),
        (1.0, s16(7301)),
        (1.0, 0.0),
        (0.5, s16(-14602)),
        (0.0, 0.0),
    ];
    assert!(
        all_near(&vertices(&g, 0), &expected),
        "{:?}",
        vertices(&g, 0)
    );
    let (x, y) = view(&g);
    assert!(near(x, (0.0, 1.5)) && near(y, (-1.0, 1.0)), "{x:?} {y:?}");
    let g = eval(
        &ctx,
        &format!("PlotWav[{STEREO}, Equation[TStep, Power[2, -1]]]"),
    );
    assert_eq!(
        kinds(&g),
        [
            (Symbol::GRAPHIC_POLYGON, 1_073_742_040),
            (Symbol::GRAPHIC_SEGMENT, 4_194_349),
            (Symbol::GRAPHIC_POLYGON, 1_073_742_040),
            (Symbol::GRAPHIC_TEXT, 1_040_187_392),
            (Symbol::GRAPHIC_TEXT, 1_040_187_392),
        ]
    );
    let expected = [
        (0.0, 1.0 + s16(14602)),
        (0.5, 1.0 + s16(29204)),
        (0.5, 1.0 + s16(-14602)),
        (0.0, 1.0),
    ];
    assert!(
        all_near(&vertices(&g, 0), &expected),
        "{:?}",
        vertices(&g, 0)
    );
    // The default width: 600 samples in 500 columns.
    let g = eval(&ctx, &format!("PlotWav[{}]", saw(600, 1000)));
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_POLYGON, 1_073_742_040)]);
    assert_eq!(vertices(&g, 0).len(), 1000);
}

/// Bad ranges, steps and arguments, and more than 40000 points.
#[test]
fn wav_refusals() {
    let ctx = Context::new();
    for (option, why) in [
        ("Equation[range, List[3, 1]]", "plotwav: empty range"),
        ("Equation[range, List[10, 20]]", "plotwav: empty range"),
        (
            "Equation[range, Range[1, Power[4, -1]]]",
            "plotwav: invalid range",
        ),
        ("Equation[range, List[1]]", "plotwav: invalid range"),
        (
            "Equation[range, List[Power[2, -1], 1]]",
            "plotwav: invalid range",
        ),
        (
            "Equation[TStep, 0]",
            "plotwav: tstep should be a positive real",
        ),
        (
            "Equation[TStep, -1]",
            "plotwav: tstep should be a positive real",
        ),
        ("x", "plotwav: invalid argument"),
    ] {
        refused(&ctx, &format!("PlotWav[{SIX}, {option}]"), why);
    }
    refused(
        &ctx,
        "PlotWav[List[1, 2]]",
        "plotwav: expected an audio clip",
    );
    refused(&ctx, "PlotWav[]", "plotwav: expected an audio clip");
    // 40001 points (one sample a column), then 2·25000 envelope points.
    let zeros = |n: usize| vec!["0"; n].join(", ");
    let clip = format!("SoundClip[1, 16, List[{}]]", zeros(40001));
    refused(
        &ctx,
        &format!("PlotWav[{clip}, Equation[TStep, Power[2, -1]]]"),
        "too many points",
    );
    let clip = format!("SoundClip[1, 16, List[{}]]", zeros(50000));
    refused(
        &ctx,
        &format!("PlotWav[{clip}, Equation[TStep, 2]]"),
        "too many points",
    );
}

/// giac's short spectra (p5.out, p6.out): the DFT's power over `len²`,
/// one polygon a bin, view `0 .. sr/2` by `0 .. 1.07·max`; stereo mixed
/// as `stereo2mono`.
#[test]
fn spectrum_short() {
    let ctx = Context::new();
    let g = eval(&ctx, &format!("PlotSpectrum[{MONO}]"));
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_POLYGON, 1_073_742_043); 2]);
    let h = 0.049_643_778_242_170_81;
    let expected = [(0.0, 0.0), (1.0, 0.0), (1.0, h), (0.0, h)];
    assert!(
        all_near(&vertices(&g, 0), &expected),
        "{:?}",
        vertices(&g, 0)
    );
    let h = 0.099_287_556_484_341_64;
    let expected = [(1.0, 0.0), (2.0, 0.0), (2.0, h), (1.0, h)];
    assert!(
        all_near(&vertices(&g, 1), &expected),
        "{:?}",
        vertices(&g, 1)
    );
    let (x, y) = view(&g);
    assert!(near(x, (0.0, 2.0)), "{x:?}");
    assert!(near(y, (0.0, 0.106_237_685_438_245_55)), "{y:?}");
    assert_eq!(axes(&g), 4);
    let g = eval(&ctx, &format!("PlotSpectrum[{STEREO}]"));
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_POLYGON, 1_073_742_043)]);
    let h = 0.111_698_501_044_884_32;
    let expected = [(0.0, 0.0), (1.0, 0.0), (1.0, h), (0.0, h)];
    assert!(
        all_near(&vertices(&g, 0), &expected),
        "{:?}",
        vertices(&g, 0)
    );
    let (_, y) = view(&g);
    assert!(near(y, (0.0, 0.119_517_396_118_026_24)), "{y:?}");
    // A sawtooth of 1000 samples: its 9 harmonics of 50 Hz.
    let g = eval(&ctx, &format!("PlotSpectrum[{}]", saw(1000, 1000)));
    assert_eq!(kinds(&g).len(), 9);
    let h = 0.001_129_657_029_248_583;
    let expected = [(50.0, 0.0), (51.0, 0.0), (51.0, h), (50.0, h)];
    assert!(
        all_near(&vertices(&g, 0), &expected),
        "{:?}",
        vertices(&g, 0)
    );
    let (x, y) = view(&g);
    assert!(near(x, (0.0, 500.0)), "{x:?}");
    assert!(near(y, (0.0, 0.010_180_263_841_127_96)), "{y:?}");
}

/// The STFT path (`len ≥ 2·bins`; values from a Python model of giac's
/// `_plotspectrum` and `stft`, which reproduces p6.out): 2048 samples in
/// 512 bins (`len = 1024`, `d = 1000/1024`), then `bins = 256`.
#[test]
fn spectrum_long() {
    let ctx = Context::new();
    let clip = saw(2048, 1000);
    let g = eval(&ctx, &format!("PlotSpectrum[{clip}]"));
    let found = kinds(&g);
    assert_eq!(found.len(), 25);
    assert!(
        found
            .iter()
            .all(|k| *k == (Symbol::GRAPHIC_POLYGON, 1_073_742_043))
    );
    let (a, d, h) = (48.828_125, 0.976_562_5, 9.783_451_979_378_506e-6);
    let expected = [(a, 0.0), (a + d, 0.0), (a + d, h), (a, h)];
    assert!(
        all_near(&vertices(&g, 0), &expected),
        "{:?}",
        vertices(&g, 0)
    );
    let (x, y) = view(&g);
    assert!(near(x, (0.0, 500.0)), "{x:?}");
    assert!(near(y, (0.0, 0.003_267_324_679_616_962)), "{y:?}");
    let g = eval(&ctx, &format!("PlotSpectrum[{clip}, Equation[Bins, 256]]"));
    assert_eq!(kinds(&g).len(), 25);
    let (a, d, h) = (48.828_125, 1.953_125, 0.000_237_423_553_081_019_39);
    let expected = [(a, 0.0), (a + d, 0.0), (a + d, h), (a, h)];
    assert!(
        all_near(&vertices(&g, 0), &expected),
        "{:?}",
        vertices(&g, 0)
    );
    let (_, y) = view(&g);
    assert!(near(y, (0.0, 0.004_150_702_578_795_073)), "{y:?}");
}

/// The band `[lo, hi]` and `frequencies = lo .. hi` agree (p6.out); the
/// view is the band.
#[test]
fn spectrum_band() {
    let ctx = Context::new();
    let clip = saw(1000, 1000);
    for option in ["List[10, 100]", "Equation[Frequencies, Range[10, 100]]"] {
        let g = eval(&ctx, &format!("PlotSpectrum[{clip}, {option}]"));
        assert_eq!(kinds(&g), [(Symbol::GRAPHIC_POLYGON, 1_073_742_043)]);
        let h = 0.001_129_657_029_248_583;
        let expected = [(50.0, 0.0), (51.0, 0.0), (51.0, h), (50.0, h)];
        assert!(all_near(&vertices(&g, 0), &expected), "{option}");
        let (x, y) = view(&g);
        assert!(near(x, (10.0, 100.0)), "{x:?}");
        assert!(near(y, (0.0, 0.001_208_733_021_295_984)), "{y:?}");
    }
}

/// Bad bands, bin counts and arguments; more than 40000 items (a silent
/// clip: every node at the threshold 0, 65536 of them).
#[test]
fn spectrum_refusals() {
    let ctx = Context::new();
    for (option, why) in [
        ("Equation[Bins, 3]", "invalid bin count"),
        ("Equation[Bins, 1]", "invalid bin count"),
        ("Equation[Bins, x]", "invalid bin count"),
        (
            "Equation[Frequencies, Range[Times[3, Power[2, -1]], 2]]",
            "invalid frequency range spec",
        ),
        ("List[1, 2, 3]", "invalid frequency range spec"),
        ("List[2, 5]", "plotspectrum: invalid frequency range"),
        (
            "Equation[Frequencies, Range[2, 1]]",
            "plotspectrum: invalid frequency range",
        ),
    ] {
        refused(&ctx, &format!("PlotSpectrum[{MONO}, {option}]"), why);
    }
    refused(&ctx, "PlotSpectrum[]", "plotspectrum: too few arguments");
    // A rate of 1 has no band (fuzz plot crash-789b6c7b: a zero width).
    refused(
        &ctx,
        "PlotSpectrum[SoundClip[1, 16, List[0, 7301, 14602]]]",
        "plotspectrum: invalid frequency range",
    );
    refused(
        &ctx,
        "PlotSpectrum[List[1]]",
        "plotspectrum: expected an audio clip",
    );
    let zeros = vec!["0"; 131_072].join(", ");
    refused(
        &ctx,
        &format!("PlotSpectrum[SoundClip[262144, 16, List[{zeros}]], Equation[Bins, 65536]]"),
        "too many points or items",
    );
}

/// The interrupt's error, never a partial graphic.
#[test]
fn wav_interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    let clip = saw(2048, 1000);
    for input in [
        format!("PlotWav[{MONO}]"),
        format!("PlotSpectrum[{MONO}]"),
        format!("PlotSpectrum[{clip}]"),
    ] {
        assert_eq!(
            ctx.eval(&read(&input)),
            Err(EvalError::Interrupted),
            "{input}"
        );
    }
    interrupt.reset();
    assert!(graphic(&ctx.eval(&read(&format!("PlotSpectrum[{MONO}]"))).unwrap()).is_some());
}

// Display and view options (CAS-723).

/// The attribute words of `x^2` (`x^2` and `x^3` when `two`) over `-1 ..
/// 1` under `xstep = 1` and `options`.
fn words(ctx: &Context, two: bool, options: &str) -> Vec<i64> {
    let f = if two {
        "List[Power[x, 2], Power[x, 3]]"
    } else {
        "Power[x, 2]"
    };
    let input = format!("PlotFunc[{f}, Equation[x, Range[-1, 1]], Equation[XStep, 1], {options}]");
    kinds(&eval(ctx, &input)).into_iter().map(|k| k.1).collect()
}

/// giac's attribute rules (proto/plot/p2.out, p4.out and the T5 probes):
/// `display`, `color`, `thickness`, `style`, lists, `legend`, a bare value.
#[test]
fn attributes() {
    let ctx = Context::new();
    for (two, options, expected) in [
        (false, "Equation[Color, Red]", vec![1]),
        (
            false,
            "Equation[Display, Plus[Red, LineWidth3]]",
            vec![131_073],
        ),
        (
            false,
            "Equation[Display, Plus[Red, Times[2, LineWidth2]]]",
            vec![131_073],
        ),
        (false, "Equation[Thickness, 3]", vec![131_128]),
        (false, "Equation[Style, DashLine]", vec![4_194_360]),
        (false, "Equation[Style, point]", vec![56]),
        (false, "Equation[Display, HiddenName]", vec![2_147_483_648]),
        (false, "Equation[Display, Filled1]", vec![1_076_887_552]),
        (false, "Equation[Display, Quadrant2]", vec![268_435_456]),
        (false, "Plus[DashLine, Red]", vec![4_194_305]),
        (true, "Equation[Color, List[Red, Blue]]", vec![1, 4]),
        (true, "Equation[Color, List[Red]]", vec![1, 56]),
        (true, "Equation[Display, Red]", vec![1, 2]),
        (true, "Equation[Thickness, 3]", vec![131_128, 131_129]),
        (
            true,
            "Equation[Color, List[Red]], Equation[Thickness, 2]",
            vec![65_537, 56],
        ),
        (
            true,
            "Equation[Thickness, 2], Equation[Color, List[Red]]",
            vec![65_537, 56],
        ),
    ] {
        assert_eq!(words(&ctx, two, options), expected, "{options}");
    }
    // `display = red, legend = "f", color = blue`: 4, legend `f`.
    let g = eval(
        &ctx,
        "PlotFunc[Power[x, 2], Equation[x, Range[-1, 1]], Equation[XStep, 1], \
         Equation[Display, Red], Equation[Legend, \"f\"], Equation[Color, Blue]]",
    );
    let curve = &graphic(&g).unwrap().items[0];
    assert_eq!(curve.args()[0], Expr::from(4));
    assert_eq!(curve.args()[1].as_str(), Some("f"));
    for (option, why) in [
        ("Equation[Thickness, 8]", "thickness should be"),
        ("Equation[Thickness, 0]", "thickness should be"),
        ("Equation[Legend, 1]", "legend should be"),
        ("Equation[Display, c]", "display should be"),
        ("Equation[Color, List[Red, c]]", "display should be"),
        ("Equation[GlX, Range[1, 0]]", "invalid argument"),
    ] {
        refused(&ctx, &format!("PlotFunc[Power[x, 2], {option}]"), why);
    }
}

/// View settings after `gl_x` and `gl_y`, in argument order, as given;
/// `gl_showaxes` stored as `axes`; a list of option equations read as its
/// elements.
#[test]
fn view_settings() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotFunc[Power[x, 2], Equation[x, Range[-1, 1]], Equation[XStep, 1], \
         Equation[Title, \"T\"], Equation[GlShowaxes, 0], \
         List[Equation[GlX, Range[-2, 2]], Equation[GlOrtho, 1]]]",
    );
    let parts = graphic(&g).unwrap();
    let keys: Vec<_> = parts.view.iter().map(|v| v.args()[0].as_symbol()).collect();
    assert_eq!(
        keys,
        [
            Some(Symbol::GL_X),
            Some(Symbol::GL_Y),
            Some(Symbol::TITLE),
            Some(Symbol::AXES),
            Some(Symbol::GL_ORTHO),
        ]
    );
    assert_eq!(parts.view[0].args()[1], read("Range[-2, 2]"));
    assert_eq!(parts.view[2].args()[1].as_str(), Some("T"));
    assert_eq!(parts.view[3].args()[1], Expr::from(0));
    // A given `axes` replaces plotwav's.
    let g = eval(&ctx, &format!("PlotWav[{MONO}, Equation[Axes, 0]]"));
    assert_eq!(axes(&g), 0);
    assert_eq!(graphic(&g).unwrap().view.len(), 3);
}

/// Options giac reads and ignores are accepted; a display option giac
/// ignores on lines, papers and sound plots is honoured (ours).
#[test]
fn options_elsewhere() {
    let ctx = Context::new();
    for input in [
        "PlotParam[t, Equation[t, Range[0, 1]], Equation[NStep, 2], Equation[XStep, 1]]",
        "Bezier[0, 1, Equation[XStep, 1]]",
        "PlotSeq[Cos[x], 0, 3, Equation[TStep, 1], Equation[XStep, 1]]",
        "Line[0, 0, 1, 1, Equation[XStep, 1]]",
        "GridPaper[1, Equation[NStep, 3]]",
    ] {
        let g = eval(&ctx, input);
        assert_eq!(
            g.head().and_then(Expr::as_symbol),
            Some(Symbol::GRAPHIC),
            "{input}"
        );
    }
    for (input, expected) in [
        (
            "PlotParam[List[t, Power[t, 2]], Equation[t, Range[-1, 1]], Equation[TStep, 1], \
             Equation[Color, Red]]"
                .to_owned(),
            vec![(Symbol::GRAPHIC_CURVE, 1)],
        ),
        (
            "PlotList[List[1, 4, 9], Equation[Color, Red]]".to_owned(),
            vec![(Symbol::GRAPHIC_CURVE, 1)],
        ),
        (
            "LineHorz[1, Equation[Color, Red]]".to_owned(),
            vec![(Symbol::GRAPHIC_LINE, 1)],
        ),
        (
            "Line[0, 0, 1, 1, Equation[Thickness, 2]]".to_owned(),
            vec![(Symbol::GRAPHIC_SEGMENT, 65_592)],
        ),
        (
            format!("PlotWav[{MONO}, Equation[Color, 1]]"),
            vec![(Symbol::GRAPHIC_CURVE, 1)],
        ),
        (
            "PlotSeq[Cos[x], 0, 1, Equation[Color, Red]]".to_owned(),
            vec![
                (Symbol::GRAPHIC_CURVE, 1),
                (Symbol::GRAPHIC_LINE, 1),
                (Symbol::GRAPHIC_CURVE, 1),
                (Symbol::GRAPHIC_VECTOR, 4_194_305),
            ],
        ),
    ] {
        assert_eq!(kinds(&eval(&ctx, &input)), expected, "{input}");
    }
    let g = eval(&ctx, &format!("PlotSpectrum[{MONO}, Equation[Color, 1]]"));
    let found = kinds(&g);
    assert!(!found.is_empty());
    assert!(found.iter().all(|k| k.1 == (1 << 30) | 1), "{found:?}");
    let g = eval(&ctx, "LineVert[2, Equation[Legend, \"v\"]]");
    assert_eq!(graphic(&g).unwrap().items[0].args()[1].as_str(), Some("v"));
}

/// A double as an exact ball.
fn dbl(x: f64) -> Expr {
    Expr::from(cas_num::ball::Ball::exact(
        cas_num::ball::Float::from_f64(x).unwrap(),
    ))
}

/// `head[args…]` evaluated.
fn apply(ctx: &Context, head: Symbol, args: Vec<Expr>) -> Expr {
    ctx.eval(&Expr::call(head, args)).unwrap()
}

/// Integers as a list.
fn ints(v: &[i64]) -> Expr {
    Expr::call(Symbol::LIST, v.iter().copied())
}

/// giac's colours (libgiac 2.0.0.21, proto/plot/t5 p7.out, p8.out, p9.out),
/// exact arguments; FLTK's colormap where libgiac has none (`rgb(red)`,
/// `hsv(red)` are `undef` there).
#[test]
fn colours() {
    let ctx = Context::new();
    let discrete = "List[23178, 59164, 61701, 63519, 6118, 13343, 64866, 45069, 8185, 38243, \
                    11999, 56607, 43135, 64787, 13011, 49699, 7178, 33569, 45172, 65316, 7657, \
                    63504, 63735, 63252, 50100, 31062, 44960, 48767, 33123, 46966, 32442, 7154, \
                    56062, 27087, 26015, 14367]";
    let vivid = "List[61701, 63519, 6118, 64866, 45069, 38243, 11999, 43135, 7178, 45172, \
                 65316, 7657, 63504, 63735, 31062, 44960, 56062, 14367]";
    for (input, expected) in [
        ("Rgb[255, 0, 0]", "63488"),
        ("Rgb[1, 0, 0]", "0"),
        ("Rgb[0, 0, 1]", "0"),
        ("Rgb[300, 0, 0]", "63488"),
        ("Rgb[List[255, 0, 0]]", "63488"),
        ("Rgb[255, 0, 0, 888]", "16711680"),
        ("Rgb[0, 0, 1, 888]", "65537"),
        ("Rgb[1, 2, 3, 565]", "0"),
        ("Rgb[1000]", "2077"),
        ("Rgb[-5]", "65535"),
        ("Rgb[1]", "1"),
        ("Rgb[382]", "382"),
        ("Rgb[383]", "Indeterminate"),
        ("Rgb[400]", "Indeterminate"),
        ("Rgb[\"#ff8000\"]", "64512"),
        ("Rgb[\"#00ff00\"]", "2016"),
        ("Rgb[\"ff\"]", "63488"),
        ("Rgb[\"\"]", "56"),
        ("Rgb[Red]", "List[255, 0, 0]"),
        ("Hsv[120, 100, 100]", "2016"),
        ("Hsv[List[120, 100, 100]]", "2016"),
        ("Hsv[400, 50, 50]", "33608"),
        ("Hsv[-30, 50, 50]", "33288"),
        ("Hsv[Power[2, -1], Power[2, -1], Power[2, -1]]", "17424"),
        ("Hsv[Red]", "List[360, 100, 100]"),
        ("Rgb2Hsv[List[255, 0, 0]]", "List[360, 100, 100]"),
        ("Rgb2Hsv[List[255, 128, 0]]", "List[30, 100, 100]"),
        ("Rgb2Hsv[List[0, 0, 1]]", "List[240, 100, 0]"),
        ("Rgb2Hsv[List[1, 1, 1]]", "List[0, 0, 0]"),
        ("Rgb2Hsv[List[0, 0, 0]]", "List[0, 0, 0]"),
        (
            "Rgb2Hsv[List[Power[2, -1], Power[2, -1], Power[2, -1]]]",
            "List[0, 0, 50]",
        ),
        ("Rgb2Hsv[1000]", "List[242, 100, 91]"),
        ("Rgb2Hsv[Red]", "Indeterminate"),
        ("Hsv2Rgb[List[200, 50, 80]]", "List[102, 170, 204]"),
        ("Hsv2Rgb[List[0, 0, 50]]", "List[128, 128, 128]"),
        ("Colormap[\"viridis\"]", "140"),
        ("Colormap[Blue]", "200"),
        ("Colormap[\"rainbow\"]", "28"),
        ("Colormap[\"default\"]", "0"),
        ("Colormap[\"viridis\", 3]", "List[16394, 9361, 65316]"),
        ("Colormap[Red, 4]", "List[65470, 64752, 57700, 24577]"),
        ("Colormap[Orange, 2]", "List[65469, 31008]"),
        ("Colormap[5, 2]", "List[12624, 65473]"),
        (
            "Colormap[\"cubehelix\", 5]",
            "List[0, 4745, 41929, 50589, 65535]",
        ),
        ("Colormap[\"viridis\", 1]", "List[16394]"),
        ("Colormap[\"viridis\", 0]", "List[]"),
        ("Colormap[\"jet\", Power[3, -1]]", "1759"),
        (
            "Colormap[\"viridis\", Inverse, 3]",
            "List[49141, 56174, 2267]",
        ),
        (
            "Colormap[\"viridis\", Inverse, Inverse, 3]",
            "List[49141, 56174, 2267]",
        ),
        (
            "Colormap[\"viridis\", Reverse, 3]",
            "List[65316, 9361, 16394]",
        ),
        ("Colormap[\"viridis\", Inverse]", "142"),
        ("Colormap[\"viridis\", Reverse, Inverse]", "143"),
        ("Colormap[Red, Inverse]", "218"),
        ("Colormap[\"rainbow\", 3]", "List[256, 308, 361]"),
        ("Colormap[\"default\", 3]", "List[256, 318, 381]"),
        ("Colormap[\"discrete\"]", discrete),
        ("Colormap[\"polychrome\"]", discrete),
        (
            "Colormap[\"discrete\", \"red\"]",
            "List[61701, 45069, 63504, 63735]",
        ),
        ("Colormap[\"discrete\", \"vivid red\"]", "61701"),
        ("Colormap[\"discrete\", \"vivid\"]", vivid),
        ("Colormap[\"discrete\", \"nothing\"]", "List[]"),
        ("Colormap[\"discrete\", List[1, 2]]", "List[59164, 61701]"),
        ("Colormap[\"discrete\", 1, 2]", "List[59164, 61701]"),
        ("Colormap[\"discrete\", -1]", "List[14367]"),
    ] {
        assert_eq!(eval(&ctx, input), read(expected), "{input}");
    }
}

/// giac's colours of doubles (exact balls), as probed.
#[test]
fn colour_doubles() {
    let ctx = Context::new();
    let d = |v: &[f64]| v.iter().map(|x| dbl(*x)).collect::<Vec<_>>();
    let list = |v: &[f64]| Expr::call(Symbol::LIST, d(v));
    for (head, args, expected) in [
        (Symbol::RGB, d(&[0.5, 0.25, 1.0]), Expr::from(33311)),
        (Symbol::RGB, d(&[0.5, 1.0, 0.0]), Expr::from(34784)),
        (Symbol::RGB, d(&[1.5, 0.0, 0.0]), Expr::from(63488)),
        (
            Symbol::RGB,
            [d(&[0.5, 0.5, 0.5]), vec![Expr::from(888)]].concat(),
            Expr::from(8_421_504),
        ),
        (Symbol::HSV, d(&[0.5, 0.5, 0.5]), Expr::from(17424)),
        (Symbol::HSV, d(&[0.5, 1.0, 0.0]), Expr::from(0)),
        (
            Symbol::RGB2HSV,
            vec![list(&[0.2, 0.4, 0.6])],
            ints(&[210, 67, 60]),
        ),
        (
            Symbol::RGB2HSV,
            vec![list(&[0.5, 1.0, 0.0])],
            ints(&[90, 100, 100]),
        ),
        (
            Symbol::RGB2HSV,
            vec![list(&[0.5, 0.5, 0.5])],
            ints(&[0, 0, 50]),
        ),
        (
            Symbol::HSV2RGB,
            vec![list(&[0.3, 0.5, 0.7])],
            ints(&[107, 178, 89]),
        ),
        (
            Symbol::HSV2RGB,
            vec![list(&[0.0, 0.0, 0.5])],
            ints(&[128, 128, 128]),
        ),
        (
            Symbol::XYZ2RGB,
            vec![list(&[0.3, 0.4, 0.5])],
            ints(&[54, 188, 189]),
        ),
        (
            Symbol::COLORMAP,
            vec![Expr::string("viridis"), dbl(0.5)],
            Expr::from(9361),
        ),
        (
            Symbol::COLORMAP,
            vec![
                Expr::string("viridis"),
                Expr::from(Symbol::INVERSE),
                dbl(0.5),
            ],
            Expr::from(56174),
        ),
    ] {
        assert_eq!(
            apply(&ctx, head, args.clone()),
            expected,
            "{head:?} {args:?}"
        );
    }
    // rgb2xyz: doubles as balls.
    for (args, expected) in [
        (
            vec![ints(&[255, 0, 0])],
            [0.438_495_828_59, 0.222_853_758_543, 0.017_320_808_895_7],
        ),
        (
            vec![Expr::from(Symbol::RED)],
            [0.438_495_828_59, 0.222_853_758_543, 0.017_320_808_895_7],
        ),
        (
            vec![list(&[0.2, 0.4, 0.6])],
            [0.120_569_672_664, 0.123_349_737_334, 0.293_092_632_593],
        ),
        (
            vec![ints(&[1, 0, 0])],
            [
                0.000_133_095_316_151,
                6.764_212_910_3e-5,
                5.257_332_876_75e-6,
            ],
        ),
    ] {
        let found = apply(&ctx, Symbol::RGB2XYZ, args.clone());
        let found: Vec<f64> = found.args().iter().map(|x| parts(x).0).collect();
        assert!(
            found.len() == 3 && (0..3).all(|k| (found[k] - expected[k]).abs() < 1e-11),
            "{args:?}: {found:?}"
        );
    }
}

/// Refused where giac errors, with giac's message.
#[test]
fn colour_refusals() {
    let ctx = Context::new();
    let d = |v: &[f64]| v.iter().map(|x| dbl(*x)).collect::<Vec<_>>();
    for (input, why) in [
        ("Rgb[-1, 0, 0]", "Bad Argument Value"),
        ("Rgb[Power[2, -1], 0, 0]", "Bad Argument Value"),
        ("Rgb[1, 2, 3, 4]", "Bad Argument Value"),
        ("Rgb[1, 2]", "Bad Argument Value"),
        ("Rgb[Power[2, 40]]", "Bad Argument Value"),
        ("Hsv[120, 100]", "Invalid dimension"),
        ("Hsv[5]", "Bad Argument Type"),
        ("Hsv2Rgb[List[400, 50, 50]]", "Bad Argument Value"),
        ("Hsv2Rgb[List[1, 2]]", "Invalid dimension"),
        ("Rgb2Hsv[List[256, 0, 0]]", "Bad Argument Value"),
        ("Rgb2Xyz[List[300, 0, 0]]", "Invalid RGB value(s)"),
        ("Rgb2Xyz[List[1, 2]]", "Invalid dimension"),
        ("Rgb2Xyz[1000]", "Invalid argument"),
        ("Xyz2Rgb[List[0, 0, 0]]", "Expected a list of three"),
        ("Colormap[30]", "Invalid colormap specification"),
        ("Colormap[\"foo\"]", "Unknown colormap"),
        ("Colormap[\"viridis\", -1]", "Invalid dimension"),
        (
            "Colormap[\"viridis\", Times[3, Power[2, -1]]]",
            "Expected a palette modifier",
        ),
        (
            "Colormap[\"viridis\", Display, 3]",
            "Expected a palette modifier",
        ),
        (
            "Colormap[List[\"viridis\"], 3]",
            "Multiple colormaps can be displayed only",
        ),
        ("Colormap[30, 3]", "Invalid colormap index"),
        ("Colormap[x, 3]", "First argument should be"),
        (
            "Colormap[\"discrete\", Times[3, Power[2, -1]]]",
            "Color indices must be integers",
        ),
        ("Colormap[\"viridis\", 40001]", "too many colours"),
    ] {
        refused(&ctx, input, why);
    }
    let xyz = vec![Expr::call(Symbol::LIST, d(&[0.3, 0.4, 1.5]))];
    let e = Expr::call(Symbol::XYZ2RGB, xyz);
    let (found, report) = ctx.eval_with(&e, &EvalOptions::default());
    assert_eq!(found.unwrap(), e);
    assert!(format!("{:?}", report.warnings).contains("Invalid XYZ value(s)"));
}

/// The corners of polygon `k`.
fn corners(g: &Expr, k: usize) -> Vec<(f64, f64)> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items[k].args()[2].args().iter().map(parts).collect()
}

/// `colormap(map, display)` (giac's drawing, p7.out, p8.out): 200 filled
/// strips, the name, `axes = 0`, `gl_ortho = 1`; a list of maps 15 apart.
#[test]
fn colormap_drawing() {
    let ctx = Context::new();
    let g = eval(&ctx, "Colormap[\"viridis\", Display]");
    let found = kinds(&g);
    assert_eq!(found.len(), 201);
    assert_eq!(found[0], (Symbol::GRAPHIC_POLYGON, 1_073_758_218));
    assert_eq!(found[1], (Symbol::GRAPHIC_POLYGON, 1_073_758_218));
    assert_eq!(found[2], (Symbol::GRAPHIC_POLYGON, 1_073_758_251));
    assert_eq!(found[200], (Symbol::GRAPHIC_TEXT, 771_751_936));
    assert_eq!(
        corners(&g, 0),
        [(0.0, 0.0), (1.0, 0.0), (1.0, 12.0), (0.0, 12.0)]
    );
    let parts = graphic(&g).unwrap();
    assert_eq!(parts.items[200].args()[1].as_str(), Some("viridis"));
    let keys: Vec<_> = parts.view.iter().map(|v| v.args()[0].as_symbol()).collect();
    assert_eq!(
        keys,
        [
            Some(Symbol::GL_X),
            Some(Symbol::GL_Y),
            Some(Symbol::AXES),
            Some(Symbol::GL_ORTHO),
        ]
    );
    assert_eq!(parts.view[2].args()[1], Expr::from(0));
    assert_eq!(parts.view[3].args()[1], Expr::from(1));
    let g = eval(&ctx, "Colormap[List[\"viridis\", \"jet\"], Display]");
    let found = kinds(&g);
    assert_eq!(found.len(), 402);
    assert_eq!(found[201], (Symbol::GRAPHIC_POLYGON, 1_073_743_889));
    assert_eq!(found[202], (Symbol::GRAPHIC_POLYGON, 1_073_743_890));
    assert_eq!(
        corners(&g, 201),
        [(0.0, -15.0), (1.0, -15.0), (1.0, -3.0), (0.0, -3.0)]
    );
    assert_eq!(
        graphic(&g).unwrap().items[401].args()[1].as_str(),
        Some("jet")
    );
    assert_eq!(item_points(&g, 401), [(0.0, -3.0)]);
    let g = eval(&ctx, "Colormap[\"viridis\", Inverse, Display]");
    assert_eq!(
        graphic(&g).unwrap().items[200].args()[1].as_str(),
        Some("viridis (I)")
    );
}

/// `axis`, the unit vectors, `frame_2d` and `legend` (giac's answers,
/// probes p4.out, p7.out, p8.out).
#[test]
fn small_2d() {
    let ctx = Context::new();
    assert_eq!(
        eval(&ctx, "Axis[-2, 4, -1, 6]"),
        read("List[Equation[GlX, Range[-2, 4]], Equation[GlY, Range[-1, 6]]]")
    );
    // Six bounds add `gl_z` (probe s3d4.cas:16-18); past the sixth ignored.
    for input in ["Axis[1, 2, 3, 4, 5, 6]", "Axis[1, 2, 3, 4, 5, 6, 7]"] {
        assert_eq!(
            eval(&ctx, input),
            read(
                "List[Equation[GlX, Range[1, 2]], Equation[GlY, Range[3, 4]], \
                 Equation[GlZ, Range[5, 6]]]"
            ),
            "{input}"
        );
    }
    let vector = Symbol::GRAPHIC_VECTOR;
    let text = Symbol::GRAPHIC_TEXT;
    for (input, expected) in [
        ("Ox2dUnitVector[]", vec![(vector, 56)]),
        ("Oy2dUnitVector[]", vec![(vector, 56)]),
        ("Frame2d[]", vec![(vector, 56), (vector, 56)]),
        ("Ox2dUnitVector[Equation[Color, Red]]", vec![(vector, 1)]),
        (
            "Frame2d[Equation[Display, Red]]",
            vec![(vector, 1), (vector, 1)],
        ),
        ("Legend[Complex[1, 1], \"A\"]", vec![(text, 234_881_024)]),
        (
            "Legend[Complex[1, 1], \"A\", Quadrant2]",
            vec![(text, 503_316_480)],
        ),
        (
            "Legend[Complex[1, 1], \"A\", Equation[Display, Red]]",
            vec![(text, 234_881_025)],
        ),
        (
            "Legend[Complex[1, 1], \"A\", Equation[Color, 5]]",
            vec![(text, 234_881_029)],
        ),
        (
            "Legend[Complex[1, 1], \"A\", Red, Blue]",
            vec![(text, 234_881_029)],
        ),
    ] {
        assert_eq!(kinds(&eval(&ctx, input)), expected, "{input}");
    }
    let g = eval(&ctx, "Ox2dUnitVector[]");
    assert_eq!(item_points(&g, 0), [(0.0, 0.0), (1.0, 0.0)]);
    let g = eval(&ctx, "Frame2d[]");
    assert_eq!(item_points(&g, 1), [(0.0, 0.0), (0.0, 1.0)]);
    let g = eval(&ctx, "Oy2dUnitVector[Equation[Legend, \"u\"]]");
    assert_eq!(item_points(&g, 0), [(0.0, 0.0), (0.0, 1.0)]);
    assert_eq!(graphic(&g).unwrap().items[0].args()[1].as_str(), Some("u"));
    let g = eval(&ctx, "Legend[Complex[1, 1], \"A\", \"B\"]");
    assert_eq!(graphic(&g).unwrap().items[0].args()[1].as_str(), Some("AB"));
    assert_eq!(item_points(&g, 0), [(1.0, 1.0)]);
    let g = eval(&ctx, "Legend[1, 2, \"A\"]");
    assert_eq!(item_points(&g, 0), [(1.0, 2.0)]);
    for (input, why) in [
        ("Axis[1, 2, 3]", "Bad Argument Value"),
        ("Ox2dUnitVector[3]", "invalid argument"),
        ("Legend[Complex[1, 1], \"A\", 5]", "strings and attributes"),
        ("Legend[Complex[1, 1]]", "strings and attributes"),
        ("Legend[x, \"A\"]", "strings and attributes"),
    ] {
        refused(&ctx, input, why);
    }
}

/// The attribute decoder (dispatch.h:500-573).
#[test]
fn style() {
    use super::colour::{Cap, Line, Mark, style};
    let s = style(56);
    assert_eq!(s.color, "#000000");
    assert_eq!((s.line_width, s.point_width, s.quadrant), (1, 1, 1));
    assert_eq!((s.line, s.cap, s.point), (Line::Solid, None, Mark::Cross));
    assert!(!s.fill && !s.hidden);
    assert!((s.opacity - 1.0).abs() < 1e-15);
    for (word, colour) in [
        (1, "#ff0000"),
        (5, "#ff00ff"),
        (400, "#000000"),
        (300, "#00fbb3"),
        (2077, "#0800e8"),
    ] {
        assert_eq!(style(word).color, colour, "{word}");
    }
    let s = style(131_073);
    assert_eq!((s.color.as_str(), s.line_width), ("#ff0000", 3));
    for (word, line, cap) in [
        (1 << 22, Line::Dash, None),
        (2 << 22, Line::Dot, None),
        (3 << 22, Line::DashDot, None),
        (4 << 22, Line::DashDotDot, None),
        (5 << 22, Line::Solid, Some(Cap::Flat)),
        (6 << 22, Line::Solid, Some(Cap::Round)),
        (7 << 22, Line::Solid, Some(Cap::Square)),
    ] {
        assert_eq!((style(word).line, style(word).cap), (line, cap), "{word}");
    }
    for (k, mark) in (0_i64..).zip([
        Mark::Cross,
        Mark::Rhombus,
        Mark::Plus,
        Mark::Square,
        Mark::Invisible,
        Mark::Triangle,
        Mark::Star,
        Mark::Point,
    ]) {
        assert_eq!(style(k << 25).point, mark);
    }
    let s = style(1_076_887_552);
    assert!(s.fill);
    assert_eq!(s.point_width, 7);
    assert!((s.opacity - 1.0 / 7.0).abs() < 1e-15);
    assert!((style(1 << 30).opacity - 1.0).abs() < 1e-15);
    assert!((style((1 << 30) | (1 << 19)).opacity - 6.0 / 7.0).abs() < 1e-15);
    assert!(style(1 << 31).hidden);
    assert_eq!(style(1 << 28).quadrant, 2);
    assert_eq!(style(3 << 28).quadrant, 4);
}

/// `legend = ["a", "b", …]`: item `k` the `k`-th (giac's, p8.out); one
/// legend over several curves on each (c1's).
#[test]
fn legend_lists() {
    let ctx = Context::new();
    let legends = |input: &str| -> Vec<String> {
        let g = eval(&ctx, input);
        let items = graphic(&g).unwrap().items.to_vec();
        items
            .iter()
            .map(|i| i.args()[1].as_str().unwrap().to_owned())
            .collect()
    };
    let f = "PlotFunc[List[Power[x, 2], Power[x, 3]], Equation[x, Range[-1, 1]], \
             Equation[XStep, 1]";
    assert_eq!(
        legends(&format!("{f}, Equation[Legend, List[\"a\", \"b\"]]]")),
        ["a", "b"]
    );
    assert_eq!(
        legends(&format!("{f}, Equation[Legend, List[\"a\"]]]")),
        ["a", ""]
    );
    assert_eq!(
        legends(&format!("{f}, Equation[Legend, \"a\"]]")),
        ["a", "a"]
    );
    refused(
        &ctx,
        &format!("{f}, Equation[Legend, List[\"a\", 1]]]"),
        "legend should be",
    );
}

// Implicit curves and inequalities (CAS-724, CAS-DOC-63 §3).

/// A `GraphicCells` list of rectangles `{x0, x1, y0, y1}`.
fn rects(cells: &Expr) -> Vec<[f64; 4]> {
    cells
        .args()
        .iter()
        .map(|r| {
            let v: Vec<f64> = r.args().iter().map(|e| parts(e).0).collect();
            [v[0], v[1], v[2], v[3]]
        })
        .collect()
}

/// `x^2 + y^2 = 1` on `-5 .. 5` at steps 1 (4 levels, cells 0.625): a curve
/// (56, no legend) whose points lie on a lattice line and near the circle,
/// then the undecided cells (decided and values empty); the view the
/// window, no `gl_ortho`. `f = g` and `unfactored` answer too.
#[test]
fn implicit_shape() {
    let ctx = Context::new();
    let steps = "Equation[XStep, 1], Equation[YStep, 1]";
    let g = eval(
        &ctx,
        &format!("PlotImplicit[Plus[Power[x, 2], Power[y, 2], -1], x, y, {steps}]"),
    );
    assert_eq!(
        kinds(&g),
        [(Symbol::GRAPHIC_CURVE, 56), (Symbol::GRAPHIC_CELLS, 56)]
    );
    let lattice: Vec<f64> = (0..=16)
        .map(|k| -5.0 + 10.0 * (f64::from(k) / 16.0))
        .collect();
    let points: Vec<(f64, f64)> = runs(&g, 0).into_iter().flatten().collect();
    assert!(points.len() >= 8, "{points:?}");
    for &(x, y) in &points {
        assert!(lattice.contains(&x) || lattice.contains(&y), "{x} {y}");
        assert!((x.hypot(y) - 1.0).abs() < 0.625 * 2.0_f64.sqrt(), "{x} {y}");
    }
    let parts = graphic(&g).unwrap();
    let cells = &parts.items[1];
    assert_eq!(cells.args()[1].as_str(), Some(""));
    assert!(cells.args()[2].args().is_empty() && cells.args()[4].args().is_empty());
    assert_eq!(parts.view.len(), 2);
    assert_eq!(parts.view[0].args()[1], read("Range[-5, 5]"));
    assert_eq!(parts.view[1].args()[1], read("Range[-5, 5]"));
    for input in [
        format!("PlotImplicit[Equation[Plus[Power[x, 2], Power[y, 2]], 1], x, y, {steps}]"),
        format!("PlotImplicit[Plus[x, y], List[x, y], Unfactored, {steps}]"),
    ] {
        assert_eq!(kinds(&eval(&ctx, &input)).len(), 2, "{input}");
    }
}

/// `x + y < 1` on `[-1, 1]^2` at steps 1 (2 x 2 cells): the lower left cell
/// is proven, the other three undecided (`x + y - 1` reaches 0 on each
/// closed cell), in row-major order; attr `56 | FILL_POLYGON`, the view
/// `{gl_x, gl_y, gl_ortho = 1}`.
#[test]
fn inequation_shape() {
    let ctx = Context::new();
    let window = "List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], \
                  Equation[XStep, 1], Equation[YStep, 1]";
    let g = eval(
        &ctx,
        &format!("PlotInequation[Less[Plus[x, y], 1], {window}]"),
    );
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_CELLS, 1_073_741_880)]);
    let parts = graphic(&g).unwrap();
    let cells = &parts.items[0];
    assert_eq!(rects(&cells.args()[2]), [[-1.0, 0.0, -1.0, 0.0]]);
    assert_eq!(
        rects(&cells.args()[3]),
        [
            [0.0, 1.0, -1.0, 0.0],
            [-1.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 1.0]
        ]
    );
    assert!(cells.args()[4].args().is_empty());
    assert_eq!(parts.view.len(), 3);
    assert_eq!(parts.view[2], read("Equation[GlOrtho, 1]"));
    // A list: one item each, giac's 56 + k; `and`, `or`, `not` and a bare
    // expression (`>= 0`) decide the same cells.
    let g = eval(
        &ctx,
        &format!("PlotInequation[List[Greater[Plus[x, y], 1], Less[x, y]], {window}]"),
    );
    assert_eq!(
        kinds(&g),
        [
            (Symbol::GRAPHIC_CELLS, 1_073_741_880),
            (Symbol::GRAPHIC_CELLS, 1_073_741_881)
        ]
    );
    let lower_left = |input: &str| {
        let g = eval(&ctx, &format!("PlotInequation[{input}, {window}]"));
        rects(&graphic(&g).unwrap().items[0].args()[2])
    };
    let proven = [[-1.0, 0.0, -1.0, 0.0]];
    assert_eq!(lower_left("Plus[1, Times[-1, x], Times[-1, y]]"), proven);
    assert_eq!(
        lower_left("And[Less[x, Power[2, -1]], Less[y, Power[2, -1]]]"),
        proven
    );
    assert_eq!(
        lower_left("Or[And[Less[x, Power[2, -1]], Less[y, Power[2, -1]]], Greater[x, 5]]"),
        proven
    );
    assert_eq!(
        lower_left("Not[GreaterEqual[Plus[x, y], Power[2, -1]]]"),
        proven
    );
    // An implicit list: a curve and its cells each, 56 and 57.
    let g = eval(
        &ctx,
        &format!("PlotImplicit[List[Plus[x, y], Plus[x, Times[-1, y]]], {window}]"),
    );
    let attrs: Vec<i64> = kinds(&g).into_iter().map(|k| k.1).collect();
    assert_eq!(attrs, [56, 56, 57, 57]);
}

/// The budget (16384 evaluations): `0` is never dropped, so levels 0 to 6
/// (4^0 + … + 4^6 = 5461 cells; `x` 9 levels, `y` 7) are enclosed, then
/// 10923 of the 16384 cells of level 7, each split in two along `x` (`y`
/// is at its finest); the 5461 level-7 cells left and the 21846 children
/// are undecided at their size.
#[test]
fn implicit_budget() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotImplicit[0, x, y, Equation[XStep, Times[10, Power[512, -1]]], \
         Equation[YStep, Times[10, Power[128, -1]]]]",
    );
    assert!(runs(&g, 0).is_empty());
    let cells = rects(&graphic(&g).unwrap().items[1].args()[3]);
    assert_eq!(cells.len(), 27307);
    let wide = cells
        .iter()
        .filter(|c| close(c[1] - c[0], 10.0 / 128.0))
        .count();
    let narrow = cells
        .iter()
        .filter(|c| close(c[1] - c[0], 10.0 / 256.0))
        .count();
    assert_eq!((wide, narrow), (5461, 21846));
    assert!(cells.iter().all(|c| close(c[3] - c[2], 10.0 / 128.0)));
}

/// Fuzz run 46819765652 (T6.c3): an `f` that never decides (no value)
/// spends the whole budget, once per point `Trace::verify` draws; one call
/// under 2 s. Levels 0 to 6 (5461 cells) enclosed, then 10923 of the 16384
/// cells of level 7, each split in four: the 5461 left and the 43692
/// children undecided, none true.
#[test]
fn inequation_budget() {
    let ctx = Context::new();
    let start = std::time::Instant::now();
    let g = eval(&ctx, "PlotInequation[YStep[Pi, I, -3]]");
    let elapsed = start.elapsed();
    let cells = &graphic(&g).unwrap().items[0];
    assert!(rects(&cells.args()[2]).is_empty());
    assert_eq!(rects(&cells.args()[3]).len(), 49153);
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}

#[test]
fn implicit_refusals() {
    let ctx = Context::new();
    let bad = "plot: invalid argument";
    refused(&ctx, "PlotImplicit[x, x, x]", bad);
    refused(&ctx, "PlotImplicit[x, x]", bad);
    refused(&ctx, "PlotImplicit[x, x, y, z]", bad);
    refused(&ctx, "PlotImplicit[x, 3]", bad);
    refused(&ctx, "PlotInequation[]", bad);
    refused(
        &ctx,
        "PlotImplicit[x, Equation[x, Range[1, 1]], y]",
        "plot: empty range",
    );
    refused(
        &ctx,
        "PlotInequation[Less[x, y], x, y, Equation[XStep, 0]]",
        "xstep should be a nonzero real",
    );
    refused(
        &ctx,
        "PlotImplicit[x, x, y, Equation[YStep, 0]]",
        "ystep should be a nonzero real",
    );
}

#[test]
fn implicit_interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    for input in ["PlotImplicit[Plus[x, y]]", "PlotInequation[Less[x, y]]"] {
        let e = read(input);
        assert_eq!(ctx.eval(&e), Err(EvalError::Interrupted), "{input}");
    }
    interrupt.reset();
    let g = eval(
        &ctx,
        "PlotInequation[Less[x, y], Equation[XStep, 5], Equation[YStep, 5]]",
    );
    assert!(graphic(&g).is_some());
}

/// C0118: each nested 30 deep is refused at once at each level, under 2 s;
/// at depth 1 a held head in `f` still answers.
#[test]
fn implicit_nesting() {
    let ctx = Context::new();
    for head in ["PlotImplicit", "PlotInequation"] {
        let mut text = String::from("x");
        for _ in 0..30 {
            text = format!("{head}[{text}]");
        }
        let e = read(&text);
        let start = std::time::Instant::now();
        let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
        let elapsed = start.elapsed();
        assert_eq!(found.unwrap().head(), e.head());
        assert!(elapsed.as_secs_f64() < 2.0, "{head}: {elapsed:?}");
        let g = eval(
            &ctx,
            &format!("{head}[{head}[], x, y, Equation[XStep, 5], Equation[YStep, 5]]"),
        );
        assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
    }
}

// Intrinsic mode function plots (CAS-724).

/// Two IMFs, giac's p7.cas:8.
const IMFS: &str = "List[List[1, 2, 3], List[0, -1, Power[2, -1]]]";

/// A text item's string.
fn text(g: &Expr, k: usize) -> String {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items[k].args()[1].as_str().expect("a string").to_owned()
}

/// giac's drawing of two IMFs (p7.out:8): per row its label, its range,
/// the curve and the frame; the view `{gl_x = 0 .. 3, gl_y = 0.15 .. 2.3,
/// axes = 0}`.
#[test]
fn imf_shape() {
    const T: Symbol = Symbol::GRAPHIC_TEXT;
    let ctx = Context::new();
    let g = eval(&ctx, &format!("ImfPlot[{IMFS}]"));
    assert_eq!(
        kinds(&g),
        [
            (T, 503_316_480),
            (T, 771_751_936),
            (Symbol::GRAPHIC_CURVE, 4),
            (Symbol::GRAPHIC_POLYGON, 56),
            (T, 503_316_480),
            (T, 771_751_936),
            (Symbol::GRAPHIC_CURVE, 4),
            (Symbol::GRAPHIC_POLYGON, 56),
        ]
    );
    assert_eq!(
        [0, 1, 4, 5].map(|k| text(&g, k)),
        ["IMF 0", "3.33", "IMF 1", "1.11"]
    );
    assert!(all_near(&item_points(&g, 0), &[(0.0, 1.35)]));
    assert!(all_near(&item_points(&g, 1), &[(0.0, 2.3)]));
    assert!(all_near(
        &runs(&g, 2)[0],
        &[(0.0, 1.95), (1.0, 2.1), (2.0, 2.25)]
    ));
    assert!(all_near(
        &runs(&g, 6)[0],
        &[(0.0, 0.65), (1.0, 0.2), (2.0, 0.875)]
    ));
    assert!(all_near(
        &vertices(&g, 3),
        &[(0.0, 1.3), (3.0, 1.3), (3.0, 2.3), (0.0, 2.3)]
    ));
    assert!(all_near(
        &vertices(&g, 7),
        &[(0.0, 0.15), (3.0, 0.15), (3.0, 1.15), (0.0, 1.15)]
    ));
    let (x, y) = view(&g);
    assert!(near(x, (0.0, 3.0)) && near(y, (0.15, 2.3)), "{x:?} {y:?}");
    assert_eq!(axes(&g), 0);
    // `plotimf`'s head is the same builtin; the command is kept.
    let g = graphic(&g).expect("a graphic");
    assert_eq!(
        g.command.head().and_then(Expr::as_symbol),
        Some(Symbol::IMF_PLOT)
    );
}

/// The options (p8.out): the positional count, `count`, `index` (lists,
/// ranges, repeats once), `residue`, `input`, `max = False`, `display`.
#[test]
fn imf_options() {
    const T: Symbol = Symbol::GRAPHIC_TEXT;
    let ctx = Context::new();
    let labels = |g: &Expr| -> Vec<String> {
        let n = graphic(g).expect("a graphic").items.len();
        (0..n)
            .filter(|&k| kinds(g)[k].0 == T)
            .map(|k| text(g, k))
            .collect()
    };
    let g = eval(&ctx, &format!("ImfPlot[{IMFS}, 1]"));
    assert_eq!(labels(&g), ["IMF 0", "3.33"]);
    assert!(all_near(
        &runs(&g, 2)[0],
        &[(0.0, 0.8), (1.0, 0.95), (2.0, 1.1)]
    ));
    let g = eval(&ctx, &format!("ImfPlot[{IMFS}, Equation[Count, 1]]"));
    assert_eq!(labels(&g), ["IMF 0", "3.33"]);
    let three = "List[List[1, 2, 3], List[0, -1, Power[2, -1]], List[2, 2, 2]]";
    let g = eval(
        &ctx,
        &format!("ImfPlot[{three}, Equation[FirstPosition, List[2, Range[0, 0], 2]]]"),
    );
    assert_eq!(labels(&g), ["IMF 0", "3.33", "IMF 2", "2.22"]);
    let g = eval(
        &ctx,
        &format!("ImfPlot[{three}, Equation[FirstPosition, 1]]"),
    );
    assert_eq!(labels(&g), ["IMF 1", "1.11"]);
    let g = eval(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[Residue, List[1, 1, 1]]]"),
    );
    assert_eq!(labels(&g), ["IMF 0", "3.33", "IMF 1", "1.11", "Residue"]);
    assert_eq!(kinds(&g)[8], (T, 503_316_480));
    assert!(all_near(&item_points(&g, 8), &[(0.0, -0.95)]));
    assert!(all_near(
        &runs(&g, 9)[0],
        &[(0.0, -0.05), (1.0, -0.05), (2.0, -0.05)]
    ));
    let g = eval(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[input, List[3, 3, 3]], Equation[Count, 1]]"),
    );
    assert_eq!(labels(&g), ["Signal", "IMF 0", "3.33"]);
    assert_eq!(kinds(&g)[0], (T, 771_751_936));
    assert!(all_near(&item_points(&g, 0), &[(0.0, 1.15)]));
    assert!(all_near(&item_points(&g, 4), &[(0.0, 0.0)]));
    let g = eval(&ctx, &format!("ImfPlot[{IMFS}, Equation[Max, False]]"));
    assert_eq!(labels(&g), ["IMF 0", "IMF 1"]);
    assert_eq!(kinds(&g)[0], (T, 771_751_936));
    let g = eval(&ctx, &format!("ImfPlot[{IMFS}, Equation[Display, Red]]"));
    assert_eq!(kinds(&g)[2], (Symbol::GRAPHIC_CURVE, 1));
    assert_eq!(kinds(&g)[3], (Symbol::GRAPHIC_POLYGON, 56));
}

/// C's `%.3g` of `1.11*a` (p8.out:1-2) and a row of zeros (giac's
/// `undef`, p8.out:7): the label `0` and the flat line at `y - 0.5`.
#[test]
fn imf_ranges() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "ImfPlot[List[List[100, Times[-2469, Power[2, -1]], 3]]]",
    );
    assert_eq!(text(&g, 1), "1.37e+03");
    let g = eval(
        &ctx,
        "ImfPlot[List[List[Power[1000, -1], Power[5000, -1], Times[-1, Power[20000, -1]]]]]",
    );
    assert_eq!(text(&g, 1), "0.00111");
    let g = eval(&ctx, "ImfPlot[List[List[0, 0, 0]]]");
    assert_eq!(text(&g, 1), "0");
    let y = 1.15 - 0.5;
    assert_eq!(runs(&g, 2)[0], [(0.0, y), (1.0, y), (2.0, y)]);
}

/// Refused where giac errors, and a count past the rows.
#[test]
fn imf_refusals() {
    let ctx = Context::new();
    let matrix = "expected a matrix of real numbers";
    refused(&ctx, "ImfPlot[]", matrix);
    refused(&ctx, "ImfPlot[5]", matrix);
    refused(&ctx, "ImfPlot[List[]]", matrix);
    refused(&ctx, "ImfPlot[List[List[1, 2], List[3]]]", matrix);
    refused(&ctx, "ImfPlot[List[List[1, x]]]", matrix);
    refused(&ctx, "ImfPlot[List[List[1, Pi]]]", matrix);
    refused(&ctx, &format!("ImfPlot[{IMFS}, 0]"), "positive integer");
    refused(&ctx, &format!("ImfPlot[{IMFS}, 3]"), "count past the IMFs");
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[Count, 0]]"),
        "positive integer",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, x]"),
        "invalid optional argument",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, 1, 1]"),
        "invalid optional argument",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[XStep, 1]]"),
        "unknown option",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[Max, 1]]"),
        "boolean",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[Residue, List[1, 1]]]"),
        "invalid residue",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[input, List[1, x, 1]]]"),
        "invalid original signal",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[FirstPosition, 2]]"),
        "IMF index out of range",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[FirstPosition, Range[1, 0]]]"),
        "invalid IMF index range",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[FirstPosition, Range[0, x]]]"),
        "range of integers",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[FirstPosition, x]]"),
        "invalid IMF index specification",
    );
    refused(
        &ctx,
        &format!("ImfPlot[{IMFS}, Equation[Display, x]]"),
        "invalid display",
    );
}

/// C0118: an `imfplot` nested 30 deep is refused at once at each level,
/// under 2 s; at depth 1 the plot answers.
#[test]
fn imf_nesting() {
    let mut text = String::from("List[List[1, 2]]");
    for _ in 0..30 {
        text = format!("ImfPlot[{text}]");
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
    let elapsed = start.elapsed();
    assert_eq!(found.unwrap().head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
    let g = eval(&ctx, "ImfPlot[List[List[1, 2]]]");
    assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
}

// Areas under a curve (CAS-725).

/// The polygon of a `PlotArea` graphic: attribute, legend, vertices.
fn area_polygon(g: &Expr) -> (i64, String, Vec<(f64, f64)>) {
    let parts_of = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    let p = &parts_of.items[0];
    assert_eq!(
        p.head().and_then(Expr::as_symbol),
        Some(Symbol::GRAPHIC_POLYGON)
    );
    let [attr, legend, vertices] = p.args() else {
        panic!("polygon: {p:?}");
    };
    (
        attr.as_i64().expect("an attribute"),
        legend.as_str().expect("a legend").to_owned(),
        vertices.args().iter().map(parts).collect(),
    )
}

/// The vertices agree with giac's within 1e-12.
fn same_vertices(found: &[(f64, f64)], giac: &[(f64, f64)], input: &str) {
    assert_eq!(found.len(), giac.len(), "{input}: {found:?}");
    for (f, g) in found.iter().zip(giac) {
        assert!(
            (f.0 - g.0).abs() < 1e-12 && (f.1 - g.1).abs() < 1e-12,
            "{input}: {found:?}"
        );
    }
}

/// `(n and method, giac's legend, giac's vertices without the repeated
/// `b`)`, p9.out:1-5.
type AreaRow = (&'static str, &'static str, &'static [(f64, f64)]);

const AREA_ROWS: [AreaRow; 5] = [
    (
        "2",
        "0.375",
        &[(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.5, 0.25), (1.0, 1.0)],
    ),
    (
        "5, Trapezoid",
        "0.34",
        &[
            (1.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.2, 0.04),
            (0.4, 0.16),
            (0.6, 0.36),
            (0.8, 0.64),
            (1.0, 1.0),
        ],
    ),
    (
        "5, MiddlePoint",
        "0.33",
        &[
            (1.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.01),
            (0.2, 0.01),
            (0.2, 0.09),
            (0.4, 0.09),
            (0.4, 0.25),
            (0.6, 0.25),
            (0.6, 0.49),
            (0.8, 0.49),
            (0.8, 0.81),
            (1.0, 0.81),
        ],
    ),
    (
        "4, LeftRectangle",
        "0.219",
        &[
            (1.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0),
            (0.25, 0.0),
            (0.25, 0.0625),
            (0.5, 0.0625),
            (0.5, 0.25),
            (0.75, 0.25),
            (0.75, 0.5625),
            (1.0, 0.5625),
        ],
    ),
    (
        "4, RightRectangle",
        "0.469",
        &[
            (1.0, 0.0),
            (0.0, 0.0),
            (0.0, 0.0625),
            (0.25, 0.0625),
            (0.25, 0.25),
            (0.5, 0.25),
            (0.5, 0.5625),
            (0.75, 0.5625),
            (0.75, 1.0),
            (1.0, 1.0),
        ],
    ),
];

/// giac's answers (crates/cas-core/proto/plot/p9.out:1-5): the
/// polygon `{b, a, …}` without giac's repeated `b`, filled, its legend
/// `%.3g` of the value; `f`'s curve as `nstep = 401` twice, 56 and
/// 4325377; the view's `gl_x` the range.
#[test]
fn area_shape() {
    let ctx = Context::new();
    let square = "Power[x, 2], Equation[x, Range[0, 1]]";
    for (rest, legend, vertices) in AREA_ROWS {
        let input = format!("PlotArea[{square}, {rest}]");
        let g = eval(&ctx, &input);
        let (attr, found_legend, found) = area_polygon(&g);
        assert_eq!(attr, 1_073_741_880, "{input}");
        assert_eq!(found_legend, legend, "{input}");
        same_vertices(&found, vertices, &input);
        let parts_of = graphic(&g).expect("a graphic");
        assert_eq!(parts_of.items.len(), 3, "{input}");
        let words: Vec<_> = parts_of.items[1..]
            .iter()
            .map(|c| c.args()[0].as_i64())
            .collect();
        assert_eq!(words, [Some(56), Some(4_325_377)], "{input}");
        let curve = runs(&g, 1);
        assert_eq!(curve, runs(&g, 2), "{input}");
        assert_eq!(curve.len(), 1, "{input}");
        assert_eq!(curve[0].len(), 402, "{input}");
        assert_eq!(parts_of.view[0], read("Equation[GlX, Range[0, 1]]"));
    }
}

/// `color =` and `legend =` on the polygon only (p9.out:11).
#[test]
fn area_options() {
    let ctx = Context::new();
    let square = "Power[x, 2], Equation[x, Range[0, 1]]";
    let g = eval(
        &ctx,
        &format!("PlotArea[{square}, 2, Equation[Color, Red]]"),
    );
    assert_eq!(area_polygon(&g).0, 1_073_741_825);
    let words: Vec<_> = graphic(&g).expect("a graphic").items[1..]
        .iter()
        .map(|c| c.args()[0].as_i64())
        .collect();
    assert_eq!(words, [Some(56), Some(4_325_377)]);
    let g = eval(
        &ctx,
        &format!("PlotArea[{square}, 2, Equation[Legend, \"A\"]]"),
    );
    assert_eq!(area_polygon(&g).1, "A");
}

/// Without `n` (proto/plot/p2.out:12): one polygon, `b`, `a` and the
/// 402 samples, its legend `%.3g` of `NIntegrate`.
#[test]
fn area_exact() {
    let ctx = Context::new();
    let input = "PlotArea[Power[x, 2], Equation[x, Range[0, 1]]]";
    let g = eval(&ctx, input);
    assert_eq!(graphic(&g).expect("a graphic").items.len(), 1);
    let (attr, legend, vertices) = area_polygon(&g);
    assert_eq!(attr, 1_073_741_880);
    assert_eq!(legend, "0.333");
    assert_eq!(vertices.len(), 404);
    same_vertices(
        &[vertices[0], vertices[1], vertices[2], vertices[403]],
        &[(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (1.0, 1.0)],
        input,
    );
}

#[test]
fn area_refusals() {
    let ctx = Context::new();
    let bad = "plot: invalid argument";
    let square = "Power[x, 2], Equation[x, Range[0, 1]]";
    let n = "n should be an integer from 1 to 10000";
    let sample = "a sample is not a finite real";
    refused(
        &ctx,
        "PlotArea[Power[x, 2], Equation[x, Range[1, 0]], 2]",
        "plot: empty range",
    );
    refused(&ctx, &format!("PlotArea[{square}, 0]"), n);
    refused(&ctx, &format!("PlotArea[{square}, 10001]"), n);
    refused(
        &ctx,
        &format!("PlotArea[{square}, Times[5, Power[2, -1]]]"),
        n,
    );
    refused(&ctx, &format!("PlotArea[{square}, Trapezoid]"), n);
    refused(
        &ctx,
        &format!("PlotArea[{square}, 4, Simpson]"),
        "the method should be",
    );
    refused(&ctx, &format!("PlotArea[{square}, 4, Trapezoid, 3]"), bad);
    refused(
        &ctx,
        &format!("PlotArea[{square}, 4, Equation[XStep, 1]]"),
        bad,
    );
    refused(
        &ctx,
        "PlotArea[List[x, Power[x, 2]], Equation[x, Range[0, 1]], 2]",
        bad,
    );
    refused(&ctx, "PlotArea[Power[x, 2], x, 0, 1]", bad);
    refused(&ctx, "PlotArea[Power[x, 2]]", bad);
    refused(
        &ctx,
        "PlotArea[Sqrt[x], Equation[x, Range[-1, 1]], 2]",
        sample,
    );
    refused(&ctx, "PlotArea[Sqrt[x], Equation[x, Range[-1, 1]]]", sample);
    // The curve's samples miss 0; the trapezoid's middle is on the pole.
    refused(
        &ctx,
        "PlotArea[Power[x, -1], Equation[x, Range[-1, 1]], 2]",
        sample,
    );
}

#[test]
fn area_interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    for input in [
        "PlotArea[x, Equation[x, Range[0, 1]], 2]",
        "PlotArea[x, Equation[x, Range[0, 1]]]",
    ] {
        let e = read(input);
        assert_eq!(ctx.eval(&e), Err(EvalError::Interrupted), "{input}");
    }
    interrupt.reset();
    let g = eval(&ctx, "PlotArea[x, Equation[x, Range[0, 1]], 2]");
    assert!(graphic(&g).is_some());
}

/// C0118: a `plotarea` nested 30 deep is refused at once at each level,
/// under 2 s; at depth 1 the plot answers.
#[test]
fn area_nesting() {
    let mut text = String::from("x");
    for _ in 0..30 {
        text = format!("PlotArea[{text}, Equation[x, Range[0, 1]], 2]");
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
    let elapsed = start.elapsed();
    assert_eq!(found.unwrap().head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
    let g = eval(&ctx, "PlotArea[x, Equation[x, Range[0, 1]], 2]");
    assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
}

// Contour and density plots (CAS-725, CAS-DOC-63 §3).

/// The legend of each item and whether its runs or cells are empty.
fn contour_items(g: &Expr) -> Vec<(Symbol, i64, String, usize)> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items
        .iter()
        .map(|i| {
            let head = i.head().and_then(Expr::as_symbol).expect("a head");
            let args = i.args();
            let attr = args[0].as_i64().expect("an attribute");
            let legend = args[1].as_str().expect("a legend").to_owned();
            let count = if head == Symbol::GRAPHIC_CURVE {
                args[2].args().len()
            } else {
                assert!(args[2].args().is_empty() && args[4].args().is_empty());
                args[3].args().len()
            };
            (head, attr, legend, count)
        })
        .collect()
}

/// `x^2 + y^2` on `[-1, 1]^2` at steps 0.5 (4 x 4 cells). Level `1/2`: a
/// curve then its cells (56, legend `1/2`), its points on a lattice line
/// and within a cell's diagonal of the circle. Default levels `0 .. 10`:
/// only 0, 1 and 2 reach the window (0 at the origin and 2 at the corners,
/// undecided cells without segments), in order; `color = red` gives 1.
#[test]
fn contour_shape() {
    let ctx = Context::new();
    let window = "List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], \
                  Equation[XStep, Power[2, -1]], Equation[YStep, Power[2, -1]]";
    let f = "Plus[Power[x, 2], Power[y, 2]]";
    let g = eval(
        &ctx,
        &format!("PlotContour[{f}, {window}, List[Power[2, -1]]]"),
    );
    let items = contour_items(&g);
    assert_eq!(items.len(), 2, "{items:?}");
    assert_eq!(
        (items[0].0, items[0].1, items[0].2.as_str()),
        (Symbol::GRAPHIC_CURVE, 56, "1/2")
    );
    assert_eq!(
        (items[1].0, items[1].1, items[1].2.as_str()),
        (Symbol::GRAPHIC_CELLS, 56, "1/2")
    );
    let lattice = [-1.0, -0.5, 0.0, 0.5, 1.0];
    let points: Vec<(f64, f64)> = runs(&g, 0).into_iter().flatten().collect();
    assert!(points.len() >= 8, "{points:?}");
    for &(x, y) in &points {
        assert!(lattice.contains(&x) || lattice.contains(&y), "{x} {y}");
        assert!(
            (x.hypot(y) - 0.5_f64.sqrt()).abs() < 0.5 * 2.0_f64.sqrt(),
            "{x} {y}"
        );
    }
    let parts = graphic(&g).unwrap();
    assert_eq!(parts.view.len(), 2);
    assert_eq!(parts.view[0].args()[1], read("Range[-1, 1]"));
    let g = eval(&ctx, &format!("PlotContour[{f}, {window}]"));
    let items = contour_items(&g);
    let legends: Vec<&str> = items.iter().map(|i| i.2.as_str()).collect();
    assert_eq!(legends, ["0", "0", "1", "1", "2", "2"]);
    let drawn: Vec<&str> = items
        .iter()
        .filter(|i| i.0 == Symbol::GRAPHIC_CURVE && i.3 > 0)
        .map(|i| i.2.as_str())
        .collect();
    assert_eq!(drawn, ["1"]);
    let g = eval(
        &ctx,
        &format!("PlotContour[{f}, {window}, List[1], Equation[Color, Red]]"),
    );
    assert_eq!(
        kinds(&g),
        [(Symbol::GRAPHIC_CURVE, 1), (Symbol::GRAPHIC_CELLS, 1)]
    );
}

/// One quadtree for every level, one budget: `f = 0` at levels `0, 0`
/// gives each level the cells `implicit_budget` gives one curve (27307,
/// 5461 wide and 21846 narrow), where two curves of `plotimplicit` spend the
/// budget one after the other.
#[test]
fn contour_budget() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotContour[0, x, y, List[0, 0], Equation[XStep, Times[10, Power[512, -1]]], \
         Equation[YStep, Times[10, Power[128, -1]]]]",
    );
    let parts = graphic(&g).unwrap();
    assert_eq!(parts.items.len(), 4);
    for k in [1, 3] {
        assert!(runs(&g, k - 1).is_empty());
        let cells = rects(&parts.items[k].args()[3]);
        assert_eq!(cells.len(), 27307);
        let wide = cells
            .iter()
            .filter(|c| close(c[1] - c[0], 10.0 / 128.0))
            .count();
        assert_eq!(wide, 5461);
    }
}

#[test]
fn contour_refusals() {
    let ctx = Context::new();
    let bad = "plot: invalid argument";
    refused(&ctx, "PlotContour[List[x, y]]", bad);
    refused(&ctx, "PlotContour[x, x, y, 3]", bad);
    refused(&ctx, "PlotContour[x, x, y, List[1], List[2]]", bad);
    refused(&ctx, "PlotContour[x, x]", bad);
    refused(&ctx, "PlotContour[x, List[1]]", bad);
    refused(
        &ctx,
        "PlotContour[x, Equation[x, Range[1, 1]], y]",
        "plot: empty range",
    );
    refused(
        &ctx,
        "PlotContour[x, x, y, List[]]",
        "the level list is empty",
    );
    for level in ["I", "y", "List[1]", "Infinity"] {
        refused(
            &ctx,
            &format!("PlotContour[x, x, y, List[1, {level}]]"),
            "a level should be a real number",
        );
    }
    let many: Vec<String> = (0..101).map(|k| k.to_string()).collect();
    refused(
        &ctx,
        &format!("PlotContour[x, x, y, List[{}]]", many.join(", ")),
        "too many levels (at most 100)",
    );
    refused(
        &ctx,
        "PlotContour[x, x, y, Equation[XStep, 0]]",
        "xstep should be a nonzero real",
    );
}

/// `x + y` on `[0, 1]^2` at steps 0.5: 4 cells in row-major order, centre
/// values 0.5, 1, 1, 1.5 on `0.5 .. 1.5`: bands `floor((v - 0.5) * 105)`
/// clamped to 104: 0, 52, 52, 104, words `FILL | (257 + k)`; with `z = 0
/// .. 4`, `floor(v/4 * 105)`: 13, 26, 26, 39; one value: band 0. The item
/// `GraphicCells[FILL | 256, "", cells, {}, words]`, the view the window.
#[test]
fn density_shape() {
    let ctx = Context::new();
    let window = "List[Equation[x, Range[0, 1]], Equation[y, Range[0, 1]]], \
                  Equation[XStep, Power[2, -1]], Equation[YStep, Power[2, -1]]";
    let words = |g: &Expr| -> Vec<i64> {
        let parts = graphic(g).unwrap();
        parts.items[0].args()[4]
            .args()
            .iter()
            .map(|w| w.as_i64().unwrap() - (1 << 30) - 257)
            .collect()
    };
    let g = eval(&ctx, &format!("PlotDensity[Plus[x, y], {window}]"));
    assert_eq!(kinds(&g), [(Symbol::GRAPHIC_CELLS, (1 << 30) + 256)]);
    let parts = graphic(&g).unwrap();
    let cells = &parts.items[0];
    assert_eq!(cells.args()[1].as_str(), Some(""));
    assert_eq!(
        rects(&cells.args()[2]),
        [
            [0.0, 0.5, 0.0, 0.5],
            [0.5, 1.0, 0.0, 0.5],
            [0.0, 0.5, 0.5, 1.0],
            [0.5, 1.0, 0.5, 1.0]
        ]
    );
    assert!(cells.args()[3].args().is_empty());
    assert_eq!(words(&g), [0, 52, 52, 104]);
    assert_eq!(parts.view.len(), 2);
    assert_eq!(parts.view[0].args()[1], read("Range[0, 1]"));
    let g = eval(
        &ctx,
        &format!("PlotDensity[Plus[x, y], {window}, Equation[z, Range[0, 4]]]"),
    );
    assert_eq!(words(&g), [13, 26, 26, 39]);
    let g = eval(&ctx, &format!("PlotDensity[3, {window}]"));
    assert_eq!(words(&g), [0, 0, 0, 0]);
    // 64 x 64 by default; `x` from band 0 to 104; `Sqrt[x]` not real left of
    // 0 (32 columns omitted).
    let g = eval(&ctx, "PlotDensity[x]");
    let found = words(&g);
    assert_eq!(found.len(), 4096);
    assert_eq!((found[0], found[63]), (0, 104));
    let g = eval(&ctx, "PlotDensity[Sqrt[x], x, y]");
    assert_eq!(words(&g).len(), 2048);
}

#[test]
fn density_refusals() {
    let ctx = Context::new();
    let bad = "plot: invalid argument";
    refused(&ctx, "PlotDensity[List[x, y]]", bad);
    refused(&ctx, "PlotDensity[x, x]", bad);
    refused(&ctx, "PlotDensity[x, x, y, 3]", bad);
    refused(&ctx, "PlotDensity[x, x, y, Equation[z, 3]]", bad);
    refused(
        &ctx,
        "PlotDensity[x, x, y, Equation[z, Range[0, 4]], Equation[w, Range[0, 4]]]",
        bad,
    );
    refused(
        &ctx,
        "PlotDensity[x, Equation[x, Range[1, 1]], y]",
        "plot: empty range",
    );
    for z in ["Range[1, 0]", "Range[0, I]"] {
        refused(
            &ctx,
            &format!("PlotDensity[x, x, y, Equation[z, {z}]]"),
            "z should be an increasing range of reals",
        );
    }
    refused(
        &ctx,
        "PlotDensity[x, x, y, Equation[XStep, -1]]",
        "xstep should be a positive real",
    );
    refused(
        &ctx,
        "PlotDensity[x, x, y, Equation[YStep, 0]]",
        "ystep should be a positive real",
    );
    refused(
        &ctx,
        "PlotDensity[x, x, y, Equation[XStep, Power[10, -3]]]",
        "too many cells (at most 16384)",
    );
    refused(
        &ctx,
        "PlotDensity[x, x, y, Equation[XStep, Power[10, -9]]]",
        "too many cells (at most 16384)",
    );
    // 128 x 128 is the most.
    let g = eval(
        &ctx,
        "PlotDensity[x, x, y, Equation[XStep, Times[10, Power[128, -1]]], \
         Equation[YStep, Times[10, Power[128, -1]]]]",
    );
    assert!(graphic(&g).is_some());
}

#[test]
fn contour_density_interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    for input in ["PlotContour[Plus[x, y]]", "PlotDensity[Plus[x, y]]"] {
        let e = read(input);
        assert_eq!(ctx.eval(&e), Err(EvalError::Interrupted), "{input}");
    }
    interrupt.reset();
    let g = eval(
        &ctx,
        "PlotContour[Plus[x, y], Equation[XStep, 5], Equation[YStep, 5]]",
    );
    assert!(graphic(&g).is_some());
}

/// C0118: each nested 30 deep is refused at once at each level, under 2 s;
/// at depth 1 a held head in `f` still answers.
#[test]
fn contour_density_nesting() {
    let ctx = Context::new();
    for head in ["PlotContour", "PlotDensity"] {
        let mut text = String::from("x");
        for _ in 0..30 {
            text = format!("{head}[{text}]");
        }
        let e = read(&text);
        let start = std::time::Instant::now();
        let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
        let elapsed = start.elapsed();
        assert_eq!(found.unwrap().head(), e.head());
        assert!(elapsed.as_secs_f64() < 2.0, "{head}: {elapsed:?}");
        let g = eval(
            &ctx,
            &format!("{head}[{head}[], x, y, Equation[XStep, 5], Equation[YStep, 5]]"),
        );
        assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
    }
}

// Slope fields and ODE curves (CAS-726, CAS-DOC-63 §1, §5).

/// A vector item: attribute, `z1`, `z2` as `(re, im)`.
type Vector = (i64, (f64, f64), (f64, f64));

/// The vectors of a `PlotField` graphic.
fn field_vectors(g: &Expr) -> Vec<Vector> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items
        .iter()
        .filter(|v| v.head().and_then(Expr::as_symbol) == Some(Symbol::GRAPHIC_VECTOR))
        .map(|v| {
            let a = v.args();
            assert_eq!(a.len(), 4, "{v:?}");
            (a[0].as_i64().expect("a word"), parts(&a[2]), parts(&a[3]))
        })
        .collect()
}

/// giac's grids (crates/cas-core/proto/plot/p2.out:5-6,
/// p10.out:8-18): `xstep`, `ystep` and `nstep` counts, `x*y`'s first
/// vectors, the default 15 x 15, `1/x` skipping `x = 0`, `normalize`.
#[test]
fn field_shape() {
    let ctx = Context::new();
    let square = "List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]]";
    let one = "Equation[XStep, 1], Equation[YStep, 1]";
    let g = eval(&ctx, &format!("PlotField[Times[x, y], {square}, {one}]"));
    let v = field_vectors(&g);
    assert_eq!(v.len(), 9);
    assert_eq!(v[0], (56, (-1.0, -1.0), (-0.5, -0.5)));
    assert_eq!(v[8], (56, (1.0, 1.0), (1.5, 1.5)));
    let view = &graphic(&g).expect("a graphic").view;
    assert_eq!(view[0], read("Equation[GlX, Range[-1, 1]]"));
    assert_eq!(view[1], read("Equation[GlY, Range[-1, 1]]"));
    let g = eval(&ctx, &format!("PlotField[List[1, x], {square}, {one}]"));
    assert_eq!(field_vectors(&g)[1], (56, (-1.0, 0.0), (-0.5, -0.5)));
    let g = eval(
        &ctx,
        &format!(
            "PlotField[Times[x, y], {square}, Equation[XStep, 1], Equation[YStep, Power[2, -1]]]"
        ),
    );
    let v = field_vectors(&g);
    assert_eq!(v.len(), 15);
    assert_eq!(v[0], (56, (-1.0, -1.0), (-0.75, -0.75)));
    let g = eval(&ctx, &format!("PlotField[Times[x, y], {square}]"));
    assert_eq!(field_vectors(&g).len(), 225);
    let g = eval(
        &ctx,
        "PlotField[Times[x, y], List[Equation[x, Range[0, 1]], Equation[y, Range[0, 1]]], Equation[NStep, 3]]",
    );
    assert_eq!(field_vectors(&g).len(), 16);
    let g = eval(&ctx, &format!("PlotField[Power[x, -1], {square}, {one}]"));
    assert_eq!(field_vectors(&g).len(), 6);
    let g = eval(
        &ctx,
        &format!("PlotField[Times[x, y], {square}, {one}, Normalize]"),
    );
    let v = field_vectors(&g);
    assert_eq!(v.len(), 9);
    assert!(near(v[0].1, (-1.176_776_695_3, -1.176_776_695_3)), "{v:?}");
    assert!(
        near(v[0].2, (-0.823_223_304_703, -0.823_223_304_703)),
        "{v:?}"
    );
    assert_eq!(v[1], (56, (-1.25, 0.0), (-0.75, 0.0)));
}

/// The forms: `x = a .. b, y = c .. d` apart, `[x, y]` with trailing
/// ranges (giac ignores them), an equation `y′ = g` as `g`, `color =`.
#[test]
fn field_forms() {
    let ctx = Context::new();
    let one = "Equation[XStep, 1], Equation[YStep, 1]";
    let ranges = "Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]";
    let want = eval(
        &ctx,
        &format!("PlotField[Times[x, y], List[{ranges}], {one}]"),
    );
    let want = field_vectors(&want);
    for input in [
        format!("PlotField[Times[x, y], {ranges}, {one}]"),
        format!("PlotField[Times[x, y], List[x, y], {one}, {ranges}]"),
        format!("PlotField[Equation[z, Times[x, y]], List[{ranges}], {one}]"),
    ] {
        assert_eq!(field_vectors(&eval(&ctx, &input)), want, "{input}");
    }
    let g = eval(
        &ctx,
        &format!("PlotField[List[Times[-1, y], x], List[{ranges}], {one}, Equation[Color, Red]]"),
    );
    let v = field_vectors(&g);
    assert_eq!(v[0], (1, (-1.0, -1.0), (-0.5, -1.5)));
    assert_eq!(v[4], (1, (0.0, 0.0), (0.0, 0.0)));
}

/// `plotode = [0, 1]` over the field: `y′ = x y`, `e^(x²/2)` on `-1 .. 1`.
#[test]
fn field_with_curves() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotField[Times[x, y], List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], Equation[XStep, 1], Equation[YStep, 1], Equation[PlotOde, List[0, 1]]]",
    );
    assert_eq!(field_vectors(&g).len(), 9);
    assert_eq!(graphic(&g).expect("a graphic").items.len(), 10);
    let curve = runs(&g, 9);
    assert_eq!(curve.len(), 1);
    assert_eq!(curve[0].len(), 101);
    for &(x, y) in &curve[0] {
        assert!((y - (x * x / 2.0).exp()).abs() < 1e-9, "{x} {y}");
    }
    assert_eq!(curve[0][0].0, -1.0);
    assert_eq!(curve[0][100].0, 1.0);
}

#[test]
fn field_refusals() {
    let ctx = Context::new();
    let bad = "plot: invalid argument";
    let square = "List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]]";
    refused(
        &ctx,
        "PlotField[Times[x, y], List[x, y], Equation[NStep, 100]]",
        "plotfield: too many vectors (at most 4096)",
    );
    refused(&ctx, "PlotField[Times[x, y]]", bad);
    refused(
        &ctx,
        "PlotField[Times[x, y], Equation[x, Range[1, -1]], Equation[y, Range[-1, 1]]]",
        "plot: empty range",
    );
    refused(&ctx, &format!("PlotField[Times[-1, y], x, {square}]"), bad);
    refused(
        &ctx,
        &format!("PlotField[Times[x, y], {square}, Equation[TStep, 1]]"),
        bad,
    );
    refused(
        &ctx,
        &format!("PlotField[Times[x, y], {square}, Equation[XStep, 0]]"),
        "nonzero",
    );
    refused(&ctx, &format!("PlotField[Times[x, y], {square}, 3]"), bad);
    refused(
        &ctx,
        &format!("PlotField[Times[x, y], {square}, Equation[PlotOde, 1]]"),
        bad,
    );
}

/// An ODE curve's samples as `(re, im)`, its only run.
fn ode_run(ctx: &Context, input: &str) -> Vec<(f64, f64)> {
    let g = eval(ctx, input);
    let r = runs(&g, 0);
    assert_eq!(r.len(), 1, "{input}");
    r.into_iter().next().unwrap_or_default()
}

/// `y′ = y` from `y(0) = 1` (`e^x`), forward, both ways and from outside
/// the range; `y′ = -y`; the system `[-y, x]` (`cos t + i sin t`); the
/// default `-5 .. 5` by 100 steps; `color =`, `odeplot`'s attribute 56.
#[test]
fn ode_shape() {
    let ctx = Context::new();
    let close = |found: &[(f64, f64)], want: &[(f64, f64)], input: &str| {
        assert_eq!(found.len(), want.len(), "{input}: {found:?}");
        for (f, w) in found.iter().zip(want) {
            let tol = 1e-9 * w.1.abs().max(1.0);
            assert!(
                (f.0 - w.0).abs() < tol && (f.1 - w.1).abs() < tol,
                "{input}: {f:?} {w:?}"
            );
        }
    };
    let exp = |xs: &[f64]| xs.iter().map(|&x| (x, x.exp())).collect::<Vec<_>>();
    let input = "PlotOde[y, List[x, y], List[0, 1], Equation[x, Range[0, 1]], Equation[TStep, Power[2, -1]]]";
    close(&ode_run(&ctx, input), &exp(&[0.0, 0.5, 1.0]), input);
    let input = "PlotOde[y, List[x, y], List[0, 1], Equation[x, Range[-1, 1]], Equation[TStep, Power[4, -1]]]";
    let xs: Vec<f64> = (0..9).map(|k| -1.0 + f64::from(k) * 0.25).collect();
    close(&ode_run(&ctx, input), &exp(&xs), input);
    let input = "PlotOde[y, List[x, y], List[2, 1], Equation[x, Range[0, 1]], Equation[NStep, 2]]";
    let want: Vec<(f64, f64)> = [0.0, 0.5, 1.0, 1.5, 2.0]
        .iter()
        .map(|&x: &f64| (x, (x - 2.0).exp()))
        .collect();
    close(&ode_run(&ctx, input), &want, input);
    let input = "PlotOde[Times[-1, y], List[x, y], List[0, 1], Equation[x, Range[0, 2]], Equation[TStep, Power[2, -1]]]";
    let want: Vec<(f64, f64)> = (0..5)
        .map(|k| f64::from(k) * 0.5)
        .map(|x| (x, (-x).exp()))
        .collect();
    close(&ode_run(&ctx, input), &want, input);
    let input = "PlotOde[List[Times[-1, y], x], List[t, x, y], List[0, 1, 0], Equation[t, Range[0, 1]], Equation[TStep, Power[2, -1]]]";
    let want: Vec<(f64, f64)> = [0.0, 0.5, 1.0_f64]
        .iter()
        .map(|t| (t.cos(), t.sin()))
        .collect();
    close(&ode_run(&ctx, input), &want, input);
    let found = ode_run(&ctx, "PlotOde[y, List[x, y], List[0, 1]]");
    assert_eq!(found.len(), 101);
    assert_eq!((found[0].0, found[100].0), (-5.0, 5.0));
    let words = |input: &str| {
        let g = eval(&ctx, input);
        graphic(&g).expect("a graphic").items[0].args()[0].as_i64()
    };
    assert_eq!(
        words("PlotOde[y, List[x, y], List[0, 1], Equation[x, Range[0, 1]], Equation[Color, Red]]"),
        Some(1)
    );
    assert_eq!(
        words("PlotOde[y, List[x, y], List[0, 1], Equation[x, Range[0, 1]]]"),
        Some(56)
    );
}

#[test]
fn ode_refusals() {
    let ctx = Context::new();
    let bad = "plot: invalid argument";
    let range = "Equation[x, Range[0, 1]]";
    refused(
        &ctx,
        &format!("PlotOde[y, List[x, y], List[0, a], {range}]"),
        "initial condition",
    );
    refused(
        &ctx,
        &format!("PlotOde[f[x, y], List[x, y], List[0, 1], {range}]"),
        "right side",
    );
    refused(
        &ctx,
        &format!("PlotOde[y, List[x, y], List[0, 1], {range}, Equation[TStep, 0]]"),
        "nonzero",
    );
    refused(
        &ctx,
        &format!("PlotOde[y, List[x, y], List[0, 1], {range}, Equation[NStep, 20000]]"),
        "too many samples",
    );
    refused(
        &ctx,
        &format!("PlotOde[y, List[x, y], List[0, 1], {range}, Equation[XStep, 1]]"),
        bad,
    );
    refused(&ctx, "PlotOde[y, List[x, y]]", bad);
    refused(&ctx, "PlotOde[y, List[x, y], List[0, 1, 2]]", bad);
    refused(&ctx, "PlotOde[List[y, x], List[x, y], List[0, 1]]", bad);
    refused(&ctx, "PlotOde[y, List[x, x], List[0, 1]]", bad);
    refused(
        &ctx,
        "PlotOde[y, List[x, y], List[0, 1], Equation[x, Range[1, 0]]]",
        "plot: empty range",
    );
}

/// `y′ = y²` from `y(0) = 1` blows up at 1, inside the second segment: the
/// run ends at 0.8, warned.
#[test]
fn ode_blow_up() {
    let ctx = Context::new();
    let input = "PlotOde[Power[y, 2], List[x, y], List[0, 1], Equation[x, Range[0, Times[8, Power[5, -1]]]], Equation[NStep, 2]]";
    let (found, report) = ctx.eval_with(&read(input), &EvalOptions::default());
    let g = found.unwrap();
    let r = runs(&g, 0);
    assert_eq!(r[0].len(), 2, "{r:?}");
    assert!(format!("{:?}", report.warnings).contains("integration failed"));
}

/// CAS-726, fuzz 46867839286 (`foqBcQJ+2Nc=`): `x′ = y + sin(cos(x))`,
/// `y′ = x + y` from `(-2, -2)` grows like `e^(1.6 t)`, so `sin(cos(x))`
/// oscillates ever faster and each segment took more Taylor steps (about
/// 32000 in all, 87 s in the fuzz build). The call's `STEP_BUDGET` ends the
/// curve, warned, the backward run kept. The bound guards the 87 s case:
/// CI's test job took 3.6 s at 512 steps (run 46878084775), 0.76 s locally.
#[test]
fn field_ode_step_budget() {
    let ctx = Context::new();
    let input = "PlotField[List[Plus[y, Sin[Cos[x]]], Plus[x, y]], List[x, y], Equation[NStep, 1], Normalize, Equation[PlotOde, List[-2, -2]]]";
    let start = std::time::Instant::now();
    let (found, report) = ctx.eval_with(&read(input), &EvalOptions::default());
    let elapsed = start.elapsed();
    assert!(elapsed.as_secs_f64() < 10.0, "{elapsed:?}"); // was 2.0
    let g = found.unwrap();
    let last = graphic(&g).expect("a graphic").items.len() - 1;
    let r = runs(&g, last);
    assert!((32..101).contains(&r[0].len()), "{}", r[0].len());
    assert!(format!("{:?}", report.warnings).contains("integration failed"));
}

#[test]
fn field_ode_interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    for input in [
        "PlotField[Times[x, y], List[x, y], Equation[NStep, 2]]",
        "PlotOde[y, List[x, y], List[0, 1]]",
    ] {
        let e = read(input);
        assert_eq!(ctx.eval(&e), Err(EvalError::Interrupted), "{input}");
    }
    interrupt.reset();
    let g = eval(&ctx, "PlotOde[y, List[x, y], List[0, 1]]");
    assert!(graphic(&g).is_some());
}

/// C0118: each nested 30 deep is refused at once at each level, under 2 s;
/// at depth 1 the plot answers.
#[test]
fn field_ode_nesting() {
    let ctx = Context::new();
    for (head, rest) in [
        ("PlotField", "List[x, y], Equation[NStep, 2]"),
        (
            "PlotOde",
            "List[x, y], List[0, 1], Equation[x, Range[0, 1]], Equation[NStep, 2]",
        ),
    ] {
        let mut text = String::from("x");
        for _ in 0..30 {
            text = format!("{head}[{text}, {rest}]");
        }
        let e = read(&text);
        let start = std::time::Instant::now();
        let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
        let elapsed = start.elapsed();
        assert_eq!(found.unwrap().head(), e.head());
        assert!(elapsed.as_secs_f64() < 2.0, "{head}: {elapsed:?}");
        let g = eval(&ctx, &format!("{head}[x, {rest}]"));
        assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
    }
}

// Markov graphs (CAS-726, CAS-DOC-63 §1, §5).

/// A `PlotProba` item: kind (`point` or `vector`), attribute, legend, its
/// points as `(re, im)`.
type ProbaItem = (&'static str, i64, String, Vec<(f64, f64)>);

fn proba_items(g: &Expr) -> Vec<ProbaItem> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items
        .iter()
        .map(|v| {
            let kind = match v.head().and_then(Expr::as_symbol) {
                Some(Symbol::GRAPHIC_POINT) => "point",
                Some(Symbol::GRAPHIC_VECTOR) => "vector",
                _ => panic!("not a proba item: {v:?}"),
            };
            let a = v.args();
            let word = a[0].as_i64().expect("a word");
            let legend = a[1].as_str().expect("a legend").to_owned();
            (kind, word, legend, a[2..].iter().map(parts).collect())
        })
        .collect()
}

/// The ends of the view's `k`-th range.
fn proba_view(g: &Expr, k: usize) -> (f64, f64) {
    let view = &graphic(g).expect("a graphic").view;
    let range = &view[k].args()[1];
    (parts(&range.args()[0]).0, parts(&range.args()[1]).0)
}

/// `(attr, legend)` of each item.
fn proba_words(g: &Expr) -> Vec<(i64, String)> {
    proba_items(g).into_iter().map(|i| (i.1, i.2)).collect()
}

fn proba_want(rows: &[(i64, &str)]) -> Vec<(i64, String)> {
    rows.iter().map(|(w, s)| (*w, (*s).to_owned())).collect()
}

/// giac's answers (crates/cas-core/proto/plot/p4.out:13,
/// p10.out:19-24): the view, the states' words, labels and points, the
/// transitions in giac's order after its transpose (column sums first).
#[test]
fn proba_shape() {
    let ctx = Context::new();
    let half = "Power[2, -1]";
    let g = eval(
        &ctx,
        &format!("PlotProba[List[List[{half}, {half}], List[1, 0]]]"),
    );
    assert_eq!(proba_view(&g, 0), (-0.5, 1.5));
    assert_eq!(proba_view(&g, 1), (-0.5, 0.5));
    let view = &graphic(&g).expect("a graphic").view;
    assert_eq!(view[2], read("Equation[Axes, 0]"));
    let items = proba_items(&g);
    assert_eq!(items.len(), 4);
    assert_eq!(
        items[0],
        ("point", 536_870_912, "A:1/2".to_owned(), vec![(0.0, 0.0)])
    );
    assert_eq!(
        items[1],
        ("point", 805_306_403, "B".to_owned(), vec![(1.0, 0.0)])
    );
    assert_eq!(
        items[2],
        ("vector", 35, "1".to_owned(), vec![(0.0, 0.0), (1.0, 0.0)])
    );
    assert_eq!(
        items[3],
        ("vector", 0, "1/2".to_owned(), vec![(1.0, 0.0), (0.0, 0.0)])
    );
    let g = eval(&ctx, "PlotProba[List[List[0, 1], List[1, 0]]]");
    assert_eq!(
        proba_words(&g),
        proba_want(&[(536_870_912, "A"), (805_306_403, "B"), (35, "1"), (0, "1")])
    );
    let g = eval(
        &ctx,
        "PlotProba[List[List[Power[3, -1], Times[2, Power[3, -1]], 0], List[0, Power[2, -1], Power[2, -1]], List[1, 0, 0]]]",
    );
    assert_eq!(
        proba_words(&g),
        proba_want(&[
            (536_870_912, "A:1/3"),
            (805_306_403, "B:1/2"),
            (11, "C"),
            (11, "1"),
            (0, "2/3"),
            (35, "1/2"),
        ])
    );
    let items = proba_items(&g);
    assert!(near(items[2].3[0], (0.5, 0.866_025_403_784)), "{items:?}");
    assert_eq!(proba_view(&g, 1), (-0.5, 1.0));
    let g = eval(
        &ctx,
        "PlotProba[List[List[N[Power[2, -1]], N[Power[2, -1]]], List[N[Power[4, -1]], N[Times[3, Power[4, -1]]]]]]",
    );
    assert_eq!(
        proba_words(&g),
        proba_want(&[
            (536_870_912, "A:0.5"),
            (805_306_403, "B:0.75"),
            (35, "0.25"),
            (0, "0.5")
        ])
    );
    let q = "Power[4, -1]";
    let g = eval(
        &ctx,
        &format!(
            "PlotProba[List[List[{q}, {q}, {q}, {q}], List[1, 0, 0, 0], List[0, 1, 0, 0], List[0, 0, 1, 0]]]"
        ),
    );
    assert_eq!(
        proba_words(&g),
        proba_want(&[
            (536_870_912, "A:1/4"),
            (805_306_403, "B"),
            (11, "C"),
            (58, "D"),
            (35, "1"),
            (0, "1/4"),
            (11, "1"),
            (0, "1/4"),
            (58, "1"),
            (0, "1/4"),
        ])
    );
    assert!(near(proba_items(&g)[3].3[0], (0.5, 0.288_675_134_595)));
}

/// Names and positions, the legend row (last, first, the `r x (r + 1)`
/// form, a string list), colour lists, more states with positions, a
/// double printed as giac's `1.0`, the matrix warning.
#[test]
fn proba_forms() {
    let ctx = Context::new();
    let half = "Power[2, -1]";
    let m = format!("List[List[{half}, {half}], List[1, 0]]");
    let labels = |input: &str| -> Vec<String> {
        let g = eval(&ctx, input);
        proba_items(&g).into_iter().take(2).map(|i| i.2).collect()
    };
    assert_eq!(
        labels(&format!("PlotProba[{m}, List[a, b]]")),
        ["a:1/2", "b"]
    );
    assert_eq!(
        labels(&format!(
            "PlotProba[List[List[{half}, {half}], List[1, 0], List[\"x\", \"y\"]]]"
        )),
        ["x:1/2", "y"]
    );
    assert_eq!(
        labels(&format!(
            "PlotProba[List[List[\"x\", \"y\"], List[{half}, {half}], List[1, 0]]]"
        )),
        ["x:1/2", "y"]
    );
    assert_eq!(
        labels(&format!(
            "PlotProba[List[List[{half}, {half}, \"x\"], List[1, 0, \"y\"]]]"
        )),
        ["x:1/2", "y"]
    );
    assert_eq!(
        labels(&format!("PlotProba[{m}, List[\"x\", \"y\"]]")),
        ["x:1/2", "y"]
    );
    let g = eval(&ctx, &format!("PlotProba[{m}, List[2, Complex[1, 1]]]"));
    let items = proba_items(&g);
    assert_eq!(items[0].3, vec![(2.0, 0.0)]);
    assert_eq!(items[1].3, vec![(1.0, 1.0)]);
    assert_eq!(items[2].3, vec![(2.0, 0.0), (1.0, 1.0)]);
    let g = eval(
        &ctx,
        &format!("PlotProba[{m}, Equation[Color, List[Red, Blue]]]"),
    );
    let w: Vec<i64> = proba_items(&g).iter().map(|i| i.1).collect();
    assert_eq!(w, [536_870_913, 805_306_372, 4, 1]);
    let g = eval(&ctx, &format!("PlotProba[{m}, Equation[Color, Red]]"));
    let w: Vec<i64> = proba_items(&g).iter().map(|i| i.1).collect();
    assert_eq!(w, [536_870_912, 805_306_403, 35, 0]);
    let g = eval(&ctx, "PlotProba[List[List[0, N[1]], List[N[1], 0]]]");
    assert_eq!(proba_items(&g)[2].2, "1.0");
    let eight: Vec<String> = (0..8)
        .map(|i| {
            let row: Vec<&str> = (0..8)
                .map(|j| if j == (i + 1) % 8 { "1" } else { "0" })
                .collect();
            format!("List[{}]", row.join(", "))
        })
        .collect();
    let places: Vec<String> = (0..8).map(|i| i.to_string()).collect();
    let g = eval(
        &ctx,
        &format!(
            "PlotProba[List[{}], List[{}]]",
            eight.join(", "),
            places.join(", ")
        ),
    );
    let items = proba_items(&g);
    assert_eq!(items.len(), 16);
    assert_eq!(items[7].2, "H");
    assert_eq!(items[7].1, 0);
    let input = "PlotProba[List[List[1, 1], List[1, 1]]]";
    let (found, report) = ctx.eval_with(&read(input), &EvalOptions::default());
    assert!(graphic(&found.unwrap()).is_some());
    assert!(format!("{:?}", report.warnings).contains("not a graph matrix"));
}

#[test]
fn proba_refusals() {
    let ctx = Context::new();
    let m = "List[List[0, 1], List[1, 0]]";
    let bad = "plotproba: a square matrix";
    refused(&ctx, "PlotProba[List[List[1]]]", "at least 2 states");
    refused(&ctx, "PlotProba[List[1, 2]]", bad);
    // CAS-742: one empty row passed `rows.len() == c0 + 1` and indexed `rows[0][0]`.
    refused(&ctx, "PlotProba[List[List[]]]", bad);
    refused(&ctx, "PlotProba[List[List[], List[]]]", bad);
    refused(&ctx, "PlotProba[List[List[0, 1], List[1]]]", bad);
    refused(
        &ctx,
        "PlotProba[List[List[0, 1, 0, 0], List[1, 0, 0, 0]]]",
        bad,
    );
    refused(
        &ctx,
        "PlotProba[List[List[0, a], List[1, 0]]]",
        "real numbers",
    );
    refused(
        &ctx,
        "PlotProba[List[List[0, Complex[0, 1]], List[1, 0]]]",
        "real numbers",
    );
    refused(
        &ctx,
        &format!("PlotProba[{m}, List[a]]"),
        "one name or position",
    );
    refused(
        &ctx,
        &format!("PlotProba[{m}, List[a, f[x]]]"),
        "one name or position",
    );
    refused(&ctx, &format!("PlotProba[{m}, 3]"), bad);
    let eight: Vec<String> = (0..8)
        .map(|_| format!("List[{}]", ["0"; 8].join(", ")))
        .collect();
    refused(
        &ctx,
        &format!("PlotProba[List[{}]]", eight.join(", ")),
        "more than 7 states",
    );
}

/// C0118 and the interrupt: nested 30 deep refused at once at each level,
/// under 2 s; an interrupted session answers the error.
#[test]
fn proba_nesting_interrupted() {
    let mut ctx = Context::new();
    let mut text = String::from("x");
    for _ in 0..30 {
        text = format!("PlotProba[{text}]");
    }
    let e = read(&text);
    let start = std::time::Instant::now();
    let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
    let elapsed = start.elapsed();
    assert_eq!(found.unwrap().head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
    let g = eval(&ctx, "PlotProba[List[List[0, 1], List[1, 0]]]");
    assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    let e = read("PlotProba[List[List[0, 1], List[1, 0]]]");
    assert_eq!(ctx.eval(&e), Err(EvalError::Interrupted));
}

// Statistics plots (CAS-734, CAS-DOC-63 §15.1-§15.3, §16).

/// A statistics item: head, word, text (a text's, else the legend), its
/// numbers as `(re, im)`: a polygon's vertices, a segment's ends, a
/// text's point, an arc's centre, radius and angles.
type StatItem = (Symbol, i64, String, Vec<(f64, f64)>);

fn stat_items(g: &Expr) -> Vec<StatItem> {
    let g = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    g.items
        .iter()
        .map(|v| {
            let head = v.head().and_then(Expr::as_symbol).expect("a head");
            let a = v.args();
            let word = a[0].as_i64().expect("a word");
            let text = a[1].as_str().expect("a text").to_owned();
            let numbers = if head == Symbol::GRAPHIC_POLYGON {
                a[2].args().iter().map(parts).collect()
            } else {
                a[2..].iter().map(parts).collect()
            };
            (head, word, text, numbers)
        })
        .collect()
}

/// Whether `got` is `want` (numbers within `close`).
fn stat_is(got: &StatItem, want: &(Symbol, i64, &str, &[(f64, f64)])) -> bool {
    got.0 == want.0
        && got.1 == want.1
        && got.2 == want.2
        && got.3.len() == want.3.len()
        && got
            .3
            .iter()
            .zip(want.3)
            .all(|(a, b)| close(a.0, b.0) && close(a.1, b.1))
}

const POLYGON: Symbol = Symbol::GRAPHIC_POLYGON;
const SEGMENT: Symbol = Symbol::GRAPHIC_SEGMENT;
const TEXT: Symbol = Symbol::GRAPHIC_TEXT;
const ARC: Symbol = Symbol::GRAPHIC_ARC;
/// giac's histogram polygon (`FL_DARK1 | _FILL_POLYGON`) and bar words.
const DARK_FILL: i64 = 1_073_741_871;
const BAR_FILL: i64 = 1_073_741_880;

/// The `k`-th bar of a histogram (items from `start`): its polygon over
/// `a .. b` at `h`, left edge and top.
fn bar_is(items: &[StatItem], start: usize, word: i64, (a, b, h): (f64, f64, f64)) {
    let polygon: &[(f64, f64)] = &[(a, 0.0), (b, 0.0), (b, h), (a, h)];
    assert!(
        stat_is(&items[start], &(POLYGON, word, "", polygon)),
        "{:?}",
        items[start]
    );
    let left: &[(f64, f64)] = &[(a, 0.0), (a, h)];
    assert!(
        stat_is(&items[start + 1], &(SEGMENT, 56, "", left)),
        "{:?}",
        items[start + 1]
    );
    let top: &[(f64, f64)] = &[(a, h), (b, h)];
    assert!(
        stat_is(&items[start + 2], &(SEGMENT, 56, "", top)),
        "{:?}",
        items[start + 2]
    );
}

/// giac's histograms (crates/cas-core/proto/plot/stats.out:1-7,
/// stats2.out:18): classes from 0 of width 1, heights count/(n w), the
/// connector from the lower bar's top to the previous one, the right
/// edge last; the view `gl_x` by the extent, giac's `gl_y`, `axes = 3`.
#[test]
fn histogram_data() {
    let ctx = Context::new();
    let data = "List[1, 2, 1, 1, 2, 1, 2, 4, 3, 3]";
    let g = eval(&ctx, &format!("Histogram[{data}]"));
    let items = stat_items(&g);
    assert_eq!(items.len(), 16);
    bar_is(&items, 0, DARK_FILL, (1.0, 2.0, 0.4));
    bar_is(&items, 3, DARK_FILL, (2.0, 3.0, 0.3));
    let connector: &[(f64, f64)] = &[(2.0, 0.3), (2.0, 0.4)];
    assert!(stat_is(&items[6], &(SEGMENT, 56, "", connector)));
    bar_is(&items, 11, DARK_FILL, (4.0, 5.0, 0.1));
    let right: &[(f64, f64)] = &[(5.0, 0.0), (5.0, 0.1)];
    assert!(stat_is(&items[15], &(SEGMENT, 56, "", right)));
    let x = proba_view(&g, 0);
    assert!(close(x.0, 0.8) && close(x.1, 5.2), "{x:?}");
    let y = proba_view(&g, 1);
    assert!(close(y.0, 0.0) && close(y.1, 0.46), "{y:?}");
    let view = &graphic(&g).expect("a graphic").view;
    assert_eq!(view[2], read("Equation[Axes, 3]"));
    assert_eq!(view.len(), 3);
    // `a, w`: a class below `a` drawn (giac counts in doubles, not as
    // `classes`); the `barplot` word gives counts.
    let g = eval(&ctx, "Histogram[List[-1, 2, 1, 1, 2], 0, 1]");
    bar_is(&stat_items(&g), 0, DARK_FILL, (-1.0, 0.0, 0.2));
    let g = eval(&ctx, &format!("Histogram[{data}, BarPlot]"));
    let items = stat_items(&g);
    bar_is(&items, 0, DARK_FILL, (1.0, 2.0, 4.0));
    assert!(close(proba_view(&g, 1).1, 4.6));
    // An empty class draws nothing and breaks the connector.
    let g = eval(&ctx, &format!("Histogram[{data}, 0, Power[2, -1]]"));
    let items = stat_items(&g);
    assert_eq!(items.len(), 13);
    bar_is(&items, 3, DARK_FILL, (2.0, 2.5, 0.6));
    // `nc` classes from the minimum, width (max - min)(1 + 1e-12)/nc.
    let g = eval(&ctx, &format!("Histogram[{data}, 3]"));
    let items = stat_items(&g);
    let w = (3.0 * (1.0 + 1e-12)) / 3.0;
    bar_is(&items, 0, DARK_FILL, (1.0, 1.0 + w, 7.0 / (10.0 * w)));
    assert_eq!(items.len(), 12);
    // A given colour keeps the fill bit.
    let g = eval(&ctx, &format!("Histogram[{data}, Equation[Color, Red]]"));
    assert_eq!(stat_items(&g)[0].1, 1_073_741_825);
}

/// giac's class forms (stats.out:3-4, proto/plot/t2/h.cas:6-7, T2.c1): centres
/// to classes, classes as given, values with counts; heights
/// `1/(b - a)*count/n`.
#[test]
fn histogram_classes() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "Histogram[List[List[0, 1], List[1, 4], List[2, 3], List[3, 2], List[4, 1]]]",
    );
    let items = stat_items(&g);
    assert_eq!(items.len(), 19);
    bar_is(&items, 0, DARK_FILL, (-0.5, 0.5, 1.0 / 11.0));
    bar_is(&items, 3, DARK_FILL, (0.5, 1.5, 4.0 / 11.0));
    let g = eval(
        &ctx,
        "Histogram[List[List[Range[Times[3, Power[2, -1]], Times[33, Power[20, -1]]], 50], \
         List[Range[Times[33, Power[20, -1]], Times[17, Power[10, -1]]], 20], \
         List[Range[Times[17, Power[10, -1]], Times[9, Power[5, -1]]], 30]]]",
    );
    let items = stat_items(&g);
    assert_eq!(items.len(), 11);
    bar_is(
        &items,
        0,
        DARK_FILL,
        (1.5, 1.65, 1.0 / (1.65 - 1.5) * 50.0 / 100.0),
    );
    let g = eval(&ctx, "Histogram[List[1, 2, 3], List[3, 5, 2]]");
    bar_is(&stat_items(&g), 0, DARK_FILL, (0.5, 1.5, 0.3));
    let g = eval(
        &ctx,
        "Histogram[List[List[0, 1], List[1, 4], List[2, 3]], Times[-1, Power[2, -1]]]",
    );
    bar_is(&stat_items(&g), 0, DARK_FILL, (-0.5, 0.5, 0.125));
}

/// giac's law form (stats.out:6, h.out:4): bars `k ± 0.5` at `P(k)`,
/// the connector from the previous height down to this one.
#[test]
fn histogram_law() {
    let ctx = Context::new();
    let g = eval(&ctx, "Histogram[Binomial, 4, Power[2, -1]]");
    let items = stat_items(&g);
    assert_eq!(items.len(), 18);
    bar_is(&items, 0, DARK_FILL, (-0.5, 0.5, 0.0625));
    bar_is(&items, 9, DARK_FILL, (2.5, 3.5, 0.25));
    let connector: &[(f64, f64)] = &[(2.5, 0.375), (2.5, 0.25)];
    assert!(
        stat_is(&items[12], &(SEGMENT, 56, "", connector)),
        "{:?}",
        items[12]
    );
    let right: &[(f64, f64)] = &[(4.5, 0.0), (4.5, 0.0625)];
    assert!(stat_is(&items[17], &(SEGMENT, 56, "", right)));
    assert!(close(proba_view(&g, 1).1, 0.43125));
    // Geometric over giac's 1 .. 10.
    let g = eval(&ctx, "Histogram[GeometricPDF, Power[2, -1]]");
    bar_is(&stat_items(&g), 0, DARK_FILL, (0.5, 1.5, 0.5));
}

/// giac's `bar_plot` (stats.out:16-17, stats2.out:15, h.out:11): bars of
/// width 0.75 from `-1`, labels raised by 2% of the largest value, a
/// group's title below; numeric names place the bars, unlabelled.
#[test]
fn bar_plot_shape() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "BarPlot[List[List[\"France\", 6], List[\"Allemagne\", 12], List[\"Suisse\", 5]]]",
    );
    let items = stat_items(&g);
    assert_eq!(items.len(), 6);
    let bar: &[(f64, f64)] = &[(-0.625, 6.0), (-0.625, 0.0), (-1.375, 0.0), (-1.375, 6.0)];
    assert!(
        stat_is(&items[0], &(POLYGON, BAR_FILL, "", bar)),
        "{:?}",
        items[0]
    );
    let label: &[(f64, f64)] = &[(-0.625, 6.24)];
    assert!(
        stat_is(&items[1], &(TEXT, 402_653_184, "France", label)),
        "{:?}",
        items[1]
    );
    let label: &[(f64, f64)] = &[(0.375, 12.24)];
    assert!(stat_is(&items[3], &(TEXT, 402_653_184, "Allemagne", label)));
    let view = &graphic(&g).expect("a graphic").view;
    assert_eq!(view[2], read("Equation[Axes, 2]"));
    let g = eval(
        &ctx,
        "BarPlot[List[List[2, \"xyz\", \"abc\"], List[\"A\", 2, 5], List[\"B\", 5, 6], List[\"C\", 7, 7]]]",
    );
    let items = stat_items(&g);
    assert_eq!(items.len(), 14);
    let title: &[(f64, f64)] = &[(-0.375, -0.7)];
    assert!(
        stat_is(&items[0], &(TEXT, 134_217_728, "xyz", title)),
        "{:?}",
        items[0]
    );
    let title: &[(f64, f64)] = &[(3.375, -0.7)];
    assert!(
        stat_is(&items[7], &(TEXT, 134_217_728, "abc", title)),
        "{:?}",
        items[7]
    );
    let bar: &[(f64, f64)] = &[(4.125, 5.0), (4.125, 0.0), (3.375, 0.0), (3.375, 5.0)];
    assert!(
        stat_is(&items[8], &(POLYGON, BAR_FILL, "", bar)),
        "{:?}",
        items[8]
    );
    let g = eval(&ctx, "BarPlot[List[List[1, 3], List[2, 5], List[3, 2]]]");
    let items = stat_items(&g);
    assert_eq!(items.len(), 3);
    let bar: &[(f64, f64)] = &[(1.375, 3.0), (1.375, 0.0), (0.625, 0.0), (0.625, 3.0)];
    assert!(
        stat_is(&items[0], &(POLYGON, BAR_FILL, "", bar)),
        "{:?}",
        items[0]
    );
    assert_eq!(graphic(&g).expect("a graphic").view.len(), 2);
    let g = eval(
        &ctx,
        "BarPlot[List[1, 2, 3], Equation[width, Power[2, -1]]]",
    );
    let bar: &[(f64, f64)] = &[(-0.75, 1.0), (-0.75, 0.0), (-1.25, 0.0), (-1.25, 1.0)];
    assert!(stat_is(&stat_items(&g)[0], &(POLYGON, BAR_FILL, "", bar)));
}

/// giac's pie (stats.out:18-19, stats2.out:14, h.out:16): sectors with
/// the colours 0, 1, 2, …, labels at the middle angle with giac's
/// quadrant words; a zero value draws nothing; titles and centres of
/// several pies.
#[test]
fn pie_shape() {
    use std::f64::consts::PI;
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "Pie[List[List[\"France\", 6], List[\"Allemagne\", 12], List[\"Suisse\", 5]]]",
    );
    let items = stat_items(&g);
    assert_eq!(items.len(), 6);
    let arc: &[(f64, f64)] = &[
        (0.0, 0.0),
        (1.0, 0.0),
        (0.0, 0.0),
        (2.0 * PI * 6.0 / 23.0, 0.0),
    ];
    assert!(
        stat_is(&items[0], &(ARC, 1 << 30, "", arc)),
        "{:?}",
        items[0]
    );
    let m = PI * 6.0 / 23.0;
    let label: &[(f64, f64)] = &[(m.cos(), m.sin())];
    assert!(
        stat_is(&items[1], &(TEXT, 134_217_728, "France: 26.09%", label)),
        "{:?}",
        items[1]
    );
    assert_eq!(
        (items[2].1, items[3].1, items[3].2.as_str()),
        ((1 << 30) + 1, 671_088_640, "Allemagne: 52.17%")
    );
    assert_eq!(
        (items[4].1, items[5].1, items[5].2.as_str()),
        ((1 << 30) + 2, 939_524_096, "Suisse: 21.74%")
    );
    let view = &graphic(&g).expect("a graphic").view;
    assert_eq!(view[2], read("Equation[Axes, 0]"));
    assert_eq!(view[3], read("Equation[GlOrtho, 1]"));
    let g = eval(&ctx, "Pie[List[1, 0, 3]]");
    let words: Vec<(i64, String)> = stat_items(&g).into_iter().map(|i| (i.1, i.2)).collect();
    assert_eq!(
        words,
        proba_want(&[
            (1 << 30, ""),
            (134_217_728, "25%"),
            ((1 << 30) + 2, ""),
            (671_088_640, "75%")
        ])
    );
    let g = eval(
        &ctx,
        "Pie[List[List[2, \"xyz\", \"abc\"], List[\"A\", 2, 5], List[\"B\", 5, 6], List[\"C\", 7, 7]]]",
    );
    let items = stat_items(&g);
    assert_eq!(items.len(), 14);
    let title: &[(f64, f64)] = &[(-1.0, 1.5)];
    assert!(
        stat_is(&items[0], &(TEXT, 134_217_728, "xyz", title)),
        "{:?}",
        items[0]
    );
    let label: &[(f64, f64)] = &[(0.0, -1.0)];
    assert!(
        stat_is(&items[6], &(TEXT, 671_088_640, "C: 50%", label)),
        "{:?}",
        items[6]
    );
    let title: &[(f64, f64)] = &[(4.0, 1.5)];
    assert!(
        stat_is(&items[7], &(TEXT, 134_217_728, "abc", title)),
        "{:?}",
        items[7]
    );
    assert_eq!(
        parts(&graphic(&g).expect("a graphic").items[8].args()[2]),
        (5.0, 0.0)
    );
    // giac's colours wrap after 7.
    let g = eval(&ctx, "Pie[List[1, 1, 1, 1, 1, 1, 1, 1]]");
    assert_eq!(stat_items(&g)[14].1, 1 << 30);
}

/// Refusals and the caps of §16: the call stays with the message.
#[test]
fn statistics_refusals() {
    let ctx = Context::new();
    refused(&ctx, "Pie[List[1, -2, 3]]", "negative value");
    refused(&ctx, "Pie[List[0, 0]]", "not all be 0");
    refused(&ctx, "Pie[List[1, a]]", "pie:");
    refused(&ctx, "Histogram[NormalPDF, 0, 1]", "binomial, negbinomial");
    refused(&ctx, "Histogram[List[1, a]]", "real numbers");
    refused(&ctx, "Histogram[List[1, 2], 0, 0]", "histogram:");
    refused(&ctx, "Histogram[x]", "histogram:");
    refused(&ctx, "BarPlot[List[1, 2], Equation[width, 2]]", "width");
    refused(&ctx, "Histogram[List[0, 100000], 0, 1]", "too many classes");
    refused(&ctx, "Histogram[List[1, 2], 20000]", "too many classes");
    refused(
        &ctx,
        "Histogram[Binomial, 20000, Power[2, -1]]",
        "too many classes",
    );
    let many = format!("List[{}]", vec!["1"; 10001].join(", "));
    refused(&ctx, &format!("BarPlot[{many}]"), "too many bars");
    refused(&ctx, &format!("Pie[{many}]"), "too many sectors");
}

/// C0118 and the interrupt: each statistics head nested 30 deep refused
/// at once at each level, under 2 s; depth 1 answers; an interrupted
/// session answers the error.
#[test]
fn statistics_nesting_interrupted() {
    let mut ctx = Context::new();
    for head in ["Histogram", "BarPlot", "Pie"] {
        let mut text = String::from("x");
        for _ in 0..30 {
            text = format!("{head}[{text}]");
        }
        let e = read(&text);
        let start = std::time::Instant::now();
        let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
        let elapsed = start.elapsed();
        assert_eq!(found.unwrap().head(), e.head());
        assert!(elapsed.as_secs_f64() < 2.0, "{head}: {elapsed:?}");
        let g = eval(&ctx, &format!("{head}[List[1, 2, 3]]"));
        assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
    }
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    for input in [
        "Histogram[List[1, 2]]",
        "BarPlot[List[1, 2]]",
        "Pie[List[1, 2]]",
    ] {
        assert_eq!(
            ctx.eval(&read(input)),
            Err(EvalError::Interrupted),
            "{input}"
        );
    }
}

// Statistics plots of series and laws (CAS-735, CAS-DOC-63 §15.4, §15.5,
// §16).

const POINT: Symbol = Symbol::GRAPHIC_POINT;

/// Each item's head and word.
fn heads(g: &Expr) -> Vec<(Symbol, i64)> {
    graphic(g)
        .expect("a graphic")
        .items
        .iter()
        .map(|v| {
            let head = v.head().and_then(Expr::as_symbol).expect("a head");
            (head, v.args()[0].as_i64().expect("a word"))
        })
        .collect()
}

/// Whether the points `got` are `want`, within `close`.
fn all_close(got: &[(f64, f64)], want: &[(f64, f64)]) -> bool {
    got.len() == want.len()
        && got
            .iter()
            .zip(want)
            .all(|(a, b)| close(a.0, b.0) && close(a.1, b.1))
}

/// giac's boxwhisker (stats.out:8-10, stats2.out:13, :24, stats3.out:12-15)
/// with our five numbers (class 7): the median of
/// `[-1, 1, 2, 2.2, 3, 4, -2, 5]` is ours, 2.1 (giac's 2.0); the whiskers,
/// the box from `Q3`, the median, the point at the max on the first series
/// only; vertical under `x = a .. b`; a colour's filled copy of the box.
#[test]
fn box_whisker_shape() {
    let ctx = Context::new();
    let data = "List[-1, 1, 2, Times[11, Power[5, -1]], 3, 4, -2, 5]";
    let g = eval(&ctx, &format!("BoxWhisker[{data}]"));
    let items = stat_items(&g);
    assert_eq!(items.len(), 5);
    let whisker: &[(f64, f64)] = &[(-2.0, 0.0), (-1.0, 0.0)];
    assert!(
        stat_is(&items[0], &(SEGMENT, 56, "", whisker)),
        "{:?}",
        items[0]
    );
    let polygon: &[(f64, f64)] = &[(3.0, -2.5), (-1.0, -2.5), (-1.0, 2.5), (3.0, 2.5)];
    assert!(
        stat_is(&items[1], &(POLYGON, 56, "", polygon)),
        "{:?}",
        items[1]
    );
    let median = parts(&eval(&ctx, &format!("Median[{data}]"))).0;
    assert!(close(median, 2.1));
    let middle: &[(f64, f64)] = &[(median, -2.5), (median, 2.5)];
    assert!(
        stat_is(&items[2], &(SEGMENT, 56, "", middle)),
        "{:?}",
        items[2]
    );
    let upper: &[(f64, f64)] = &[(3.0, 0.0), (5.0, 0.0)];
    assert!(
        stat_is(&items[3], &(SEGMENT, 56, "", upper)),
        "{:?}",
        items[3]
    );
    let mark: &[(f64, f64)] = &[(5.0, 0.0)];
    assert!(
        stat_is(&items[4], &(POINT, 234_881_024, "", mark)),
        "{:?}",
        items[4]
    );
    let view = &graphic(&g).expect("a graphic").view;
    assert_eq!(view[2], read("Equation[Axes, 4]"));
    // Vertical: centred at 1.5, half-width 0.25; our median 3.5.
    let g = eval(
        &ctx,
        "BoxWhisker[List[1, 2, 3, 5, 10, 4], Equation[x, Range[1, 2]]]",
    );
    let items = stat_items(&g);
    let whisker: &[(f64, f64)] = &[(1.5, 1.0), (1.5, 2.0)];
    assert!(
        stat_is(&items[0], &(SEGMENT, 56, "", whisker)),
        "{:?}",
        items[0]
    );
    let polygon: &[(f64, f64)] = &[(1.75, 5.0), (1.75, 2.0), (1.25, 2.0), (1.25, 5.0)];
    assert!(
        stat_is(&items[1], &(POLYGON, 56, "", polygon)),
        "{:?}",
        items[1]
    );
    let middle: &[(f64, f64)] = &[(1.75, 3.5), (1.25, 3.5)];
    assert!(
        stat_is(&items[2], &(SEGMENT, 56, "", middle)),
        "{:?}",
        items[2]
    );
    let mark: &[(f64, f64)] = &[(1.5, 10.0)];
    assert!(
        stat_is(&items[4], &(POINT, 503_316_480, "", mark)),
        "{:?}",
        items[4]
    );
    let view = &graphic(&g).expect("a graphic").view;
    assert_eq!(view[2], read("Equation[Axes, 2]"));
    // Weighted: our quartiles [1, 2, 7/2, 4, 10].
    let g = eval(
        &ctx,
        "BoxWhisker[List[1, 2, 3, 5, 10, 4], List[1, 2, 3, 1, 2, 3]]",
    );
    let items = stat_items(&g);
    let polygon: &[(f64, f64)] = &[(4.0, -2.5), (2.0, -2.5), (2.0, 2.5), (4.0, 2.5)];
    assert!(
        stat_is(&items[1], &(POLYGON, 56, "", polygon)),
        "{:?}",
        items[1]
    );
    let middle: &[(f64, f64)] = &[(3.5, -2.5), (3.5, 2.5)];
    assert!(
        stat_is(&items[2], &(SEGMENT, 56, "", middle)),
        "{:?}",
        items[2]
    );
}

/// giac's boxwhisker of a matrix (stats3.out:13), in a given window
/// (:12) and with a colour (:15).
#[test]
fn box_whisker_layout() {
    let ctx = Context::new();
    // A matrix: one box per column, the point on the first only.
    let g = eval(&ctx, "BoxWhisker[List[List[1, 2], List[3, 4], List[5, 6]]]");
    let items = stat_items(&g);
    assert_eq!(items.len(), 9);
    let polygon: &[(f64, f64)] = &[(5.0, 1.25), (1.0, 1.25), (1.0, 3.75), (5.0, 3.75)];
    assert!(
        stat_is(&items[1], &(POLYGON, 56, "", polygon)),
        "{:?}",
        items[1]
    );
    let polygon: &[(f64, f64)] = &[(6.0, -3.75), (2.0, -3.75), (2.0, -1.25), (6.0, -1.25)];
    assert!(
        stat_is(&items[6], &(POLYGON, 56, "", polygon)),
        "{:?}",
        items[6]
    );
    let upper: &[(f64, f64)] = &[(6.0, -2.5), (6.0, -2.5)];
    assert!(
        stat_is(&items[8], &(SEGMENT, 56, "", upper)),
        "{:?}",
        items[8]
    );
    // `y = a .. b` sets the window: half-width 1.
    let g = eval(
        &ctx,
        "BoxWhisker[List[1, 2, 3, 4], Equation[y, Range[-2, 2]]]",
    );
    let polygon: &[(f64, f64)] = &[(3.0, -1.0), (1.0, -1.0), (1.0, 1.0), (3.0, 1.0)];
    let items = stat_items(&g);
    assert!(
        stat_is(&items[1], &(POLYGON, 56, "", polygon)),
        "{:?}",
        items[1]
    );
    // A colour: the filled copy first.
    let g = eval(
        &ctx,
        "BoxWhisker[List[1, 2, 3, 4, 5], Equation[Color, Red]]",
    );
    let items = stat_items(&g);
    assert_eq!(items.len(), 6);
    let polygon: &[(f64, f64)] = &[(4.0, -2.5), (2.0, -2.5), (2.0, 2.5), (4.0, 2.5)];
    assert!(
        stat_is(&items[1], &(POLYGON, 1_073_741_825, "", polygon)),
        "{:?}",
        items[1]
    );
    assert!(
        stat_is(&items[2], &(POLYGON, 56, "", polygon)),
        "{:?}",
        items[2]
    );
}

/// giac's scatterplot, polygonplot, polygonscatterplot and batons
/// (stats.out:11-15, stats2.out:11-12, stats3.out:16-20): rows sorted by
/// `x` (stably), words 56 for one column, else the column's index, a
/// colour replacing them; exact points from exact data.
#[test]
fn series_shapes() {
    let ctx = Context::new();
    let m = "List[List[1, 2, 3], List[2, 0, 1], List[-1, 2, 3]]";
    let g = eval(&ctx, &format!("ScatterPlot[{m}]"));
    let items = stat_items(&g);
    let want: Vec<StatItem> = [
        (0, (-1.0, 2.0)),
        (0, (1.0, 2.0)),
        (0, (2.0, 0.0)),
        (1, (-1.0, 3.0)),
        (1, (1.0, 3.0)),
        (1, (2.0, 1.0)),
    ]
    .into_iter()
    .map(|(w, p)| (POINT, w, String::new(), vec![p]))
    .collect();
    assert_eq!(items, want);
    let first = &graphic(&g).expect("a graphic").items[0].args()[2];
    assert!(matches!(first.view(), View::Complex(_)), "{first:?}");
    let g = eval(&ctx, "ScatterPlot[List[1, 2, 0], List[2, 3, 1]]");
    let points: Vec<(i64, (f64, f64))> =
        stat_items(&g).into_iter().map(|i| (i.1, i.3[0])).collect();
    assert_eq!(
        points,
        [(56, (0.0, 1.0)), (56, (1.0, 2.0)), (56, (2.0, 3.0))]
    );
    let g = eval(
        &ctx,
        "ScatterPlot[List[List[1, 2], List[1, 0], List[0, 1]]]",
    );
    let points: Vec<(f64, f64)> = stat_items(&g).into_iter().map(|i| i.3[0]).collect();
    assert_eq!(points, [(0.0, 1.0), (1.0, 2.0), (1.0, 0.0)]);
    let g = eval(
        &ctx,
        "ScatterPlot[List[List[1, 2], List[2, 3]], Equation[Color, Red]]",
    );
    assert_eq!(heads(&g), [(POINT, 1), (POINT, 1)]);
    let g = eval(&ctx, &format!("PolygonPlot[{m}]"));
    assert_eq!(
        heads(&g),
        [(Symbol::GRAPHIC_CURVE, 0), (Symbol::GRAPHIC_CURVE, 1)]
    );
    assert!(all_close(
        &points_of(&g, 0),
        &[(-1.0, 2.0), (1.0, 2.0), (2.0, 0.0)]
    ));
    assert_eq!(runs(&g, 1).len(), 1);
    let g = eval(
        &ctx,
        "PolygonScatterPlot[List[List[1, 2], List[2, 3], List[0, 1]]]",
    );
    assert_eq!(
        heads(&g),
        [
            (POINT, 56),
            (POINT, 56),
            (POINT, 56),
            (Symbol::GRAPHIC_CURVE, 56)
        ]
    );
    assert!(all_close(
        &points_of(&g, 3),
        &[(0.0, 1.0), (1.0, 2.0), (2.0, 3.0)]
    ));
    let g = eval(&ctx, "Batons[List[List[1, 3, 4], List[2, 5, 1]]]");
    let items = stat_items(&g);
    let want: Vec<StatItem> = [
        (0, (1.0, 3.0)),
        (0, (2.0, 5.0)),
        (1, (1.0, 4.0)),
        (1, (2.0, 1.0)),
    ]
    .into_iter()
    .map(|(w, p)| (SEGMENT, w, String::new(), vec![(p.0, 0.0), p]))
    .collect();
    assert_eq!(items, want);
    let g = eval(&ctx, "Batons[List[1, 2, 3], List[3, 5, 2]]");
    assert_eq!(heads(&g), [(SEGMENT, 56), (SEGMENT, 56), (SEGMENT, 56)]);
}

/// The samples of the `k`-th item's single run.
fn points_of(g: &Expr, k: usize) -> Vec<(f64, f64)> {
    let r = runs(g, k);
    assert_eq!(r.len(), 1, "{r:?}");
    r.into_iter().flatten().collect()
}

/// giac's plotcdf (stats.out:26-28, stats2.out:9-10, stats3.out:1-26):
/// discrete laws' step polylines over giac's windows (ours `F(k)` for
/// poisson, class 6), continuous laws' 402 samples over the truncated
/// support, data's cumulated frequencies, exact.
#[test]
fn plot_cdf_shapes() {
    let ctx = Context::new();
    let g = eval(&ctx, "PlotCdf[Binomial, 3, Power[2, -1]]");
    assert_eq!(heads(&g), [(Symbol::GRAPHIC_CURVE, 56)]);
    let want = [
        (0.0, 0.125),
        (1.0, 0.125),
        (1.0, 0.5),
        (2.0, 0.5),
        (2.0, 0.875),
        (3.0, 0.875),
        (3.0, 1.0),
    ];
    assert!(
        all_close(&points_of(&g, 0), &want),
        "{:?}",
        points_of(&g, 0)
    );
    let g = eval(&ctx, "PlotCdf[GeometricPDF, Power[2, -1]]");
    let p = points_of(&g, 0);
    assert_eq!(p.len(), 19);
    assert!(close(p[0].0, 1.0) && close(p[0].1, 0.5));
    assert!(close(p[18].0, 10.0) && close(p[18].1, 1023.0 / 1024.0));
    let g = eval(&ctx, "PlotCdf[PoissonPDF, 2]");
    let p = points_of(&g, 0);
    assert_eq!(p.len(), 11);
    assert!(close(p[0].1, (-2.0_f64).exp()), "{p:?}");
    assert!(close(p[1].0, 1.0) && close(p[1].1, (-2.0_f64).exp()));
    let g = eval(&ctx, "PlotCdf[NormalPDF, 0, 1]");
    let p = points_of(&g, 0);
    assert_eq!(p.len(), 402);
    assert!(
        close(p[0].0, -5.0) && close(p[0].1, 2.866_515_735_89e-7),
        "{:?}",
        p[0]
    );
    assert!(close(p[1].0, -4.975_062_344_14) && close(p[1].1, 3.261_332_199_86e-7));
    assert!(close(p[401].0, 5.0));
    let g = eval(&ctx, "PlotCdf[ExponentialPDF, 1]");
    let p = points_of(&g, 0);
    assert!(close(p[0].0, 0.0) && close(p[401].0, 5.0));
    assert!(close(p[1].1, 0.012_391_414_182_1), "{:?}", p[1]);
    let g = eval(&ctx, "PlotCdf[BetaPDF, 2, 3]");
    let p = points_of(&g, 0);
    assert!(
        close(p[401].0, 1.0) && close(p[1].1, 3.718_924_964_34e-5),
        "{:?}",
        p[1]
    );
    let g = eval(&ctx, "PlotCdf[UniformPDF, 0, 2]");
    let p = points_of(&g, 0);
    assert!(p.iter().all(|z| close(z.1, z.0 / 2.0)), "{p:?}");
    let g = eval(&ctx, "PlotCdf[NormalPDF, 0, 1, Equation[x, Range[-2, 2]]]");
    assert!(close(points_of(&g, 0)[0].0, -2.0));
    // Data, plain and weighted, exact; an interval at its midpoint.
    let g = eval(&ctx, "PlotCdf[List[1, 3, 4, 3, 5, 6]]");
    let s = 1.0 / 6.0;
    let want = [
        (1.0, 0.0),
        (1.0, s),
        (3.0, s),
        (3.0, 2.0 * s),
        (3.0, 2.0 * s),
        (3.0, 3.0 * s),
        (4.0, 3.0 * s),
        (4.0, 4.0 * s),
        (5.0, 4.0 * s),
        (5.0, 5.0 * s),
        (6.0, 5.0 * s),
        (6.0, 1.0),
    ];
    assert!(
        all_close(&points_of(&g, 0), &want),
        "{:?}",
        points_of(&g, 0)
    );
    let run = &graphic(&g).expect("a graphic").items[0].args()[2].args()[0];
    assert!(matches!(run.args()[1].view(), View::Complex(_)), "{run:?}");
    let g = eval(&ctx, "PlotCdf[List[List[1, 2], List[3, 1], List[5, 3]]]");
    let want = [
        (1.0, 0.0),
        (1.0, 1.0 / 3.0),
        (3.0, 1.0 / 3.0),
        (3.0, 0.5),
        (5.0, 0.5),
        (5.0, 1.0),
    ];
    assert!(
        all_close(&points_of(&g, 0), &want),
        "{:?}",
        points_of(&g, 0)
    );
    let g = eval(
        &ctx,
        "PlotCdf[List[List[Range[1, 2], 2], List[Range[3, 4], 1]]]",
    );
    let want = [(1.5, 0.0), (1.5, 2.0 / 3.0), (3.5, 2.0 / 3.0), (3.5, 1.0)];
    assert!(
        all_close(&points_of(&g, 0), &want),
        "{:?}",
        points_of(&g, 0)
    );
}

/// CAS-735's refusals and caps (§16): the call stays with the message.
#[test]
fn series_refusals() {
    let ctx = Context::new();
    refused(&ctx, "BoxWhisker[x]", "boxwhisker:");
    refused(
        &ctx,
        "BoxWhisker[List[1, 2], Equation[y, Range[a, 1]]]",
        "window's ends",
    );
    refused(&ctx, "ScatterPlot[List[1, 2, 3]]", "scatterplot:");
    refused(&ctx, "PolygonPlot[List[1, 2], List[1]]", "polygonplot:");
    refused(&ctx, "PolygonScatterPlot[x]", "polygonscatterplot:");
    refused(&ctx, "Batons[List[List[1, a]]]", "batons:");
    refused(
        &ctx,
        "PlotCdf[NormalPDF, 0, 1, Equation[x, Range[1, 1]]]",
        "window is empty",
    );
    refused(
        &ctx,
        "PlotCdf[Binomial, 3, Power[2, -1], Equation[x, Range[0, 1]]]",
        "continuous law",
    );
    refused(&ctx, "PlotCdf[NormalPDF, a, 1]", "parameters");
    refused(&ctx, "PlotCdf[List[1, a]]", "plotcdf:");
    refused(
        &ctx,
        "PlotCdf[Binomial, 20000, Power[2, -1]]",
        "too many support points",
    );
    let row = format!("List[{}]", vec!["1"; 10001].join(", "));
    refused(
        &ctx,
        &format!("BoxWhisker[List[{row}, {row}]]"),
        "too many boxes",
    );
}

/// C0118 and the interrupt: each CAS-735 head nested 30 deep refused at
/// once at each level, under 2 s; depth 1 answers; an interrupted session
/// answers the error.
#[test]
fn series_nesting_interrupted() {
    let mut ctx = Context::new();
    let inputs = [
        ("BoxWhisker", "BoxWhisker[List[1, 2, 3]]"),
        ("ScatterPlot", "ScatterPlot[List[1, 2], List[3, 4]]"),
        ("PolygonPlot", "PolygonPlot[List[1, 2], List[3, 4]]"),
        (
            "PolygonScatterPlot",
            "PolygonScatterPlot[List[1, 2], List[3, 4]]",
        ),
        ("Batons", "Batons[List[1, 2], List[3, 4]]"),
        ("PlotCdf", "PlotCdf[List[1, 2, 3]]"),
    ];
    for (head, input) in inputs {
        let mut text = String::from("x");
        for _ in 0..30 {
            text = format!("{head}[{text}]");
        }
        let e = read(&text);
        let start = std::time::Instant::now();
        let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
        let elapsed = start.elapsed();
        assert_eq!(found.unwrap().head(), e.head());
        assert!(elapsed.as_secs_f64() < 2.0, "{head}: {elapsed:?}");
        let g = eval(&ctx, input);
        assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
    }
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    for (_, input) in inputs {
        assert_eq!(
            ctx.eval(&read(input)),
            Err(EvalError::Interrupted),
            "{input}"
        );
    }
}

// Regression plots (CAS-736, CAS-DOC-63 §15.6, §15.8, §16).

/// Whether `a` is `b` within `tol` relative (giac's 12 printed digits).
fn within(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * b.abs().max(1.0)
}

/// giac's `linear_regression_plot` (stats.out:20, stats4.out:1-4): the
/// sorted exact points, then the exact line through `b*i` and `1 +
/// (a + b)*i`; both data forms; `legend =` on the first point and the
/// line, a colour on every item; the view the extent widened by 5%.
#[test]
fn linear_regression_plot_shape() {
    let ctx = Context::new();
    let m = "List[List[2, 4], List[0, 0], List[1, 1]]";
    let g = eval(&ctx, &format!("LinearRegressionPlot[{m}]"));
    let items = stat_items(&g);
    let want: Vec<StatItem> = vec![
        (POINT, 56, String::new(), vec![(0.0, 0.0)]),
        (POINT, 56, String::new(), vec![(1.0, 1.0)]),
        (POINT, 56, String::new(), vec![(2.0, 4.0)]),
        (
            Symbol::GRAPHIC_LINE,
            56,
            String::new(),
            vec![(0.0, -1.0 / 3.0), (1.0, 5.0 / 3.0)],
        ),
    ];
    assert_eq!(items.len(), want.len(), "{items:?}");
    for (got, w) in items.iter().zip(&want) {
        assert!(
            stat_is(got, &(w.0, w.1, w.2.as_str(), w.3.as_slice())),
            "{got:?}"
        );
    }
    let line = &graphic(&g).expect("a graphic").items[3];
    assert!(
        line.args()[2..]
            .iter()
            .all(|z| matches!(z.view(), View::Complex(_))),
        "{line:?}"
    );
    let (vx, vy) = view(&g);
    assert!(near(vx, (-0.1, 2.1)), "{vx:?}");
    assert!(
        near(vy, (-1.0 / 3.0 - 0.65 / 3.0, 4.0 + 0.65 / 3.0)),
        "{vy:?}"
    );
    let two = eval(&ctx, "LinearRegressionPlot[List[0, 1, 2], List[0, 1, 4]]");
    assert_eq!(stat_items(&two), items);
    let g = eval(
        &ctx,
        &format!("LinearRegressionPlot[{m}, Equation[Legend, \"L\"]]"),
    );
    let legends: Vec<String> = stat_items(&g).into_iter().map(|i| i.2).collect();
    assert_eq!(legends, ["L", "", "", "L"]);
    let g = eval(
        &ctx,
        &format!("LinearRegressionPlot[{m}, Equation[Color, Red]]"),
    );
    let words: Vec<i64> = stat_items(&g).into_iter().map(|i| i.1).collect();
    assert_eq!(words, [1, 1, 1, 1]);
}

/// giac's exponential, logarithmic and power plots (stats.out:21-23,
/// stats4.out:7, :10, :12): the points, then 402 samples of the fit over
/// `[xmin, xmax]` (exponential) or `[xmin, 2 xmax - xmin]`.
#[test]
fn regression_curves() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "ExponentialRegressionPlot[List[List[0, 3], List[1, 6], List[2, 12]]]",
    );
    assert_eq!(
        heads(&g),
        [
            (POINT, 56),
            (POINT, 56),
            (POINT, 56),
            (Symbol::GRAPHIC_CURVE, 56)
        ]
    );
    let p = points_of(&g, 3);
    assert_eq!(p.len(), 402);
    assert!(close(p[0].0, 0.0) && close(p[0].1, 3.0), "{:?}", p[0]);
    let x1 = 2.0 / 401.0;
    assert!(
        close(p[1].0, x1) && close(p[1].1, 3.0 * 2f64.powf(x1)),
        "{:?}",
        p[1]
    );
    assert!(
        close(p[401].0, 2.0) && close(p[401].1, 12.0),
        "{:?}",
        p[401]
    );
    let (vx, vy) = view(&g);
    assert!(
        near(vx, (-0.1, 2.1)) && near(vy, (2.55, 12.45)),
        "{vx:?} {vy:?}"
    );
    let g = eval(
        &ctx,
        "LogarithmicRegressionPlot[List[List[1, 2], List[2, 4], List[4, 6]]]",
    );
    let p = points_of(&g, 3);
    let f = |x: f64| 2.0 * x.ln() / 2f64.ln() + 2.0;
    assert_eq!(p.len(), 402);
    assert!(close(p[0].0, 1.0) && close(p[401].0, 7.0), "{p:?}");
    assert!(p.iter().all(|z| within(z.1, f(z.0), 1e-12)), "{p:?}");
    let g = eval(
        &ctx,
        "PowerRegressionPlot[List[List[1, 2], List[2, 8], List[4, 32]]]",
    );
    let p = points_of(&g, 3);
    assert!(
        close(p[401].0, 7.0) && close(p[401].1, 98.0),
        "{:?}",
        p[401]
    );
    assert!(
        p.iter().all(|z| within(z.1, 2.0 * z.0 * z.0, 1e-12)),
        "{p:?}"
    );
}

/// giac's polynomial and logistic plots (stats.out:24, stats2.out:6,
/// stats4.out:16-18): no points, one curve; the polynomial over `[xmin,
/// 2 xmax - xmin]`, the logistic rate curve over `[t0, t0 + 2(n - 1)]`.
#[test]
fn regression_curves_without_points() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PolynomialRegressionPlot[List[List[3, 10], List[0, 1], List[2, 5], List[1, 2]], 2]",
    );
    assert_eq!(heads(&g), [(Symbol::GRAPHIC_CURVE, 56)]);
    let p = points_of(&g, 0);
    assert_eq!(p.len(), 402);
    assert!(close(p[0].0, 0.0) && close(p[401].0, 6.0), "{p:?}");
    assert!(
        p.iter().all(|z| within(z.1, z.0 * z.0 + 1.0, 1e-12)),
        "{p:?}"
    );
    let two = eval(
        &ctx,
        "PolynomialRegressionPlot[List[0, 1, 2, 3], List[1, 2, 5, 10], 2]",
    );
    assert_eq!(points_of(&two, 0), p);
    let g = eval(
        &ctx,
        "LogisticRegressionPlot[List[1, 2, 4, 6, 8, 7, 5], 1, 2]",
    );
    assert_eq!(heads(&g), [(Symbol::GRAPHIC_CURVE, 56)]);
    let p = points_of(&g, 0);
    assert_eq!(p.len(), 402);
    assert!(
        within(p[0].0, 1.0, 1e-12) && within(p[0].1, 1.359_518_757_67, 1e-10),
        "{:?}",
        p[0]
    );
    assert!(
        within(p[401].0, 13.0, 1e-12) && within(p[401].1, 0.707_123_700_506, 1e-10),
        "{:?}",
        p[401]
    );
    let g = eval(
        &ctx,
        "LogisticRegressionPlot[List[5, 4, 3, 2, 1], 0, 1, Equation[Legend, \"G\"]]",
    );
    assert_eq!(heads(&g), [(Symbol::GRAPHIC_CURVE, 56)]);
    let curve = &graphic(&g).expect("a graphic").items[0];
    assert_eq!(curve.args()[1].as_str(), Some("G"));
    let p = points_of(&g, 0);
    assert!(close(p[401].0, 8.0), "{:?}", p[401]);
}

/// CAS-736's refusals: data that are no matrix of rows `[x, y]` or two
/// lists, and fits our natives leave or answer undefined (§15.6).
#[test]
fn regression_refusals() {
    let ctx = Context::new();
    let bad = "Bad Argument Value";
    refused(&ctx, "LinearRegressionPlot[x]", bad);
    refused(&ctx, "LinearRegressionPlot[List[1, 2, 3]]", bad);
    refused(
        &ctx,
        "LinearRegressionPlot[List[List[0, a], List[1, 2]]]",
        bad,
    );
    refused(
        &ctx,
        "LinearRegressionPlot[List[List[1, 1], List[1, 2]]]",
        bad,
    );
    refused(
        &ctx,
        "ExponentialRegressionPlot[List[List[1, -2], List[2, 3]]]",
        bad,
    );
    refused(
        &ctx,
        "LogarithmicRegressionPlot[List[List[0, 2], List[2, 4]]]",
        bad,
    );
    refused(
        &ctx,
        "PowerRegressionPlot[List[List[1, 2, 3], List[2, 3, 4]]]",
        bad,
    );
    refused(
        &ctx,
        "PolynomialRegressionPlot[List[List[0, 1], List[1, 2]], 3]",
        bad,
    );
    refused(
        &ctx,
        "PolynomialRegressionPlot[List[List[0, 1], List[1, 2], List[2, 5]], x]",
        bad,
    );
    refused(
        &ctx,
        "LogisticRegressionPlot[List[0, 1, 2, 3], 0, 1]",
        "Data not suited for logistic regression",
    );
    refused(&ctx, "LogisticRegressionPlot[List[1, 2, 4, 8], 0, 1]", bad);
    refused(&ctx, "LogisticRegressionPlot[List[0, 0, 1, -1], 0, 1]", bad);
    refused(&ctx, "LogisticRegressionPlot[List[1, 2, 4], a, 1]", bad);
}

/// C0118 and the interrupt: each CAS-736 head nested 30 deep refused at
/// once at each level, under 2 s; depth 1 answers; an interrupted session
/// answers the error.
#[test]
fn regression_nesting_interrupted() {
    let mut ctx = Context::new();
    let inputs = [
        (
            "LinearRegressionPlot",
            "LinearRegressionPlot[List[1, 2], List[3, 5]]",
        ),
        (
            "ExponentialRegressionPlot",
            "ExponentialRegressionPlot[List[1, 2], List[3, 5]]",
        ),
        (
            "LogarithmicRegressionPlot",
            "LogarithmicRegressionPlot[List[1, 2], List[3, 5]]",
        ),
        (
            "PowerRegressionPlot",
            "PowerRegressionPlot[List[1, 2], List[3, 5]]",
        ),
        (
            "PolynomialRegressionPlot",
            "PolynomialRegressionPlot[List[1, 2, 3], List[3, 5, 4], 2]",
        ),
        (
            "LogisticRegressionPlot",
            "LogisticRegressionPlot[List[5, 4, 3, 2, 1], 0, 1]",
        ),
    ];
    for (head, input) in inputs {
        let mut text = String::from("x");
        for _ in 0..30 {
            text = format!("{head}[{text}]");
        }
        let e = read(&text);
        let start = std::time::Instant::now();
        let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
        let elapsed = start.elapsed();
        assert_eq!(found.unwrap().head(), e.head());
        assert!(elapsed.as_secs_f64() < 2.0, "{head}: {elapsed:?}");
        let g = eval(&ctx, input);
        assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
    }
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    for (_, input) in inputs {
        assert_eq!(
            ctx.eval(&read(input)),
            Err(EvalError::Interrupted),
            "{input}"
        );
    }
}

// Surfaces (CAS-737, CAS-DOC-63 §13.1, §14.1, §16): expected grids from
// giac's answers, crates/cas-core/proto/plot/s3d.out and s3d2.out, and
// giac's f64 loops replayed in Python.

/// A graphic's surface item.
fn surface(g: &Expr) -> &Expr {
    let parts = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    assert_eq!(parts.items.len(), 1);
    let s = &parts.items[0];
    assert_eq!(
        s.head().and_then(Expr::as_symbol),
        Some(Symbol::GRAPHIC_SURFACE)
    );
    assert_eq!(s.args().len(), 5);
    s
}

/// A surface's rows: each sample `[x, y, z]` as doubles, `None` for `Null`.
fn grid(g: &Expr) -> Vec<Vec<Option<[f64; 3]>>> {
    surface(g).args()[3]
        .args()
        .iter()
        .map(|row| {
            row.args()
                .iter()
                .map(|p| {
                    if p.as_symbol() == Some(Symbol::NULL) {
                        return None;
                    }
                    let c: Vec<f64> = p.args().iter().map(|c| parts(c).0).collect();
                    Some([c[0], c[1], c[2]])
                })
                .collect()
        })
        .collect()
}

/// A grid's shape: rows and the length of each.
fn shape_of(rows: &[Vec<Option<[f64; 3]>>]) -> (usize, Vec<usize>) {
    (rows.len(), rows.iter().map(Vec::len).collect())
}

/// The view's keys, in order.
fn view_keys(g: &Expr) -> Vec<Option<Symbol>> {
    graphic(g)
        .unwrap()
        .view
        .iter()
        .map(|v| v.args()[0].as_symbol())
        .collect()
}

/// The range of the view's key `s`.
fn view_range(g: &Expr, s: Symbol) -> Expr {
    let parts = graphic(g).unwrap();
    let v = parts
        .view
        .iter()
        .find(|v| v.args()[0].as_symbol() == Some(s));
    v.unwrap_or_else(|| panic!("no {s:?} in the view")).args()[1].clone()
}

/// s3d.cas:2: 3x3 for xstep = ystep = 1 on -1 .. 1, `z = x*y`; the ranges as
/// given, no holes, word 56, the view `{gl_x, gl_y, gl_z}` (z by the
/// bulk rule: -1 .. 1 widened 5%).
#[test]
fn surface_shape() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotFunc[Times[x, y], List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], \
         Equation[XStep, 1], Equation[YStep, 1]]",
    );
    let s = surface(&g);
    assert_eq!(s.args()[0], Expr::from(56));
    assert_eq!(s.args()[1].as_str(), Some(""));
    assert_eq!(s.args()[2], read("List[List[-1, 1], List[-1, 1]]"));
    assert_eq!(s.args()[4], read("List[]"));
    let rows = grid(&g);
    assert_eq!(shape_of(&rows), (3, vec![3, 3, 3]));
    for (i, row) in rows.iter().enumerate() {
        for (j, p) in row.iter().enumerate() {
            let [x, y, z] = p.unwrap();
            #[allow(clippy::cast_precision_loss, reason = "i, j ≤ 2")]
            let (ex, ey) = (i as f64 - 1.0, j as f64 - 1.0);
            assert_eq!((x, y), (ex, ey));
            assert!(close(z, ex * ey), "{z}");
        }
    }
    assert_eq!(
        view_keys(&g),
        [Some(Symbol::GL_X), Some(Symbol::GL_Y), Some(Symbol::GL_Z)]
    );
    assert_eq!(view_range(&g, Symbol::GL_X), read("Range[-1, 1]"));
    assert_eq!(view_range(&g, Symbol::GL_Y), read("Range[-1, 1]"));
    let z = view_range(&g, Symbol::GL_Z);
    assert!(close(parts(&z.args()[0]).0, -1.1) && close(parts(&z.args()[1]).0, 1.1));
    // s3d.cas:11-12: color = red is 1, display = filled 1073741824.
    for (option, word) in [
        ("Equation[Color, Red]", 1),
        ("Equation[Display, Filled]", 1_073_741_824),
    ] {
        let g = eval(
            &ctx,
            &format!(
                "Plot3D[Times[x, y], Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]], Equation[XStep, 1], Equation[YStep, 1], {option}]"
            ),
        );
        assert_eq!(surface(&g).args()[0], Expr::from(word), "{option}");
    }
}

/// giac's grids (§14.1): the default 27x27 with `y` accumulated (s3d.cas:9,
/// -2.77555756156e-16 at the middle), nstep = 9 4x4 (s3d2.cas:12), xstep =
/// 0.5 and ystep = 1 5 rows of 3 (s3d2.cas:19), the parametric default
/// 11x11 on 0 .. 1 (s3d.cas:6), `u` accumulated by 0.1.
#[test]
fn surface_grids() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "Plot3D[Times[x, y], Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]]",
    );
    let rows = grid(&g);
    assert_eq!(shape_of(&rows), (27, vec![27; 27]));
    assert_eq!(rows[0][13].unwrap()[1], -2.775_557_561_562_891_4e-16);
    assert_eq!(rows[0][26].unwrap()[1], 0.999_999_999_999_999_6);
    assert_eq!(rows[13][0].unwrap()[0], -2.775_557_561_562_891_4e-16);
    let g = eval(
        &ctx,
        "PlotFunc[Times[x, y], List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], Equation[NStep, 9]]",
    );
    let rows = grid(&g);
    assert_eq!(shape_of(&rows), (4, vec![4; 4]));
    let ys: Vec<f64> = rows[0].iter().map(|p| p.unwrap()[1]).collect();
    assert_eq!(
        ys,
        [
            -1.0,
            -0.333_333_333_333_333_37,
            0.333_333_333_333_333_26,
            0.999_999_999_999_999_9
        ]
    );
    let g = eval(
        &ctx,
        "PlotFunc[Times[x, y], List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], \
         Equation[XStep, Power[2, -1]], Equation[YStep, 1]]",
    );
    let rows = grid(&g);
    assert_eq!(shape_of(&rows), (5, vec![3; 5]));
    let xs: Vec<f64> = rows.iter().map(|r| r[0].unwrap()[0]).collect();
    assert_eq!(xs, [-1.0, -0.5, 0.0, 0.5, 1.0]);
    // The default ranges: -5 .. 5 (s3d.cas:15, xstep = ystep = 5: 3x3).
    let g = eval(
        &ctx,
        "PlotFunc[Times[x, y], List[x, y], Equation[XStep, 5], Equation[YStep, 5]]",
    );
    assert_eq!(shape_of(&grid(&g)), (3, vec![3; 3]));
    assert_eq!(
        surface(&g).args()[2],
        read("List[List[-5, 5], List[-5, 5]]")
    );
    let g = eval(
        &ctx,
        "Plot3D[List[u, v, Plus[u, v]], Equation[u, Range[0, 1]], Equation[v, Range[0, 1]]]",
    );
    let rows = grid(&g);
    assert_eq!(shape_of(&rows), (11, vec![11; 11]));
    let [u, v, w] = rows[3][10].unwrap();
    assert_eq!((u, v), (0.300_000_000_000_000_04, 0.999_999_999_999_999_9));
    assert!(close(w, u + v));
    assert_eq!(surface(&g).args()[2], read("List[List[0, 1], List[0, 1]]"));
    // A parametric view takes x and y by the bulk rule.
    let x = view_range(&g, Symbol::GL_X);
    assert!(parts(&x.args()[0]).0 < 0.0 && parts(&x.args()[1]).0 > 1.0);
    // ustep = vstep = 0.5: 3x3 (giac's plotparam, s3d.cas:7).
    let g = eval(
        &ctx,
        "Plot3D[List[u, v, Times[u, v]], Equation[u, Range[0, 1]], Equation[v, Range[0, 1]], \
         Equation[UStep, Power[2, -1]], Equation[VStep, Power[2, -1]]]",
    );
    assert_eq!(shape_of(&grid(&g)), (3, vec![3; 3]));
}

/// The sample rule (§14.3 rule 1): a `z` that is not a finite real is a
/// hole (s3d2.cas:17-18, s3d.cas:10, where giac keeps `infinity` and `i`).
#[test]
fn surface_holes() {
    let ctx = Context::new();
    let at = |f: &str| {
        grid(&eval(
            &ctx,
            &format!(
                "PlotFunc[{f}, List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], \
                 Equation[XStep, 1], Equation[YStep, 1]]"
            ),
        ))
    };
    let holes = |rows: &[Vec<Option<[f64; 3]>>]| -> Vec<Vec<bool>> {
        rows.iter()
            .map(|r| r.iter().map(Option::is_none).collect())
            .collect()
    };
    let none = vec![false; 3];
    let all = vec![true; 3];
    // 1/x + y: the row at x = 0.
    let rows = at("Plus[Power[x, -1], y]");
    assert_eq!(holes(&rows), [none.clone(), all.clone(), none.clone()]);
    assert!(close(rows[0][0].unwrap()[2], -2.0));
    // ln(x) + y: x < 0 non-real, x = 0 -infinity.
    let rows = at("Plus[Log[x], y]");
    assert_eq!(holes(&rows), [all.clone(), all.clone(), none.clone()]);
    // sqrt(x): x < 0 only.
    let rows = at("Sqrt[x]");
    assert_eq!(holes(&rows), [all, none.clone(), none]);
    assert_eq!(surface(&eval(&ctx, "Plot3D[Sqrt[x], Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]], Equation[XStep, 1], Equation[YStep, 1]]")).args()[4], read("List[]"));
}

/// A list of functions: a list of graphics, words 56 and 57 (s3d.cas:13),
/// each holding the whole call.
#[test]
fn surface_list() {
    let ctx = Context::new();
    let input = "PlotFunc[List[Times[x, y], Plus[x, y]], List[Equation[x, Range[-1, 1]], \
                 Equation[y, Range[-1, 1]]], Equation[XStep, 1], Equation[YStep, 1]]";
    let found = eval(&ctx, input);
    assert_eq!(found.head().and_then(Expr::as_symbol), Some(Symbol::LIST));
    assert_eq!(found.args().len(), 2);
    for (k, g) in found.args().iter().enumerate() {
        assert_eq!(graphic(g).unwrap().command.head(), read(input).head());
        assert_eq!(
            surface(g).args()[0],
            Expr::from(56 + i64::try_from(k).unwrap())
        );
    }
    let rows = grid(&found.args()[1]);
    assert!(close(rows[0][0].unwrap()[2], -2.0));
}

/// `gl_z` follows `gl_y` in a 3D view and in a 2D one where given (never
/// the 2D `y` slot); `z = e .. f` after the variables is the 3D `gl_z`;
/// `z` stays a 2D plot variable.
#[test]
fn surface_views() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "Plot3D[Times[x, y], Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]], \
         Equation[XStep, 1], Equation[YStep, 1], Equation[GlZ, Range[-3, 3]]]",
    );
    assert_eq!(
        view_keys(&g),
        [Some(Symbol::GL_X), Some(Symbol::GL_Y), Some(Symbol::GL_Z)]
    );
    assert_eq!(view_range(&g, Symbol::GL_Z), read("Range[-3, 3]"));
    let g = eval(
        &ctx,
        "PlotFunc[Times[x, y], List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], \
         Equation[XStep, 1], Equation[YStep, 1], Equation[z, Range[-2, 2]]]",
    );
    assert_eq!(view_range(&g, Symbol::GL_Z), read("Range[-2, 2]"));
    let g = eval(&ctx, "PlotFunc[Sin[x], x, Equation[GlZ, Range[-1, 1]]]");
    assert_eq!(
        view_keys(&g),
        [Some(Symbol::GL_X), Some(Symbol::GL_Y), Some(Symbol::GL_Z)]
    );
    assert_ne!(view_range(&g, Symbol::GL_Y), read("Range[-1, 1]"));
    assert_eq!(view_range(&g, Symbol::GL_Z), read("Range[-1, 1]"));
    assert_eq!(runs(&g, 0).len(), 1);
    let g = eval(&ctx, "PlotFunc[Sin[z], Equation[z, Range[0, 1]]]");
    assert_eq!(runs(&g, 0).len(), 1);
    assert_eq!(view_range(&g, Symbol::GL_X), read("Range[0, 1]"));
}

/// The 3D view settings (CAS-739, §13.3) after `gl_x`, `gl_y`, `gl_z`, in
/// argument order, as given: on a surface, a space curve and `frame_3d`;
/// `gl_ztick` on a 2D plot after its `gl_x`, `gl_y`; `gl_quaternion` not a
/// list of four reals and `gl_texture` not a string refused.
#[test]
fn z_view_settings() {
    let ctx = Context::new();
    let given = "Equation[GlZtick, 2], Equation[GlZAxisUnit, 3], \
                 Equation[GlZAxisColor, Red], Equation[GlZAxisName, \"h\"], \
                 Equation[GlQuaternion, List[1, 0, 0, Power[2, -1]]], \
                 Equation[GlTexture, \"t\"]";
    let settings = eval(&ctx, &format!("List[{given}]"));
    for input in [
        format!(
            "PlotFunc[Times[x, y], List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]], \
             Equation[XStep, 1], Equation[YStep, 1], {given}]"
        ),
        format!("PlotParam[List[Cos[t], Sin[t], t], Equation[t, Range[0, 1]], {given}]"),
        format!("Frame3d[{given}]"),
    ] {
        let g = eval(&ctx, &input);
        let view = graphic(&g).unwrap().view;
        assert_eq!(
            view_keys(&g)[..3],
            [Some(Symbol::GL_X), Some(Symbol::GL_Y), Some(Symbol::GL_Z)],
            "{input}"
        );
        assert_eq!(view[3..], *settings.args(), "{input}");
    }
    let g = eval(&ctx, "PlotFunc[Sin[x], x, Equation[GlZtick, 2]]");
    assert_eq!(
        view_keys(&g),
        [
            Some(Symbol::GL_X),
            Some(Symbol::GL_Y),
            Some(Symbol::GL_ZTICK)
        ]
    );
    for (input, why) in [
        (
            "PlotFunc[Sin[x], x, Equation[GlQuaternion, List[1, 0, 0]]]",
            "gl_quaternion should be a list of four reals",
        ),
        (
            "PlotFunc[Sin[x], x, Equation[GlQuaternion, List[1, 0, 0, y]]]",
            "gl_quaternion should be a list of four reals",
        ),
        (
            "PlotFunc[Sin[x], x, Equation[GlTexture, 5]]",
            "gl_texture should be a string",
        ),
    ] {
        refused(&ctx, input, why);
    }
}

/// Refusals: the caps (§16) before sampling, too narrow a window, an empty
/// range.
#[test]
fn surface_refusals() {
    let ctx = Context::new();
    let many = "too many samples (at most 16384 per surface)";
    // 1001^2 samples.
    refused(
        &ctx,
        "PlotFunc[Times[x, y], List[x, y], Equation[XStep, Power[100, -1]]]",
        many,
    );
    // Three surfaces of 121^2 = 14641: 43923 samples per call.
    refused(
        &ctx,
        "PlotFunc[List[x, y, Times[x, y]], List[Equation[x, Range[0, 1]], Equation[y, Range[0, 1]]], \
         Equation[XStep, Power[120, -1]]]",
        many,
    );
    refused(
        &ctx,
        "Plot3D[Times[x, y], Equation[x, Range[1, 1]], y]",
        "empty range",
    );
    // Two ulps of 1 over 10 steps: `x += dx` never moves.
    refused(
        &ctx,
        "Plot3D[Times[x, y], Equation[x, Range[1, Plus[1, Power[2, -51]]]], y, Equation[NStep, 100]]",
        "too narrow for the step",
    );
}

/// The interrupt's error, never a partial surface.
#[test]
fn surface_interrupted() {
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    interrupt.interrupt();
    let e = read("Plot3D[Times[x, y], x, y]");
    assert_eq!(ctx.eval(&e), Err(EvalError::Interrupted));
    interrupt.reset();
    assert!(graphic(&ctx.eval(&e).unwrap()).is_some());
}

/// C0118: plot3d nested 30 deep is refused at each level, under 2 s; at
/// depth 1 a held plot head in `f` still answers.
#[test]
fn surface_nesting() {
    let mut text = String::from("x");
    for _ in 0..30 {
        text = format!("Plot3D[{text}]");
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let (found, _) = ctx.eval_with(&e, &EvalOptions::default());
    let elapsed = start.elapsed();
    assert_eq!(found.unwrap().head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
    let g = eval(
        &ctx,
        "Plot3D[Plot3D[], x, y, Equation[XStep, 1], Equation[YStep, 1]]",
    );
    assert_eq!(g.head().and_then(Expr::as_symbol), Some(Symbol::GRAPHIC));
}

/// A surface's `holes` as cells `(i, j)`, checked flat and ascending
/// row-major.
fn cells(g: &Expr) -> Vec<(i64, i64)> {
    let flat: Vec<i64> = surface(g).args()[4]
        .args()
        .iter()
        .map(|n| n.as_i64().expect("an index"))
        .collect();
    assert_eq!(flat.len() % 2, 0, "{flat:?}");
    let out: Vec<(i64, i64)> = flat.chunks(2).map(|c| (c[0], c[1])).collect();
    assert!(out.windows(2).all(|w| w[0] < w[1]), "{out:?}");
    out
}

/// The cell rules (§14.3 rules 2 and 3), by hand: 1/x + y's `Null` row drops
/// its 4 cells unlisted; sign(x)*y with xstep 0.5 breaks every edge beside x
/// = 0 off y = 0 (each cell there has an end at y = ±1, s3d2.cas:19); x*y
/// none; 1/(x*y) the cells touching row or column 13 (-2.78e-16, finite:
/// the end values ~3.6e15/|y| against a view about 1.5e16 high); tan(x) + y
/// the rows holding ±π/2 (2 and 23 of 26 on -2 .. 2), as does the parametric
/// form's `Z` (rows 0 and 7 of 8 by ustep 0.5); a wide steep continuous
/// surface (exp(x)*y on -10 .. 10) keeps every cell.
#[test]
fn surface_cells() {
    let ctx = Context::new();
    let unit = "List[Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]]";
    let g = eval(
        &ctx,
        &format!("PlotFunc[Plus[Power[x, -1], y], {unit}, Equation[XStep, 1], Equation[YStep, 1]]"),
    );
    assert!(cells(&g).is_empty());
    let g = eval(
        &ctx,
        &format!(
            "PlotFunc[Times[Sign[x], y], {unit}, Equation[XStep, Power[2, -1]], Equation[YStep, 1]]"
        ),
    );
    assert_eq!(shape_of(&grid(&g)), (5, vec![3; 5]));
    assert_eq!(cells(&g), [(1, 0), (1, 1), (2, 0), (2, 1)]);
    let g = eval(&ctx, &format!("PlotFunc[Times[x, y], {unit}]"));
    assert!(cells(&g).is_empty());
    let g = eval(
        &ctx,
        "Plot3D[Power[Times[x, y], -1], Equation[x, Range[-1, 1]], Equation[y, Range[-1, 1]]]",
    );
    assert!(grid(&g).iter().flatten().all(Option::is_some));
    let near = |k: i64| k == 12 || k == 13;
    let want: Vec<(i64, i64)> = (0..26)
        .flat_map(|i| (0..26).map(move |j| (i, j)))
        .filter(|&(i, j)| near(i) || near(j))
        .collect();
    assert_eq!(want.len(), 100);
    assert_eq!(cells(&g), want);
    let g = eval(
        &ctx,
        "Plot3D[Plus[Tan[x], y], Equation[x, Range[-2, 2]], Equation[y, Range[-1, 1]]]",
    );
    let want: Vec<(i64, i64)> = [2, 23]
        .into_iter()
        .flat_map(|i| (0..26).map(move |j| (i, j)))
        .collect();
    assert_eq!(cells(&g), want);
    let g = eval(
        &ctx,
        "Plot3D[List[u, v, Tan[u]], Equation[u, Range[-2, 2]], Equation[v, Range[0, 1]], \
         Equation[UStep, Power[2, -1]], Equation[VStep, Power[2, -1]]]",
    );
    assert_eq!(shape_of(&grid(&g)), (9, vec![3; 9]));
    assert_eq!(cells(&g), [(0, 0), (0, 1), (7, 0), (7, 1)]);
    let g = eval(
        &ctx,
        "Plot3D[Times[Exp[x], y], Equation[x, Range[-10, 10]], Equation[y, Range[-1, 1]]]",
    );
    assert!(cells(&g).is_empty());
}

/// The budget (§14.3 rule 4): tan(x) + y on 128x128 spends 32768 by cell
/// (85, 99) (509 on row 0, 382 a row, 255 on the dropped row 13), so the
/// pole at row 113 takes the sample rule only; the same answer twice. On
/// 61x61 both poles' rows (6 and 53) are listed.
#[test]
fn surface_budget() {
    let ctx = Context::new();
    let at = |n: i64| {
        eval(
            &ctx,
            &format!(
                "Plot3D[Plus[Tan[x], y], Equation[x, Range[-2, 2]], Equation[y, Range[0, 1]], \
                 Equation[NStep, {n}]]"
            ),
        )
    };
    let g = at(16129);
    assert_eq!(shape_of(&grid(&g)), (128, vec![128; 128]));
    let want: Vec<(i64, i64)> = (0..127).map(|j| (13, j)).collect();
    assert_eq!(cells(&g), want);
    assert_eq!(at(16129), g);
    let want: Vec<(i64, i64)> = [6, 53]
        .into_iter()
        .flat_map(|i| (0..60).map(move |j| (i, j)))
        .collect();
    assert_eq!(cells(&at(3600)), want);
}

/// The hole pass directly: the interrupt's error from its first enclosure;
/// 5 enclosures for a held cell (4 edges, its interior), none for a cell
/// with a `Null` corner; 1/x across 0 breaks its edges, and a budget that
/// cannot pay the cell's tests leaves it to the sample rule.
#[test]
fn surface_cells_pass() {
    use super::surface::{Cells, Sample};
    use crate::eval::Eval;
    use cas_num::ball::{Ball, Float};
    let ball = |v: f64| Ball::exact(Float::from_f64(v).unwrap());
    let (x, y) = (read("x"), read("y"));
    let rows = |f: fn(f64, f64) -> f64, us: &[f64], vs: &[f64]| -> Vec<Vec<Sample>> {
        us.iter()
            .map(|&u| {
                vs.iter()
                    .map(|&v| Some([ball(u), ball(v), ball(f(u, v))]))
                    .collect()
            })
            .collect()
    };
    let mut ctx = Context::new();
    let interrupt = Interrupt::new();
    ctx.set_interrupt(interrupt.clone());
    let (f, g) = (read("Times[x, y]"), read("Power[x, -1]"));
    let held = rows(|u, v| u * v, &[0.0, 1.0], &[0.0, 1.0]);
    let pass = |f, rows| Cells {
        f,
        parametric: false,
        u: &x,
        v: &y,
        us: &[0.0, 1.0],
        vs: &[0.0, 1.0],
        rows,
        narrow: [1.0 / 64.0; 3],
    };
    interrupt.interrupt();
    let mut ev = Eval::new(&ctx, ctx.limits().recursion);
    let mut budget = 100;
    assert_eq!(
        pass(&f, &held).holes(&mut ev, &mut budget),
        Err(EvalError::Interrupted)
    );
    interrupt.reset();
    let mut budget = 100;
    assert_eq!(pass(&f, &held).holes(&mut ev, &mut budget), Ok(vec![]));
    assert_eq!(budget, 95);
    let mut null = held.clone();
    null[1][1] = None;
    assert_eq!(pass(&f, &null).holes(&mut ev, &mut budget), Ok(vec![]));
    assert_eq!(budget, 95);
    let pole = rows(|u, _| 1.0 / u, &[-1.0, 1.0], &[0.0, 1.0]);
    let across = Cells {
        us: &[-1.0, 1.0],
        ..pass(&g, &pole)
    };
    for (spend, want) in [(4, vec![(0, 0)]), (3, vec![]), (0, vec![])] {
        let mut budget = spend;
        assert_eq!(across.holes(&mut ev, &mut budget), Ok(want), "{spend}");
        assert_eq!(budget, 0, "{spend}");
    }
}

// Space curves, plotparam's surfaces and the 3D frame (CAS-738, CAS-DOC-63
// §13.2, §14.1, §14.2): giac's answers, crates/cas-core/proto/plot/s3d2.out,
// and giac's f64 loops replayed in Python.

/// A space curve's runs, each sample `[x, y, z]` as doubles.
fn runs_3d(g: &Expr) -> Vec<Vec<[f64; 3]>> {
    let parts_of = graphic(g).unwrap_or_else(|| panic!("not a graphic: {g:?}"));
    assert_eq!(parts_of.items.len(), 1);
    let curve = &parts_of.items[0];
    assert_eq!(
        curve.head().and_then(Expr::as_symbol),
        Some(Symbol::GRAPHIC_CURVE_3D)
    );
    curve.args()[2]
        .args()
        .iter()
        .map(|run| {
            run.args()
                .iter()
                .map(|p| {
                    let c: Vec<f64> = p.args().iter().map(|c| parts(c).0).collect();
                    [c[0], c[1], c[2]]
                })
                .collect()
        })
        .collect()
}

/// plotparam's space curve under giac's loop (§14.2): `tstep = 1/4` and
/// `nstep = 4` give 5 samples over `0 .. 1`; word 56, legend `""`, the view
/// `{gl_x, gl_y, gl_z}`, a given `gl_z` kept, `color = red` 1.
#[test]
fn space_curve_uniform() {
    let ctx = Context::new();
    for step in ["Equation[TStep, Power[4, -1]]", "Equation[NStep, 4]"] {
        let g = eval(
            &ctx,
            &format!("PlotParam[List[Cos[t], Sin[t], t], Equation[t, Range[0, 1]], {step}]"),
        );
        let r = runs_3d(&g);
        assert_eq!(r.len(), 1, "{step}");
        let ts: Vec<f64> = r[0].iter().map(|p| p[2]).collect();
        assert_eq!(ts, [0.0, 0.25, 0.5, 0.75, 1.0], "{step}");
        for [x, y, t] in &r[0] {
            assert!(close(*x, t.cos()) && close(*y, t.sin()), "{step}");
        }
        let curve = &graphic(&g).unwrap().items[0];
        assert_eq!(curve.args()[0], Expr::from(56));
        assert_eq!(curve.args()[1].as_str(), Some(""));
        assert_eq!(
            view_keys(&g),
            [Some(Symbol::GL_X), Some(Symbol::GL_Y), Some(Symbol::GL_Z)]
        );
    }
    let g = eval(
        &ctx,
        "PlotParam[List[t, t, t], Equation[t, Range[0, 1]], Equation[NStep, 4], \
         Equation[GlZ, Range[-3, 3]], Equation[Color, Red]]",
    );
    assert_eq!(view_range(&g, Symbol::GL_Z), read("Range[-3, 3]"));
    assert_eq!(graphic(&g).unwrap().items[0].args()[0], Expr::from(1));
}

/// Breaks and drops (§14.2): `[t, t, 1/t]` under `tstep = 0.3` over `-1 ..
/// 1` splits between -0.1 and 0.2 on `z`; `[t, t, sqrt(t)]` drops `t < 0`.
#[test]
fn space_curve_breaks() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotParam[List[t, t, Power[t, -1]], Equation[t, Range[-1, 1]], \
         Equation[TStep, Times[3, Power[10, -1]]]]",
    );
    let r = runs_3d(&g);
    assert_eq!(r.iter().map(Vec::len).collect::<Vec<_>>(), [4, 4], "{r:?}");
    assert!(close(r[0][3][0], -0.1) && close(r[1][0][2], 5.0), "{r:?}");
    let g = eval(
        &ctx,
        "PlotParam[List[t, t, Sqrt[t]], Equation[t, Range[-1, 1]], Equation[NStep, 4]]",
    );
    let r = runs_3d(&g);
    let ts: Vec<Vec<f64>> = r
        .iter()
        .map(|run| run.iter().map(|p| p[0]).collect())
        .collect();
    assert_eq!(ts, [vec![0.0, 0.5, 1.0]]);
}

/// Without steps, plotparam's space curve is adaptive (one run of 101 to
/// 2001 samples; `t` and `-6 .. 6` by default), plot3d's takes giac's
/// `tstep = 0.1` (11 samples over `0 .. 1`, the last accumulated).
#[test]
fn space_curve_defaults() {
    let ctx = Context::new();
    let g = eval(&ctx, "PlotParam[List[Cos[t], Sin[t], t]]");
    let r = runs_3d(&g);
    assert_eq!(r.len(), 1);
    assert!((101..=2001).contains(&r[0].len()), "{}", r[0].len());
    assert_eq!(r[0][0][2], -6.0);
    let g = eval(&ctx, "PlotParam[List[t, t, t]]");
    assert_eq!(runs_3d(&g)[0].len(), 101);
    let g = eval(
        &ctx,
        "Plot3D[List[Cos[t], Sin[t], t], Equation[t, Range[0, 1]]]",
    );
    let r = runs_3d(&g);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].len(), 11);
    assert_eq!(r[0][10][2], 0.999_999_999_999_999_9);
    let g = eval(
        &ctx,
        "Plot3D[List[Cos[t], Sin[t], t], Equation[t, Range[0, 1]], Equation[TStep, Power[4, -1]]]",
    );
    assert_eq!(runs_3d(&g)[0].len(), 5);
}

/// plotparam's surfaces (§14.1): `[u = a .. b, v = c .. d]` or `[u, v]`,
/// default steps `(b - a)/sqrt(401)`: 21x21, the last `v` on `0 .. 1`
/// 0.998752338878 (stats2.cas:21); `ustep = vstep = 1/2` 3x3; `[u, v]` on
/// the default `-6 .. 6`.
#[test]
fn plotparam_surfaces() {
    let ctx = Context::new();
    let g = eval(
        &ctx,
        "PlotParam[List[u, v, Plus[u, v]], List[Equation[u, Range[0, 1]], Equation[v, Range[0, 1]]]]",
    );
    let rows = grid(&g);
    assert_eq!(shape_of(&rows), (21, vec![21; 21]));
    assert_eq!(rows[0][20].unwrap()[1], 0.998_752_338_877_844_3);
    assert_eq!(surface(&g).args()[2], read("List[List[0, 1], List[0, 1]]"));
    let g = eval(
        &ctx,
        "PlotParam[List[u, v, Times[u, v]], List[Equation[u, Range[0, 1]], Equation[v, Range[0, 1]]], \
         Equation[UStep, Power[2, -1]], Equation[VStep, Power[2, -1]]]",
    );
    assert_eq!(shape_of(&grid(&g)), (3, vec![3; 3]));
    let g = eval(&ctx, "PlotParam[List[u, v, Times[u, v]], List[u, v]]");
    assert_eq!(shape_of(&grid(&g)), (21, vec![21; 21]));
    assert_eq!(
        surface(&g).args()[2],
        read("List[List[-6, 6], List[-6, 6]]")
    );
}

/// `frame_3d` and the 3D unit vectors (s3d2.out:1-4): per axis a segment
/// (56) and a vector (131073, 131074, 131076; "x", "y", "z") from the
/// origin to the unit point; one vector (56, "") each; the view -0.1 .. 1.1
/// on every axis; options read, arguments refused.
#[test]
fn frame_3d() {
    let ctx = Context::new();
    let g = eval(&ctx, "Frame3d[]");
    let expected = read(
        "List[GraphicSegment3D[56, \"\", List[0, 0, 0], List[1, 0, 0]], \
         GraphicVector3D[131073, \"x\", List[0, 0, 0], List[1, 0, 0]], \
         GraphicSegment3D[56, \"\", List[0, 0, 0], List[0, 1, 0]], \
         GraphicVector3D[131074, \"y\", List[0, 0, 0], List[0, 1, 0]], \
         GraphicSegment3D[56, \"\", List[0, 0, 0], List[0, 0, 1]], \
         GraphicVector3D[131076, \"z\", List[0, 0, 0], List[0, 0, 1]]]",
    );
    assert_eq!(graphic(&g).unwrap().items, expected.args());
    assert_eq!(
        view_keys(&g),
        [Some(Symbol::GL_X), Some(Symbol::GL_Y), Some(Symbol::GL_Z)]
    );
    for s in [Symbol::GL_X, Symbol::GL_Y, Symbol::GL_Z] {
        let r = view_range(&g, s);
        assert_eq!(
            (parts(&r.args()[0]).0, parts(&r.args()[1]).0),
            (-0.1, 1.1),
            "{s:?}"
        );
    }
    for (input, end) in [
        ("Ox3dUnitVector[]", "List[1, 0, 0]"),
        ("Oy3dUnitVector[]", "List[0, 1, 0]"),
        ("Oz3dUnitVector[]", "List[0, 0, 1]"),
    ] {
        let g = eval(&ctx, input);
        let expected = read(&format!(
            "List[GraphicVector3D[56, \"\", List[0, 0, 0], {end}]]"
        ));
        assert_eq!(graphic(&g).unwrap().items, expected.args(), "{input}");
    }
    let g = eval(&ctx, "Ox3dUnitVector[Equation[Color, Red]]");
    assert_eq!(graphic(&g).unwrap().items[0].args()[0], Expr::from(1));
    let g = eval(&ctx, "Frame3d[Equation[GlZ, Range[-2, 2]]]");
    assert_eq!(view_range(&g, Symbol::GL_Z), read("Range[-2, 2]"));
    refused(&ctx, "Frame3d[1]", "invalid argument");
    refused(&ctx, "Oz3dUnitVector[x]", "invalid argument");
}
