//! `Integrate` (CAS-DOC-9, CAS-193): antiderivatives and definite integrals
//! in one symbol, Xcas's `integrate` and `int`, without a constant of
//! integration.
//!
//! - `Integrate[f]` is `Integrate[f, x]`, as giac's `int(f)` (CAS-578).
//! - Lists thread over the integrand (CAS-194).
//! - What is free of the variable `x` is `f x`.
//! - Sums go term by term, and the terms that do not integrate stay under
//!   one `Integrate`, as giac's `x + f(x)` gives `x^2/2 + integrate(f(x), x)`.
//! - The factors of a product free of `x` come out of its antiderivative;
//!   when the rest does not integrate, the product stays whole, as giac's
//!   `integrate(2*f(x),x)`.
//! - The table at linear arguments `u = a x + b`, `a` and `b` free of `x`
//!   (CAS-DOC-9 §4, CAS-195), each entry over `a`: `u^n` is
//!   `u^(n+1) / (n+1)` for `n` free of `x`, giac's answer even for a
//!   symbolic `n`, and `u^-1` is `Log[Abs[u]]`; `Exp[u]` and `E^u` are
//!   themselves, `c^u` is `c^u / Log[c]`; `Sin`, `Cos`, `Tan` (`−ln|cos u|`),
//!   `Sinh`, `Cosh`, `Tanh` (`ln cosh u`) and `Log` (`u ln u − u`); `1/√(α + β x²)` with `α > 0 > β` is an
//!   arcsine, `1/(α + β x²)` with `α, β > 0` and `1/(1 + u²)` arctangents;
//!   `√q` and `1/√q` for `q = a x² + b x + c`, rationals, the square
//!   completed (CAS-428): an inverse hyperbolic sine, a logarithm or an
//!   arcsine as `a` and `q`'s minimum are signed, so a parabola's length
//!   `∫ √(1 + 4x²)` is `x √(1 + 4x²)/2 + asinh(2x)/4`.
//! - Polynomials in `x`, through the conversion of CAS-DOC-8 §2 (CAS-194):
//!   each term `c x^k` is `c x^(k+1) / (k+1)`, over the common denominator.
//! - Rational functions of `x` with numeric coefficients (CAS-196), through
//!   cas-poly: the polynomial part, Hermite's rational part, and the
//!   logarithms with rational residues, `ln|S|` where `S` has a real root
//!   and `ln S` where it has none; pairs of conjugate quadratic residues
//!   (CAS-197), two logarithms joined for real ones, a logarithm and
//!   Rioboo's arctangents of polynomials for complex ones; the part whose
//!   residues are of degree 3 or more stays under `Integrate`.
//! - Heuristics on what is left (CAS-199, `heuristics`): an exponential
//!   times a sine or cosine; a polynomial times an exponential, sine or
//!   cosine, by parts; derivative-divides, `2x exp(x²)` as `exp(u)` in
//!   `u = x²`; a polynomial times a logarithm or an inverse trigonometric
//!   function, by parts; products of sines and cosines, linearised.
//!
//! `Integrate[f, x, a, b]`, and Mathematica's `Integrate[f, {x, a, b}]`, is
//! `F(b) − F(a)` where the integrand is shown continuous between the bounds,
//! and so the antiderivative `F` (CAS-198, `definite`); an improper one, by
//! the limits of `F` at the bounds and at rational poles inside (CAS-207),
//! or it stays, with a warning. Where the integrand has `Abs[u]`, `Sign[u]`
//! or `HeavisideTheta[u]`, the interval splits at the zeros of `u` between
//! the bounds, and on each piece `Abs[u]` is `±u`, `Sign[u]` is `±1` and
//! `HeavisideTheta[u]` is 1 or 0 (CAS-316, `piecewise`). A definite
//! integrand holding `Integrate` within `Integrate` (`holds_nested`, at
//! depth 2 or more) leaves the call before the sifting, `piecewise` and indicator
//! paths evaluate it again, each of which would re-run the level below,
//! 2^n in all (CAS-650, CAS-720); the general path refuses it as well
//! (`definite::integral`), so no answer is lost. Each call that
//! rewrites takes one step, `"Integrate"`, whose identity `D[F, x] = f`
//! `Trace::verify` checks.

#![allow(
    clippy::many_single_char_names,
    reason = "the names of the calculus: f in x from a to b, n and m exponents"
)]

use cas_num::algebra::{GaussianIntegers, Integers, Rationals};
use cas_num::{Integer, Natural, Rational};
use cas_poly::{
    Cancel, Cancelled, Dense, DenseRing, Pair, Ratio, RationalIntegral, Sparse, SparseRing, Surd,
};

use super::polynomial::{Numbers, convert};
use super::radical::square_root;
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::poly::{Fraction, Polynomials};
use crate::symbol::Symbol;

