//! Tests of `Integrate` (CAS-194 to CAS-199): giac's antiderivatives,
//! compared as values once evaluated; the heuristics, by derivatives at
//! points; definite integrals, by value, and the improper ones that stay
//! with their warnings; what stays; the trace and its verification; and a
//! proptest that the derivative of a polynomial's antiderivative is the
//! polynomial.

use proptest::prelude::*;

use crate::trace::{EvalOptions, Step, StepKind, Trace, TraceLevel};
use crate::{Context, Expr, Symbol, Warning};

fn read(text: &str) -> Expr {
    Expr::parse_full_form(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

/// Whether `a` and `b`, evaluated, are the same expression, or rational
/// functions of their generators whose difference is 0.
fn same(ctx: &Context, a: &Expr, b: &Expr) -> bool {
    if a == b {
        return true;
    }
    let difference = Expr::call(Symbol::TOGETHER, [a.clone() - b.clone()]);
    ctx.eval(&difference) == Ok(Expr::from(0))
}

/// `(input, expected)`, both evaluated: the same value.
fn check(cases: &[(&str, &str)]) {
    let ctx = Context::new();
    let mut wrong = Vec::new();
    for (input, expected) in cases {
        let found = ctx
            .eval(&read(input))
            .unwrap_or_else(|e| panic!("{input}: {e}"));
        let expected = ctx.eval(&read(expected)).unwrap();
        if !same(&ctx, &found, &expected) {
            wrong.push(format!("{input}: {found:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One argument: the variable is `x`, as giac's `int(f)` (CAS-578).
#[test]
fn in_x_by_default() {
    check(&[
        ("Integrate[x]", "Times[1/2, Power[x, 2]]"),
        ("Integrate[Sin[x]]", "Times[-1, Cos[x]]"),
        ("Integrate[y]", "Times[x, y]"),
        ("Preval[Integrate[x], 0, 1]", "1/2"),
    ]);
}

/// giac's answers (CAS-DOC-9 §2), as values.
#[test]
fn antiderivatives() {
    check(&[
        // integrate(x^2,x) = x^3/3.
        ("Integrate[Power[x, 2], x]", "Times[1/3, Power[x, 3]]"),
        // 3*x^3/3+2*x^2/2+x.
        (
            "Integrate[Plus[Times[3, Power[x, 2]], Times[2, x], 1], x]",
            "Plus[x, Power[x, 2], Power[x, 3]]",
        ),
        // ln(abs(x)) and -1/x.
        ("Integrate[Power[x, -1], x]", "Log[Abs[x]]"),
        ("Integrate[Power[x, -2], x]", "Times[-1, Power[x, -1]]"),
        // x^(n+1)/(n+1), even for a symbolic n.
        (
            "Integrate[Power[x, n], x]",
            "Times[Power[x, Plus[n, 1]], Power[Plus[n, 1], -1]]",
        ),
        // 3*x^(1/3)*x/4.
        ("Integrate[Power[x, 1/3], x]", "Times[3/4, Power[x, 4/3]]"),
        // a*x^2/2, and constants.
        ("Integrate[Times[a, x], x]", "Times[1/2, a, Power[x, 2]]"),
        ("Integrate[c, x]", "Times[c, x]"),
        ("Integrate[3, x]", "Times[3, x]"),
        ("Integrate[x, x]", "Times[1/2, Power[x, 2]]"),
        (
            "Integrate[Times[x, Power[Plus[y, 1], -1]], x]",
            "Times[1/2, Power[x, 2], Power[Plus[1, y], -1]]",
        ),
        // x^2/2+integrate(f(x),x), and a product that stays whole.
        (
            "Integrate[Plus[x, f[x]], x]",
            "Plus[Times[1/2, Power[x, 2]], Integrate[f[x], x]]",
        ),
        (
            "Integrate[Plus[x, Times[2, f[x]]], x]",
            "Plus[Times[1/2, Power[x, 2]], Integrate[Times[2, f[x]], x]]",
        ),
        // [1/2*x^2,1/3*x^3].
        (
            "Integrate[List[x, Power[x, 2]], x]",
            "List[Times[1/2, Power[x, 2]], Times[1/3, Power[x, 3]]]",
        ),
        // A power of a linear form, as giac: (x+1)^3/3; polynomials that
        // are not expanded.
        (
            "Integrate[Power[Plus[x, 1], 2], x]",
            "Times[1/3, Power[Plus[1, x], 3]]",
        ),
        (
            "Integrate[Times[x, Plus[x, y]], x]",
            "Plus[Times[1/3, Power[x, 3]], Times[1/2, Power[x, 2], y]]",
        ),
        (
            "Integrate[Times[Plus[x, 1], Plus[x, -1], Power[Plus[y, 2], -1]], x]",
            "Times[Plus[Times[1/3, Power[x, 3]], Times[-1, x]], Power[Plus[y, 2], -1]]",
        ),
        // Gaussian coefficients.
        (
            "Integrate[Times[Complex[0, 1], Power[x, 3]], x]",
            "Times[Complex[0, 1/4], Power[x, 4]]",
        ),
        // Definite integrals of polynomials: integrate(x^2,x,0,1) = 1/3.
        ("Integrate[Power[x, 2], x, 0, 1]", "1/3"),
        ("Integrate[Power[x, 2], List[x, 0, 1]]", "1/3"),
        (
            "Integrate[Plus[x, 1], x, a, b]",
            "Plus[Times[1/2, Power[b, 2]], b, Times[-1/2, Power[a, 2]], Times[-1, a]]",
        ),
        ("Integrate[Power[Plus[x, 1], 2], x, -1, 2]", "9"),
    ]);
}

/// giac's answers at linear arguments (CAS-DOC-9 §4, CAS-195), as values.
#[test]
fn the_table_at_linear_arguments() {
    check(&[
        // exp(x), exp(2*x+1)/2, -exp(-x), exp(a*x)/a, and E^x.
        ("Integrate[Exp[x], x]", "Exp[x]"),
        (
            "Integrate[Exp[Plus[Times[2, x], 1]], x]",
            "Times[1/2, Exp[Plus[1, Times[2, x]]]]",
        ),
        (
            "Integrate[Exp[Times[-1, x]], x]",
            "Times[-1, Exp[Times[-1, x]]]",
        ),
        (
            "Integrate[Exp[Times[a, x]], x]",
            "Times[Power[a, -1], Exp[Times[a, x]]]",
        ),
        ("Integrate[Power[E, x], x]", "Power[E, x]"),
        // 1/ln(2)*2^x, and 3^(2x)/(2 ln 3).
        (
            "Integrate[Power[2, x], x]",
            "Times[Power[2, x], Power[Log[2], -1]]",
        ),
        (
            "Integrate[Power[3, Times[2, x]], x]",
            "Times[1/2, Power[3, Times[2, x]], Power[Log[3], -1]]",
        ),
        // -cos(x), sin(3*x)/3, -cos(a*x+b)/a, 2*sin(x/2).
        ("Integrate[Sin[x], x]", "Times[-1, Cos[x]]"),
        (
            "Integrate[Cos[Times[3, x]], x]",
            "Times[1/3, Sin[Times[3, x]]]",
        ),
        (
            "Integrate[Sin[Plus[Times[a, x], b]], x]",
            "Times[-1, Power[a, -1], Cos[Plus[b, Times[a, x]]]]",
        ),
        (
            "Integrate[Cos[Times[1/2, x]], x]",
            "Times[2, Sin[Times[1/2, x]]]",
        ),
        // -ln(abs(cos(x))) and -ln(abs(cos(2*x)))/2.
        ("Integrate[Tan[x], x]", "Times[-1, Log[Abs[Cos[x]]]]"),
        (
            "Integrate[Tan[Times[2, x]], x]",
            "Times[-1/2, Log[Abs[Cos[Times[2, x]]]]]",
        ),
        // x*ln(x)-x and (-2*x-1+(2*x+1)*ln(2*x+1))/2.
        (
            "Integrate[Log[x], x]",
            "Plus[Times[-1, x], Times[x, Log[x]]]",
        ),
        (
            "Integrate[Log[Plus[Times[2, x], 1]], x]",
            "Times[1/2, Plus[-1, Times[-2, x], Times[Plus[1, Times[2, x]], Log[Plus[1, Times[2, x]]]]]]",
        ),
        // Powers of linear forms: 1/2*ln(abs(2*x+3)), ln(abs(x+a)),
        // -(2*x+1)^-2/4, sqrt(2*x+1)*(2*x+1)/3.
        (
            "Integrate[Power[Plus[Times[2, x], 3], -1], x]",
            "Times[1/2, Log[Abs[Plus[3, Times[2, x]]]]]",
        ),
        (
            "Integrate[Power[Plus[x, a], -1], x]",
            "Log[Abs[Plus[a, x]]]",
        ),
        (
            "Integrate[Power[Plus[Times[2, x], 1], -3], x]",
            "Times[-1/4, Power[Plus[1, Times[2, x]], -2]]",
        ),
        (
            "Integrate[Power[Plus[Times[2, x], 1], 1/2], x]",
            "Times[1/3, Power[Plus[1, Times[2, x]], 3/2]]",
        ),
        // asin(x), 1/2*asin(2*x), asin(1/2*x).
        (
            "Integrate[Power[Plus[1, Times[-1, Power[x, 2]]], -1/2], x]",
            "ArcSin[x]",
        ),
        (
            "Integrate[Power[Plus[1, Times[-4, Power[x, 2]]], -1/2], x]",
            "Times[1/2, ArcSin[Times[2, x]]]",
        ),
        (
            "Integrate[Power[Plus[4, Times[-1, Power[x, 2]]], -1/2], x]",
            "ArcSin[Times[1/2, x]]",
        ),
        // atan(x), 1/2*atan(2*x+1), and atan(2x)/2 for 1/(1+4x^2).
        ("Integrate[Power[Plus[1, Power[x, 2]], -1], x]", "ArcTan[x]"),
        (
            "Integrate[Power[Plus[1, Power[Plus[Times[2, x], 1], 2]], -1], x]",
            "Times[1/2, ArcTan[Plus[1, Times[2, x]]]]",
        ),
        (
            "Integrate[Power[Plus[1, Times[4, Power[x, 2]]], -1], x]",
            "Times[1/2, ArcTan[Times[2, x]]]",
        ),
        // With a constant factor.
        ("Integrate[Times[3, Cos[x]], x]", "Times[3, Sin[x]]"),
    ]);
}

/// giac's answers for rational functions with rational residues (CAS-196),
/// as values; an arctangent where what is left meets the table.
#[test]
fn rational_functions() {
    check(&[
        // 1/2*ln(abs(x-1))-1/2*ln(abs(x+1)).
        (
            "Integrate[Power[Plus[-1, Power[x, 2]], -1], x]",
            "Plus[Times[1/2, Log[Abs[Plus[-1, x]]]], Times[-1/2, Log[Abs[Plus[1, x]]]]]",
        ),
        // 1/2*ln(x^2+1): no real root, no absolute value.
        (
            "Integrate[Times[x, Power[Plus[1, Power[x, 2]], -1]], x]",
            "Times[1/2, Log[Plus[1, Power[x, 2]]]]",
        ),
        // ln(abs(x))-ln(abs(x+1))+1/(x+1).
        (
            "Integrate[Times[Power[x, -1], Power[Plus[1, x], -2]], x]",
            "Plus[Log[Abs[x]], Times[-1, Log[Abs[Plus[1, x]]]], Power[Plus[1, x], -1]]",
        ),
        // -1/x-ln(abs(x))+ln(abs(x+1)).
        (
            "Integrate[Times[Power[x, -2], Power[Plus[1, x], -1]], x]",
            "Plus[Times[-1, Power[x, -1]], Times[-1, Log[Abs[x]]], Log[Abs[Plus[1, x]]]]",
        ),
        // x/(2*(x^2+1))+1/2*atan(x): what Hermite's reduction leaves meets
        // the table.
        (
            "Integrate[Power[Plus[1, Power[x, 2]], -2], x]",
            "Plus[Times[1/2, x, Power[Plus[1, Power[x, 2]], -1]], Times[1/2, ArcTan[x]]]",
        ),
        // 1/4*ln(abs(x-1))-1/4*ln(abs(x+1))-1/2*atan(x).
        (
            "Integrate[Power[Plus[-1, Power[x, 4]], -1], x]",
            "Plus[Times[1/4, Log[Abs[Plus[-1, x]]]], Times[-1/4, Log[Abs[Plus[1, x]]]], Times[-1/2, ArcTan[x]]]",
        ),
        // (x^3+1)/(x-1): x^3/3+x^2/2+x+2*ln(abs(x-1)).
        (
            "Integrate[Times[Plus[1, Power[x, 3]], Power[Plus[-1, x], -1]], x]",
            "Plus[x, Times[1/2, Power[x, 2]], Times[1/3, Power[x, 3]], Times[2, Log[Abs[Plus[-1, x]]]]]",
        ),
        // x^3/(x^2+1): 1/2*(x^2-ln(x^2+1)).
        (
            "Integrate[Times[Power[x, 3], Power[Plus[1, Power[x, 2]], -1]], x]",
            "Plus[Times[1/2, Power[x, 2]], Times[-1/2, Log[Plus[1, Power[x, 2]]]]]",
        ),
        // (3*x^2+1)/(x^3+x): ln(abs(x^3+x)), one residue.
        (
            "Integrate[Times[Plus[1, Times[3, Power[x, 2]]], Power[Plus[x, Power[x, 3]], -1]], x]",
            "Log[Abs[Plus[x, Power[x, 3]]]]",
        ),
        // A residue's argument with fractions, as its primitive integer
        // multiple: 1/(2x - 1)/(x + 1).
        (
            "Integrate[Times[Power[Plus[-1, Times[2, x]], -1], Power[Plus[1, x], -1]], x]",
            "Plus[Times[1/3, Log[Abs[Plus[-1, Times[2, x]]]]], Times[-1/3, Log[Abs[Plus[1, x]]]]]",
        ),
    ]);
}

/// giac's answers for pairs of conjugate quadratic residues (CAS-197), as
/// values: real ones joined in one logarithm, complex ones as arctangents
/// of polynomials, each surd as `Power` writes it.
#[test]
fn quadratic_residues() {
    check(&[
        // 2/sqrt(3)*atan((2*x+1)/sqrt(3)).
        (
            "Integrate[Power[Plus[1, x, Power[x, 2]], -1], x]",
            "Times[2/3, Power[3, 1/2], ArcTan[Times[1/3, Power[3, 1/2], Plus[1, Times[2, x]]]]]",
        ),
        // 1/sqrt(5)*ln(abs((2*x-1-sqrt(5))/(2*x-1+sqrt(5)))).
        (
            "Integrate[Power[Plus[-1, Times[-1, x], Power[x, 2]], -1], x]",
            "Times[1/5, Power[5, 1/2], Log[Abs[Times[Plus[-1, Times[2, x], Times[-1, Power[5, 1/2]]], Power[Plus[-1, Times[2, x], Power[5, 1/2]], -1]]]]]",
        ),
        // sqrt(2)/4*ln(abs(x-sqrt(2)))-sqrt(2)/4*ln(abs(x+sqrt(2))), joined.
        (
            "Integrate[Power[Plus[-2, Power[x, 2]], -1], x]",
            "Times[1/4, Power[2, 1/2], Log[Abs[Times[Plus[x, Times[-1, Power[2, 1/2]]], Power[Plus[x, Power[2, 1/2]], -1]]]]]",
        ),
        // 1/2*atan(x^2).
        (
            "Integrate[Times[x, Power[Plus[1, Power[x, 4]], -1]], x]",
            "Times[1/2, ArcTan[Power[x, 2]]]",
        ),
        // ln(x^2+2*x+5)+1/2*atan((x+1)/2).
        (
            "Integrate[Times[Plus[3, Times[2, x]], Power[Plus[5, Times[2, x], Power[x, 2]], -1]], x]",
            "Plus[Log[Plus[5, Times[2, x], Power[x, 2]]], Times[1/2, ArcTan[Times[1/2, Plus[1, x]]]]]",
        ),
        // Bronstein's example [Bro05 §2.8]: R = 45796 (4t^2 + 1)^3,
        // atan(x)+atan(x^3)+atan((x^5-3*x^3+x)/2).
        (
            "Integrate[Times[Plus[6, Times[-3, Power[x, 2]], Power[x, 4]], Power[Plus[4, Times[5, Power[x, 2]], Times[-5, Power[x, 4]], Power[x, 6]], -1]], x]",
            "Plus[ArcTan[x], ArcTan[Power[x, 3]], ArcTan[Times[1/2, Plus[x, Times[-3, Power[x, 3]], Power[x, 5]]]]]",
        ),
        // Real residues ±√2 at the complex roots of x^4 - 2x^2 + 9: no
        // absolute value, as giac's sqrt(2)*ln(x^2-2*sqrt(2)*x+3)-....
        (
            "Integrate[Times[Plus[-24, Times[8, Power[x, 2]]], Power[Plus[9, Times[-2, Power[x, 2]], Power[x, 4]], -1]], x]",
            "Times[Power[2, 1/2], Log[Times[Plus[3, Times[-2, Power[2, 1/2], x], Power[x, 2]], Power[Plus[3, Times[2, Power[2, 1/2], x], Power[x, 2]], -1]]]]",
        ),
    ]);
}

/// A rational function whose residues are not all rational or quadratic:
/// those integrate, the rest stays under `Integrate`, and the derivative is
/// the integrand (CAS-196, CAS-197).
#[test]
fn partial_rational_functions() {
    let ctx = Context::new();
    for input in [
        // 1/((x - 1)(x^3 - 2)): -ln|x - 1| and the rest over x^3 - 2.
        "Integrate[Power[Times[Plus[-1, x], Plus[-2, Power[x, 3]]], -1], x]",
        // A pair over x^2 + 1, residues (1 ± 2i)/10, and the rest.
        "Integrate[Power[Times[Plus[1, Power[x, 2]], Plus[-2, Power[x, 3]]], -1], x]",
    ] {
        let e = read(input);
        let found = ctx.eval(&e).unwrap();
        assert!(
            found.contains(&Expr::from(Symbol::LOG))
                || found.contains(&Expr::from(Symbol::ARC_TAN)),
            "{input}: {found:?}"
        );
        assert!(
            found.contains(&Expr::from(Symbol::INTEGRATE)),
            "{input}: {found:?}"
        );
        let derivative = ctx
            .eval(&Expr::call(Symbol::D, [found, Expr::symbol("x")]))
            .unwrap();
        assert!(
            same(&ctx, &derivative, &e.args()[0]),
            "{input}: {derivative:?}"
        );
    }
}

/// Whether `a` and `b` are the same, or numbers that `N` makes equal
/// balls: `Cos[0] - Cos[Pi]` stays as it is, and is 2. Not their
/// difference, a ball about 0 that `Equal` cannot tell from 0.
fn same_value(ctx: &Context, a: &Expr, b: &Expr) -> bool {
    if same(ctx, a, b) {
        return true;
    }
    let n = |e: &Expr| ctx.eval(&Expr::call(Symbol::N, [e.clone()]));
    let (Ok(a), Ok(b)) = (n(a), n(b)) else {
        return false;
    };
    ctx.eval(&Expr::call(Symbol::EQUAL, [a, b]))
        .is_ok_and(|t| t.as_symbol() == Some(Symbol::TRUE))
}

/// `(input, value)` in `ctx`: a definite integral that integrates, to the
/// same value, without a warning.
fn check_values(ctx: &Context, cases: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for (input, expected) in cases {
        let (found, report) = ctx.eval_with(&read(input), &EvalOptions::default());
        let found = found.unwrap_or_else(|e| panic!("{input}: {e}"));
        let expected = ctx.eval(&read(expected)).unwrap();
        if found.contains(&Expr::from(Symbol::INTEGRATE))
            || !same_value(ctx, &found, &expected)
            || !report.warnings.is_empty()
        {
            wrong.push(format!(
                "{input}: {found:?} {:?}, expected {expected:?}",
                report.warnings
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// giac's definite integrals (CAS-198): `F(b) − F(a)` where the integrand
/// is continuous between the bounds, rational or real numbers, symbols, or
/// a complex bound for an integrand continuous on the plane.
#[test]
fn definite_integrals() {
    let ctx = Context::new();
    check_values(
        &ctx,
        &[
            // ln(2), pi/4, pi/(3*sqrt(3)).
            ("Integrate[Power[x, -1], x, 1, 2]", "Log[2]"),
            (
                "Integrate[Power[Plus[1, Power[x, 2]], -1], x, 0, 1]",
                "Times[1/4, Pi]",
            ),
            (
                "Integrate[Power[Plus[1, Power[x, 2]], -1], List[x, 0, 1]]",
                "Times[1/4, Pi]",
            ),
            (
                "Integrate[Power[Plus[1, x, Power[x, 2]], -1], x, 0, 1]",
                "Times[1/9, Power[3, 1/2], Pi]",
            ),
            // 1/4*(-sqrt(2)*ln(sqrt(2)+1)+sqrt(2)*ln(sqrt(2)-1)): the pole
            // at sqrt(2) is past the bound.
            (
                "Integrate[Power[Plus[-2, Power[x, 2]], -1], x, 0, 1]",
                "Times[1/4, Power[2, 1/2], Plus[Log[Plus[-1, Power[2, 1/2]]], Times[-1, Log[Plus[1, Power[2, 1/2]]]]]]",
            ),
            // 1/18*sqrt(3)*pi+1/18*(sqrt(3)*pi+6*ln(2)).
            (
                "Integrate[Power[Plus[1, Power[x, 3]], -1], x, 0, 1]",
                "Plus[Times[1/9, Power[3, 1/2], Pi], Times[1/3, Log[2]]]",
            ),
            // The bounds the other way: -ln(2).
            ("Integrate[Power[x, -1], x, 2, 1]", "Times[-1, Log[2]]"),
            // Real numbers as bounds, and the table.
            ("Integrate[Sin[x], x, 0, Pi]", "2"),
            ("Integrate[Cos[x], x, 0, Times[1/2, Pi]]", "1"),
            ("Integrate[Exp[x], x, 0, 1]", "Plus[-1, E]"),
            (
                "Integrate[Power[x, 2], x, 0, Power[2, 1/2]]",
                "Times[2/3, Power[2, 1/2]]",
            ),
            ("Integrate[Power[x, -1], x, 1, E]", "1"),
            // sqrt(x) is continuous at 0, and so is its antiderivative.
            ("Integrate[Power[x, 1/2], x, 0, 1]", "2/3"),
            ("Integrate[Log[x], x, 1, 2]", "Plus[-1, Times[2, Log[2]]]"),
            ("Integrate[Tan[x], x, 0, 1]", "Times[-1, Log[Cos[1]]]"),
            (
                "Integrate[Power[Plus[1, Times[-1, Power[x, 2]]], -1/2], x, 0, 1/2]",
                "Times[1/6, Pi]",
            ),
            // A complex bound, for a polynomial.
            ("Integrate[x, x, 0, I]", "-1/2"),
            // Improper (CAS-207): infinite bounds, singular points at the
            // bounds, poles inside: 1, 1, pi, 2, -1, 1 and +infinity.
            ("Integrate[Exp[Times[-1, x]], x, 0, Infinity]", "1"),
            ("Integrate[Power[x, -2], x, 1, Infinity]", "1"),
            (
                "Integrate[Power[Plus[1, Power[x, 2]], -1], x, Times[-1, Infinity], Infinity]",
                "Pi",
            ),
            ("Integrate[Power[x, -1/2], x, 0, 1]", "2"),
            ("Integrate[Log[x], x, 0, 1]", "-1"),
            (
                "Integrate[Times[x, Exp[Times[-1, x]]], x, 0, Infinity]",
                "1",
            ),
            ("Integrate[Power[x, -2], x, -1, 1]", "Infinity"),
            ("Integrate[Power[x, -1], x, 1, Infinity]", "Infinity"),
            ("Integrate[Exp[x], x, 0, Infinity]", "Infinity"),
            // Symbolic bounds, where the integrand is continuous on the line.
            (
                "Integrate[x, x, a, b]",
                "Plus[Times[1/2, Power[b, 2]], Times[-1/2, Power[a, 2]]]",
            ),
            (
                "Integrate[Times[x, Power[Plus[1, Power[x, 2]], -1]], x, a, b]",
                "Plus[Times[1/2, Log[Plus[1, Power[b, 2]]]], Times[-1/2, Log[Plus[1, Power[a, 2]]]]]",
            ),
            (
                "Integrate[Exp[Times[2, x]], x, a, b]",
                "Plus[Times[1/2, Exp[Times[2, b]]], Times[-1/2, Exp[Times[2, a]]]]",
            ),
        ],
    );
    // An assumption bounds a symbolic bound: 1 - 1/a.
    let assumed = ctx.assuming(read("Greater[a, 1]"));
    check_values(
        &assumed,
        &[(
            "Integrate[Power[x, -2], x, 1, a]",
            "Plus[1, Times[-1, Power[a, -1]]]",
        )],
    );
}

/// Piecewise integrands (CAS-DOC-25 §5, CAS-316): split at the zeros of
/// the arguments of `Abs`, `Sign` and `HeavisideTheta` between the bounds,
/// linear or polynomial, rational or in radicals; infinite bounds; symbolic
/// zeros and bounds ordered by the assumptions.
#[test]
fn piecewise_integrals() {
    let ctx = Context::new();
    check_values(
        &ctx,
        &[
            ("Integrate[Abs[x], x, -1, 2]", "5/2"),
            ("Integrate[Abs[x], x, 2, -1]", "-5/2"),
            ("Integrate[Abs[x], x, 1, 2]", "3/2"),
            ("Integrate[Sign[x], x, -1, 2]", "1"),
            ("Integrate[HeavisideTheta[x], x, -1, 2]", "2"),
            ("Integrate[HeavisideTheta[Plus[x, -1]], x, 0, 3]", "2"),
            ("Integrate[Times[x, Abs[x]], x, -1, 1]", "0"),
            ("Integrate[Abs[Plus[1, Times[-2, x]]], x, 0, 1]", "1/2"),
            ("Integrate[Abs[Plus[-1, Power[x, 2]]], x, -2, 2]", "4"),
            (
                "Integrate[Abs[Plus[-2, Power[x, 2]]], x, 0, 2]",
                "Plus[-4/3, Times[8/3, Power[2, 1/2]]]",
            ),
            (
                "Integrate[Times[Sign[x], Cos[x]], x, Times[-1, Pi], Pi]",
                "0",
            ),
            (
                "Integrate[Times[Abs[x], Cos[x]], x, Times[-1, Pi], Pi]",
                "-4",
            ),
            (
                "Integrate[Exp[Times[-1, Abs[x]]], x, Times[-1, Infinity], Infinity]",
                "2",
            ),
            (
                "Integrate[Times[HeavisideTheta[x], Exp[Times[-1, x]]], x, Times[-1, Infinity], Infinity]",
                "1",
            ),
        ],
    );
    let between = ctx.assuming(read("And[Greater[c, 0], Less[c, 1]]"));
    check_values(
        &between,
        &[(
            "Integrate[Abs[Plus[x, Times[-1, c]]], x, 0, 1]",
            "Plus[Times[1/2, Power[c, 2]], Times[1/2, Power[Plus[1, Times[-1, c]], 2]]]",
        )],
    );
    let period = ctx.assuming(read("Greater[T, 0]"));
    check_values(
        &period,
        &[
            ("Integrate[Sign[x], x, Times[-1/2, T], Times[1/2, T]]", "0"),
            (
                "Integrate[Abs[x], x, Times[-1/2, T], Times[1/2, T]]",
                "Times[1/4, Power[T, 2]]",
            ),
        ],
    );
    // An unknown order (c and 0), a cubic factor with a real root, and a
    // complex zero leave the integral.
    for input in [
        "Integrate[Abs[Plus[x, Times[-1, c]]], x, 0, 1]",
        "Integrate[Abs[Plus[-2, Power[x, 3]]], x, 0, 2]",
        "Integrate[Abs[Plus[x, I]], x, 0, 1]",
    ] {
        let e = read(input);
        let found = ctx.eval(&e).unwrap();
        assert_eq!(found.head(), e.head(), "{input}: {found:?}");
    }
}

/// Piecewise integrands with sines and cosines of linear arguments
/// (CAS-DOC-25 §5, CAS-317): `|sin x|` over a period, the rectified
/// sine's coefficients, a zero inside at `π`, a phase.
#[test]
fn periodic_switches() {
    let ctx = Context::new();
    check_values(
        &ctx,
        &[
            ("Integrate[Abs[Sin[x]], x, 0, Times[2, Pi]]", "4"),
            ("Integrate[Abs[Sin[x]], x, Times[-1, Pi], Pi]", "4"),
            ("Integrate[Abs[Cos[x]], x, 0, Pi]", "2"),
            ("Integrate[Sign[Sin[x]], x, 0, Times[2, Pi]]", "0"),
            ("Integrate[Abs[Sin[x]], x, 0, 4]", "Plus[3, Cos[4]]"),
            (
                "Integrate[HeavisideTheta[Sin[x]], x, 0, Times[3, Pi]]",
                "Times[2, Pi]",
            ),
            (
                "Integrate[Times[Abs[Sin[x]], Cos[Times[2, x]]], x, Times[-1, Pi], Pi]",
                "-4/3",
            ),
            ("Integrate[Abs[Sin[Times[2, x]]], x, 0, Pi]", "2"),
            (
                "Integrate[Abs[Cos[Plus[x, Times[1/3, Pi]]]], x, 0, Pi]",
                "2",
            ),
        ],
    );
    for input in [
        "Integrate[Abs[Sin[x]], x, 0, a]",
        "Integrate[Abs[Sin[Times[a, x]]], x, 0, 1]",
    ] {
        let e = read(input);
        let found = ctx.eval(&e).unwrap();
        assert_eq!(found.head(), e.head(), "{input}: {found:?}");
    }
}

/// What stays of improper integrals and those not shown proper, each with
/// its warning: parts diverging to both signs, where giac answers the
/// principal value; poles inside that are not split; bounds that may lie
/// on either side of a pole (CAS-198, CAS-207).
#[test]
fn improper_integrals_stay() {
    let ctx = Context::new();
    let unbounded = "an improper integral: the integrand is unbounded between the bounds";
    let unknown = "the integrand is not shown continuous between the bounds";
    let both_signs = "an improper integral whose parts diverge, or whose limits are not found";
    for (input, message) in [
        // giac's principal value 0.
        ("Integrate[Power[x, -1], x, -1, 1]", both_signs),
        ("Integrate[Power[Plus[-1, x], -1], x, 0, 2]", both_signs),
        // A pole inside at sqrt(2) is not split; tan has one at pi/2.
        (
            "Integrate[Power[Plus[-2, Power[x, 2]], -1], x, 0, 2]",
            unbounded,
        ),
        ("Integrate[Tan[x], x, 0, 2]", unbounded),
        // Where the bounds may lie on either side of the pole.
        ("Integrate[Power[x, -1], x, a, b]", unknown),
        ("Integrate[Power[x, -2], x, 1, a]", unknown),
        // A complex bound and a pole.
        ("Integrate[Power[x, -1], x, 1, I]", unknown),
        // A pole at the bound sqrt(2), which balls cannot tell apart.
        (
            "Integrate[Power[Plus[-2, Power[x, 2]], -1], x, 0, Power[2, 1/2]]",
            unknown,
        ),
        (
            "Integrate[x, x, 0, ComplexInfinity]",
            "an infinite bound without a sign",
        ),
    ] {
        let e = read(input);
        let (found, report) = ctx.eval_with(&e, &EvalOptions::default());
        let found = found.unwrap();
        assert_eq!(found.head(), e.head(), "{input}: {found:?}");
        assert_eq!(found.args().len(), e.args().len(), "{input}: {found:?}");
        let messages: Vec<String> = report.warnings.iter().map(Warning::to_string).collect();
        assert!(
            messages.iter().any(|m| m.starts_with(message)),
            "{input}: {messages:?}"
        );
    }
}

/// Whether `D[found, x]` and `f` have the same values at three points, by
/// [`same_value`]: trigonometric identities are beyond `Together`.
fn derivative_agrees(ctx: &Context, f: &Expr, found: &Expr) -> bool {
    let x = Expr::symbol("x");
    let Ok(derivative) = ctx.eval(&Expr::call(Symbol::D, [found.clone(), x.clone()])) else {
        return false;
    };
    [(3, 7), (5, 2), (-4, 3)].into_iter().all(|(p, q)| {
        let point = [(x.clone(), Expr::from(p) / Expr::from(q))];
        let (d, f) = (derivative.substitute(&point), f.substitute(&point));
        match (ctx.eval(&d), ctx.eval(&f)) {
            (Ok(d), Ok(f)) => same_value(ctx, &d, &f),
            _ => false,
        }
    })
}

/// An exponential times a sine or cosine at resonance, `α² + γ² = 0`
/// (CAS-DOC-25 §6, CAS-318), where the two-term formula divided by 0:
/// definite integrals by value, antiderivatives by their derivatives.
#[test]
fn resonance() {
    let ctx = Context::new();
    check_values(
        &ctx,
        &[
            (
                "Integrate[Times[Exp[Times[I, x]], Cos[x]], x, 0, Times[2, Pi]]",
                "Pi",
            ),
            (
                "Integrate[Times[Exp[Times[I, x]], Sin[x]], x, 0, Times[2, Pi]]",
                "Times[I, Pi]",
            ),
            (
                "Integrate[Times[Power[E, Times[-1, I, x]], Cos[x]], x, 0, Pi]",
                "Times[1/2, Pi]",
            ),
        ],
    );
    let mut wrong = Vec::new();
    for f in [
        "Times[Exp[Times[I, x]], Cos[x]]",
        "Times[Exp[Times[Complex[0, -2], x]], Sin[Times[2, x]]]",
        "Times[Exp[Plus[1, Times[I, x]]], Cos[Plus[x, 2]]]",
    ] {
        let f = read(f);
        let found = ctx
            .eval(&Expr::call(
                Symbol::INTEGRATE,
                [f.clone(), Expr::symbol("x")],
            ))
            .unwrap();
        if found.contains(&Expr::from(Symbol::INTEGRATE)) || !derivative_agrees(&ctx, &f, &found) {
            wrong.push(format!("{f:?}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The heuristics of CAS-199, on giac's cases: what integrates whole, its
/// derivative the integrand at three points; giac's forms where they are
/// this CAS's.
#[test]
fn heuristics() {
    let ctx = Context::new();
    let mut wrong = Vec::new();
    for input in [
        // Derivative-divides: exp(x^2), ln|ln x| (giac's ln(ln(x))),
        // exp(sin(x)), sqrt(x^2+1)*(x^2+1)/3, ln(x)^2/2, -cos(x)^3/3,
        // 2*exp(sqrt(x)), sin(ln(x)).
        "Integrate[Times[2, x, Exp[Power[x, 2]]], x]",
        "Integrate[Power[Times[x, Log[x]], -1], x]",
        "Integrate[Times[Cos[x], Exp[Sin[x]]], x]",
        "Integrate[Times[x, Power[Plus[1, Power[x, 2]], 1/2]], x]",
        "Integrate[Times[Power[x, -1], Log[x]], x]",
        "Integrate[Times[Sin[x], Power[Cos[x], 2]], x]",
        "Integrate[Times[Exp[Power[x, 1/2]], Power[x, -1/2]], x]",
        "Integrate[Times[Cos[Log[x]], Power[x, -1]], x]",
        // Parts, tabular: x*exp(x)-exp(x), 2*cos(x)+2*x*sin(x)-x^2*cos(x),
        // and at linear arguments, with other bases.
        "Integrate[Times[x, Exp[x]], x]",
        "Integrate[Times[Power[x, 2], Sin[x]], x]",
        "Integrate[Times[x, Cos[Plus[1, Times[2, x]]]], x]",
        "Integrate[Times[Power[x, 3], Exp[Times[-1, x]]], x]",
        "Integrate[Times[x, Power[2, x]], x]",
        // Parts with a logarithm or an inverse function.
        "Integrate[Times[x, Log[x]], x]",
        "Integrate[Times[Power[x, 2], Log[x]], x]",
        "Integrate[Power[Log[x], 2], x]",
        "Integrate[ArcTan[x], x]",
        "Integrate[Times[x, ArcTan[x]], x]",
        "Integrate[ArcSin[x], x]",
        // An exponential times a sine or cosine.
        "Integrate[Times[Exp[x], Sin[x]], x]",
        "Integrate[Times[Exp[Times[2, x]], Cos[Times[3, x]]], x]",
        // Products of sines and cosines, alone or with more.
        "Integrate[Times[Sin[x], Cos[x]], x]",
        "Integrate[Power[Cos[x], 2], x]",
        "Integrate[Power[Sin[x], 3], x]",
        "Integrate[Times[Sin[Times[2, x]], Cos[Times[3, x]]], x]",
        "Integrate[Times[x, Power[Sin[x], 2]], x]",
        "Integrate[Times[Exp[x], Sin[x], Cos[x]], x]",
    ] {
        let e = read(input);
        let found = ctx.eval(&e).unwrap();
        if found.contains(&Expr::from(Symbol::INTEGRATE))
            || !derivative_agrees(&ctx, &e.args()[0], &found)
        {
            wrong.push(format!("{input}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    check(&[
        (
            "Integrate[Times[2, x, Exp[Power[x, 2]]], x]",
            "Exp[Power[x, 2]]",
        ),
        (
            "Integrate[Power[Times[x, Log[x]], -1], x]",
            "Log[Abs[Log[x]]]",
        ),
        (
            "Integrate[Times[x, Exp[x]], x]",
            "Plus[Times[-1, Exp[x]], Times[x, Exp[x]]]",
        ),
        (
            "Integrate[Power[Cos[x], 2], x]",
            "Plus[Times[1/2, x], Times[1/4, Sin[Times[2, x]]]]",
        ),
        (
            "Integrate[Times[Sin[x], Power[Cos[x], 2]], x]",
            "Times[-1/3, Power[Cos[x], 3]]",
        ),
    ]);
}

/// Square roots of quadratics and their reciprocals (CAS-428), the square
/// completed: inverse hyperbolic sines, logarithms and arcsines.
#[test]
fn roots_of_quadratics() {
    check(&[
        (
            "Integrate[Power[Plus[1, Times[4, Power[x, 2]]], 1/2], x]",
            "Plus[Times[1/2, x, Power[Plus[1, Times[4, Power[x, 2]]], 1/2]], \
             Times[1/4, ArcSinh[Times[2, x]]]]",
        ),
        (
            "Integrate[Power[Plus[1, Times[4, Power[x, 2]]], -1/2], x]",
            "Times[1/2, ArcSinh[Times[2, x]]]",
        ),
        (
            "Integrate[Power[Plus[-1, Power[x, 2]], -1/2], x]",
            "Log[Abs[Plus[x, Power[Plus[-1, Power[x, 2]], 1/2]]]]",
        ),
        (
            "Integrate[Power[Plus[3, Times[-2, x], Times[-1, Power[x, 2]]], -1/2], x]",
            "ArcSin[Times[1/2, Plus[1, x]]]",
        ),
    ]);
    let ctx = Context::new();
    let mut wrong = Vec::new();
    for f in [
        "Power[Plus[2, Times[2, x], Power[x, 2]], 1/2]",
        // q > 0 at the three points, k = −1/25: the logarithm, the sign
        // of √a u + √q changing.
        "Power[Plus[Power[x, 2], Times[1/5, x], -3/100], 1/2]",
        "Power[Plus[Times[1/2, Power[x, 2]], x, 7], -1/2]",
    ] {
        let f = read(f);
        let found = ctx
            .eval(&Expr::call(
                Symbol::INTEGRATE,
                [f.clone(), Expr::symbol("x")],
            ))
            .unwrap();
        if found.contains(&Expr::from(Symbol::INTEGRATE)) || !derivative_agrees(&ctx, &f, &found) {
            wrong.push(format!("{f:?}: {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // A parabola's length, and a half disc's area 2π.
    check_values(
        &ctx,
        &[
            (
                "Integrate[Power[Plus[1, Times[4, Power[x, 2]]], 1/2], x, 0, 1]",
                "Plus[Times[1/2, Power[5, 1/2]], Times[1/4, ArcSinh[2]]]",
            ),
            (
                "Integrate[Power[Plus[4, Times[-1, Power[x, 2]]], 1/2], x, -2, 2]",
                "Times[2, Pi]",
            ),
        ],
    );
}

/// Definite integrals of CAS-DOC-40 (CAS-436): denominators that a ball
/// over the interval clears, the hyperbolic functions, and antiderivatives
/// whose tangents have poles inside or at a bound, split there.
#[test]
fn definite_by_substitutions() {
    let ctx = Context::new();
    check_values(
        &ctx,
        &[
            // giac's 2*pi/sqrt(3): tan(x/2) has its pole at π.
            (
                "Integrate[Power[Plus[2, Cos[x]], -1], x, 0, Times[2, Pi]]",
                "Times[2/3, Pi, Power[3, 1/2]]",
            ),
            // The pole at the bound π.
            (
                "Integrate[Power[Plus[2, Cos[x]], -1], x, 0, Pi]",
                "Times[1/3, Pi, Power[3, 1/2]]",
            ),
            // giac's pi/sqrt(2): tan x has its pole at π/2.
            (
                "Integrate[Power[Plus[1, Power[Sin[x], 2]], -1], x, 0, Pi]",
                "Times[1/2, Pi, Power[2, 1/2]]",
            ),
            (
                "Integrate[Power[Plus[1, Exp[x]], -1], x, 0, 1]",
                "Plus[1, Log[2], Times[-1, Log[Plus[1, E]]]]",
            ),
            (
                "Integrate[Power[Cosh[x], -1], x, -1, 1]",
                "Times[2, Plus[ArcTan[E], Times[-1, ArcTan[Power[E, -1]]]]]",
            ),
            (
                "Integrate[Times[x, Power[Plus[1, x], 1/2]], x, 0, 3]",
                "116/15",
            ),
        ],
    );
}

/// What the methods of CAS-194 to CAS-199 leave as it is.
#[test]
fn integrals_that_stay() {
    let ctx = Context::new();
    for input in [
        // Arguments that are not linear, without the derivative that
        // derivative-divides wants.
        "Integrate[Sin[Power[x, 2]], x]",
        "Integrate[Exp[Power[x, 2]], x]",
        // Residues of degree 3 and 4.
        "Integrate[Power[Plus[-2, Power[x, 3]], -1], x]",
        "Integrate[Power[Plus[1, Power[x, 4]], -1], x]",
        // Parameters in a denominator with x (CAS-DOC-9 §3.4).
        "Integrate[Power[Plus[a, Power[x, 2]], -1], x]",
        "Integrate[f[x], x]",
        // giac's integrate(2*f(x),x) stays whole.
        "Integrate[Times[2, f[x]], x]",
        "Integrate[Power[x, x], x]",
        // Not a symbol, or the wrong arguments.
        "Integrate[x, 2]",
        "Integrate[x, x, 1]",
        // `Integrate[x]` integrates in x since CAS-578 (giac's int(e)).
        "Integrate[x, List[x, 1]]",
    ] {
        // The arguments evaluate, the call stays.
        let e = read(input);
        let found = ctx.eval(&e).unwrap();
        assert_eq!(found.head(), e.head(), "{input}: {found:?}");
        assert_eq!(found.args().len(), e.args().len(), "{input}: {found:?}");
    }
}

/// A denominator identically 0, `3 − 3cos² − 3sin²`: Bioche's tangent
/// substitution leaves a `Together` that does not convert, and the
/// derivative-divides a level deeper used to evaluate `Together` of it
/// without end (CAS-638, the `integrate_two` fuzz target).
#[test]
fn a_zero_denominator_ends() {
    let ctx = Context::new();
    let input = "Integrate[Times[Power[Plus[3, Times[-3, Power[Cos[Plus[1, x]], 2]], \
        Times[-3, Power[Sin[Plus[1, x]], 2]]], -1], Plus[3, Times[3, Cos[Plus[1, x]], \
        Sin[Plus[1, x]]], Times[-3, Power[Sin[Plus[1, x]], 2]]], Tan[Plus[1, x]]], x]";
    let found = ctx.eval(&read(input));
    assert!(found.is_ok(), "{input}: {found:?}");
}

/// One `"Integrate"` step a call, which `Trace::verify` checks through the
/// derivative of the antiderivative, as it checks the threading of lists.
#[test]
fn traces_verify() {
    let ctx = Context::new();
    for input in [
        "Integrate[Plus[Times[3, Power[x, 2]], Times[2, x], 1], x]",
        "Integrate[Power[x, -1], x]",
        "Integrate[Power[x, 1/2], x]",
        "Integrate[Tan[Times[2, x]], x]",
        "Integrate[Log[Plus[x, 1]], x]",
        "Integrate[Power[Plus[4, Times[-1, Power[x, 2]]], -1/2], x]",
        "Integrate[Power[3, x], x]",
        "Integrate[Power[Plus[-1, Power[x, 2]], -1], x]",
        "Integrate[Power[Plus[1, Power[x, 2]], -2], x]",
        "Integrate[Power[Plus[1, x, Power[x, 2]], -1], x]",
        "Integrate[Power[Plus[-1, Times[-1, x], Power[x, 2]], -1], x]",
        "Integrate[Power[Plus[1, Power[x, 3]], -1], x]",
        "Integrate[Times[a, Power[Plus[x, y], 2]], x]",
        "Integrate[Times[Power[x, 2], Sin[x]], x]",
        "Integrate[Times[Cos[x], Exp[Sin[x]]], x]",
        "Integrate[Power[Cos[x], 2], x]",
        "Integrate[Times[x, Log[x]], x]",
        "Integrate[Plus[x, f[x]], x]",
        "Integrate[List[x, Power[x, 2]], x]",
    ] {
        let options = EvalOptions {
            trace: TraceLevel::Rules,
        };
        let (result, report) = ctx.eval_with(&read(input), &options);
        result.unwrap();
        let verification = report.trace.verify(&ctx);
        assert!(
            verification.wrong.is_none(),
            "{input}: {:?}",
            verification.wrong
        );
        assert!(verification.passed > 0, "{input}");
        let steps: Vec<&Step> = report
            .trace
            .steps
            .iter()
            .filter(|s| matches!(s.kind, StepKind::Algorithm(_)))
            .collect();
        // Derivative-divides takes `Together` steps of its own.
        assert!(
            steps
                .iter()
                .any(|s| s.before.head() == Some(&Expr::from(Symbol::INTEGRATE))),
            "{input}"
        );
    }
}

/// A wrong antiderivative fails the verification: the step's claim is its
/// derivative.
#[test]
fn a_wrong_antiderivative_is_caught() {
    let ctx = Context::new();
    let step = |after: &str| Step {
        id: 0,
        kind: StepKind::Algorithm("Integrate".into()),
        position: Vec::new(),
        before: read("Integrate[Power[x, 2], x]"),
        after: read(after),
        parent: None,
        children: Vec::new(),
    };
    let wrong = Trace {
        steps: vec![step("Times[1/2, Power[x, 3]]")],
        truncated: false,
    };
    assert!(wrong.verify(&ctx).wrong.is_some());
    // A constant more is right.
    let right = Trace {
        steps: vec![step("Plus[7, Times[1/3, Power[x, 3]]]")],
        truncated: false,
    };
    let verification = right.verify(&ctx);
    assert!(verification.wrong.is_none() && verification.passed == 1);
}

/// Terms in `x` and `y`, small exponents and coefficients.
fn terms() -> impl Strategy<Value = Vec<((u32, u32), i64)>> {
    prop::collection::vec(((0u32..5, 0u32..3), -9i64..9), 1..6)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// `D[Integrate[p, x], x]` is `p` for polynomials `p` in `x` and `y`.
    #[test]
    fn derivatives_of_antiderivatives(terms in terms()) {
        let ctx = Context::new();
        let x = Expr::symbol("x");
        let y = Expr::symbol("y");
        let p: Expr = terms
            .iter()
            .map(|&((i, j), c)| Expr::from(c) * x.pow(i64::from(i)) * y.pow(i64::from(j)))
            .sum();
        let p = ctx.eval(&p).unwrap();
        let integral = ctx.eval(&Expr::call(Symbol::INTEGRATE, [p.clone(), x.clone()])).unwrap();
        prop_assert!(!integral.contains(&Expr::from(Symbol::INTEGRATE)), "{integral:?}");
        let derivative = ctx.eval(&Expr::call(Symbol::D, [integral, x])).unwrap();
        prop_assert!(same(&ctx, &derivative, &p), "{derivative:?} against {p:?}");
    }
}

/// CAS-650: `∫ 1/x` from 1 to a bound holding the level below, 30 deep,
/// stays at once, not approximated again at each level (2^n). It reaches
/// `ball_ends` (definite.rs) through `region`'s `enclosure` of the held
/// inner bound; that bound need not be real, so `1/x` is not shown
/// continuous and the call stays. Each level integrates in a variable of
/// its own, so the inner call is never rewritten and stays held.
#[test]
fn nested_bound() {
    let mut text = String::from("c");
    for i in 0..30 {
        text = format!("Integrate[Power[x{i}, -1], x{i}, 1, {text}]");
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let found = ctx.eval(&e).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(found.head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}

/// CAS-650: `∫ sin(x²) + h` from 0 to 1, `h` the level below, 30 deep,
/// stays at once. It reaches the `holds_nested` guard in `integral`
/// (definite.rs) before `continuity`'s `cleared`; `sin(x²)` has no
/// antiderivative, so each inner call stays held, and each level
/// integrates in a variable of its own.
#[test]
fn nested_integrand() {
    let mut text = String::from("c");
    for i in 0..30 {
        text = format!("Integrate[Plus[Sin[Power[x{i}, 2]], {text}], x{i}, 0, 1]");
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let found = ctx.eval(&e).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(found.head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}

/// The innermost level of the CAS-720 tests: `Integrate` holding
/// `Integrate`, held (as `nested_integrand`), so every level above holds
/// its own head at depth >= 2.
const HELD: &str =
    "Integrate[Plus[Sin[Power[y1, 2]], Integrate[Sin[Power[y0, 2]], y0, 0, 1]], y1, 0, 1]";

/// Evaluates `text`, checks it stays an `Integrate` and took under 2 s.
fn stays_at_once(text: &str) {
    let ctx = Context::new();
    let e = read(text);
    let start = std::time::Instant::now();
    let found = ctx.eval(&e).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(found.head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}

/// CAS-720: `∫ DiracDelta[x + h]` from 0 to 1, `h` the level below, 30
/// deep, stays at once: the `holds_nested` guard in `integrate` comes
/// before `definite::sifting` evaluates `D[u, x]` and `u` at 0 again.
#[test]
fn nested_delta() {
    let mut text = String::from(HELD);
    for i in 0..30 {
        text = format!("Integrate[DiracDelta[Plus[x{i}, {text}]], x{i}, 0, 1]");
    }
    stays_at_once(&text);
}

/// CAS-720: `∫ |x − 1/2| + h` from 0 to 1, `h` the level below, 30 deep,
/// stays at once: the guard comes before `piecewise::integral`.
#[test]
fn nested_switch() {
    let mut text = String::from(HELD);
    for i in 0..30 {
        text = format!("Integrate[Plus[Abs[Plus[x{i}, -1/2]], {text}], x{i}, 0, 1]");
    }
    stays_at_once(&text);
}

/// CAS-720: a delta beside a held `Integrate`, depth 1, still sifts:
/// `∫ δ(x − 1/2) (x + h)` from 0 to 1 is `1/2 + h`.
#[test]
fn delta_in_integrate() {
    let e = read(
        "Integrate[Times[DiracDelta[Plus[x, -1/2]], \
         Plus[x, Integrate[Sin[Power[y, 2]], y, 0, 1]]], x, 0, 1]",
    );
    let found = Context::new().eval(&e).unwrap();
    assert_ne!(found.head(), e.head(), "{found:?}");
}

/// CAS-650: `Integrate` holding `Integrate` once still answers, the
/// `integral` guard (definite.rs) passing depth 1: `∫ x + 1/2` from 0 to 1
/// is 1; a held depth-1 integrand is not refused, depth 2 is.
#[test]
fn integrate_in_integrate() {
    check_values(
        &Context::new(),
        &[("Integrate[Plus[x, Integrate[y, y, 0, 1]], x, 0, 1]", "1")],
    );
    let one = read("Plus[x1, Integrate[Sin[Power[x0, 2]], x0, 0, 1]]");
    assert!(!crate::native::holds_nested(&one, Symbol::INTEGRATE));
    let two =
        read("Plus[x2, Integrate[Plus[x1, Integrate[Sin[Power[x0, 2]], x0, 0, 1]], x1, 0, 1]]");
    assert!(crate::native::holds_nested(&two, Symbol::INTEGRATE));
}
