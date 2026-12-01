//! Tests of the function plots (CAS-721, CAS-DOC-63 §1, §2, §5): the
//! graphic's shape, giac's uniform samples under `xstep` and `nstep`
//! (expected abscissas from giac's answers, crates/cas-core/proto/plot and
//! .run/2.6/probes), the breaks, the caps, the interrupt and nesting.

use super::graphic;
use crate::{Context, EvalError, EvalOptions, Expr, Interrupt, Symbol, View};

fn read(text: &str) -> Expr {
    Expr::parse_full_form(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

fn eval(ctx: &Context, text: &str) -> Expr {
    ctx.eval(&read(text))
        .unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// A sample's parts as doubles: `(re, im)`.
fn parts(z: &Expr) -> (f64, f64) {
    match z.view() {
        View::Ball(b) => (b.mid().to_f64(), 0.0),
        View::ComplexBall(z) => (z.re().mid().to_f64(), z.im().mid().to_f64()),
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
