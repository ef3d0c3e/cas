//! Sound clip plots (CAS-722, CAS-DOC-63 §1): giac's `plotwav` and
//! `plotspectrum` (signalprocessing.cc `_plotwav` :2221-2334,
//! `_plotspectrum` :2354-2436, `stft` :754-781), as the function plots'
//! inert `Graphic[command, view, items]` ([`super`]), points `x + i*y` as
//! machine balls, the samples decoded `k/2^(b−1)` as `ChannelData`.
//!
//! `plotwav(clip, options…)`: `range = [a, b]` in samples (offset `a`,
//! up to `b`), `range = a .. b` in seconds (offset `round(sr·a)`, up to
//! `round(sr·b)`, `round(x) = floor(x + 1/2)`; `a ≥ b` refused), each
//! narrowing the last as giac's (`offset = max(offset, a)`, `len =
//! min(len − offset, b − offset)`), and `tstep = h` (`width =
//! floor(dur/h + .5)`, else 500). Channel `c` sits at `y = y0 − 2c`, `y0`
//! 0 for one channel, else 1. When `len ≤ width`, giac's drawing in `f64`:
//! per channel `GraphicCurve[216, "", {{t0 + k·dt + i*(s_k + y)}}]`, `t0 =
//! offset/sr`, `dt = 1/sr`. Longer clips, ours (giac draws three bands
//! per column, means and extremes, with dozens of items a column): per
//! channel one filled `GraphicPolygon[216 | 1 << 30, "", {…}]`, the
//! envelope through each column's chunk maximum left to right, then its
//! minimum right to left, column `i` the samples `floor(i·sc) ..
//! floor((i+1)·sc)` (`sc = len/width`) at `t0 + i·dur/width` (no polygon
//! when `width` is 0). In both, as giac: between channels the separator
//! `GraphicSegment[4194349, "", t0 + i(y − 1), t0 + dur + i(y − 1)]`, and
//! for two channels the labels `GraphicText[1040187392, "L", t0 + 1.95i]`
//! and `GraphicText[1040187392, "R", t0 − 0.05i]`, items in giac's order.
//! The view `{gl_x = t0 .. t0 + dur, gl_y = y0 − 2nc + 1 .. y0 + 1, axes =
//! 3}` (`axes = 4` for more than one channel). Refused: an empty range or
//! `len ≤ 0` (giac answers `[]`), a range that is not two integers or two
//! reals, `tstep` not a positive real, any other argument.
//!
//! `plotspectrum(clip, options…)`: a positional `[lo, hi]` or
//! `frequencies = lo .. hi` (integers; the band `max(0, lo) .. min(sr/2,
//! hi)`, refused when empty) and `bins = 2^k ≥ 2` (512). Channels are
//! mixed as `stereo2mono`. When `len < 2·bins`, the power `|X_k|²` of the
//! DFT of the samples (computed directly, for the bins read); else giac's
//! `stft`: the samples padded with zeros to a multiple of `bins = m`,
//! frames of `2m` samples at steps of `m` (`n/m − 1` of them), each packed
//! into `m` complex values `x_{2j} + i x_{2j+1}` weighted by giac's Welch
//! window `1 − (2(j − d/2)/d)²`, `d = m − 1`, transformed (radix-2 FFT)
//! and unpacked with giac's `(1 ∓ w)/2`, `w = i·exp(−iπj/m)`; the power is
//! the frames' mean, and `len = 2m`. Then giac's nodes: `n1 = len·lo/sr`,
//! `n2 = len·hi/sr`, `width = min(hi − lo, max(500, (hi − lo)/5))`,
//! `step = max(1, (n2 − n1)/(2 width))`, the power summed over each step, the
//! node `i·d + i*f/len²` at `i % step = 0`, `d = sr/len`. Items: per node
//! at or above `10^-3` of the largest, `GraphicPolygon[1073742043, "", {A,
//! B, C, node}]`, `A = re(node)`, `B = A + d`, `C = node + d` (giac
//! repeats `A` to close; ours is closed implicitly). The view `{gl_x = lo
//! .. hi, gl_y = 0 .. 1.07 fmax/len², axes = 4}`. Refused: a bad band or
//! bin count, any other argument.
//!
//! Both read giac's display and view options ([`super::options`],
//! CAS-723), which giac ignores here; ours honours them: the waves'
//! (channel `k`) and the bands' attribute words and legend (the separators
//! and labels keep theirs), `gl_x` and `gl_y` replacing the view's sides,
//! the settings after them (a given `axes` replaces the command's).
//!
//! Safety and caps (§5): more than 40000 points (plotwav) or items
//! (plotspectrum) per call are refused before they are built, as is a
//! direct DFT of more than 5·10^7 terms (`len·n2`); the
//! interrupt is checked per channel, per frame of the STFT and per DFT
//! bin. A nested plot is refused.