type Native = Result<Option<Expr>, EvalError>;

/// The integrand, the variable, and the bounds of a definite integral.
type Parts<'e> = (&'e Expr, &'e Expr, Option<[&'e Expr; 2]>);

/// The parts of `Integrate[f, x]`, `Integrate[f, x, a, b]` or
/// `Integrate[f, {x, a, b}]`, the variable a symbol.
fn parts(e: &Expr) -> Option<Parts<'_>> {
    let (f, x, bounds) = match e.args() {
        [f, x] if x.head() == Some(&Expr::from(Symbol::LIST)) => match x.args() {
            [x, a, b] => (f, x, Some([a, b])),
            _ => return None,
        },
        [f, x] => (f, x, None),
        [f, x, a, b] => (f, x, Some([a, b])),
        _ => return None,
    };
    x.as_symbol().is_some().then_some((f, x, bounds))
}

pub(super) fn integrate(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if let [f] = e.args() {
        // giac's `int(f)` integrates in `x` (CAS-578).
        let x = Expr::from(Symbol::new("x"));
        return integrate(ev, &Expr::call(Symbol::INTEGRATE, [f.clone(), x]));
    }
    let Some((f, x, bounds)) = parts(e) else {
        return Ok(None);
    };
    let result = if f.head() == Some(&Expr::from(Symbol::LIST)) {
        // Lists thread over the integrand alone.
        let mut args = e.args().to_vec();
        Expr::call(
            Symbol::LIST,
            f.args().iter().map(|fi| {
                args[0] = fi.clone();
                Expr::call(Symbol::INTEGRATE, args.clone())
            }),
        )
    } else if bounds.is_some() && super::holds_nested(f, Symbol::INTEGRATE) {
        // Before any path evaluates the nested input again (CAS-720).
        return Ok(None);
    } else if let Some(sifted) = match bounds {
        // A delta in a definite integral sifts (CAS-DOC-18 §2).
        Some(bounds) if f.contains(&Expr::from(Symbol::DIRAC_DELTA)) => {
            definite::sifting(ev, f, x, bounds)?
        }
        _ => None,
    } {
        sifted
    } else if let Some(split) = match bounds {
        // `Abs`, `Sign` and `HeavisideTheta` split the interval
        // (CAS-DOC-25 §5).
        Some(bounds) if !piecewise::switches(f, x).is_empty() => {
            piecewise::integral(ev, e, f, x, bounds)?
        }
        _ => None,
    } {
        split
    } else if bounds.is_some() && f.contains(&Expr::from(Symbol::PIECEWISE)) {
        // A branchwise antiderivative need not be continuous, so its values
        // at the bounds would not give the integral: indicator functions
        // instead, which split the interval (CAS-DOC-53 §3).
        let Some(g) = super::piecewise::indicators(f, x) else {
            return Ok(None);
        };
        let mut args = e.args().to_vec();
        args[0] = ev.eval(&g)?;
        match integrate(ev, &Expr::call(Symbol::INTEGRATE, args))? {
            Some(value) => value,
            None => return Ok(None),
        }
    } else {
        let Some(antiderivative) = integral(ev, e, f, x)? else {
            return Ok(None);
        };
        match bounds {
            None => antiderivative,
            Some(bounds) => match definite::integral(ev, e, f, x, &antiderivative, bounds)? {
                Some(value) => value,
                None => return Ok(None),
            },
        }
    };
    ev.step("Integrate", e, &result);
    Ok(Some(result))
}

/// An antiderivative of `f` in `x`, the parts that do not integrate kept
/// under `Integrate`; `None` when no part integrates.
fn integral(ev: &mut Eval<'_>, e: &Expr, f: &Expr, x: &Expr) -> Result<Option<Expr>, EvalError> {
    integral_at(ev, e, f, x, 0)
}

