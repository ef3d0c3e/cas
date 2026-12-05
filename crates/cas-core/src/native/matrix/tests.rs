//! Tests of the matrix basics (CAS-218): giac 1.9's `tran`, `idn`,
//! `trace`, `dot` and `cross`, and what stays.

use cas_num::Integer;
use cas_num::ball::{ComplexBall, Mag};

use crate::trace::EvalOptions;
use crate::{Context, EvalError, Expr, Warning};

fn read(text: &str) -> Expr {
    Expr::parse_full_form(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

/// `(input, expected)` in full form, both evaluated: the same expression.
fn check(cases: &[(&str, &str)]) {
    let ctx = Context::new();
    let mut wrong = Vec::new();
    for (input, expected) in cases {
        let found = ctx.eval(&read(input)).unwrap();
        let expected = ctx.eval(&read(expected)).unwrap();
        if found != expected {
            wrong.push(format!("{input}: {found:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const M23: &str = "List[List[1, 2, 3], List[4, 5, 6]]";

#[test]
fn transposes() {
    check(&[
        (
            &format!("Transpose[{M23}]"),
            "List[List[1, 4], List[2, 5], List[3, 6]]",
        ),
        (
            "Transpose[List[1, 2, 3]]",
            "List[List[1], List[2], List[3]]",
        ),
        (
            "Transpose[List[List[a, b], List[c, d]]]",
            "List[List[a, c], List[b, d]]",
        ),
        ("Transpose[x]", "Transpose[x]"),
    ]);
}

#[test]
fn identities_and_traces() {
    check(&[
        (
            "IdentityMatrix[3]",
            "List[List[1, 0, 0], List[0, 1, 0], List[0, 0, 1]]",
        ),
        ("IdentityMatrix[1]", "List[List[1]]"),
        ("IdentityMatrix[0]", "IdentityMatrix[0]"),
        ("IdentityMatrix[n]", "IdentityMatrix[n]"),
        ("Tr[List[List[1, 2], List[3, 4]]]", "5"),
        ("Tr[List[List[a, b], List[c, d]]]", "Plus[a, d]"),
        (&format!("Tr[{M23}]"), &format!("Tr[{M23}]")),
    ]);
}

#[test]
fn dot_products() {
    check(&[
        ("Dot[List[1, 2, 3], List[4, 5, 6]]", "32"),
        // The conjugate of the first, as giac's dot([i,0],[1,0]) is -i.
        ("Dot[List[I, 0], List[1, 0]]", "Times[-1, I]"),
        ("Dot[List[1, 0], List[I, 0]]", "I"),
        (
            "Dot[List[Plus[1, I], 2], List[3, Times[4, I]]]",
            "Plus[3, Times[5, I]]",
        ),
        // Real symbols are their own conjugates; of matrices, entrywise.
        (
            "Dot[List[a, b], List[c, d]]",
            "Plus[Times[a, c], Times[b, d]]",
        ),
        ("Dot[List[List[1, 2], List[3, 4]], IdentityMatrix[2]]", "5"),
    ]);
}

#[test]
fn cross_products() {
    check(&[
        ("Cross[List[1, 0, 0], List[0, 1, 0]]", "List[0, 0, 1]"),
        ("Cross[List[1, 2], List[3, 4]]", "List[0, 0, -2]"),
        (
            "Cross[List[a, b, c], List[x, y, z]]",
            "List[Plus[Times[b, z], Times[-1, c, y]], Plus[Times[c, x], Times[-1, a, z]], \
             Plus[Times[a, y], Times[-1, b, x]]]",
        ),
    ]);
}

/// Dimensions that do not fit are shape errors; a trace needs a square.
#[test]
fn shapes() {
    let ctx = Context::new();
    for input in [
        "Dot[List[1, 2], List[1, 2, 3]]",
        "Cross[List[1, 2, 3, 4], List[1, 2, 3, 4]]",
    ] {
        assert_eq!(ctx.eval(&read(input)), Err(EvalError::Shape), "{input}");
    }
    let (_, report) = ctx.eval_with(&read(&format!("Tr[{M23}]")), &EvalOptions::default());
    let messages: Vec<String> = report.warnings.iter().map(Warning::to_string).collect();
    assert!(
        messages.iter().any(|m| m.contains("a square matrix")),
        "{messages:?}"
    );
}

const M2: &str = "List[List[1, 2], List[3, 4]]";

/// Determinants (CAS-219): exact over the generators, numeric with balls.
#[test]
fn determinants() {
    check(&[
        (&format!("Det[{M2}]"), "-2"),
        (
            "Det[List[List[a, b], List[c, d]]]",
            "Plus[Times[a, d], Times[-1, b, c]]",
        ),
        (
            "Det[List[List[1, 2, 3], List[4, 5, 6], List[7, 8, 10]]]",
            "-3",
        ),
        ("Det[List[List[1, 2], List[2, 4]]]", "0"),
        ("Det[List[List[1/2, 1/3], List[1/4, 1/5]]]", "1/60"),
        ("Det[List[List[I, 1], List[1, I]]]", "-2"),
        ("Det[List[List[x, 1], List[1, x]]]", "Plus[-1, Power[x, 2]]"),
        ("Det[List[List[2]]]", "2"),
        // A row swap: [[0,1],[1,0]].
        ("Det[List[List[0, 1], List[1, 0]]]", "-1"),
    ]);
}

/// The value of `input`, each entry of a matrix through `Together`.
fn together(ctx: &Context, input: &str) -> Expr {
    let found = ctx.eval(&read(input)).unwrap();
    let rows = found
        .args()
        .iter()
        .map(|r| {
            let entries = r
                .args()
                .iter()
                .map(|x| {
                    ctx.eval(&Expr::call(crate::Symbol::TOGETHER, [x.clone()]))
                        .unwrap()
                })
                .collect::<Vec<_>>();
            Expr::call(crate::Symbol::LIST, entries)
        })
        .collect::<Vec<_>>();
    Expr::call(crate::Symbol::LIST, rows)
}

/// Inverses and negative powers (CAS-219).
#[test]
fn inverses() {
    check(&[
        (
            &format!("Inverse[{M2}]"),
            "List[List[-2, 1], List[3/2, -1/2]]",
        ),
        (
            &format!("Power[{M2}, -1]"),
            "List[List[-2, 1], List[3/2, -1/2]]",
        ),
        (
            &format!("Power[{M2}, -2]"),
            "List[List[11/2, -5/2], List[-15/4, 7/4]]",
        ),
        (
            "Inverse[List[List[1, 2, 3], List[0, 1, 4], List[5, 6, 0]]]",
            "List[List[-24, 18, 5], List[20, -15, -4], List[-5, 4, 1]]",
        ),
        ("Inverse[List[List[2]]]", "List[List[1/2]]"),
        (
            "Inverse[List[List[I, 0], List[0, 2]]]",
            "List[List[Times[-1, I], 0], List[0, 1/2]]",
        ),
    ]);
    // With parameters: the product with the matrix is the identity.
    let ctx = Context::new();
    for m in [
        "List[List[a, b], List[c, d]]",
        "List[List[1, a], List[a, 2]]",
        "List[List[x, 1, 0], List[0, x, 1], List[1, 0, x]]",
    ] {
        let product = together(&ctx, &format!("Times[{m}, Inverse[{m}]]"));
        let n = read(m).args().len();
        let identity = ctx.eval(&read(&format!("IdentityMatrix[{n}]"))).unwrap();
        assert_eq!(product, identity, "{m}");
    }
}

/// A singular matrix stays, with a warning.
#[test]
fn singular_matrices() {
    let ctx = Context::new();
    for input in [
        "Inverse[List[List[1, 2], List[2, 4]]]",
        "Power[List[List[1, 2], List[2, 4]], -1]",
        "Inverse[List[List[a, b], List[Times[2, a], Times[2, b]]]]",
    ] {
        let read = read(input);
        let (found, report) = ctx.eval_with(&read, &EvalOptions::default());
        assert_eq!(found.unwrap(), read, "{input}");
        let messages: Vec<String> = report.warnings.iter().map(Warning::to_string).collect();
        assert!(
            messages.iter().any(|m| m.contains("singular")),
            "{input}: {messages:?}"
        );
    }
}

/// Numeric entries: elimination on balls.
#[test]
fn numeric_matrices() {
    let ctx = Context::new();
    let value = |input: &str| -> f64 {
        let found = ctx.eval(&read(input)).unwrap();
        match found.view() {
            crate::View::Ball(b) => b.mid().to_f64(),
            _ => panic!("{input}: {found:?}"),
        }
    };
    let m = "List[List[Ball[3/2, 0], 2], List[3, Ball[5, 0]]]";
    assert!((value(&format!("Det[{m}]")) - 1.5).abs() < 1e-12);
    let inverse = ctx.eval(&read(&format!("Inverse[{m}]"))).unwrap();
    let entry = |i: usize, j: usize| match inverse.args()[i].args()[j].view() {
        crate::View::Ball(b) => b.mid().to_f64(),
        _ => panic!("{inverse:?}"),
    };
    // [[1.5, 2], [3, 5]]^-1 = [[10/3, -4/3], [-2, 1]].
    for (i, j, x) in [
        (0, 0, 10.0 / 3.0),
        (0, 1, -4.0 / 3.0),
        (1, 0, -2.0),
        (1, 1, 1.0),
    ] {
        assert!((entry(i, j) - x).abs() < 1e-12, "{inverse:?}");
    }
}

const M33: &str = "List[List[1, 2, 3], List[4, 5, 6], List[7, 8, 9]]";

/// Row reductions (CAS-220): giac's rref, rank, ker and image.
#[test]
fn row_reductions() {
    check(&[
        (
            &format!("RowReduce[{M23}]"),
            "List[List[1, 0, -1], List[0, 1, 2]]",
        ),
        (
            "RowReduce[List[List[a, b], List[c, d]]]",
            "List[List[1, 0], List[0, 1]]",
        ),
        (
            "RowReduce[List[List[0, 1], List[0, 0]]]",
            "List[List[0, 1], List[0, 0]]",
        ),
        (
            &format!("RowReduce[{M33}]"),
            "List[List[1, 0, -1], List[0, 1, 2], List[0, 0, 0]]",
        ),
        ("MatrixRank[List[List[1, 2], List[2, 4]]]", "1"),
        (&format!("MatrixRank[{M33}]"), "2"),
        ("MatrixRank[List[List[0, 0], List[0, 0]]]", "0"),
        ("MatrixRank[List[List[a, b], List[c, d]]]", "2"),
        (
            "NullSpace[List[List[1, 2, 3], List[2, 4, 6]]]",
            "List[List[2, -1, 0], List[3, 0, -1]]",
        ),
        ("NullSpace[List[List[1, 0], List[0, 1]]]", "List[]"),
        (&format!("NullSpace[{M33}]"), "List[List[-1, 2, -1]]"),
        (
            "NullSpace[List[List[a, b], List[Times[2, a], Times[2, b]]]]",
            "List[List[Times[b, Power[a, -1]], -1]]",
        ),
        (
            "NullSpace[List[List[0, 0], List[0, 0]]]",
            "List[List[-1, 0], List[0, -1]]",
        ),
        (
            "ColumnSpace[List[List[1, 2, 3], List[2, 4, 6]]]",
            "List[List[1, 2]]",
        ),
        (
            "ColumnSpace[List[List[1, 0, 1], List[0, 1, 1]]]",
            "List[List[1, 0], List[0, 1]]",
        ),
        // Numeric entries.
        ("MatrixRank[List[List[Ball[1, 0], 2], List[2, 4]]]", "1"),
    ]);
}

/// Linear systems by `LinSolve` (CAS-220): one list.
#[test]
fn linear_solutions() {
    let two = "List[Equation[Plus[x, y], 1], Equation[Plus[x, Times[-1, y]], 3]]";
    check(&[
        (&format!("LinSolve[{two}, List[x, y]]"), "List[2, -1]"),
        (
            "LinSolve[List[Equation[Plus[x, y], 1], Equation[Plus[Times[2, x], Times[2, y]], 2]], List[x, y]]",
            "List[Plus[1, Times[-1, y]], y]",
        ),
        (
            "LinSolve[List[Equation[Plus[x, y], 1], Equation[Plus[x, y], 2]], List[x, y]]",
            "List[]",
        ),
        (
            "LinSolve[List[List[1, 1], List[1, -1]], List[1, 3]]",
            "List[2, -1]",
        ),
        (
            "LinSolve[List[List[1, 2], List[3, 4]], List[5, 6]]",
            "List[-4, 9/2]",
        ),
        (
            "LinSolve[List[List[1, 1], List[1, 1]], List[1, 2]]",
            "List[]",
        ),
        // A family in matrix form stays, with a warning.
        (
            "LinSolve[List[List[1, 1], List[1, 1]], List[1, 1]]",
            "LinSolve[List[List[1, 1], List[1, 1]], List[1, 1]]",
        ),
    ]);
}

/// Characteristic polynomials and eigenvalues (CAS-221).
#[test]
fn eigenvalues() {
    check(&[
        (
            &format!("CharacteristicPolynomial[{M2}, x]"),
            "Plus[-2, Times[-5, x], Power[x, 2]]",
        ),
        (
            &format!("CharacteristicPolynomial[{M2}]"),
            "List[1, -5, -2]",
        ),
        (
            "CharacteristicPolynomial[List[List[1, 2, 3], List[4, 5, 6], List[7, 8, 10]], x]",
            "Plus[3, Times[-12, x], Times[-16, Power[x, 2]], Power[x, 3]]",
        ),
        (
            "CharacteristicPolynomial[List[List[a, b], List[c, d]], x]",
            "Plus[Times[a, d], Times[-1, b, c], Times[-1, a, x], Times[-1, d, x], Power[x, 2]]",
        ),
        // A variable the matrix holds stays.
        (
            "CharacteristicPolynomial[List[List[x, 1], List[1, x]], x]",
            "CharacteristicPolynomial[List[List[x, 1], List[1, x]], x]",
        ),
        ("Eigenvalues[List[List[2, 1], List[1, 2]]]", "List[1, 3]"),
        (
            "Eigenvalues[List[List[0, -1], List[1, 0]]]",
            "List[I, Times[-1, I]]",
        ),
        (
            &format!("Eigenvalues[{M2}]"),
            "List[Plus[5/2, Times[-1/2, Power[33, 1/2]]], Plus[5/2, Times[1/2, Power[33, 1/2]]]]",
        ),
        ("Eigenvalues[List[List[1, 1], List[0, 1]]]", "List[1, 1]"),
        (
            "Eigenvalues[List[List[2, 0, 0], List[0, 2, 0], List[0, 0, 3]]]",
            "List[2, 2, 3]",
        ),
        (
            "Eigenvalues[List[List[1, 2, 0], List[2, 1, 0], List[0, 0, 5]]]",
            "List[-1, 3, 5]",
        ),
    ]);
    // Numeric entries: the Faddeev–Le Verrier recurrence.
    let ctx = Context::new();
    let found = ctx
        .eval(&read("Eigenvalues[List[List[Ball[1, 0], 2], List[3, 4]]]"))
        .unwrap();
    let values: Vec<f64> = found
        .args()
        .iter()
        .map(|v| match v.view() {
            crate::View::Ball(b) => b.mid().to_f64(),
            _ => panic!("{found:?}"),
        })
        .collect();
    let root = 33f64.sqrt();
    assert_eq!(values.len(), 2, "{found:?}");
    assert!((values[0] - (5.0 - root) / 2.0).abs() < 1e-12, "{found:?}");
    assert!(
        (values[1] - f64::midpoint(5.0, root)).abs() < 1e-12,
        "{found:?}"
    );
    // CAS-733 (fuzz decompositions_three): `λ³ − 8` of exact balls, its
    // eigenvalues 2, 2ω, 2ω² as balls, `det(λ I − A)` by Horner holding 0.
    let m = "List[List[Ball[0, 0], Ball[4, 0], Ball[-2, 0]], \
             List[Ball[-2, 0], Ball[0, 0], Ball[-2, 0]], \
             List[Ball[-2, 0], Ball[-2, 0], Ball[0, 0]]]";
    let found = ctx.eval(&read(&format!("Eigenvalues[{m}]"))).unwrap();
    let c = ctx
        .eval(&read(&format!("CharacteristicPolynomial[{m}]")))
        .unwrap();
    assert_eq!(found.args().len(), 3, "{found:?}");
    for lambda in found.args() {
        let det = c
            .args()
            .iter()
            .fold(Expr::from(0), |acc, ci| acc * lambda.clone() + ci.clone());
        let det = ctx.eval(&det).unwrap();
        let zero = match det.view() {
            crate::View::Ball(b) => b.contains_rational(&cas_num::Rational::ZERO),
            crate::View::ComplexBall(z) => z.may_be_zero(),
            _ => false,
        };
        assert!(zero, "{found:?}: {det:?}");
    }
}

/// `λ³ − 8`'s matrix, its eigenvalues 2, 2ω, 2ω² (CAS-733, CAS-763).
const CUBE: &str = "List[List[0, 4, -2], List[-2, 0, -2], List[-2, -2, 0]]";

/// CAS-763: `N[A, 30]` of `λ³ − 8`'s matrix has its eigenvalues certified
/// by [`super::eigen::numeric_eigenvalues`] itself, not the closed-form
/// fallback (which also gives balls): three disjoint narrow balls, each
/// holding a root of `λ³ − 8`.
#[test]
fn certified_cube_roots() {
    let ctx = Context::new();
    let m = ctx.eval(&read(&format!("N[{CUBE}, 30]"))).unwrap();
    let e = Expr::call(crate::symbol::Symbol::EIGENVALUES, [m.clone()]);
    let mut ev = crate::eval::Eval::new(&ctx, ctx.limits().recursion);
    let found = super::eigen::numeric_eigenvalues(&mut ev, &e, &m, 3)
        .unwrap()
        .unwrap_or_else(|| panic!("not certified: {m:?}"));
    let balls: Vec<ComplexBall> = found
        .args()
        .iter()
        .map(|v| match v.view() {
            crate::View::Ball(b) => ComplexBall::from_real(b.clone()),
            crate::View::ComplexBall(z) => z.clone(),
            _ => panic!("{found:?}"),
        })
        .collect();
    assert_eq!(balls.len(), 3, "{found:?}");
    for (i, a) in balls.iter().enumerate() {
        for b in &balls[i + 1..] {
            assert!(!a.overlaps(b), "{found:?}");
        }
    }
    let limit = Mag::power_of_two(&Integer::from(-60));
    let c = read("List[1, 0, 0, -8]");
    for lambda in found.args() {
        let det = c
            .args()
            .iter()
            .fold(Expr::from(0), |acc, ci| acc * lambda.clone() + ci.clone());
        let det = ctx.eval(&det).unwrap();
        let zero = match det.view() {
            crate::View::Ball(b) => b.contains_rational(&cas_num::Rational::ZERO),
            crate::View::ComplexBall(z) => z.may_be_zero(),
            _ => false,
        };
        assert!(zero, "{found:?}: {det:?}");
    }
    for z in &balls {
        assert!(*z.re().rad() < limit && *z.im().rad() < limit, "{found:?}");
    }
}

// TEMP CAS-763: `verified::attempt` near each guess for `N[A, 30]` of
// `λ³ − 8`'s matrix, from the current start (the shifted inverse's largest
// column) and the old all-ones one; the report is the panic message.
#[test]
fn cas_763_attempt_starts() {
    use std::fmt::Write as _;

    use super::verified::{ONES_START, attempt};
    let ctx = Context::new();
    let m = ctx.eval(&read(&format!("N[{CUBE}, 30]"))).unwrap();
    let e = Expr::call(crate::symbol::Symbol::EIGENVALUES, [m.clone()]);
    let mut ev = crate::eval::Eval::new(&ctx, ctx.limits().recursion);
    let prec = ctx.working_precision();
    let mut report = String::new();
    writeln!(report, "DIAG matrix {m:?}").unwrap();
    writeln!(report, "DIAG prec {prec}").unwrap();
    let values = super::eigen::guesses(&mut ev, &m).unwrap();
    writeln!(report, "DIAG guesses {values:?}").unwrap();
    let mut a = Vec::new();
    for row in m.args() {
        let mut entries = Vec::new();
        for x in row.args() {
            let z = super::eigen::complex_ball(&mut ev, x, prec).unwrap();
            entries.push(z.unwrap_or_else(|| panic!("{report}DIAG entry {x:?}: no ball")));
        }
        a.push(entries);
    }
    for value in values.args() {
        let Some(guess) = super::eigen::complex_ball(&mut ev, value, prec).unwrap() else {
            writeln!(report, "DIAG guess {value:?}: no ball").unwrap();
            continue;
        };
        for (start, ones) in [("column", false), ("ones", true)] {
            ONES_START.with(|c| c.set(ones));
            let line = match attempt(&a, &guess, prec) {
                Ok((lambda, _)) => format!("Ok({lambda:?})"),
                Err(msg) => format!("Err({msg})"),
            };
            writeln!(report, "DIAG {start} {guess:?} -> {line}").unwrap();
        }
        ONES_START.with(|c| c.set(false));
    }
    let found = super::eigen::numeric_eigenvalues(&mut ev, &e, &m, 3);
    let some = match &found {
        Ok(Some(_)) => "Some",
        Ok(None) => "None",
        Err(_) => "Err",
    };
    writeln!(report, "DIAG numeric_eigenvalues {some} {found:?}").unwrap();
    panic!("{report}");
}

/// Eigenvectors (CAS-222): columns in the order of the eigenvalues, 1 or
/// a positive integer at the free entry.
#[test]
fn eigenvectors() {
    check(&[
        (
            "Eigenvectors[List[List[1, 2], List[2, 1]]]",
            "List[List[-1, 1], List[1, 1]]",
        ),
        (
            "Eigenvectors[List[List[2, 1], List[1, 2]]]",
            "List[List[-1, 1], List[1, 1]]",
        ),
        (
            "Eigenvectors[List[List[0, -1], List[1, 0]]]",
            "List[List[I, Times[-1, I]], List[1, 1]]",
        ),
        (
            "Eigenvectors[List[List[2, 0, 0], List[0, 2, 0], List[0, 0, 3]]]",
            "List[List[1, 0, 0], List[0, 1, 0], List[0, 0, 1]]",
        ),
        // Not diagonalizable: it stays.
        (
            "Eigenvectors[List[List[1, 1], List[0, 1]]]",
            "Eigenvectors[List[List[1, 1], List[0, 1]]]",
        ),
    ]);
    // M v = λ v for each column, numerically, for eigenvalues in radicals.
    let ctx = Context::new();
    for m in [
        "List[List[1, 2], List[3, 4]]",
        "List[List[1, 2, 0], List[2, 1, 0], List[0, 0, 5]]",
        "List[List[2, 1, 1], List[1, 3, 1], List[1, 1, 4]]",
    ] {
        let vectors = ctx.eval(&read(&format!("Eigenvectors[{m}]"))).unwrap();
        let values = ctx.eval(&read(&format!("Eigenvalues[{m}]"))).unwrap();
        let n = values.args().len();
        assert_eq!(vectors.args().len(), n, "{m}: {vectors:?}");
        for (j, lambda) in values.args().iter().enumerate() {
            let column = Expr::call(
                crate::Symbol::LIST,
                vectors
                    .args()
                    .iter()
                    .map(|r| r.args()[j].clone())
                    .collect::<Vec<_>>(),
            );
            let residual = Expr::call(
                crate::Symbol::N,
                [read(m) * column.clone() - lambda.clone() * column],
            );
            let residual = ctx.eval(&residual).unwrap();
            for r in residual.args() {
                let small = match r.view() {
                    crate::View::Ball(b) => b.mid().to_f64().abs() < 1e-9,
                    crate::View::ComplexBall(z) => {
                        z.re().mid().to_f64().abs() < 1e-9 && z.im().mid().to_f64().abs() < 1e-9
                    }
                    _ => false,
                };
                assert!(small, "{m}, eigenvalue {lambda:?}: {residual:?}");
            }
        }
    }
}

const M32: &str = "List[List[1, 2], List[3, 4], List[5, 6]]";

/// giac's constructors (CAS-531), as giac 2.0 answers.
#[test]
fn constructors() {
    let jk = "Function[List[j, k], Plus[j, k]]";
    check(&[
        (
            &format!("Matrix[3, 2, {jk}]"),
            "List[List[0, 1], List[1, 2], List[2, 3]]",
        ),
        ("Matrix[2, 3]", "List[List[0, 0, 0], List[0, 0, 0]]"),
        ("Matrix[2, 2, 7]", "List[List[7, 7], List[7, 7]]"),
        (
            "Matrix[2, 3, List[1, 2, 3, 4, 5, 6]]",
            "List[List[1, 2, 3], List[4, 5, 6]]",
        ),
        (
            "Matrix[2, 2, List[1, 2, 3]]",
            "List[List[1, 2], List[3, 0]]",
        ),
        ("Matrix[2, 2, List[1, 2, 3, 4, 5]]", M2),
        (
            &format!("MakeMatrix[{jk}, 3, 2]"),
            "List[List[0, 1], List[1, 2], List[2, 3]]",
        ),
        ("MakeMatrix[2, 2, 3]", "List[List[2, 2, 2], List[2, 2, 2]]"),
        (
            "ListToMatrix[List[1, 8, 4, 9, 5], 2]",
            "List[List[1, 8], List[4, 9], List[5, 0]]",
        ),
        (
            "ListToMatrix[List[1, 8, 4, 9], 1]",
            "List[List[1], List[8], List[4], List[9]]",
        ),
        ("ListToMatrix[List[], 2]", "List[]"),
        (
            "MatrixToList[List[List[1, 8], List[4, 9]]]",
            "List[1, 8, 4, 9]",
        ),
        ("MatrixToList[List[1, 2, 3]]", "List[1, 2, 3]"),
        (
            "MatrixToList[List[List[1, List[2, 3]], List[4, 5]]]",
            "List[1, List[2, 3], 4, 5]",
        ),
        (
            "BlockMatrix[2, 1, List[List[List[1, 2]], List[List[3, 4]]]]",
            M2,
        ),
        (
            "BlockMatrix[1, 2, List[List[List[1], List[2]], List[List[3], List[4]]]]",
            "List[List[1, 3], List[2, 4]]",
        ),
        (
            "JordanBlock[7, 3]",
            "List[List[7, 1, 0], List[0, 7, 1], List[0, 0, 7]]",
        ),
        ("JordanBlock[a, 1]", "List[List[a]]"),
        (
            "BlockDiagonalMatrix[List[List[1, 2], List[3, 4]]]",
            "List[1, 4]",
        ),
        (
            "BlockDiagonalMatrix[List[1, 2, 3]]",
            "List[List[1, 0, 0], List[0, 2, 0], List[0, 0, 3]]",
        ),
        (
            "BlockDiagonalMatrix[List[List[List[1]], List[List[2, 3], List[4, 5]]]]",
            "List[List[1, 0, 0], List[0, 2, 3], List[0, 4, 5]]",
        ),
    ]);
    // What stays.
    check(&[
        ("Matrix[0, 2]", "Matrix[0, 2]"),
        ("Matrix[2, x]", "Matrix[2, x]"),
        (
            "ListToMatrix[List[1, 2, 3], 0]",
            "ListToMatrix[List[1, 2, 3], 0]",
        ),
        (
            "BlockMatrix[2, 2, List[1, 2, 3, 4]]",
            "BlockMatrix[2, 2, List[1, 2, 3, 4]]",
        ),
        ("JordanBlock[2, 0]", "JordanBlock[2, 0]"),
        (
            "BlockDiagonalMatrix[List[List[List[1, 2]], List[List[3], List[4]]]]",
            "BlockDiagonalMatrix[List[List[List[1, 2]], List[List[3], List[4]]]]",
        ),
    ]);
}

/// Dimensions, rows, columns and submatrices (CAS-532).
#[test]
fn slices() {
    check(&[
        (&format!("RowDimension[{M23}]"), "2"),
        (&format!("ColumnDimension[{M23}]"), "3"),
        ("RowDimension[List[1, 2, 3]]", "RowDimension[List[1, 2, 3]]"),
        (
            "ColumnDimension[List[1, 2, 3]]",
            "ColumnDimension[List[1, 2, 3]]",
        ),
        (&format!("MatrixRow[{M32}, 0]"), "List[1, 2]"),
        (&format!("MatrixRow[{M32}, -1]"), "List[5, 6]"),
        (
            &format!("MatrixRow[{M32}, Range[1, 2]]"),
            "List[List[3, 4], List[5, 6]]",
        ),
        ("MatrixRow[List[1, 2, 3], 0]", "1"),
        (&format!("MatrixColumn[{M33}, 1]"), "List[2, 5, 8]"),
        (&format!("MatrixColumn[{M2}, -1]"), "List[2, 4]"),
        (
            &format!("MatrixColumn[{M33}, Range[0, 1]]"),
            "List[List[1, 4, 7], List[2, 5, 8]]",
        ),
        (
            &format!("SubMatrix[{M32}, 1, 0, 2, 1]"),
            "List[List[3, 4], List[5, 6]]",
        ),
        (
            &format!("SubMatrix[{M33}, 1, 1]"),
            "List[List[5, 6], List[8, 9]]",
        ),
        (&format!("SubMatrix[{M33}]"), M33),
        (
            &format!("SubMatrix[{M33}, 2, 2, 0, 0]"),
            &format!("SubMatrix[{M33}, 2, 2, 0, 0]"),
        ),
        (
            &format!("DeleteRows[{M32}, Range[1, 2]]"),
            "List[List[1, 2]]",
        ),
        (
            &format!("DeleteRows[{M33}, 1]"),
            "List[List[1, 2, 3], List[7, 8, 9]]",
        ),
        (&format!("DeleteRows[{M2}, Range[0, 1]]"), "List[]"),
        (
            &format!("DeleteColumns[{M33}, 1]"),
            "List[List[1, 3], List[4, 6], List[7, 9]]",
        ),
        (
            &format!("DeleteColumns[{M33}, Range[0, 1]]"),
            "List[List[3], List[6], List[9]]",
        ),
        (&format!("DeleteColumns[{M2}, Range[0, 1]]"), "List[]"),
    ]);
    let ctx = Context::new();
    for input in [
        format!("MatrixRow[{M32}, 3]"),
        format!("MatrixColumn[{M2}, -3]"),
        format!("SubMatrix[{M2}, 0, 0, 2, 1]"),
        format!("DeleteRows[{M2}, 2]"),
    ] {
        assert_eq!(
            ctx.eval(&read(&input)),
            Err(EvalError::IndexOutOfRange),
            "{input}"
        );
    }
}

/// Row operations (CAS-533).
#[test]
fn row_operations() {
    check(&[
        (
            &format!("MultiplyRow[12, {M32}, 0]"),
            "List[List[12, 24], List[3, 4], List[5, 6]]",
        ),
        (
            &format!("ScaleRow[{M32}, 12, 0]"),
            "List[List[12, 24], List[3, 4], List[5, 6]]",
        ),
        (
            &format!("MultiplyRow[2, {M2}, -1]"),
            "List[List[1, 2], List[6, 8]]",
        ),
        (
            &format!("MultiplyRowAdd[12, {M32}, 0, 2]"),
            "List[List[1, 2], List[3, 4], List[17, 30]]",
        ),
        (
            &format!("ScaleRowAdd[{M32}, 12, 0, 2]"),
            "List[List[1, 2], List[3, 4], List[17, 30]]",
        ),
        (
            &format!("MultiplyRowAdd[x, {M2}, 1, 0]"),
            "List[List[Plus[Times[3, x], 1], Plus[Times[4, x], 2]], List[3, 4]]",
        ),
        (
            &format!("RowAdd[{M32}, 1, 2]"),
            "List[List[1, 2], List[3, 4], List[8, 10]]",
        ),
        (
            &format!("RowAdd[{M2}, 0, 0]"),
            "List[List[2, 4], List[3, 4]]",
        ),
        (
            &format!("RowSwap[{M32}, 1, 2]"),
            "List[List[1, 2], List[5, 6], List[3, 4]]",
        ),
        (&format!("RowSwap[{M2}, 0, 0]"), M2),
        (
            &format!("ColumnSwap[{M32}, 0, 1]"),
            "List[List[2, 1], List[4, 3], List[6, 5]]",
        ),
        ("RowSwap[List[1, 2], 0, 1]", "RowSwap[List[1, 2], 0, 1]"),
        (
            &format!("RowAdd[{M2}, Range[0, 1], 1]"),
            &format!("RowAdd[{M2}, Range[0, 1], 1]"),
        ),
    ]);
    let ctx = Context::new();
    let input = format!("RowSwap[{M2}, 0, 2]");
    assert_eq!(ctx.eval(&read(&input)), Err(EvalError::IndexOutOfRange));
}

/// giac's `maxnorm` (CAS-534), as giac 2.0 answers, and what stays.
#[test]
fn max_norms() {
    check(&[
        ("MaxNorm[List[List[1, 2], List[3, -4]]]", "4"),
        ("MaxNorm[List[1, -5, 3]]", "5"),
        ("MaxNorm[List[Plus[3, Times[4, I]], 1]]", "5"),
        ("MaxNorm[List[List[1, 2], List[3, Times[-4, I]]]]", "4"),
        ("MaxNorm[5]", "5"),
        ("MaxNorm[List[List[1, 2], List[3, x]]]", "Max[2, 3, Abs[x]]"),
        ("MaxNorm[List[]]", "MaxNorm[List[]]"),
        (
            "MaxNorm[List[List[1, 2], List[3]]]",
            "MaxNorm[List[List[1, 2], List[3]]]",
        ),
    ]);
}

const M43: &str = "List[List[1, 2, 3], List[1, 2, 3], List[1, 2, 4], List[1, 2, 5]]";

/// giac's `rowspace`, `colspace` and `ibasis` (CAS-532), in reduced row
/// echelon form, and what stays.
#[test]
fn spaces() {
    check(&[
        (
            &format!("RowSpace[{M43}]"),
            "List[List[1, 2, 0], List[0, 0, 1]]",
        ),
        (
            "RowSpace[List[List[2, 3], List[4, 1]]]",
            "List[List[1, 0], List[0, 1]]",
        ),
        ("RowSpace[List[List[2, 4], List[1, 2]]]", "List[List[1, 2]]"),
        ("RowSpace[List[List[0, 0], List[0, 0]]]", "List[]"),
        (
            &format!("RowSpace[{M43}, d]"),
            &format!("RowSpace[{M43}, d]"),
        ),
        (
            &format!("ColSpace[{M43}]"),
            "List[List[1, 0], List[1, 0], List[0, 1], List[-1, 2]]",
        ),
        (
            "ColSpace[List[List[2, 4], List[1, 2]]]",
            "List[List[1], List[1/2]]",
        ),
        ("ColSpace[List[List[0, 0], List[0, 0]]]", "List[]"),
        ("ColSpace[x]", "ColSpace[x]"),
        (
            "IntersectionBasis[List[List[1, 0, 0], List[0, 1, 0]], List[List[1, 1, 0], List[0, 0, 1]]]",
            "FiniteSet[List[1, 1, 0]]",
        ),
        (
            "IntersectionBasis[List[List[1, 0, 0], List[0, 1, 0]], List[List[1, 1, 1], List[0, 0, 1]]]",
            "FiniteSet[List[1, 1, 0]]",
        ),
        (
            "IntersectionBasis[List[List[1, 0, 0], List[0, 1, 0], List[0, 0, 1]], List[List[1, 1, 1], List[0, 0, 2]]]",
            "FiniteSet[List[1, 1, 0], List[0, 0, 1]]",
        ),
        (
            "IntersectionBasis[List[List[1, 2]], List[List[2, 4]]]",
            "FiniteSet[List[1, 2]]",
        ),
        (
            "IntersectionBasis[List[List[1, 0], List[0, 1]], List[List[a, 1]]]",
            "FiniteSet[List[1, Power[a, -1]]]",
        ),
        // None, where giac errs.
        (
            "IntersectionBasis[List[List[1, 0, 0], List[0, 1, 0]], List[List[0, 0, 1]]]",
            "FiniteSet[]",
        ),
        (
            "IntersectionBasis[List[List[1, 0], List[0, 1]], List[List[1, 2, 3]]]",
            "IntersectionBasis[List[List[1, 0], List[0, 1]], List[List[1, 2, 3]]]",
        ),
    ]);
}

/// giac's `syst2mat` (CAS-532), as giac 2.0 answers, and what stays.
#[test]
fn system_matrices() {
    check(&[
        (
            "SystemMatrix[List[Equation[Plus[x, Times[-1, y]], 1], Plus[x, Times[2, y]]], List[x, y]]",
            "List[List[1, -1, -1], List[1, 2, 0]]",
        ),
        (
            "SystemMatrix[List[Equal[Times[x, y], 1]], List[x, y]]",
            "List[List[y, x, -1]]",
        ),
        (
            "SystemMatrix[List[Equation[Plus[Times[2, x], Times[3, y]], 5], Equation[Plus[x, Times[-1, y]], a]], List[x, y]]",
            "List[List[2, 3, -5], List[1, -1, Times[-1, a]]]",
        ),
        (
            "SystemMatrix[List[Plus[x, y]], List[x, y, z]]",
            "List[List[1, 1, 0, 0]]",
        ),
        (
            "SystemMatrix[List[x], List[1]]",
            "SystemMatrix[List[x], List[1]]",
        ),
        ("SystemMatrix[x, List[x]]", "SystemMatrix[x, List[x]]"),
    ]);
}

/// giac's `det_minor`, `adjoint_matrix`, `ref`, `pivot`,
/// `rref(…, keep_pivot)` and `egvl` (CAS-530, CAS-528), as giac 2.0
/// answers, and what stays.
#[test]
fn minors_echelons_and_pivots() {
    check(&[
        ("DetMinor[List[List[1, 2], List[3, 4]]]", "-2"),
        (
            "DetMinor[List[List[1, 2, 3], List[4, 5, 6], List[7, 8, 10]]]",
            "-3",
        ),
        (
            "DetMinor[List[List[a, b], List[c, d]]]",
            "Plus[Times[a, d], Times[-1, b, c]]",
        ),
        (
            "DetMinor[List[List[1, 2, 3]]]",
            "DetMinor[List[List[1, 2, 3]]]",
        ),
        (
            "AdjointMatrix[List[List[1, 2], List[3, 4]]]",
            "List[List[1, -5, -2], List[List[List[1, 0], List[0, 1]], List[List[-4, 2], List[3, -1]]]]",
        ),
        (
            "AdjointMatrix[List[List[a, b], List[c, d]]]",
            "List[List[1, Plus[Times[-1, a], Times[-1, d]], Plus[Times[a, d], Times[-1, b, c]]], List[List[List[1, 0], List[0, 1]], List[List[Times[-1, d], b], List[c, Times[-1, a]]]]]",
        ),
        (
            "RowEchelon[List[List[1, 2], List[3, 4]]]",
            "List[List[1, 2], List[0, 1]]",
        ),
        (
            "RowEchelon[List[List[2, 1], List[1, 3]]]",
            "List[List[1, 3], List[0, 1]]",
        ),
        (
            "RowEchelon[List[List[3, 1, -2], List[3, 2, 2]]]",
            "List[List[1, 1/3, -2/3], List[0, 1, 4]]",
        ),
        (
            "RowEchelon[List[List[2, 1, 1, -1], List[1, 1, 2, -1], List[1, 2, 1, -4]]]",
            "List[List[1, 1, 2, -1], List[0, 1, -1, -3], List[0, 0, 1, 1/2]]",
        ),
        (
            "RowEchelon[List[List[0, 0], List[0, 3]]]",
            "List[List[0, 1], List[0, 0]]",
        ),
        (
            "RowEchelon[List[List[0, 2], List[0, 3], List[1, 1]]]",
            "List[List[1, 1], List[0, 1], List[0, 0]]",
        ),
        (
            "RowEchelon[List[List[a, b], List[c, d]]]",
            "List[List[1, Times[b, Power[a, -1]]], List[0, 1]]",
        ),
        (
            "Pivot[List[List[1, 2], List[3, 4]], 1, 1]",
            "List[List[-2, 0], List[3, 4]]",
        ),
        (
            "Pivot[List[List[1, 2, 3], List[4, 5, 6], List[7, 8, 10]], 1, 2]",
            "List[List[-6, -3, 0], List[4, 5, 6], List[2, -2, 0]]",
        ),
        (
            "Pivot[List[List[1, 2], List[3, 4], List[5, 6]], 0, 1]",
            "List[List[1, 2], List[2, 0], List[4, 0]]",
        ),
        (
            "RowReduce[List[List[1, 2], List[3, 4]], KeepPivot]",
            "List[List[-2, 0], List[0, -2]]",
        ),
        (
            "RowReduce[List[List[4, 2], List[2, 4]], KeepPivot]",
            "List[List[-3, 0], List[0, -3]]",
        ),
        (
            "RowReduce[List[List[0, 2], List[3, 4]], KeepPivot]",
            "List[List[3, 0], List[0, 3]]",
        ),
        (
            "RowReduce[List[List[2, 1], List[1, 3]], KeepPivot]",
            "List[List[-5, 0], List[0, -5]]",
        ),
        (
            "RowReduce[List[List[2, 4, 6], List[1, 3, 5]], KeepPivot]",
            "List[List[1, 0, -1], List[0, 1, 2]]",
        ),
        (
            "RowReduce[List[List[1, 2, 3], List[4, 5, 6], List[7, 8, 10]], KeepPivot]",
            "List[List[-3, 0, 0], List[0, -3, 0], List[0, 0, -3]]",
        ),
        (
            "RowReduce[List[List[a, b], List[c, d]], KeepPivot]",
            "List[List[Plus[Times[a, d], Times[-1, b, c]], 0], List[0, Plus[Times[a, d], Times[-1, b, c]]]]",
        ),
        (
            "JordanMatrix[List[List[4, 1], List[-4, 0]]]",
            "List[List[2, 1], List[0, 2]]",
        ),
        (
            "JordanMatrix[List[List[1, 1], List[0, 2]]]",
            "List[List[2, 0], List[0, 1]]",
        ),
    ]);
}

/// giac leaves a row with 0 in the pivot's column (1.8 T8, the sweep's
/// `pivot([[0,0],[0,1]],0,0)`).
#[test]
fn pivot_keeps_zero_rows() {
    check(&[
        (
            "Pivot[List[List[0, 0], List[0, 1]], 0, 0]",
            "List[List[0, 0], List[0, 1]]",
        ),
        (
            "Pivot[List[List[2, 1], List[3, 5], List[4, 0]], 0, 1]",
            "List[List[2, 1], List[-7, 0], List[4, 0]]",
        ),
    ]);
}

/// giac 2.0's `gauss`, `rat_jordan` and `egvl` order (CAS-535, CAS-530).
#[test]
fn squares_and_rational_jordan_forms() {
    check(&[
        (
            "GaussSquares[Plus[Power[x, 2], Times[2, x, y]], List[x, y]]",
            "Plus[Power[Plus[x, y], 2], Times[-1, Power[y, 2]]]",
        ),
        (
            "GaussSquares[Plus[Power[x, 2], Power[y, 2], Power[z, 2], Times[2, x, y], Times[4, y, z]], List[x, y, z]]",
            "Plus[Power[Plus[x, y], 2], Power[Plus[Times[2, y], z], 2], Times[-4, Power[y, 2]]]",
        ),
        (
            "GaussSquares[Times[x, y], List[x, y]]",
            "Plus[Power[Plus[Times[x, Power[2, -1]], Times[y, Power[2, -1]]], 2], Times[-1, Power[Plus[Times[-1, x, Power[2, -1]], Times[y, Power[2, -1]]], 2]]]",
        ),
        (
            "GaussSquares[Plus[Times[2, Power[x, 2]], Times[-3, Power[y, 2]]], List[x, y]]",
            "Plus[Times[Power[Times[2, x], 2], Power[2, -1]], Times[-3, Power[y, 2]]]",
        ),
        (
            "GaussSquares[Plus[Power[x, 2], Times[2, a, x, y]], List[x, y]]",
            "Plus[Power[Plus[Times[a, y], x], 2], Times[-1, Power[y, 2], Power[a, 2]]]",
        ),
        (
            "GaussSquares[Plus[Power[x, 3], Power[y, 2]], List[x, y]]",
            "GaussSquares[Plus[Power[x, 3], Power[y, 2]], List[x, y]]",
        ),
        (
            "JordanMatrix[List[List[1, 0, 1], List[0, 2, 0], List[0, 0, 3]]]",
            "List[List[3, 0, 0], List[0, 2, 0], List[0, 0, 1]]",
        ),
        (
            "JordanMatrix[List[List[1, 2], List[2, 1]]]",
            "List[List[3, 0], List[0, -1]]",
        ),
        (
            "JordanMatrix[List[List[2, 0, 0], List[0, 1, 0], List[0, 0, 3]]]",
            "List[List[2, 0, 0], List[0, 1, 0], List[0, 0, 3]]",
        ),
        (
            "JordanMatrix[List[List[1, 1, 0], List[0, 1, 0], List[0, 0, -2]]]",
            "List[List[1, 1, 0], List[0, 1, 0], List[0, 0, -2]]",
        ),
        (
            "RationalJordanForm[List[List[1, 2], List[3, 4]]]",
            "List[List[List[1, 1], List[0, 3]], List[List[0, 2], List[1, 5]]]",
        ),
        (
            "RationalJordanForm[List[List[2, 0], List[0, 3]]]",
            "List[List[List[1, 0], List[0, 1]], List[List[2, 0], List[0, 3]]]",
        ),
        (
            "RationalJordanForm[List[List[1, 2, 0], List[3, 4, 0], List[0, 0, 7]]]",
            "List[List[List[1, 1, 0], List[0, 3, 0], List[0, 0, 1]], List[List[0, 2, 0], List[1, 5, 0], List[0, 0, 7]]]",
        ),
        (
            "RationalJordanForm[List[List[2, 1], List[0, 3]]]",
            "List[List[List[1, 1], List[1, 0]], List[List[3, 0], List[0, 2]]]",
        ),
        (
            "RationalJordanForm[List[List[3, 1], List[0, 2]]]",
            "List[List[List[1, -1], List[0, 1]], List[List[3, 0], List[0, 2]]]",
        ),
        (
            "RationalJordanForm[List[List[a, 1], List[0, a]]]",
            "RationalJordanForm[List[List[a, 1], List[0, a]]]",
        ),
    ]);
}

/// `RationalJordanForm[A]` is `{P, R}` with `P` invertible and `A P = P R`.
#[test]
fn rational_jordan_forms_are_similar() {
    use cas_num::Rational;
    let ctx = Context::new();
    let rationals = |m: &Expr| -> Vec<Vec<Rational>> {
        m.args()
            .iter()
            .map(|r| r.args().iter().map(|x| x.to_rational().unwrap()).collect())
            .collect()
    };
    let product = |a: &[Vec<Rational>], b: &[Vec<Rational>]| -> Vec<Vec<Rational>> {
        a.iter()
            .map(|row| {
                (0..b[0].len())
                    .map(|j| {
                        row.iter()
                            .zip(b)
                            .fold(Rational::ZERO, |s, (x, r)| s + x * &r[j])
                    })
                    .collect()
            })
            .collect()
    };
    let mut wrong = Vec::new();
    for a in [
        "List[List[1, 1], List[0, 1]]",
        "List[List[1, 2], List[3, 4]]",
        "List[List[0, -1], List[1, 0]]",
        "List[List[2, 1], List[0, 3]]",
        "List[List[3, 1], List[0, 2]]",
        "List[List[1, 2, 0], List[3, 4, 0], List[0, 0, 7]]",
        "List[List[-2, -2, 1], List[-2, 1, -2], List[1, -2, -2]]",
        "List[List[0, -1, 1, 0], List[1, 0, 0, 1], List[0, 0, 0, -1], List[0, 0, 1, 0]]",
        "List[List[0, 1, 0, 0], List[0, 0, 1, 0], List[0, 0, 0, 1], List[1, 0, 0, 0]]",
        "List[List[2, 1, 0, 0], List[0, 2, 1, 0], List[0, 0, 2, 0], List[0, 0, 0, 2]]",
        "List[List[1, 1, 1], List[0, 1, 1], List[0, 0, 1]]",
        "List[List[0, 0, 0, -1], List[1, 0, 0, 0], List[0, 1, 0, -2], List[0, 0, 1, 0]]",
        "List[List[Power[2, -1], 1], List[-1, Power[3, -1]]]",
    ] {
        let found = ctx
            .eval(&read(&format!("RationalJordanForm[{a}]")))
            .unwrap();
        let [p, r] = found.args() else {
            wrong.push(format!("{a}: {found:?}"));
            continue;
        };
        let m = rationals(&ctx.eval(&read(a)).unwrap());
        let (pq, rq) = (rationals(p), rationals(r));
        let det = ctx
            .eval(&Expr::call(crate::Symbol::DET, [p.clone()]))
            .unwrap();
        if product(&m, &pq) != product(&pq, &rq) || det == Expr::from(0) {
            wrong.push(format!("{a}: P = {p:?}, R = {r:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const M22: &str = "List[List[1, 2], List[3, 4]]";
const R33: &str = "List[List[1, 2, 3], List[3, -9, 6], List[4, 5, 6]]";

/// giac's `REDIM`, `border`, `semi_augment`, `newMat` and `Fill`'s value
/// (CAS-639), as giac 2.0 answers, and what stays where giac errs or takes
/// `|r|`.
#[test]
fn reshapes() {
    check(&[
        (&format!("Redimension[{R33}, 1, 2]"), "List[List[1, 2]]"),
        (
            &format!("Redimension[{R33}, List[2, 5]]"),
            "List[List[1, 2, 3, 0, 0], List[3, -9, 6, 0, 0]]",
        ),
        (
            &format!("Redimension[{M22}, 3, 1]"),
            "List[List[1], List[3], List[0]]",
        ),
        ("Redimension[List[1, 2, 3], 5]", "List[1, 2, 3, 0, 0]"),
        ("Redimension[List[1, 2, 3], 2]", "List[1, 2]"),
        (&format!("Redimension[{M22}, 3]"), "List[1, 2, 3]"),
        ("Redimension[List[1, 2], List[3]]", "List[1, 2, 0]"),
        ("Redimension[List[1, 2], 0]", "List[]"),
        ("Redimension[List[1, 2], -1]", "List[]"),
        (
            "Redimension[List[1, 2, 3, 4, 5], 2, 3]",
            "List[List[1, 2, 3], List[4, 5, 0]]",
        ),
        (
            &format!("Redimension[{M22}, 0, 0]"),
            &format!("Redimension[{M22}, 0, 0]"),
        ),
        ("Redimension[5, 2]", "Redimension[5, 2]"),
        (
            &format!("Border[{M22}, List[5, 6]]"),
            "List[List[1, 2, 5], List[3, 4, 6]]",
        ),
        (
            &format!("Border[{M22}, List[List[5, 7], List[6, 8]]]"),
            "List[List[1, 2, 5, 7], List[3, 4, 6, 8]]",
        ),
        (
            &format!("Border[{M22}, List[1, 2, 3]]"),
            &format!("Border[{M22}, List[1, 2, 3]]"),
        ),
        (
            "SemiAugment[List[List[1, 2]], List[List[3, 4, 5]]]",
            "List[List[1, 2], List[3, 4, 5]]",
        ),
        ("SemiAugment[List[List[1, 2]], 5]", "List[List[1, 2], 5]"),
        ("SemiAugment[5, List[1, 2]]", "List[5, 1, 2]"),
        ("NewMatrix[2, 3]", "List[List[0, 0, 0], List[0, 0, 0]]"),
        ("NewMatrix[0, 2]", "List[]"),
        ("NewMatrix[2, -1]", "NewMatrix[2, -1]"),
        ("NewMatrix[2, x]", "NewMatrix[2, x]"),
        ("FillValue[7, List[1, 2, 3]]", "List[7, 7, 7]"),
        (
            &format!("FillValue[x, {M22}]"),
            "List[List[x, x], List[x, x]]",
        ),
        ("FillValue[0, List[1, List[2, 3]]]", "List[0, 0]"),
        ("FillValue[2, List[]]", "List[]"),
        ("FillValue[7, a]", "7"),
        ("FillValue[2, 5]", "2"),
        ("FillValue[2]", "FillValue[2]"),
    ]);
}

/// giac's `upper`, `lower`, `trn`, `simult`, `changebase`, `a2q`, `q2a`,
/// `basis` and `charpoly(A, fadeev)` (CAS-639), as giac 2.0 answers, and
/// what stays where giac errs.
#[test]
fn triangles_and_forms() {
    check(&[
        (
            &format!("UpperTriangle[{M23}]"),
            "List[List[1, 2, 3], List[0, 5, 6]]",
        ),
        (
            "LowerTriangle[List[List[1, 2], List[3, 4], List[5, 6]]]",
            "List[List[1, 0], List[3, 4], List[5, 6]]",
        ),
        (
            "UpperTriangle[\"Hello World 1\u{e9}\"]",
            "\"HELLO WORLD 1\u{e9}\"",
        ),
        ("LowerTriangle[\"\u{c9}A b\"]", "\"\u{c9}a b\""),
        (
            "UpperTriangle[List[1, 2, 3]]",
            "UpperTriangle[List[1, 2, 3]]",
        ),
        (
            "ConjugateTranspose[List[List[1, Plus[2, I]], List[3, 4]]]",
            "List[List[1, 3], List[Plus[2, Times[-1, I]], 4]]",
        ),
        (
            "ConjugateTranspose[List[1, Plus[2, I]]]",
            "List[List[1], List[Plus[2, Times[-1, I]]]]",
        ),
        ("ConjugateTranspose[2]", "ConjugateTranspose[2]"),
        (
            "Simultaneous[List[List[3, 1], List[3, 2]], List[List[-2, 1], List[2, -1]]]",
            "List[List[-2, 1], List[4, -2]]",
        ),
        (
            "Simultaneous[List[List[3, 1], List[3, 2]], List[-2, 2]]",
            "Simultaneous[List[List[3, 1], List[3, 2]], List[-2, 2]]",
        ),
        (
            "ChangeBasis[List[List[1, 2], List[1, 3]], List[List[1, 1], List[0, 1]]]",
            "List[List[0, -1], List[1, 4]]",
        ),
        (
            "ChangeBasis[List[List[a, b], List[c, d]], List[List[1, 1], List[0, 1]]]",
            "List[List[Plus[a, Times[-1, c]], Plus[a, b, Times[-1, c], Times[-1, d]]], List[c, Plus[c, d]]]",
        ),
        (
            "MatrixToQuadratic[List[List[1, 2], List[4, 4]], List[x, y]]",
            "Plus[Power[x, 2], Times[6, x, y], Times[4, Power[y, 2]]]",
        ),
        (
            "MatrixToQuadratic[List[List[1, 2], List[2, 1]], List[x, y, z]]",
            "MatrixToQuadratic[List[List[1, 2], List[2, 1]], List[x, y, z]]",
        ),
        (
            "QuadraticToMatrix[Plus[Times[x, y], Times[y, z]], List[x, y, z]]",
            "List[List[0, 1/2, 0], List[1/2, 0, 1/2], List[0, 1/2, 0]]",
        ),
        (
            "QuadraticToMatrix[Plus[Times[a, Power[x, 2]], Times[b, x, y]], List[x, y]]",
            "List[List[a, Times[1/2, b]], List[Times[1/2, b], 0]]",
        ),
        (
            "QuadraticToMatrix[0, List[x, y]]",
            "List[List[0, 0], List[0, 0]]",
        ),
        (
            "QuadraticToMatrix[Power[x, 3], List[x]]",
            "QuadraticToMatrix[Power[x, 3], List[x]]",
        ),
        (
            "QuadraticToMatrix[Plus[Power[x, 2], Power[y, 2]], List[x]]",
            "QuadraticToMatrix[Plus[Power[x, 2], Power[y, 2]], List[x]]",
        ),
        (
            "Basis[List[List[1, 2], List[2, 4]]]",
            "FiniteSet[List[1, 2]]",
        ),
        (
            "Basis[List[List[0, 1], List[1, 0]]]",
            "FiniteSet[List[1, 0], List[0, 1]]",
        ),
        ("Basis[List[List[0, 0], List[0, 0]]]", "FiniteSet[]"),
        (
            &format!("CharacteristicPolynomial[{M22}, fadeev]"),
            "List[1, -5, -2]",
        ),
        (
            &format!("CharacteristicPolynomial[{M22}, x, fadeev]"),
            "Plus[Power[x, 2], Times[-5, x], -2]",
        ),
    ]);
}

/// CAS-650: `JordanMatrix` of `[[1, 0], [1, h]]`, `h` the level below,
/// 30 deep. A `JordanMatrix` that reaches `plane` always answers, so the
/// held call at each level is a `JacobiLinearSolve` around it, whose
/// entry, a matrix holding `h`, has no ball. Each level's eigenvalue `h` is
/// that held call, which `plane` takes; it is refused at once, not
/// approximated again at each level (2^n).
#[test]
fn nested_eigenvalue() {
    let mut text = String::from("c");
    for _ in 0..30 {
        text = format!(
            "JacobiLinearSolve[List[List[JordanMatrix[List[List[1, 0], List[1, {text}]]]]], \
             List[1], Power[10, -12]]"
        );
    }
    let ctx = Context::new();
    let e = read(&text);
    let start = std::time::Instant::now();
    let found = ctx.eval(&e).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(found.head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}