use std::f64::consts::PI;

use super::lines::{item, z};
use super::options::{self, Options, ends};
use super::{Native, check_interrupt, equation, is, is_list, list, nested, range, real, refuse};
use crate::context::EvalError;
use crate::eval::Eval;
use crate::expr::Expr;
use crate::native::sound::{Clip, clip, mono};
use crate::symbol::Symbol;

const NESTED: &str = "plot: a plot inside a plot";
const TOO_MANY: &str = "plot: too many points or items (at most 40000)";
/// Points (plotwav) or items (plotspectrum) per call.
const MAX_POINTS: f64 = 40000.0;
/// giac's wave colour, its fill bit, the separator's dashed colour
/// (`45 + _DASH_LINE`) and the labels' `_QUADRANT4`.
const WAVE: i64 = 216;
const FILL: i64 = 1 << 30;
const SEPARATOR: i64 = 4_194_349;
const LABEL: i64 = 1_040_187_392;
/// plotspectrum's attribute word: `_FILL_POLYGON + 219` (`0xdb`).
const BAND: i64 = FILL | 0xdb;
/// plotwav's default columns.
const WIDTH: f64 = 500.0;
/// plotspectrum's default bins.
const BINS: usize = 512;
/// Terms of plotspectrum's direct DFT per call (`len·n2`).
const DFT_WORK: usize = 50_000_000;

/// A count or a code as a double.
#[allow(
    clippy::cast_precision_loss,
    reason = "counts and codes below 2^53: exact doubles"
)]
fn float(n: usize) -> f64 {
    n as f64
}

/// An `i64` as a double, as giac's `int` to `double`.
#[allow(clippy::cast_precision_loss, reason = "rates and codes below 2^53")]
fn float_i(n: i64) -> f64 {
    n as f64
}

/// `floor(x)` of a finite `x ≥ 0` below the caps.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "x ≥ 0, finite and below the caps"
)]
fn floor(x: f64) -> usize {
    x.floor() as usize
}

/// giac's `_round` of a double: `floor(x + 1/2)`, saturated.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a saturating float-to-int conversion, as intended"
)]
fn rounded(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// The sample of code `k` at `depth` bits.
fn decoded(depth: u32, k: i64) -> f64 {
    float_i(k) / float_i(1_i64 << (depth - 1))
}

/// `x + i*y`; coordinates here are finite.
fn pt(x: f64, y: f64) -> Expr {
    z(x, y).unwrap_or_else(|| Expr::from(Symbol::INDETERMINATE))
}

/// `Graphic[e, {gl_x = …, gl_y = …, axes = n, settings…}, items]`, the
/// given `gl_x`, `gl_y` and `axes` first.
fn graphic(
    e: &Expr,
    o: &Options,
    x: (f64, f64),
    y: (f64, f64),
    axes: i64,
    items: Vec<Expr>,
) -> Expr {
    let (x, y) = (ends(o.gl_x.as_ref(), x), ends(o.gl_y.as_ref(), y));
    let view = o.view(x, y, &[(Symbol::AXES, Expr::from(axes))]);
    Expr::call(Symbol::GRAPHIC, [e.clone(), view, list(items)])
}

/// What a plotwav call asks for: the offset and length in samples, and
/// the time step.
fn wav_request(
    ev: &Eval<'_>,
    c: &Clip,
    options: &[Expr],
    o: &Options,
) -> Result<(usize, usize, Option<f64>), &'static str> {
    const BAD: &str = "plotwav: invalid argument";
    const RANGE: &str = "plotwav: invalid range";
    let rate = float_i(c.rate);
    let mut offset = 0_i64;
    let mut len = i64::try_from(c.channels[0].len()).unwrap_or(i64::MAX);
    let mut step = None;
    for rhs in o.given(Symbol::T_STEP) {
        let h = real(ev, rhs).filter(|h| *h > 0.0);
        step = Some(h.ok_or("plotwav: tstep should be a positive real")?);
    }
    for o in options {
        let Some((lhs, rhs)) = equation(o) else {
            return Err(BAD);
        };
        if is(lhs, Symbol::RANGE, "range") || is(lhs, Symbol::ARITHMETIC_RANGE, "range") {
            let (a, b) = if is_list(rhs) {
                let [a, b] = rhs.args() else {
                    return Err(RANGE);
                };
                (a.as_i64().ok_or(RANGE)?, b.as_i64().ok_or(RANGE)?)
            } else if let Some((a, b)) = range(rhs) {
                let (a, b) = (real(ev, a).ok_or(RANGE)?, real(ev, b).ok_or(RANGE)?);
                if a >= b {
                    return Err(RANGE);
                }
                (rounded(rate * a), rounded(rate * b))
            } else {
                return Err(RANGE);
            };
            offset = offset.max(a);
            len = len.saturating_sub(offset).min(b.saturating_sub(offset));
        } else {
            return Err(BAD);
        }
    }
    if len <= 0 {
        return Err("plotwav: empty range");
    }
    let offset = usize::try_from(offset).map_err(|_| RANGE)?;
    let len = usize::try_from(len).map_err(|_| RANGE)?;
    Ok((offset, len, step))
}