/// [`integral`] with the heuristics of CAS-199 nested `depth` deep.
fn integral_at(
    ev: &mut Eval<'_>,
    e: &Expr,
    f: &Expr,
    x: &Expr,
    depth: u8,
) -> Result<Option<Expr>, EvalError> {
    if !f.contains(x) {
        return Ok(Some(f.clone() * x.clone()));
    }
    if f == x {
        return Ok(Some(x.pow(2) / 2));
    }
    match f.head().and_then(Expr::as_symbol) {
        Some(Symbol::PIECEWISE) => {
            // Branch by branch (CAS-DOC-53 §2), every branch or none.
            let (pairs, default) = super::piecewise::branches(f.args());
            let mut whole = |v: &Expr| -> Result<Option<Expr>, EvalError> {
                Ok(integral_at(ev, e, v, x, depth)?
                    .filter(|g| !g.contains(&Expr::from(Symbol::INTEGRATE))))
            };
            let mut done = Vec::with_capacity(pairs.len());
            for (c, v) in pairs {
                let Some(g) = whole(v)? else {
                    return Ok(None);
                };
                done.push((c.clone(), g));
            }
            let default = match default {
                Some(d) => match whole(d)? {
                    Some(g) => Some(g),
                    None => return Ok(None),
                },
                None => None,
            };
            Ok(Some(super::piecewise::piecewise(&done, default)))
        }
        Some(Symbol::PLUS) => {
            let mut done = Vec::new();
            let mut rest = Vec::new();
            for t in f.args() {
                match integral_at(ev, e, t, x, depth)? {
                    Some(g) => done.push(g),
                    None => rest.push(t.clone()),
                }
            }
            if done.is_empty() {
                return Ok(None);
            }
            if !rest.is_empty() {
                let rest: Expr = rest.into_iter().sum();
                done.push(Expr::call(Symbol::INTEGRATE, [rest, x.clone()]));
            }
            Ok(Some(done.into_iter().sum()))
        }
        Some(Symbol::TIMES) => {
            let (constant, varying): (Vec<Expr>, Vec<Expr>) =
                f.args().iter().cloned().partition(|a| !a.contains(x));
            if constant.is_empty() {
                return match rational(ev, e, f, x)? {
                    Some(g) => Ok(Some(g)),
                    None => heuristics::integral(ev, e, f, x, depth),
                };
            }
            // When the rest does not integrate, the product stays whole, as
            // giac leaves integrate(2*f(x),x).
            let varying: Expr = varying.into_iter().product();
            Ok(integral_at(ev, e, &varying, x, depth)?
                .map(|g| constant.into_iter().product::<Expr>() * g))
        }
        _ => match table(f, x) {
            Some(g) => Ok(Some(g)),
            None => match rational(ev, e, f, x)? {
                Some(g) => Ok(Some(g)),
                None => heuristics::integral(ev, e, f, x, depth),
            },
        },
    }
}

/// The coefficient `a` of `u = a x + b`, `a` and `b` free of `x`; `None`
/// when `u` is not linear in `x`.
fn slope(u: &Expr, x: &Expr) -> Option<Expr> {
    // The coefficient of `x` in a term `c x`.
    let coefficient = |t: &Expr| -> Option<Expr> {
        if t == x {
            return Some(Expr::from(1));
        }
        if t.head() != Some(&Expr::from(Symbol::TIMES)) {
            return None;
        }
        let mut rest = Vec::new();
        let mut found = false;
        for factor in t.args() {
            if factor == x && !found {
                found = true;
            } else if factor.contains(x) {
                return None;
            } else {
                rest.push(factor.clone());
            }
        }
        found.then(|| rest.into_iter().product())
    };
    if let Some(a) = coefficient(u) {
        return Some(a);
    }
    if u.head() != Some(&Expr::from(Symbol::PLUS)) {
        return None;
    }
    let mut a = Vec::new();
    for t in u.args() {
        if t.contains(x) {
            a.push(coefficient(t)?);
        }
    }
    (!a.is_empty()).then(|| a.into_iter().sum())
}

fn call(head: Symbol, arg: Expr) -> Expr {
    Expr::call(head, [arg])
}

