//! Numbers and infinities, as the arithmetic natives see them: exact ones,
//! and balls (CAS-DOC-5 §9.1), which absorb exact ones.

use std::borrow::Cow;
use std::cmp::Ordering;

use cas_num::ball::{Ball, ComplexBall};
use cas_num::{Complex, Integer, Rational};

use crate::context::Context;
use crate::expr::{Expr, View};
use crate::symbol::Symbol;

/// The value of a number atom: real values as rationals, so real arithmetic
/// never pays for an imaginary part, and balls, real or complex. The balls
/// are boxed, which keeps a `Num` as small as a `Complex`: exact arithmetic
/// moves no more than it did before them.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Num {
    Real(Rational),
    Complex(Complex),
    Ball(Box<Ball>),
    /// Its imaginary part is not exactly 0.
    ComplexBall(Box<ComplexBall>),
}

/// The guard bits of ball arithmetic: an operation runs at this many bits
/// more than its result keeps.
const GUARD: u64 = 16;

/// The least precision ball arithmetic keeps, a double's.
const MIN_BITS: u64 = 53;

/// The precisions ball arithmetic works with: the context's working
/// precision, and the most bits a ball result keeps, its
/// `Limits::number_bits`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Precision {
    pub(super) working: u64,
    pub(super) most: u64,
}

impl Precision {
    /// The precisions of `ctx`.
    pub(super) fn of(ctx: &Context) -> Precision {
        Precision {
            working: ctx.working_precision(),
            most: ctx.limits().number_bits,
        }
    }
}

/// The precisions to give arithmetic where no ball can occur: the
/// directions of infinities and exact roots. Exact arithmetic ignores them.
pub(super) const EXACT_ONLY: Precision = Precision {
    working: MIN_BITS,
    most: MIN_BITS,
};

/// The bits a ball result keeps (CAS-DOC-5 §9.1): the least accuracy of the
/// inexact balls among `operands`, since the least accurate bounds the
/// result, at least [`MIN_BITS`]; or with exact balls only, their longest
/// midpoint, at least the working precision (CAS-148), so that `1/3.0` has
/// the digits a precision set for it asks. At most `most` bits: a ball may
/// know far more than it was computed to, as `7.5` plus a ball of `2^-10^11`
/// knows `10^11` bits, and working at its accuracy would take that many.
/// `None` without a ball.
///
/// A complex ball's accuracy is relative to its larger part, as `N`
/// measures it. A ball around 0 has no relative accuracy, and its radius
/// alone bounds the error it adds, so it is left out; with nothing else,
/// the working precision applies, which is `N`'s inside its loop. Counted
/// as 0 bits, such a ball made every operation it took part in run at
/// [`MIN_BITS`], as `1 + (0 ± ε)i` after a cancellation did (CAS-290).
fn ball_bits(operands: &[&Num], precision: Precision) -> Option<u64> {
    let mut inexact: Option<u64> = None;
    let mut exact: Option<u64> = None;
    let mut around_zero = false;
    for n in operands {
        let accuracy = match n {
            Num::Real(_) | Num::Complex(_) => continue,
            Num::Ball(b) if b.is_exact() => {
                exact = Some(exact.unwrap_or(0).max(b.mid().bit_length()));
                continue;
            }
            Num::ComplexBall(z) if z.is_exact() => {
                let longest = z.re().mid().bit_length().max(z.im().mid().bit_length());
                exact = Some(exact.unwrap_or(0).max(longest));
                continue;
            }
            Num::Ball(b) => b.rel_accuracy_bits(),
            Num::ComplexBall(z) => z.rel_accuracy_bits(),
        };
        match u64::try_from(accuracy) {
            Ok(bits) if bits > 0 => inexact = Some(inexact.map_or(bits, |p| p.min(bits))),
            _ => around_zero = true,
        }
    }
    inexact
        .map(|bits| bits.max(MIN_BITS))
        .or(exact.map(|bits| bits.max(precision.working)))
        .or(around_zero.then_some(precision.working))
        .map(|bits| bits.min(precision.most.max(MIN_BITS)))
}