/// `PlotWav[clip, options…]`.
pub(in crate::native) fn plot_wav(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let Some(c) = args.first().and_then(clip) else {
        return refuse(ev, e, "plotwav: expected an audio clip");
    };
    let (offset, len, step) = match wav_request(ev, &c, &args[1..], &o) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let nc = c.channels.len();
    let rate = float_i(c.rate);
    let dur = float(len) / rate;
    let width = step.map_or(WIDTH, |h| (dur / h + 0.5).floor());
    let short = float(len) <= width;
    let points = float(nc) * if short { float(len) } else { 2.0 * width };
    if points > MAX_POINTS {
        return refuse(ev, e, TOO_MANY);
    }
    let (t0, dt) = (float(offset) / rate, 1.0 / rate);
    let y0 = if nc == 1 { 0.0 } else { 1.0 };
    let mut y = y0;
    let mut items = Vec::new();
    for (k, ch) in c.channels.iter().enumerate() {
        check_interrupt(ev)?;
        let samples = &ch[offset..offset + len];
        if short {
            let run = samples
                .iter()
                .enumerate()
                .map(|(i, &s)| pt(t0 + float(i) * dt, decoded(c.depth, s) + y))
                .collect();
            items.push(item(
                Symbol::GRAPHIC_CURVE,
                o.attr(k, WAVE),
                o.legend(k),
                vec![list(vec![list(run)])],
            ));
        } else {
            let (sc, dw) = (float(len) / width, dur / width);
            let columns = floor(width);
            let (mut upper, mut lower) = (Vec::with_capacity(columns), Vec::new());
            for i in 0..columns {
                let p = floor(float(i) * sc);
                let np = floor(float(i + 1) * sc).min(len);
                let Some(chunk) = samples.get(p..np).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let (hi, lo) = chunk
                    .iter()
                    .fold((i64::MIN, i64::MAX), |(hi, lo), &s| (hi.max(s), lo.min(s)));
                let x = t0 + float(i) * dw;
                upper.push(pt(x, y + decoded(c.depth, hi)));
                lower.push(pt(x, y + decoded(c.depth, lo)));
            }
            if !upper.is_empty() {
                upper.extend(lower.into_iter().rev());
                items.push(item(
                    Symbol::GRAPHIC_POLYGON,
                    o.attr(k, WAVE | FILL),
                    o.legend(k),
                    vec![list(upper)],
                ));
            }
        }
        if k + 1 < nc {
            items.push(item(
                Symbol::GRAPHIC_SEGMENT,
                SEPARATOR,
                "",
                vec![pt(t0, y - 1.0), pt(t0 + dur, y - 1.0)],
            ));
        }
        y -= 2.0;
    }
    if nc == 2 {
        for (text, at) in [("L", 1.95), ("R", -0.05)] {
            items.push(Expr::call(
                Symbol::GRAPHIC_TEXT,
                [Expr::from(LABEL), Expr::string(text), pt(t0, at)],
            ));
        }
    }
    let axes = if nc == 1 { 3 } else { 4 };
    let height = (y0 - 2.0 * float(nc) + 1.0, y0 + 1.0);
    Ok(Some(graphic(e, &o, (t0, t0 + dur), height, axes, items)))
}

/// A frequency band `lo .. hi`, when given.
type Band = Option<(i64, i64)>;