/// `f` from the table of antiderivatives at linear arguments `u = a x + b`
/// (CAS-DOC-9 §4), each entry over `a`.
fn table(f: &Expr, x: &Expr) -> Option<Expr> {
    let log_abs = |u: Expr| call(Symbol::LOG, call(Symbol::ABS, u));
    match (f.head()?.as_symbol()?, f.args()) {
        (Symbol::POWER, [u, n]) if !n.contains(x) => {
            let Some(a) = slope(u, x) else {
                return reciprocal_logarithm(u, n, x)
                    .or_else(|| quadratic(u, n, x))
                    .or_else(|| root_of_quadratic(u, &n.to_rational()?, x));
            };
            if n.as_i64() == Some(-1) {
                return Some(log_abs(u.clone()) / a);
            }
            let m = n.clone() + 1;
            Some(u.pow(m.clone()) / (m * a))
        }
        (Symbol::POWER, [c, u]) if !c.contains(x) => {
            let a = slope(u, x)?;
            // Log[E] stays as it is: E^u is the exponential's case.
            if c.as_symbol() == Some(Symbol::E) {
                return Some(f.clone() / a);
            }
            Some(f.clone() / (a * call(Symbol::LOG, c.clone())))
        }
        (Symbol::EXP, [u]) => Some(f.clone() / slope(u, x)?),
        (Symbol::SIN, [u]) => Some(-call(Symbol::COS, u.clone()) / slope(u, x)?),
        (Symbol::COS, [u]) => Some(call(Symbol::SIN, u.clone()) / slope(u, x)?),
        (Symbol::TAN, [u]) => {
            let a = slope(u, x)?;
            Some(-log_abs(call(Symbol::COS, u.clone())) / a)
        }
        // The hyperbolic functions (CAS-DOC-15 §2): cosh > 0, so tanh's is a
        // logarithm without an absolute value.
        (Symbol::SINH, [u]) => Some(call(Symbol::COSH, u.clone()) / slope(u, x)?),
        (Symbol::COSH, [u]) => Some(call(Symbol::SINH, u.clone()) / slope(u, x)?),
        (Symbol::TANH, [u]) => {
            let a = slope(u, x)?;
            Some(call(Symbol::LOG, call(Symbol::COSH, u.clone())) / a)
        }
        (Symbol::LOG, [u]) => {
            let a = slope(u, x)?;
            Some((u.clone() * f.clone() - u.clone()) / a)
        }
        // The step and the delta (CAS-DOC-18 §2): u θ(u), and θ(u).
        (Symbol::HEAVISIDE_THETA, [u]) => {
            let a = slope(u, x)?;
            Some(u.clone() * f.clone() / a)
        }
        (Symbol::DIRAC_DELTA, [u]) => Some(call(Symbol::HEAVISIDE_THETA, u.clone()) / slope(u, x)?),
        // The special functions (CAS-DOC-31 §4), by parts: `u f(u) − ∫ u f′(u)`.
        (Symbol::EXP_INTEGRAL_EI, [u]) => {
            let a = slope(u, x)?;
            Some((u.clone() * f.clone() - Expr::from(Symbol::E).pow(u.clone())) / a)
        }
        (Symbol::SIN_INTEGRAL, [u]) => {
            let a = slope(u, x)?;
            Some((u.clone() * f.clone() + call(Symbol::COS, u.clone())) / a)
        }
        (Symbol::COS_INTEGRAL, [u]) => {
            let a = slope(u, x)?;
            Some((u.clone() * f.clone() - call(Symbol::SIN, u.clone())) / a)
        }
        (Symbol::ERF | Symbol::ERFC, [u]) => {
            let a = slope(u, x)?;
            let gauss =
                Expr::from(Symbol::E).pow(-u.pow(2)) / call(Symbol::SQRT, Expr::from(Symbol::PI));
            let gauss = if f.head() == Some(&Expr::from(Symbol::ERF)) {
                gauss
            } else {
                -gauss
            };
            Some((u.clone() * f.clone() + gauss) / a)
        }
        (Symbol::POLY_GAMMA, [u, m]) => {
            let a = slope(u, x)?;
            let m = m.as_i64().filter(|&m| m >= 1)?;
            Some(Expr::call(Symbol::POLY_GAMMA, [u.clone(), Expr::from(m - 1)]) / a)
        }
        (Symbol::LAMBERT_W, [u, ..]) => {
            let a = slope(u, x)?;
            Some(u.clone() * (f.clone() - 1 + f.pow(-1)) / a)
        }
        // The Bessel and Airy functions (CAS-DOC-34 §5): `C_1′ = ∓C_0`, and
        // `Ai′` and `Bi′` integrate to `Ai` and `Bi`.
        (Symbol::BESSEL_J | Symbol::BESSEL_Y | Symbol::BESSEL_I | Symbol::BESSEL_K, [n, u])
            if n.as_i64() == Some(1) =>
        {
            let a = slope(u, x)?;
            let head = f.head()?.as_symbol()?;
            let zero = Expr::call(head, [Expr::from(0), u.clone()]);
            Some(if head == Symbol::BESSEL_I {
                zero / a
            } else {
                -zero / a
            })
        }
        (Symbol::AIRY_AI_PRIME, [u]) => Some(call(Symbol::AIRY_AI, u.clone()) / slope(u, x)?),
        (Symbol::AIRY_BI_PRIME, [u]) => Some(call(Symbol::AIRY_BI, u.clone()) / slope(u, x)?),
        _ => None,
    }
}

/// `1/log(a x + b)`, `Ei(log(a x + b))/a` (CAS-DOC-31 §4), giac's `Li`
/// written out.
fn reciprocal_logarithm(u: &Expr, n: &Expr, x: &Expr) -> Option<Expr> {
    if n.as_i64() != Some(-1) || u.head() != Some(&Expr::from(Symbol::LOG)) {
        return None;
    }
    let [v] = u.args() else {
        return None;
    };
    let a = slope(v, x)?;
    Some(call(Symbol::EXP_INTEGRAL_EI, u.clone()) / a)
}