/// Bounds on `log2 |b|` from the exponents of its midpoint and radius and an
/// `f64` of the midpoint's fraction, with no ball arithmetic; `±∞` past an
/// `f64`'s range (CAS-719). `None` when `b` may be 0 or is nearly as wide as
/// it is far from 0.
#[allow(clippy::cast_precision_loss, reason = "an estimate")]
fn log2_range(b: &Ball) -> Option<(f64, f64)> {
    let mid = b.mid();
    if mid.is_zero() || !b.rad().is_finite() {
        return None;
    }
    // `rad < 2^rad.exponent` and `|mid| ≥ 2^(mid.exponent - 1)`: `r` bounds
    // the radius relative to `|mid|`.
    let r = if b.rad().is_zero() {
        0.0
    } else {
        let gap = &(b.rad().exponent() - mid.exponent()) + &Integer::ONE;
        if !gap.is_negative() {
            return None;
        }
        gap.to_i64().map_or(0.0, |g| (g.max(-1100) as f64).exp2())
    };
    let Some(e) = mid.exponent().to_i64() else {
        let far = if mid.exponent().is_negative() {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        return Some((far, far));
    };
    // `|mid| = f·2^e` with `1/2 ≤ f < 1`.
    let f = mid.mul_2exp(&-mid.exponent()).abs().to_f64();
    let log = e as f64 + f.log2();
    Some((
        log + (-r).ln_1p() / std::f64::consts::LN_2,
        log + r.ln_1p() / std::f64::consts::LN_2,
    ))
}

/// An upper bound on `log2 |b|`: `-∞` for exactly 0, `+∞` past an `f64`'s
/// range.
#[allow(clippy::cast_precision_loss, reason = "an estimate")]
fn log2_upper(b: &Ball) -> f64 {
    if let Some((_, hi)) = log2_range(b) {
        return hi;
    }
    if b.is_exact() && b.mid().is_zero() {
        return f64::NEG_INFINITY;
    }
    if !b.rad().is_finite() {
        return f64::INFINITY;
    }
    // Near 0 or wide: `|b| ≤ |mid| + rad < 4·rad + rad < 2^(rad.exponent + 3)`.
    b.rad()
        .exponent()
        .to_i64()
        .map_or(f64::INFINITY, |e| e as f64 + 3.0)
}

/// A complex ball rounded to `bits`.
fn round_complex(z: &ComplexBall, bits: u64) -> ComplexBall {
    ComplexBall::new(
        z.re().round_to_accuracy(bits),
        z.im().round_to_accuracy(bits),
    )
}

impl Num {
    /// The value of `e`, if it is a number atom.
    pub(super) fn of(e: &Expr) -> Option<Num> {
        match e.view() {
            View::Complex(z) => Some(Num::Complex(z.clone())),
            View::Ball(b) => Some(Num::Ball(Box::new(b.clone()))),
            View::ComplexBall(z) => Some(Num::ComplexBall(Box::new(z.clone()))),
            _ => e.to_rational().map(Num::Real),
        }
    }

    pub(super) fn zero() -> Num {
        Num::Real(Rational::from(0))
    }

    pub(super) fn one() -> Num {
        Num::Real(Rational::from(1))
    }

    /// Exactly 0, as `0.0` is too.
    pub(super) fn is_zero(&self) -> bool {
        match self {
            Num::Real(q) => q.is_zero(),
            Num::Complex(z) => z.is_zero(),
            Num::Ball(b) => b.is_exact() && b.mid().is_zero(),
            Num::ComplexBall(_) => false,
        }
    }

    /// Exactly 1 and exact: a ball coefficient stays, so `1.0 x` keeps the
    /// mark of its inexactness, as in Mathematica.
    pub(super) fn is_one(&self) -> bool {
        match self {
            Num::Real(q) => q.is_one(),
            Num::Complex(z) => z.is_one(),
            Num::Ball(_) | Num::ComplexBall(_) => false,
        }
    }

    pub(super) fn real(&self) -> Option<&Rational> {
        match self {
            Num::Real(q) => Some(q),
            _ => None,
        }
    }

    /// Whether this is a ball, real or complex.
    pub(super) fn is_ball(&self) -> bool {
        matches!(self, Num::Ball(_) | Num::ComplexBall(_))
    }

    fn complex(&self) -> Complex {
        match self {
            Num::Real(q) => Complex::from(q.clone()),
            Num::Complex(z) => z.clone(),
            Num::Ball(_) | Num::ComplexBall(_) => unreachable!("an exact number"),
        }
    }

    /// The canonical form of a complex value: a real one is real.
    fn from_complex(z: Complex) -> Num {
        if z.is_real() {
            Num::Real(z.re().clone())
        } else {
            Num::Complex(z)
        }
    }

    /// The canonical form of a complex ball: one whose imaginary part is
    /// exactly 0 is a real ball.
    fn from_complex_ball(z: ComplexBall) -> Num {
        if z.is_real() {
            Num::Ball(Box::new(z.re().clone()))
        } else {
            Num::ComplexBall(Box::new(z))
        }
    }

    /// A real value as a ball at `prec` bits.
    fn to_ball(&self, prec: u64) -> Option<Ball> {
        match self {
            Num::Real(q) => Some(Ball::from_rational(q, prec)),
            Num::Ball(b) => Some(Ball::clone(b)),
            Num::Complex(_) | Num::ComplexBall(_) => None,
        }
    }

    /// The value as a complex ball at `prec` bits.
    fn to_complex_ball(&self, prec: u64) -> ComplexBall {
        match self {
            Num::Real(q) => ComplexBall::from_real(Ball::from_rational(q, prec)),
            Num::Complex(z) => ComplexBall::from_complex(z, prec),
            Num::Ball(b) => ComplexBall::from_real(Ball::clone(b)),
            Num::ComplexBall(z) => ComplexBall::clone(z),
        }
    }

    /// `real(a, b, bits)` on real balls or `complex(a, b, bits)` on complex
    /// ones, at the guarded precision of [`ball_bits`], rounded back.
    fn ball_op(
        &self,
        other: &Num,
        precision: Precision,
        real: impl Fn(&Ball, &Ball, u64) -> Ball,
        complex: impl Fn(&ComplexBall, &ComplexBall, u64) -> ComplexBall,
    ) -> Num {
        let bits = ball_bits(&[self, other], precision).expect("a ball");
        let working = bits + GUARD;
        if let (Some(a), Some(b)) = (self.to_ball(working), other.to_ball(working)) {
            return Num::Ball(Box::new(real(&a, &b, working).round_to_accuracy(bits)));
        }
        let (a, b) = (
            self.to_complex_ball(working),
            other.to_complex_ball(working),
        );
        Num::from_complex_ball(round_complex(&complex(&a, &b, working), bits))
    }

    /// `real(x, bits)` of a real ball, or `complex(z, bits)` of a complex
    /// one and of a real ball where the real function has no finite value
    /// (`Log[-2.0]`, `ArcSin[2.0]`): the principal value, at the guarded
    /// precision of [`ball_bits`], rounded back. `None` for an exact value.
    pub(super) fn ball_function(
        &self,
        precision: Precision,
        real: impl Fn(&Ball, u64) -> Ball,
        complex: impl Fn(&ComplexBall, u64) -> ComplexBall,
    ) -> Option<Num> {
        let bits = ball_bits(&[self], precision)?;
        let prec = bits + GUARD;
        if let Num::Ball(x) = self {
            let y = real(x, prec);
            if y.is_finite() {
                return Some(Num::Ball(Box::new(y.round_to_accuracy(bits))));
            }
        }
        let z = complex(&self.to_complex_ball(prec), prec);
        Some(Num::from_complex_ball(round_complex(&z, bits)))
    }

    /// Exactly 0 or 1, and exact: identities of ball arithmetic too, which
    /// must leave a ball as it is. Ball arithmetic by an exact 1 would still
    /// grow the radius, so `Times[ball, x]` would not be a fixpoint.
    fn is_exact(&self, one: bool) -> bool {
        match self {
            Num::Real(q) => {
                if one {
                    q.is_one()
                } else {
                    q.is_zero()
                }
            }
            _ => false,
        }
    }

    /// `k` when this is exactly `k/2` for an odd `k` that fits an `i64`.
    fn odd_halves(&self) -> Option<i64> {
        match self {
            Num::Real(q) if *q.denom() == Integer::from(2) => q.numer().to_i64(),
            // The lowest bit of an exact ball's midpoint weighs 1/2.
            Num::Ball(b) if b.is_exact() && !b.mid().is_zero() => {
                let low = b.mid().exponent() - &Integer::from(b.mid().bit_length());
                if low != Integer::from(-1) {
                    return None;
                }
                b.mid().to_rational().numer().to_i64()
            }
            _ => None,
        }
    }

    /// Exactly -1.
    fn is_minus_one(&self) -> bool {
        matches!(self, Num::Real(q) if *q == Rational::from(-1))
    }

    /// `-self`, exactly.
    pub(super) fn negated(&self) -> Num {
        match self {
            Num::Real(q) => Num::Real(-q),
            Num::Complex(z) => Num::Complex(-z),
            Num::Ball(b) => Num::Ball(Box::new(b.neg())),
            Num::ComplexBall(z) => Num::ComplexBall(Box::new(z.neg())),
        }
    }

    /// `self + other`; balls at the precision of [`ball_bits`].
    pub(super) fn add(&self, other: &Num, precision: Precision) -> Num {
        match (self, other) {
            (Num::Real(a), Num::Real(b)) => Num::Real(a + b),
            _ if self.is_ball() || other.is_ball() => {
                if self.is_exact(false) {
                    return other.clone();
                }
                if other.is_exact(false) {
                    return self.clone();
                }
                self.ball_op(other, precision, Ball::add, ComplexBall::add)
            }
            _ => Num::from_complex(&self.complex() + &other.complex()),
        }
    }

    /// `self · other`; balls at the precision of [`ball_bits`].
    pub(super) fn mul(&self, other: &Num, precision: Precision) -> Num {
        match (self, other) {
            (Num::Real(a), Num::Real(b)) => Num::Real(a * b),
            _ if self.is_ball() || other.is_ball() => {
                if self.is_exact(true) {
                    return other.clone();
                }
                if other.is_exact(true) {
                    return self.clone();
                }
                // Negation is exact too, so `-ball(c, r)` keeps its midpoint
                // (CAS-148).
                if self.is_minus_one() {
                    return other.negated();
                }
                if other.is_minus_one() {
                    return self.negated();
                }
                self.ball_op(other, precision, Ball::mul, ComplexBall::mul)
            }
            _ => Num::from_complex(&self.complex() * &other.complex()),
        }
    }

    /// `self^n`; `None` for zero to a negative power. A ball containing 0
    /// to a negative power is the indeterminate ball, which becomes
    /// `Indeterminate`.
    pub(super) fn pow(&self, n: i64, precision: Precision) -> Option<Num> {
        if self.is_zero() && n < 0 {
            return None;
        }
        Some(match self {
            Num::Real(q) => Num::Real(q.pow(n)),
            Num::Complex(z) => Num::from_complex(z.pow(n)),
            Num::Ball(b) => {
                let bits = ball_bits(&[self], precision).expect("a ball");
                Num::Ball(Box::new(b.pow(n, bits + GUARD).round_to_accuracy(bits)))
            }
            Num::ComplexBall(z) => {
                let bits = ball_bits(&[self], precision).expect("a ball");
                Num::from_complex_ball(round_complex(&z.pow_int(n, bits + GUARD), bits))
            }
        })
    }

    /// `self^exponent` when either is a ball: `x^y`, the real root of odd
    /// order in the Real domain for a negative `x` and an exact `p/q` of odd
    /// `q` (O7), and the principal complex power when the real one has no
    /// value. `None` for 0 to a negative or 0th power, which the caller
    /// decides.
    pub(super) fn ball_power(
        &self,
        exponent: &Num,
        real_domain: bool,
        precision: Precision,
    ) -> Option<Num> {
        let bits = ball_bits(&[self, exponent], precision)?;
        let working = bits + GUARD;
        if self.is_zero() && !matches!(exponent.sign(), Some(Ordering::Greater)) {
            return None;
        }
        if let (Some(x), Some(y)) = (self.to_ball(working), exponent.to_ball(working)) {
            if let (true, Some(q)) = (real_domain, exponent.real()) {
                let odd = q.denom().unsigned_abs().bit(0);
                if odd && !q.is_integer() && x.sign() == Some(Ordering::Less) {
                    let root = x.root(u64::try_from(q.denom()).ok()?, working);
                    let power = root.pow(q.numer().to_i64()?, working);
                    return Some(Num::Ball(Box::new(power.round_to_accuracy(bits))));
                }
            }
            // A negative real to an odd number of halves, `i^k·|x|^(k/2)`:
            // its real part is exactly 0, where the principal complex power
            // would give it a radius (`Sqrt[-2.0]`, CAS-84).
            if let (Some(Ordering::Less), Some(k)) = (x.sign(), exponent.odd_halves()) {
                let magnitude = x.neg().pow_ball(&y, working).round_to_accuracy(bits);
                let im = if k.rem_euclid(4) == 1 {
                    magnitude
                } else {
                    magnitude.neg()
                };
                return Some(Num::from_complex_ball(ComplexBall::new(Ball::ZERO, im)));
            }
            let power = x.pow_ball(&y, working);
            if power.is_finite() || x.sign() != Some(Ordering::Less) {
                return Some(Num::Ball(Box::new(power.round_to_accuracy(bits))));
            }
        }
        let (x, y) = (
            self.to_complex_ball(working),
            exponent.to_complex_ball(working),
        );
        Some(Num::from_complex_ball(round_complex(
            &x.pow(&y, working),
            bits,
        )))
    }

    /// Whether this is a real value known to be negative.
    pub(super) fn is_negative(&self) -> bool {
        self.sign() == Some(Ordering::Less)
    }

    /// The bits ball arithmetic on this value keeps ([`ball_bits`]); the
    /// least for an exact value.
    pub(super) fn precision(&self, precision: Precision) -> u64 {
        ball_bits(&[self], precision).unwrap_or(precision.working)
    }

    /// The sign of a real value, if known.
    fn sign(&self) -> Option<Ordering> {
        match self {
            Num::Real(q) => Some(q.cmp(&Rational::from(0))),
            Num::Ball(b) => b.sign(),
            Num::Complex(_) | Num::ComplexBall(_) => None,
        }
    }

    /// log2 of a bound on the binary exponent of `self^exponent`, to refuse
    /// ball powers too large to compute (CAS-719): `|log2 |x^y||` is at most
    /// `|y·ln x| / ln 2 ≤ |y|·(|log2 |x|| + |arg x| / ln 2)`, bounded from
    /// the parts' exponents with no ball logarithm. `-∞` for a zero exponent,
    /// `+∞` or NaN past an `f64`'s range, which mean too large; `None` when
    /// `self` may be 0, whose powers have no such bound.
    pub(super) fn power_size_log2(&self, exponent: &Num) -> Option<f64> {
        use std::f64::consts::{LN_2, PI};
        let (re, im) = self.parts();
        let (lo, hi, arg) = match &im {
            None => {
                let (lo, hi) = log2_range(&re)?;
                (lo, hi, if re.mid().is_negative() { PI } else { 0.0 })
            }
            Some(im) => {
                // `max(|re|, |im|) ≤ |x| ≤ 2·max(|re|, |im|)`.
                let (re_range, im_range) = (log2_range(&re), log2_range(im));
                if re_range.is_none() && im_range.is_none() {
                    return None;
                }
                let low = |r: Option<(f64, f64)>| r.map_or(f64::NEG_INFINITY, |r| r.0);
                let hi = log2_upper(&re).max(log2_upper(im)) + 1.0;
                // `|arg x| ≤ |im| / re` for `re > 0`.
                let arg = match re_range {
                    Some((re_lo, _)) if !re.mid().is_negative() => {
                        PI.min((log2_upper(im) - re_lo).exp2())
                    }
                    _ => PI,
                };
                (low(re_range).max(low(im_range)), hi, arg)
            }
        };
        let (y_re, y_im) = exponent.parts();
        let y = match &y_im {
            None => log2_upper(&y_re),
            Some(y_im) => log2_upper(&y_re).max(log2_upper(y_im)) + 1.0,
        };
        if y == f64::NEG_INFINITY {
            return Some(y);
        }
        Some(y + (lo.abs().max(hi.abs()) + arg / LN_2).log2())
    }

    /// The real and imaginary parts as balls, exact ones at 64 bits; no
    /// imaginary part for a real value.
    fn parts(&self) -> (Cow<'_, Ball>, Option<Cow<'_, Ball>>) {
        const BITS: u64 = 64;
        let exact = |q: &Rational| Cow::Owned(Ball::from_rational(q, BITS));
        match self {
            Num::Real(q) => (exact(q), None),
            Num::Complex(z) => (exact(z.re()), Some(exact(z.im()))),
            Num::Ball(b) => (Cow::Borrowed(&**b), None),
            Num::ComplexBall(z) => (Cow::Borrowed(z.re()), Some(Cow::Borrowed(z.im()))),
        }
    }

    /// An estimate of the bits of `self^n`, to refuse powers too large to
    /// hold.
    pub(super) fn power_bits(&self, n: i64) -> u64 {
        let bits = |q: &Rational| q.numer().bit_length().max(q.denom().bit_length());
        let base = match self {
            Num::Real(q) => bits(q),
            Num::Complex(z) => bits(z.re()).max(bits(z.im())) + 1,
            // A ball's power keeps its precision.
            Num::Ball(_) | Num::ComplexBall(_) => return 0,
        };
        base.saturating_mul(n.unsigned_abs())
    }

    /// `self / |self|` when it is exact: the sign of a real number, or a
    /// complex number whose modulus is rational. `None` for zero and for a
    /// complex number with an irrational modulus.
    pub(super) fn unit(&self) -> Option<Num> {
        match self {
            Num::Real(q) if q.is_zero() => None,
            Num::Real(q) => Some(Num::Real(Rational::from(if q.is_negative() {
                -1
            } else {
                1
            }))),
            Num::Complex(z) => {
                let modulus = rational_sqrt(&z.norm())?;
                Some(Num::from_complex(Complex::new(
                    z.re() / &modulus,
                    z.im() / &modulus,
                )))
            }
            Num::Ball(b) => match b.sign()? {
                Ordering::Greater => Some(Num::one()),
                Ordering::Less => Some(Num::Real(Rational::from(-1))),
                Ordering::Equal => None,
            },
            Num::ComplexBall(_) => None,
        }
    }

    /// The expression of the value; `Indeterminate` for a ball that is not
    /// finite, which is no value.
    pub(super) fn to_expr(&self) -> Expr {
        match self {
            Num::Real(q) => Expr::from(q),
            Num::Complex(z) => Expr::from(z.clone()),
            Num::Ball(b) if b.is_finite() => Expr::from(&**b),
            Num::ComplexBall(z) if z.is_finite() => Expr::from(&**z),
            Num::Ball(_) | Num::ComplexBall(_) => Symbol::INDETERMINATE.into(),
        }
    }
}

/// The square root of a non-negative rational, if it is rational.
fn rational_sqrt(q: &Rational) -> Option<Rational> {
    let root = |n: &Integer| {
        let (r, rem) = n.sqrt_rem();
        rem.is_zero().then_some(r)
    };
    Some(Rational::new(root(q.numer())?, root(q.denom())?))
}

/// An infinite or indeterminate quantity (CAS-DOC-4 R14).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Infinity {
    /// `DirectedInfinity[d]`: the direction `d` has modulus 1. `Infinity` is
    /// the direction 1.
    Directed(Num),
    /// `ComplexInfinity`, without a direction.
    Complex,
    Indeterminate,
}