/// plotspectrum's options: the band and the bin count.
fn spectrum_options(options: &[Expr]) -> Result<(Band, usize), &'static str> {
    const BAND_SPEC: &str = "plotspectrum: invalid frequency range specification";
    const BIN_SPEC: &str = "plotspectrum: invalid bin count specification";
    let (mut band, mut bins) = (None, BINS);
    let ends = |a: &Expr, b: &Expr| Some((a.as_i64()?, b.as_i64()?));
    for o in options {
        if let Some((lhs, rhs)) = equation(o) {
            if is(lhs, Symbol::FREQUENCIES, "frequencies") {
                band = Some(range(rhs).and_then(|(a, b)| ends(a, b)).ok_or(BAND_SPEC)?);
            } else if is(lhs, Symbol::BINS, "bins") {
                bins = rhs
                    .as_i64()
                    .and_then(|n| usize::try_from(n).ok())
                    .filter(|n| *n >= 2 && n.is_power_of_two())
                    .ok_or(BIN_SPEC)?;
            } else {
                return Err("plotspectrum: invalid argument");
            }
        } else if is_list(o) {
            let [a, b] = o.args() else {
                return Err(BAND_SPEC);
            };
            band = Some(ends(a, b).ok_or(BAND_SPEC)?);
        } else {
            return Err("plotspectrum: invalid argument");
        }
    }
    Ok((band, bins))
}

/// `PlotSpectrum[clip, options…]`.
pub(in crate::native) fn plot_spectrum(ev: &mut Eval<'_>, e: &Expr) -> Native {
    if e.args().iter().any(nested) {
        return refuse(ev, e, NESTED);
    }
    let (args, o) = match options::read(ev, e.args()) {
        Ok(r) => r,
        Err(why) => return refuse(ev, e, why),
    };
    let Some((x, options)) = args.split_first() else {
        return refuse(ev, e, "plotspectrum: too few arguments");
    };
    let (band, bins) = match spectrum_options(options) {
        Ok(o) => o,
        Err(why) => return refuse(ev, e, why),
    };
    let Some(c) = clip(x) else {
        return refuse(ev, e, "plotspectrum: expected an audio clip");
    };
    let sr = c.rate;
    let (mut lfreq, mut ufreq) = (0, sr / 2);
    if let Some((lo, hi)) = band {
        (lfreq, ufreq) = (lfreq.max(lo), ufreq.min(hi));
    }
    // Also without a band: a rate of 1 leaves no band below 1/2 Hz, where
    // giac divides by a zero width (fuzz plot, CAS-722).
    if lfreq >= ufreq {
        return refuse(ev, e, "plotspectrum: invalid frequency range");
    }
    let codes = if c.channels.len() > 1 {
        mono(&c)
    } else {
        c.channels[0].clone()
    };
    let mut data: Vec<f64> = codes.iter().map(|&k| decoded(c.depth, k)).collect();
    let len = data.len();
    let long = bins.checked_mul(2).is_some_and(|b| len >= b);
    let n = if long { 2 * bins } else { len };
    // giac's `long` arithmetic, all ends ≥ 0.
    let at = |f: i64| {
        usize::try_from(i128::try_from(n).unwrap_or(i128::MAX) * i128::from(f) / i128::from(sr))
            .unwrap_or(usize::MAX)
    };
    let (n1, n2) = (at(lfreq), at(ufreq));
    // The direct DFT costs `len·n2`: a large `bins` over a long clip is
    // refused, not left to the interrupt (fuzz eval, CAS-722).
    if !long && len.saturating_mul(n2) > DFT_WORK {
        return refuse(ev, e, TOO_MANY);
    }
    let spec = if long {
        if len % bins != 0 {
            data.resize((len / bins + 1) * bins, 0.0);
        }
        stft_power(ev, &data, bins)?
    } else {
        dft_power(ev, &data, n2)?
    };
    let dfreq = ufreq - lfreq;
    let width = dfreq.min(500.max(dfreq / 5));
    let step = usize::try_from((i64::try_from(n2 - n1).unwrap_or(i64::MAX) / (2 * width)).max(1))
        .unwrap_or(1);
    let (d, len2) = (float_i(sr) / float(n), float(n) * float(n));
    let (mut f, mut fmax) = (0.0, 0.0_f64);
    let mut nodes = Vec::new();
    for (i, s) in spec.iter().enumerate().take(n2).skip(n1) {
        f += s;
        if i % step == 0 {
            nodes.push((float(i) * d, f / len2));
            fmax = fmax.max(f);
            f = 0.0;
        }
    }
    let threshold = 1e-3 * fmax / len2;
    let kept: Vec<(f64, f64)> = nodes.into_iter().filter(|n| n.1 >= threshold).collect();
    if float(kept.len()) > MAX_POINTS {
        return refuse(ev, e, TOO_MANY);
    }
    let items = kept
        .iter()
        .map(|&(x, y)| {
            let corners = vec![pt(x, 0.0), pt(x + d, 0.0), pt(x + d, y), pt(x, y)];
            item(
                Symbol::GRAPHIC_POLYGON,
                o.attr(0, BAND),
                o.legend(0),
                vec![list(corners)],
            )
        })
        .collect();
    let view_x = (float_i(lfreq), float_i(ufreq));
    Ok(Some(graphic(
        e,
        &o,
        view_x,
        (0.0, 1.07 * fmax / len2),
        4,
        items,
    )))
}