/// `q^n` with `q = α + β x²`, `α` and `β` rationals, as an arcsine for
/// `n = −1/2` and `α > 0 > β`, `asin(x √(−β/α)) / √(−β)`, or an
/// arctangent for `n = −1` and `α, β > 0`, `atan(x √(β/α)) / √(α β)`; and
/// `(1 + u²)^−1` for a linear `u`, `atan(u) / a`.
fn quadratic(q: &Expr, n: &Expr, x: &Expr) -> Option<Expr> {
    let n = n.to_rational()?;
    let minus_one = Rational::from(Integer::from(-1));
    let minus_half = Rational::new(Integer::from(-1), Integer::from(2));
    let sqrt =
        |r: Rational| Expr::from(r).pow(Expr::from(Rational::new(Integer::ONE, Integer::from(2))));
    if n == minus_one
        && let [one, square] = q.args()
        && q.head() == Some(&Expr::from(Symbol::PLUS))
        && one.as_i64() == Some(1)
        && square.head() == Some(&Expr::from(Symbol::POWER))
        && square.args()[1].as_i64() == Some(2)
        && let Some(a) = slope(&square.args()[0], x)
    {
        return Some(call(Symbol::ARC_TAN, square.args()[0].clone()) / a);
    }
    let (alpha, beta) = even_quadratic(q, x)?;
    if n == minus_half && alpha.is_positive() && beta.is_negative() {
        let scale = sqrt(&-&beta / &alpha);
        return Some(call(Symbol::ARC_SIN, x.clone() * scale) / sqrt(-beta));
    }
    if n == minus_one && alpha.is_positive() && beta.is_positive() {
        let scale = sqrt(&beta / &alpha);
        return Some(call(Symbol::ARC_TAN, x.clone() * scale) / sqrt(&alpha * &beta));
    }
    None
}

/// `q` as `a x² + b x + c`, rationals, `a` not 0.
pub(super) fn quadratic_coefficients(q: &Expr, x: &Expr) -> Option<(Rational, Rational, Rational)> {
    if q.head() != Some(&Expr::from(Symbol::PLUS)) {
        return None;
    }
    let square = x.pow(2);
    let (mut a, mut b, mut c) = (Rational::ZERO, Rational::ZERO, Rational::ZERO);
    for t in q.args() {
        if let Some(r) = t.to_rational() {
            c = &c + &r;
            continue;
        }
        let (k, rest) = match (t.head().and_then(Expr::as_symbol), t.args()) {
            (Some(Symbol::TIMES), [k, rest]) => (k.to_rational()?, rest),
            _ => (Rational::ONE, t),
        };
        if *rest == square {
            a = &a + &k;
        } else if rest == x {
            b = &b + &k;
        } else {
            return None;
        }
    }
    (!a.is_zero()).then_some((a, b, c))
}

/// `q^(1/2)` and `q^(−1/2)` for `q = a x² + b x + c`, rationals (CAS-428),
/// the square completed, `q = a u² + k` for `u = x + b/(2a)`: `∫ q^(−1/2)`
/// is `asinh(u √(a/k))/√a` for `a, k > 0`, `ln|√a u + √q|/√a` for `a > 0 >
/// k`, `asin(u √(−a/k))/√(−a)` for `a < 0 < k`; and `∫ q^(1/2) = u √q/2 +
/// (k/2) ∫ q^(−1/2)`. Otherwise `None`: `q` a square times `a`, or never
/// positive.
fn root_of_quadratic(q: &Expr, n: &Rational, x: &Expr) -> Option<Expr> {
    let half = Rational::new(Integer::ONE, Integer::from(2));
    if *n != half && *n != -half.clone() {
        return None;
    }
    let (a, b, c) = quadratic_coefficients(q, x)?;
    let sqrt = |r: Rational| Expr::from(r).pow(Expr::from(half.clone()));
    let u = x.clone() + Expr::from(&b / &(&a * &Rational::from(Integer::from(2))));
    let k = &c - &(&(&b * &b) / &(&a * &Rational::from(Integer::from(4))));
    let root = q.pow(Expr::from(half.clone()));
    let reciprocal = if a.is_positive() && k.is_positive() {
        call(Symbol::ARC_SINH, u.clone() * sqrt(&a / &k)) / sqrt(a.clone())
    } else if a.is_positive() && k.is_negative() {
        let inner = sqrt(a.clone()) * u.clone() + root.clone();
        call(Symbol::LOG, call(Symbol::ABS, inner)) / sqrt(a.clone())
    } else if a.is_negative() && k.is_positive() {
        call(Symbol::ARC_SIN, u.clone() * sqrt(-(&a / &k))) / sqrt(-a.clone())
    } else {
        return None;
    };
    Some(if n.is_positive() {
        u * root / 2 + Expr::from(&k / &Rational::from(Integer::from(2))) * reciprocal
    } else {
        reciprocal
    })
}