impl Infinity {
    /// What `e` is, if it is an infinity or `Indeterminate`: `Infinity`,
    /// `ComplexInfinity`, `DirectedInfinity[d]` with a number `d`, `DirectedInfinity[]`
    /// or `Indeterminate`.
    pub(super) fn of(e: &Expr) -> Option<Infinity> {
        match e.view() {
            View::Symbol(Symbol::INFINITY) => Some(Infinity::Directed(Num::one())),
            View::Symbol(Symbol::COMPLEX_INFINITY) => Some(Infinity::Complex),
            View::Symbol(Symbol::INDETERMINATE) => Some(Infinity::Indeterminate),
            View::Apply { head, args } if head.as_symbol() == Some(Symbol::DIRECTED_INFINITY) => {
                match args {
                    [] => Some(Infinity::Complex),
                    [d] => Num::of(d).map(Infinity::Directed),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The sum of two infinite terms.
    pub(super) fn add(self, other: Infinity) -> Infinity {
        match (self, other) {
            (Infinity::Directed(a), Infinity::Directed(b)) if a == b => Infinity::Directed(a),
            _ => Infinity::Indeterminate,
        }
    }

    /// The product of two infinite factors.
    pub(super) fn mul(self, other: Infinity) -> Infinity {
        match (self, other) {
            (Infinity::Indeterminate, _) | (_, Infinity::Indeterminate) => Infinity::Indeterminate,
            (Infinity::Directed(a), Infinity::Directed(b)) => {
                Infinity::Directed(a.mul(&b, EXACT_ONLY))
            }
            _ => Infinity::Complex,
        }
    }

    /// The canonical expression: `Infinity` for the direction 1,
    /// `DirectedInfinity[d]` for another, `ComplexInfinity`,
    /// `Indeterminate`.
    pub(super) fn to_expr(&self) -> Expr {
        match self {
            Infinity::Directed(d) if d.is_one() => Symbol::INFINITY.into(),
            Infinity::Directed(d) => Expr::apply(&Symbol::DIRECTED_INFINITY.into(), &[d.to_expr()]),
            Infinity::Complex => Symbol::COMPLEX_INFINITY.into(),
            Infinity::Indeterminate => Symbol::INDETERMINATE.into(),
        }
    }
}
