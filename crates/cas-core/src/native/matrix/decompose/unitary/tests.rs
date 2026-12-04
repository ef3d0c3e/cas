//! Tests of the unitary decompositions (CAS-DOC-51): `Q` unitary, `T` upper
//! triangular and `A = Q T Qᴴ`, exactly where the entries are rational and
//! at 40 digits where they have radicals.

use crate::{Context, Expr, Symbol};

fn read(text: &str) -> Expr {
    Expr::parse_full_form(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

fn eval(ctx: &Context, e: &Expr) -> Expr {
    ctx.eval(e).unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

/// The matrix product, its factors in their order.
fn dot(a: &Expr, b: &Expr) -> Expr {
    Expr::apply(&Symbol::TIMES.into(), &[a.clone(), b.clone()])
}

/// `Mᴴ`.
fn adjoint(m: &Expr) -> Expr {
    Expr::call(
        Symbol::CONJUGATE,
        [Expr::call(Symbol::TRANSPOSE, [m.clone()])],
    )
}

/// Whether every entry of the matrix `m` is 0 within `10⁻²⁰` at 40 digits.
fn negligible(ctx: &Context, m: &Expr) -> bool {
    let value = eval(ctx, &Expr::call(Symbol::N, [m.clone(), Expr::from(40)]));
    value.args().iter().all(|row| {
        row.args().iter().all(|x| {
            // `|Re| + |Im|`: `Abs` of a complex ball holding 0 stays.
            let size = Expr::call(
                Symbol::PLUS,
                [
                    Expr::call(Symbol::ABS, [Expr::call(Symbol::RE, [x.clone()])]),
                    Expr::call(Symbol::ABS, [Expr::call(Symbol::IM, [x.clone()])]),
                ],
            );
            let small = Expr::call(Symbol::LESS, [size, read("Power[10, -20]")]);
            eval(ctx, &small).as_symbol() == Some(Symbol::TRUE)
        })
    })
}

/// The Schur form of `a`, checked: `Q` unitary, `T` upper triangular with
/// `diagonal` on its diagonal when given, `Q T Qᴴ = A`.
fn schur(ctx: &Context, a: &str, diagonal: Option<&[&str]>) -> (Expr, Expr) {
    let a = read(a);
    let found = eval(ctx, &Expr::call(Symbol::SCHUR_DECOMPOSITION, [a.clone()]));
    let [q, t] = found.args() else {
        let jordan = eval(ctx, &Expr::call(Symbol::JORDAN_DECOMPOSITION, [a.clone()]));
        let qr = eval(
            ctx,
            &Expr::call(
                Symbol::QR_DECOMPOSITION,
                [jordan
                    .args()
                    .first()
                    .cloned()
                    .unwrap_or_else(|| Expr::from(0))],
            ),
        );
        panic!("{a:?}: {found:?}; Jordan {jordan:?}; its P's QR {qr:?}");
    };
    let n = t.args().len();
    for (i, row) in t.args().iter().enumerate() {
        for (k, x) in row.args().iter().enumerate() {
            assert!(k >= i || *x == Expr::from(0), "{a:?}: T = {t:?}");
        }
        if let Some(d) = diagonal {
            let want = eval(ctx, &read(d[i]));
            let gap = eval(ctx, &(row.args()[i].clone() - want));
            assert!(negligible(ctx, &read_matrix(gap)), "{a:?}: T = {t:?}");
        }
    }
    let ident = eval(
        ctx,
        &Expr::call(
            Symbol::IDENTITY_MATRIX,
            [Expr::from(i64::try_from(n).expect("small"))],
        ),
    );
    let unitary = eval(ctx, &(dot(&adjoint(q), q) - ident));
    assert!(negligible(ctx, &unitary), "{a:?}: Q = {q:?}");
    let back = eval(ctx, &(dot(&dot(q, t), &adjoint(q)) - a.clone()));
    assert!(negligible(ctx, &back), "{a:?}: Q = {q:?}, T = {t:?}");
    (q.clone(), t.clone())
}

/// The 1 × 1 matrix of `x`.
fn read_matrix(x: Expr) -> Expr {
    Expr::call(Symbol::LIST, [Expr::call(Symbol::LIST, [x])])
}

#[test]
fn schur_forms() {
    let ctx = Context::new();
    // Rational eigenvalues: exact, giac's T has 3 then 1 and the corner −2.
    let (q, t) = schur(&ctx, "List[List[1, 2], List[0, 3]]", None);
    let product = eval(&ctx, &dot(&dot(&q, &t), &adjoint(&q)));
    assert_eq!(
        eval(&ctx, &Expr::call(Symbol::TOGETHER, [product])),
        read("List[List[1, 2], List[0, 3]]")
    );
    // Radicals: (5 ± √33)/2.
    schur(&ctx, "List[List[1, 2], List[3, 4]]", None);
    // Symmetric: T diagonal, 3 and −1 in some order.
    let (_, t) = schur(&ctx, "List[List[1, 2], List[2, 1]]", None);
    let corner = t.args()[0].args()[1].clone();
    assert!(negligible(&ctx, &read_matrix(corner)), "T = {t:?}");
    // Complex eigenvalues ±i: the complex form.
    schur(&ctx, "List[List[0, -1], List[1, 0]]", None);
    // A Jordan block: not diagonalizable.
    schur(&ctx, "List[List[2, 1], List[0, 2]]", Some(&["2", "2"]));
    schur(
        &ctx,
        "List[List[2, 1, 0], List[-1, 4, 0], List[1, 1, 5]]",
        None,
    );
    // Three by three with distinct rational eigenvalues.
    schur(
        &ctx,
        "List[List[2, 0, 0], List[1, 3, 0], List[4, 5, 6]]",
        None,
    );
}

#[test]
fn schur_stays() {
    let ctx = Context::new();
    for input in [
        "SchurDecomposition[List[List[1, 2, 3], List[4, 5, 6]]]",
        "SchurDecomposition[x]",
        "SchurDecomposition[List[List[1, 2], List[3, 4]], 1]",
    ] {
        let e = read(input);
        assert_eq!(eval(&ctx, &e), e, "{input}");
    }
}

/// The SVD of `a`, checked: `U` and `V` unitary, `s` descending and equal
/// to `SingularValues` reversed, `U diag(s) Vᴴ = A`.
fn svd(ctx: &Context, a: &str) -> Expr {
    let a = read(a);
    let found = eval(
        ctx,
        &Expr::call(Symbol::SINGULAR_VALUE_DECOMPOSITION, [a.clone()]),
    );
    let [u, s, v] = found.args() else {
        let gram = eval(ctx, &dot(&adjoint(&a), &a));
        let vectors = eval(ctx, &Expr::call(Symbol::EIGENVECTORS, [gram.clone()]));
        let values = eval(ctx, &Expr::call(Symbol::EIGENVALUES, [gram.clone()]));
        let basis = eval(
            ctx,
            &Expr::call(
                Symbol::GRAM_SCHMIDT,
                [Expr::call(Symbol::TRANSPOSE, [vectors.clone()])],
            ),
        );
        panic!(
            "{a:?}: {found:?}; AᴴA {gram:?}, values {values:?}, vectors {vectors:?}, GramSchmidt {basis:?}"
        );
    };
    let n = s.args().len();
    let ident = eval(
        ctx,
        &Expr::call(
            Symbol::IDENTITY_MATRIX,
            [Expr::from(i64::try_from(n).expect("small"))],
        ),
    );
    for w in [u, v] {
        let unitary = eval(ctx, &(dot(&adjoint(w), w) - ident.clone()));
        assert!(negligible(ctx, &unitary), "{a:?}: {found:?}");
    }
    let ascending = eval(ctx, &Expr::call(Symbol::SINGULAR_VALUES, [a.clone()]));
    let reversed = eval(ctx, &Expr::call(Symbol::REVERSE, [ascending]));
    let gap = eval(ctx, &(s.clone() - reversed));
    assert!(
        negligible(ctx, &Expr::call(Symbol::LIST, [gap])),
        "{a:?}: s = {s:?}"
    );
    let diagonal = Expr::call(Symbol::DIAGONAL_MATRIX, [s.clone()]);
    let back = eval(ctx, &(dot(&dot(u, &diagonal), &adjoint(v)) - a.clone()));
    assert!(negligible(ctx, &back), "{a:?}: {found:?}");
    s.clone()
}

#[test]
fn singular_value_decompositions() {
    let ctx = Context::new();
    // giac's s = [3√5, √5].
    let s = svd(&ctx, "List[List[3, 0], List[4, 5]]");
    let gap = eval(
        &ctx,
        &(s.clone() - read("List[Times[3, Sqrt[5]], Sqrt[5]]")),
    );
    assert!(negligible(&ctx, &Expr::call(Symbol::LIST, [gap])), "{s:?}");
    // √(15 ± √221), giac's [5.46498570422,0.365966190626].
    svd(&ctx, "List[List[1, 2], List[3, 4]]");
    // Singular: a zero singular value, U completed.
    let s = svd(&ctx, "List[List[1, 2], List[2, 4]]");
    assert_eq!(s, eval(&ctx, &read("List[5, 0]")), "{s:?}");
    // A repeated singular value: an orthogonal matrix.
    svd(&ctx, "List[List[0, 1], List[1, 0]]");
    svd(&ctx, "List[List[2, 0, 0], List[0, 0, 3], List[0, 0, 0]]");
    // Complex entries: Eigenvectors of AᴴA is not taken over ℚ(i), the call
    // stays.
    let e = read("SingularValueDecomposition[List[List[1, I], List[0, 1]]]");
    assert_eq!(eval(&ctx, &e).head(), e.head());
}

/// CAS-730 (fuzz run 46819765652): `Aᴴ A` has a cubic's three real roots,
/// and `GramSchmidt` of its eigenvectors took minutes; each is normalised
/// alone. Under 2 s, then checked as the others.
#[test]
fn singular_value_decomposition_cubic() {
    let ctx = Context::new();
    let a = "List[List[-3, -3, -3], List[-1, -3, -3], List[-3, -3, 5]]";
    let e = Expr::call(Symbol::SINGULAR_VALUE_DECOMPOSITION, [read(a)]);
    let start = std::time::Instant::now();
    let found = eval(&ctx, &e);
    let elapsed = start.elapsed();
    assert_ne!(found.head(), e.head());
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
    svd(&ctx, a);
}

/// Whether every entry of the matrix `m` is a ball holding 0, or 0.
fn holds_zero(ctx: &Context, m: &Expr) -> bool {
    use crate::expr::View;
    let m = eval(ctx, m);
    m.args().iter().all(|row| {
        row.args().iter().all(|x| match x.view() {
            View::Ball(b) => b.contains_rational(&cas_num::Rational::ZERO),
            View::ComplexBall(z) => z.may_be_zero(),
            _ => *x == Expr::from(0),
        })
    })
}

/// For each column `x` of `p`, `A x − (A x)_k x`, `k` the component that
/// is exactly 1: 0 for an eigenvector, whatever its eigenvalue.
fn eigen_gaps(ctx: &Context, a: &Expr, p: &Expr) -> Expr {
    let n = p.args().len();
    let one = |x: &Expr| match x.view() {
        crate::expr::View::Ball(b) => b.is_exact() && b.contains_rational(&cas_num::Rational::ONE),
        _ => *x == Expr::from(1),
    };
    let mut gaps = Vec::with_capacity(n);
    for j in 0..n {
        let x: Vec<Expr> = p.args().iter().map(|row| row.args()[j].clone()).collect();
        let k = x
            .iter()
            .position(one)
            .unwrap_or_else(|| panic!("{p:?}: no 1 in column {j}"));
        let x = Expr::call(Symbol::LIST, x);
        let image = eval(ctx, &dot(a, &x));
        let scale = image.args()[k].clone();
        gaps.push(image - scale * x);
    }
    Expr::call(Symbol::LIST, gaps)
}

/// Balls (CAS-498): the identities hold as balls holding 0.
#[test]
fn ball_matrices() {
    let ctx = Context::new();
    for a in [
        // The fuzz target's: T held Together[Ball[…]].
        "N[List[List[-5]], 30]",
        "N[List[List[1, 2], List[3, 4]], 30]",
        "N[List[List[0, -1], List[1, 0]], 30]",
        // The fuzz target's: exact eigenvalues of x³ + 27 with balls.
        "N[List[List[3, -3, 5], List[3, 0, 0], List[0, 0, -3]], 30]",
    ] {
        let a = eval(&ctx, &read(a));
        let found = eval(&ctx, &Expr::call(Symbol::SCHUR_DECOMPOSITION, [a.clone()]));
        let [q, t] = found.args() else {
            let p = eval(&ctx, &Expr::call(Symbol::EIGENVECTORS, [a.clone()]));
            let qr = eval(&ctx, &Expr::call(Symbol::QR_DECOMPOSITION, [p.clone()]));
            let chains = eval(&ctx, &Expr::call(Symbol::JORDAN_DECOMPOSITION, [a.clone()]));
            panic!("{a:?}: {found:?}; Eigenvectors {p:?}, its QR {qr:?}, Jordan {chains:?}");
        };
        let back = dot(&dot(q, t), &adjoint(q)) - a.clone();
        assert!(holds_zero(&ctx, &back), "{a:?}: {found:?}");
        let n = i64::try_from(q.args().len()).expect("small");
        let ident = Expr::call(Symbol::IDENTITY_MATRIX, [Expr::from(n)]);
        assert!(
            holds_zero(&ctx, &(dot(&adjoint(q), q) - ident.clone())),
            "{a:?}: {found:?}"
        );
        let found = eval(
            &ctx,
            &Expr::call(Symbol::SINGULAR_VALUE_DECOMPOSITION, [a.clone()]),
        );
        // A repeated singular value (the rotation's): not certified.
        let repeated = found.head() == Some(&Expr::from(Symbol::SINGULAR_VALUE_DECOMPOSITION));
        let [u, s, v] = found.args() else {
            assert!(repeated, "{a:?}: {found:?}");
            continue;
        };
        let diagonal = Expr::call(Symbol::DIAGONAL_MATRIX, [s.clone()]);
        let back = dot(&dot(u, &diagonal), &adjoint(v)) - a.clone();
        assert!(holds_zero(&ctx, &back), "{a:?}: {found:?}");
        // Eigenvectors: each column's image parallel to it.
        let p = eval(&ctx, &Expr::call(Symbol::EIGENVECTORS, [a.clone()]));
        let values = eval(&ctx, &Expr::call(Symbol::EIGENVALUES, [a.clone()]));
        assert!(
            holds_zero(&ctx, &eigen_gaps(&ctx, &a, &p)),
            "{a:?}: {p:?}, Eigenvalues {values:?}"
        );
    }
    // A double eigenvalue: not certified, the call stays.
    let a = eval(&ctx, &read("N[List[List[1, 0], List[0, 1]], 30]"));
    let found = eval(&ctx, &Expr::call(Symbol::EIGENVECTORS, [a]));
    assert_eq!(
        found.head(),
        Some(&Expr::from(Symbol::EIGENVECTORS)),
        "{found:?}"
    );
}

/// The SVD of the ball `[[-5.]]` (fuzz `decompositions_three`): each step
/// on its own, the first that errs named.
#[test]
fn ball_singular_value_steps() {
    let ctx = Context::new();
    let a = eval(&ctx, &read("N[List[List[-5]], 30]"));
    let gram = dot(&adjoint(&a), &a);
    let steps = [
        ("gram", gram.clone()),
        (
            "Eigenvalues",
            Expr::call(Symbol::EIGENVALUES, [gram.clone()]),
        ),
        (
            "Eigenvectors",
            Expr::call(Symbol::EIGENVECTORS, [gram.clone()]),
        ),
        (
            "Jordan",
            Expr::call(Symbol::JORDAN_DECOMPOSITION, [gram.clone()]),
        ),
        (
            "Together",
            Expr::call(
                Symbol::TOGETHER,
                [read("Times[N[-5, 30], Power[N[5, 30], -1]]")],
            ),
        ),
        ("GramSchmidt", Expr::call(Symbol::GRAM_SCHMIDT, [a.clone()])),
        ("Sqrt", Expr::call(Symbol::SQRT, [read("N[25, 30]")])),
        (
            "SVD",
            Expr::call(Symbol::SINGULAR_VALUE_DECOMPOSITION, [a.clone()]),
        ),
    ];
    let mut report = Vec::new();
    for (name, e) in steps {
        report.push(format!("{name}: {:?}", ctx.eval(&e)));
    }
    assert!(
        report.iter().all(|r| !r.contains("Err")),
        "{}",
        report.join("\n")
    );
}

/// The fuzz target's `[[-2, 3], [-2, -5]]`, eigenvalues `−7/2 ± i√15/2`:
/// `Conjugate` of `Q`'s entries against their balls' conjugates, then the
/// form itself.
#[test]
fn conjugates_of_complex_radicals() {
    let ctx = Context::new();
    let x = read("Plus[Times[Complex[0, -1/4], Power[6, 1/2]], Times[-3/20, Power[10, 1/2]]]");
    let symbolic = eval(
        &ctx,
        &Expr::call(
            Symbol::N,
            [Expr::call(Symbol::CONJUGATE, [x.clone()]), Expr::from(30)],
        ),
    );
    let numeric = eval(
        &ctx,
        &Expr::call(
            Symbol::CONJUGATE,
            [Expr::call(Symbol::N, [x.clone(), Expr::from(30)])],
        ),
    );
    let conjugate = eval(&ctx, &Expr::call(Symbol::CONJUGATE, [x]));
    assert!(
        negligible(&ctx, &read_matrix(symbolic.clone() - numeric.clone())),
        "Conjugate {conjugate:?}: N {symbolic:?}, of N {numeric:?}"
    );
    schur(&ctx, "List[List[-2, 3], List[-2, -5]]", None);
}

/// A 3 × 3 ball matrix: its `Eigenvectors`.
#[test]
fn three_by_three_balls() {
    let ctx = Context::new();
    let a = eval(
        &ctx,
        &read("N[List[List[2, 1, 0], List[1, 3, 1], List[0, 1, 4]], 30]"),
    );
    let values = eval(&ctx, &Expr::call(Symbol::EIGENVALUES, [a.clone()]));
    let vectors = eval(&ctx, &Expr::call(Symbol::EIGENVECTORS, [a.clone()]));
    // `Eigenvalues`' certified balls (CAS-502).
    assert!(
        vectors.head() == Some(&Expr::from(Symbol::LIST)),
        "Eigenvalues {values:?}, Eigenvectors {vectors:?}"
    );
    assert!(
        holds_zero(&ctx, &eigen_gaps(&ctx, &a, &vectors)),
        "{vectors:?}"
    );
}

/// CAS-752 (fuzz `decompositions_three`, `pC2hBABu9wAF`): the plane `x₂ =
/// x₃` is invariant and holds all ones but not `λ = −5`'s `(0, 1/2, 1)`;
/// inverse iteration from all ones gave a wide eigenvector and a `Q` with a
/// column `Indeterminate`. `T` upper triangular, `Qᴴ Q − I` and `Q T Qᴴ −
/// A` balls holding 0.
#[test]
fn schur_of_balls_with_invariant_plane() {
    let ctx = Context::new();
    let a = eval(
        &ctx,
        &read("N[List[List[-4, 2, -1], List[-5, -5, 0], List[-5, 0, -5]], 30]"),
    );
    let found = eval(&ctx, &Expr::call(Symbol::SCHUR_DECOMPOSITION, [a.clone()]));
    let [q, t] = found.args() else {
        panic!("{a:?}: {found:?}");
    };
    for (i, row) in t.args().iter().enumerate() {
        for x in &row.args()[..i] {
            assert_eq!(*x, Expr::from(0), "{a:?}: T = {t:?}");
        }
    }
    let ident = Expr::call(Symbol::IDENTITY_MATRIX, [Expr::from(3)]);
    assert!(
        holds_zero(&ctx, &(dot(&adjoint(q), q) - ident)),
        "{a:?}: Q = {q:?}"
    );
    let back = dot(&dot(q, t), &adjoint(q)) - a.clone();
    assert!(holds_zero(&ctx, &back), "{a:?}: {found:?}");
}

/// `det(λ I − A)` by the characteristic polynomial's coefficients, unevaluated.
fn characteristic_at(ctx: &Context, a: &Expr, lambda: &Expr) -> Expr {
    let c = eval(
        ctx,
        &Expr::call(Symbol::CHARACTERISTIC_POLYNOMIAL, [a.clone()]),
    );
    // By Horner's scheme: no 0⁰ at λ = 0.
    c.args()
        .iter()
        .fold(Expr::from(0), |acc, ci| acc * lambda.clone() + ci.clone())
}

/// `Eigenvalues` of 3 × 3 ball matrices (CAS-502): `n` balls, each holding
/// a zero of `det(λ I − A)`, real ones real; a repeated eigenvalue is not
/// certified and goes to the characteristic polynomial's roots.
#[test]
fn three_by_three_eigenvalues() {
    let ctx = Context::new();
    for (a, real) in [
        ("List[List[2, 1, 0], List[1, 3, 1], List[0, 1, 4]]", true),
        ("List[List[0, -1, 0], List[1, 0, 0], List[0, 0, 2]]", false),
        // A fuzz finding: −15, 0 and 0, exact zeros from the polynomial.
        (
            "List[List[-5, -5, -5], List[-5, -5, -5], List[-5, -5, -5]]",
            false,
        ),
        (
            "List[List[1, 2, 3, 4], List[0, 5, 6, 7], List[1, 0, 2, 1], List[3, 1, 0, 1]]",
            false,
        ),
    ] {
        let a = eval(&ctx, &read(&format!("N[{a}, 30]")));
        let values = eval(&ctx, &Expr::call(Symbol::EIGENVALUES, [a.clone()]));
        let n = a.args().len();
        assert!(
            values.head() == Some(&Expr::from(Symbol::LIST)) && values.args().len() == n,
            "{a:?}: {values:?}"
        );
        for lambda in values.args() {
            if real {
                assert!(
                    matches!(lambda.view(), crate::expr::View::Ball(_)),
                    "{a:?}: {values:?}"
                );
            }
            // `det(λ I − A)`, from the characteristic polynomial: `Det` of
            // a ball matrix that may be singular stays.
            let det = characteristic_at(&ctx, &a, lambda);
            let det = Expr::call(Symbol::LIST, [Expr::call(Symbol::LIST, [det])]);
            assert!(holds_zero(&ctx, &det), "{a:?}: {lambda:?}");
        }
    }
    // N[3 I]: 3 thrice, not certified, from the polynomial's roots.
    let a = eval(&ctx, &read("N[Times[3, IdentityMatrix[3]], 30]"));
    let values = eval(&ctx, &Expr::call(Symbol::EIGENVALUES, [a.clone()]));
    // Diagonal: the polynomial's roots are 3 thrice, or the call stays.
    if values.head() == Some(&Expr::from(Symbol::LIST)) {
        assert_eq!(values.args().len(), 3, "{values:?}");
    }
}