/// `q` as `α + β x²`, `α` and `β` rationals, `β` not 0.
fn even_quadratic(q: &Expr, x: &Expr) -> Option<(Rational, Rational)> {
    if q.head() != Some(&Expr::from(Symbol::PLUS)) {
        return None;
    }
    let square = x.pow(2);
    let (mut alpha, mut beta) = (None, None);
    for t in q.args() {
        if let Some(r) = t.to_rational() {
            alpha = Some(r);
        } else if *t == square {
            beta = Some(Rational::ONE);
        } else if let [c, s] = t.args()
            && t.head() == Some(&Expr::from(Symbol::TIMES))
            && *s == square
            && let Some(r) = c.to_rational()
        {
            beta = Some(r);
        } else {
            return None;
        }
    }
    Some((alpha?, beta?))
}

/// `f` as a rational function whose generators but `x` are free of `x`,
/// with `x`'s index; `None` when it is not one.
fn in_x(
    ev: &mut Eval<'_>,
    e: &Expr,
    f: &Expr,
    x: &Expr,
) -> Result<Option<(Polynomials, usize)>, EvalError> {
    let Some(p) = convert(ev, e, std::slice::from_ref(f), false)? else {
        return Ok(None);
    };
    let Some(k) = p.variable(x) else {
        return Ok(None);
    };
    if p.generators()
        .iter()
        .enumerate()
        .any(|(j, g)| j != k && g.contains(x))
    {
        return Ok(None);
    }
    Ok(Some((p, k)))
}

/// The antiderivative of `f` as a rational function of `x` (CAS-DOC-9 §3):
/// over a denominator free of `x`, term by term, `c x^k` to
/// `c x^(k+1) / (k+1)` (CAS-194); otherwise, with `x` the only generator,
/// by cas-poly's integration of rational functions over ℚ (CAS-196), the
/// part whose residues are not rational kept under `Integrate`. `None` when
/// nothing integrates.
fn rational(ev: &mut Eval<'_>, e: &Expr, f: &Expr, x: &Expr) -> Result<Option<Expr>, EvalError> {
    let Some((p, k)) = in_x(ev, e, f, x)? else {
        return Ok(None);
    };
    let n = p.generators().len();
    let (num, den) = match &p.fractions()[0] {
        Fraction::Integers { num, den } => {
            let ring = SparseRing::new(Integers, n);
            if let Some(g) = terms_integrated(&p, &ring, num, den, k) {
                return Ok(Some(g));
            }
            (num, den)
        }
        Fraction::GaussianIntegers { num, den } => {
            let ring = SparseRing::new(GaussianIntegers, n);
            return Ok(terms_integrated(&p, &ring, num, den, k));
        }
    };
    // Coefficients with other generators wait for CAS-DOC-9 §3.4.
    if n != 1 {
        return Ok(None);
    }
    let ring = SparseRing::new(Integers, 1);
    let qx = DenseRing::new(Rationals);
    let to_q = |s: &Sparse<Integer>| {
        let dense = ring.to_dense(s, 0).expect("one variable");
        qx.poly(
            dense
                .coeffs()
                .iter()
                .map(|c| Rational::from(c.clone()))
                .collect(),
        )
    };
    let cancel: &dyn Cancel = ev.context().interrupt_flag();
    let integral = qx
        .integrate_rational_with(&to_q(num), &to_q(den), cancel)
        .map_err(|Cancelled| EvalError::Interrupted)?;
    Ok(rational_expr(&integral, x))
}

/// The expression of cas-poly's `∫ A / D`: the polynomial and rational
/// parts, the logarithms of the primitive integer multiples of their
/// arguments, of their absolute values where they have real roots, as
/// giac's `ln(abs(x-1))` and `ln(x^2+1)`, the parts of the pairs of
/// quadratic residues, and what is left under `Integrate`. `None` when
/// nothing integrated, so that what is left does not come back as itself.
fn rational_expr(r: &RationalIntegral, x: &Expr) -> Option<Expr> {
    let (gn, gd) = &r.rational;
    if r.polynomial.is_zero() && gn.is_zero() && r.logarithms.is_empty() && r.pairs.is_empty() {
        return None;
    }
    let mut terms = Vec::new();
    if !r.polynomial.is_zero() {
        terms.push(dense_expr(&r.polynomial, x));
    }
    if !gn.is_zero() {
        terms.push(dense_expr(gn, x) / dense_expr(gd, x));
    }
    for log in &r.logarithms {
        let argument = dense_expr(&primitive(&log.argument), x);
        let argument = if log.real_root {
            call(Symbol::ABS, argument)
        } else {
            argument
        };
        terms.push(Expr::from(log.coefficient.clone()) * call(Symbol::LOG, argument));
    }
    terms.extend(r.pairs.iter().flat_map(|pair| pair_terms(pair, x)));
    if let Some((p, q)) = &r.rest {
        let rest = dense_expr(p, x) / dense_expr(q, x);
        terms.push(Expr::call(Symbol::INTEGRATE, [rest, x.clone()]));
    }
    Some(terms.into_iter().sum())
}