/// A complex number as `(re, im)`.
type C = (f64, f64);

fn mul(a: C, b: C) -> C {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn add(a: C, b: C) -> C {
    (a.0 + b.0, a.1 + b.1)
}

fn sub(a: C, b: C) -> C {
    (a.0 - b.0, a.1 - b.1)
}

/// `|X_k|²` of the DFT `X_k = Σ x_j exp(−2πi jk/n)` for `k < count`
/// (`count ≤ n/2`), the interrupt checked per bin.
fn dft_power(ev: &Eval<'_>, x: &[f64], count: usize) -> Result<Vec<f64>, EvalError> {
    let n = x.len();
    let angle = 2.0 * PI / float(n);
    let turns: Vec<C> = (0..n)
        .map(|m| {
            let t = angle * float(m);
            (t.cos(), t.sin())
        })
        .collect();
    let mut spec = Vec::with_capacity(count);
    for k in 0..count {
        check_interrupt(ev)?;
        let (mut re, mut im, mut m) = (0.0, 0.0, 0);
        for &v in x {
            re += v * turns[m].0;
            im -= v * turns[m].1;
            m += k;
            if m >= n {
                m -= n;
            }
        }
        spec.push(re * re + im * im);
    }
    Ok(spec)
}

/// giac's `stft(x, m, welch_window)` (`x.len()` a multiple of `m`, at
/// least `2m`), its rows' `|·|²` averaged: the power of `m` bins.
fn stft_power(ev: &Eval<'_>, x: &[f64], m: usize) -> Result<Vec<f64>, EvalError> {
    let frames = x.len() / m - 1;
    let d = float(m - 1);
    let window: Vec<f64> = (0..m)
        .map(|j| {
            let t = 2.0 * (float(j) - d / 2.0) / d;
            1.0 - t * t
        })
        .collect();
    let theta = 2.0 * PI / (2.0 * float(m));
    // `w = i·exp(−iθj)`, `a = (1 − w)/2`, `b = (1 + w)/2`.
    let (a, b): (Vec<C>, Vec<C>) = (0..m)
        .map(|j| {
            let t = theta * float(j);
            let w = (t.sin(), t.cos());
            (
                (f64::midpoint(1.0, -w.0), -w.1 / 2.0),
                (f64::midpoint(1.0, w.0), w.1 / 2.0),
            )
        })
        .unzip();
    let turns: Vec<C> = (0..m / 2)
        .map(|k| {
            let t = 2.0 * PI * float(k) / float(m);
            (t.cos(), -t.sin())
        })
        .collect();
    let mut power = vec![0.0; m];
    let mut v = vec![(0.0, 0.0); m];
    for i in 0..frames {
        check_interrupt(ev)?;
        let frame = &x[i * m..i * m + 2 * m];
        for (j, slot) in v.iter_mut().enumerate() {
            *slot = (window[j] * frame[2 * j], window[j] * frame[2 * j + 1]);
        }
        fft(&mut v, &turns);
        for (j, p) in power.iter_mut().enumerate() {
            let u = v[(m - j) % m];
            let r = add(mul(a[j], v[j]), mul(b[j], (u.0, -u.1)));
            *p += r.0 * r.0 + r.1 * r.1;
        }
    }
    let frames = float(frames);
    Ok(power.into_iter().map(|p| p / frames).collect())
}

/// The in-place radix-2 DFT of `v` (`v.len()` a power of 2), `turns[k] =
/// exp(−2πik/n)` for `k < n/2`.
fn fft(v: &mut [C], turns: &[C]) {
    let n = v.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            v.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let (half, stride) = (size / 2, n / size);
        for start in (0..n).step_by(size) {
            for k in 0..half {
                let p = v[start + k];
                let q = mul(v[start + k + half], turns[k * stride]);
                v[start + k] = add(p, q);
                v[start + k + half] = sub(p, q);
            }
        }
        size *= 2;
    }
}