/// The terms of a pair of conjugate residues `u ± v √d` (CAS-197), surds
/// written as `Power` writes them, `k √m`: real ones,
/// `u ln|N| + v √d ln|S / S̄|`, the two logarithms joined as giac joins
/// them, `(√5/5) ln|(2x − 1 − √5)/(2x − 1 + √5)|`, without the absolute
/// values when `N` has no real root; complex ones,
/// `u ln N + v √−d Σ 2 atan(Qⱼ)`, Rioboo's arctangents of polynomials,
/// `(2√3/3) atan((√3/3)(2x + 1))`, a sign out of each as it is odd.
fn pair_terms(pair: &Pair, x: &Expr) -> Vec<Expr> {
    let log = |e: Expr, real_root: bool| {
        call(
            Symbol::LOG,
            if real_root { call(Symbol::ABS, e) } else { e },
        )
    };
    let (u, norm, real_root) = match pair {
        Pair::Real {
            u, norm, real_root, ..
        } => (u, norm, *real_root),
        Pair::Complex { u, norm, .. } => (u, norm, false),
    };
    let mut terms = Vec::new();
    if !u.is_zero() {
        let norm = dense_expr(&primitive(norm), x);
        terms.push(scaled(u.clone(), log(norm, real_root)));
    }
    match pair {
        Pair::Real { d, v, s, .. } => {
            let (k, m) = square_root(d);
            let (_, a, b) = surd_parts(s, &k, &m);
            let minus_b: Vec<Rational> = b.iter().map(|c| -c).collect();
            let ratio = surd_expr(&a, &b, &m, x) / surd_expr(&a, &minus_b, &m, x);
            terms.push(scaled(v * &k, times_root(&m, log(ratio, real_root))));
        }
        Pair::Complex { d, v, atans, .. } => {
            let (k, m) = square_root(&-d);
            let scale = &(v * &k) * &Rational::from(Integer::from(2));
            for q in atans {
                let (c, a, b) = surd_parts(q, &k, &m);
                let atan = call(Symbol::ARC_TAN, scaled(c.abs(), surd_expr(&a, &b, &m, x)));
                let scale = if c.is_negative() {
                    -&scale
                } else {
                    scale.clone()
                };
                terms.push(scaled(scale, times_root(&m, atan)));
            }
        }
    }
    terms
}

/// A polynomial over ℚ(√D), its coefficients `aₖ + bₖ √D` with
/// `√D = k √m`, as `c (A + B √m)`: `A` and `B` integer polynomials without
/// a common factor, the leading coefficient of `A`, or of `B` when `A` is
/// 0, positive, and `B` 0 when `m` is 1.
fn surd_parts(
    coeffs: &[Surd],
    k: &Rational,
    m: &Natural,
) -> (Rational, Vec<Rational>, Vec<Rational>) {
    let mut a: Vec<Rational> = coeffs.iter().map(|(a, _)| a.clone()).collect();
    let mut b: Vec<Rational> = coeffs.iter().map(|(_, b)| b * k).collect();
    if *m == Natural::from(1u64) {
        for (a, b) in a.iter_mut().zip(&mut b) {
            *a = &*a + &std::mem::replace(b, Rational::ZERO);
        }
    }
    let mut c = content(a.iter().chain(&b));
    if a.iter()
        .rev()
        .chain(b.iter().rev())
        .find(|c| !c.is_zero())
        .is_some_and(Rational::is_negative)
    {
        c = -c;
    }
    let divided = |p: &[Rational]| p.iter().map(|e| e / &c).collect();
    (c.clone(), divided(&a), divided(&b))
}

/// `A + B √m`, built, without a part that is 0.
fn surd_expr(a: &[Rational], b: &[Rational], m: &Natural, x: &Expr) -> Expr {
    let rational = coefficients_expr(a, x);
    if b.iter().all(Rational::is_zero) {
        return rational;
    }
    let surd = times_root(m, coefficients_expr(b, x));
    if a.iter().all(Rational::is_zero) {
        return surd;
    }
    rational + surd
}

/// `√m e`, `e` alone when `m` is 1.
fn times_root(m: &Natural, e: Expr) -> Expr {
    if *m == Natural::from(1u64) {
        return e;
    }
    let half = Expr::from(Rational::new(Integer::ONE, Integer::from(2)));
    Expr::from(Integer::from(m.clone())).pow(half) * e
}

/// `c e`, `e` alone when `c` is 1.
fn scaled(c: Rational, e: Expr) -> Expr {
    if c == Rational::ONE {
        e
    } else {
        Expr::from(c) * e
    }
}

/// `p` over ℚ as a polynomial in `x`, built.
fn dense_expr(p: &Dense<Rational>, x: &Expr) -> Expr {
    coefficients_expr(p.coeffs(), x)
}

/// `Σ cₖ xᵏ`, built.
fn coefficients_expr(coeffs: &[Rational], x: &Expr) -> Expr {
    coeffs
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_zero())
        .map(|(k, c)| match k {
            0 => Expr::from(c.clone()),
            1 => Expr::from(c.clone()) * x.clone(),
            _ => Expr::from(c.clone()) * x.pow(i64::try_from(k).expect("a degree in memory")),
        })
        .sum()
}

/// The primitive integer multiple of `p` with a positive leading
/// coefficient: `2x − 1` for `x − 1/2`.
fn primitive(p: &Dense<Rational>) -> Dense<Rational> {
    let mut c = content(p.coeffs().iter());
    if p.lead().is_some_and(Rational::is_negative) {
        c = -c;
    }
    DenseRing::new(Rationals).poly(p.coeffs().iter().map(|e| e / &c).collect())
}

/// The rational `c > 0` such that the `cs / c` are integers without a
/// common factor, 1 when they are all 0.
fn content<'a>(cs: impl Iterator<Item = &'a Rational> + Clone) -> Rational {
    let l = cs.clone().fold(Integer::ONE, |l, c| l.lcm(c.denom()));
    let g = cs.fold(Integer::ZERO, |g, c| {
        g.gcd((c * &Rational::from(l.clone())).numer())
    });
    if g.is_zero() {
        Rational::ONE
    } else {
        Rational::new(g, l)
    }
}

/// `num / den` integrated term by term in the variable `k`, `den` free of
/// it: with `l` the lcm of the `e + 1`, `Σ (l / (e + 1)) c x^(e+1) / (l den)`,
/// in integers.
fn terms_integrated<R: Numbers>(
    p: &Polynomials,
    ring: &SparseRing<R>,
    num: &Sparse<R::Elem>,
    den: &Sparse<R::Elem>,
    k: usize,
) -> Option<Expr> {
    if ring.degree(den, k).unwrap_or(0) > 0 {
        return None;
    }
    let l = num
        .terms()
        .map(|(e, _)| Integer::from(e[k] + 1))
        .fold(Integer::ONE, |l, m| l.lcm(&m));
    let base = ring.base();
    let shifted = ring.from_terms(num.terms().map(|(mut e, c)| {
        let m = Integer::from(e[k] + 1);
        e[k] += 1;
        (e, base.mul(c, &base.elem_integer(&l.div_exact(&m))))
    }));
    let den = ring.scale(den, &base.elem_integer(&l));
    Some(p.ratio_expr(&shifted, &den))
}

/// `g` as a polynomial in `x` over ℚ, `None` when it is not one.
pub(super) fn polynomial(
    ev: &mut Eval<'_>,
    e: &Expr,
    g: &Expr,
    x: &Expr,
) -> Result<Option<Dense<Rational>>, EvalError> {
    Ok(rational_function(ev, e, g, x)?.and_then(|(num, den)| {
        (den.degree() == Some(0)).then(|| {
            let qx = DenseRing::new(Rationals);
            let inverse = den.coeffs()[0].checked_recip().expect("not 0");
            qx.scale(&num, &inverse)
        })
    }))
}

/// `g` as a rational function of `x` alone over ℚ, `None` when it is not
/// one.
pub(super) fn rational_function(
    ev: &mut Eval<'_>,
    e: &Expr,
    g: &Expr,
    x: &Expr,
) -> Result<Option<Ratio>, EvalError> {
    let Some((p, _)) = in_x(ev, e, g, x)? else {
        return Ok(None);
    };
    if p.generators().len() != 1 {
        return Ok(None);
    }
    let Fraction::Integers { num, den } = &p.fractions()[0] else {
        return Ok(None);
    };
    let ring = SparseRing::new(Integers, 1);
    let qx = DenseRing::new(Rationals);
    let to_q = |s: &Sparse<Integer>| {
        let dense = ring.to_dense(s, 0).expect("one variable");
        qx.poly(
            dense
                .coeffs()
                .iter()
                .map(|c| Rational::from(c.clone()))
                .collect(),
        )
    };
    Ok(Some((to_q(num), to_q(den))))
}

mod definite;
mod heuristics;
mod piecewise;
mod rationalise;
mod risch;
mod special;
#[cfg(test)]
mod tests;

pub(super) use risch::risch;
