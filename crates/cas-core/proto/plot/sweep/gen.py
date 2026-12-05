"""Mirror of plot.rs random sweeps' generator; one libgiac process (C0114)."""
import random
import mpmath as mp

mp.mp.dps = 40
UNARY = ["sin", "cos", "exp", "sqrt", "ln", "atan"]
MPF = {"sin": mp.sin, "cos": mp.cos, "exp": mp.exp, "sqrt": mp.sqrt, "ln": mp.log, "atan": mp.atan}


def poly(r):
    deg = r.randint(2, 4)
    cs = [r.randint(-3, 3) for _ in range(deg)] + [r.choice([-3, -2, -1, 1, 2, 3])]
    return ("poly", cs)


def atom(r, names=UNARY):
    if r.random() < 0.5:
        return poly(r)
    return ("fn", r.choice(names), ("var",))


# Inner functions per outer one: no exp of a polynomial (overflow), no
# ln/sqrt of a non-monotone argument (domain gaps hidden between samples),
# no exp(ln) or ln(exp) (giac simplifies to x: a segment).
INNER = {
    "sin": ["poly", "sin", "cos", "exp", "atan"],
    "cos": ["poly", "sin", "cos", "exp", "atan"],
    "atan": ["poly", "sin", "cos", "exp", "atan"],
    "exp": ["sin", "cos", "atan"],
    "sqrt": ["exp", "sqrt", "ln", "atan"],
    "ln": ["sqrt", "ln", "atan"],
}


def func(r):
    k = r.randrange(4)
    if k == 0:
        return atom(r)
    if k == 1:
        real = ["sin", "cos", "exp", "atan"]  # a non-real factor times 0 or i is real
        return ("mul", atom(r, real), atom(r, real))
    if k == 2:
        a = atom(r)
        b = ("fn", r.choice(UNARY), ("var",)) if a[0] == "poly" else atom(r)
        return ("add", a, b)
    outer = r.choice(UNARY)
    i = r.choice(INNER[outer])
    return ("fn", outer, poly(r) if i == "poly" else ("fn", i, ("var",)))


BOUNDED = ["sin", "cos", "atan"]


def batom(r):
    k = r.randint(1, 3)
    return ("fn", r.choice(BOUNDED), ("poly", [0, k]) if k > 1 else ("var",))


def wave(r):
    """Bounded and real: parametric and polar curves (no jump split, no complex radius)."""
    k = r.randrange(3)
    if k == 0:
        return batom(r)
    return ("mul" if k == 1 else "add", batom(r), batom(r))


def text(e, v):
    if e[0] == "var":
        return v
    if e[0] == "poly":
        out = ""
        for k in range(len(e[1]) - 1, -1, -1):
            c = e[1][k]
            if c == 0:
                continue
            mono = "" if k == 0 else (v if k == 1 else f"{v}^{k}")
            a = abs(c)
            body = str(a) if not mono else (mono if a == 1 else f"{a}*{mono}")
            out += ("-" if c < 0 else ("+" if out else "")) + body
        return out
    if e[0] == "fn":
        return f"{e[1]}({text(e[2], v)})"
    a, b = text(e[1], v), text(e[2], v)
    pa = f"({a})" if e[1][0] == "poly" else a
    pb = f"({b})" if e[2][0] == "poly" else b
    return f"{pa}*{pb}" if e[0] == "mul" else f"{pa}+{pb}"


def value(e, x):
    if e[0] == "var":
        return x
    if e[0] == "poly":
        return sum(c * x**k for k, c in enumerate(e[1]))
    if e[0] == "fn":
        a = value(e[2], x)
        if e[1] == "ln" and a == 0:
            return mp.mpf("-inf")
        return MPF[e[1]](a)
    a, b = value(e[1], x), value(e[2], x)
    return a * b if e[0] == "mul" else a + b


def num(t10):
    return str(t10 // 10) if t10 % 10 == 0 else f"{'-' if t10 < 0 else ''}{abs(t10) // 10}.{abs(t10) % 10}"


def rng(r):
    a, b = r.randint(-50, 50), r.randint(-50, 50)
    while a == b:
        b = r.randint(-50, 50)
    lo, hi = min(a, b), max(a, b)
    if r.random() < 0.5:  # integer ends
        lo, hi = lo // 10 * 10, -(-hi // 10) * 10
        if lo == hi:
            hi += 10
    return lo, hi


def step(r, lo, hi, name, least=1):
    n = r.randint(least, 59)
    if r.random() < 0.5:
        return f"nstep={n}", ("n", n)
    w100 = (hi - lo) * 10
    k = -(-w100 // n)
    if 2 * w100 % k == 0 and (2 * w100 // k) % 2 == 1:  # (hi-lo)/h ends in .5
        k += 1
    return f"{name}={k // 100}.{k % 100:02}", ("h", k / 100)


def plotfunc(r):
    f = func(r)
    lo, hi = rng(r)
    s, st = step(r, lo, hi, "xstep", 10)  # 11 samples or more: giac's jump test fires on coarse grids
    return f"plotfunc({text(f, 'x')},x={num(lo)}..{num(hi)},{s})", ("func", f, lo, hi, st)


def plotparam(r):
    a, b = wave(r), wave(r)
    lo, hi = rng(r)
    s, st = step(r, lo, hi, "tstep")
    ta, tb = text(a, "t"), text(b, "t")
    if r.random() < 0.5:
        return f"plotparam([{ta},{tb}],t={num(lo)}..{num(hi)},{s})", ("list", (a, b), lo, hi, st)
    return f"plotparam({ta}+i*({tb}),t={num(lo)}..{num(hi)},{s})", ("cplx", (a, b), lo, hi, st)


def plotpolar(r):
    f = wave(r)
    lo, hi = rng(r)
    s, st = step(r, lo, hi, "tstep")
    return f"plotpolar({text(f, 't')},t={num(lo)}..{num(hi)},{s})", ("polar", f, lo, hi, st)


SEQ = ["cos(x)", "sin(x){c}", "atan(x){c}", "x/{k}{c}", "sqrt({p}+x)", "cos(x)/{k}{c}"]


def plotseq(r):
    m = r.choice(SEQ).format(c="%+d" % r.randint(-3, 3), k=r.randint(2, 5), p=r.randint(1, 5))
    u0 = num(r.randint(-10, 50))
    n = r.randint(2, 8)
    if r.random() < 0.5:
        return f"plotseq({m},x={u0},{n})", ("seq", m, u0, n, None)
    a = r.randint(-5, 0)
    b = r.randint(1, 6)
    return f"plotseq({m},x=[{u0},{a},{b}],{n})", ("seq", m, u0, n, (a, b))


import math

F64 = {"sin": math.sin, "cos": math.cos, "exp": math.exp, "atan": math.atan,
       "sqrt": lambda a: math.sqrt(a) if a >= 0 else math.nan,
       "ln": lambda a: math.log(a) if a > 0 else (-math.inf if a == 0 else math.nan)}


def f64(e, x):
    """The Rust sweep's f64 value: NaN off the reals."""
    if e[0] == "var":
        return x
    if e[0] == "poly":
        return sum(c * x**k for k, c in enumerate(e[1]))
    if e[0] == "fn":
        a = f64(e[2], x)
        if math.isnan(a):
            return a
        try:
            return F64[e[1]](a)
        except OverflowError:
            return math.inf
    a, b = f64(e[1], x), f64(e[2], x)
    return a * b if e[0] == "mul" else a + b


def skip(spec, ts):
    """The Rust sweeps' skip predicates, in order; None to compare."""
    kind = spec[0]
    if kind == "func":
        f = spec[1]
        ys = [f64(f, x) for x in ts]
        if not any(math.isfinite(y) for y in ys):
            return "skip none real"
        if len(ts) < 11:
            return "skip coarse"
        t = text(f, "x")
        if ("sqrt" in t or "ln" in t) and any(abs(x) < 1e-9 or abs(x - 1) < 1e-9 for x in ts[1:]):
            return "skip edge"
        for x, y in zip(ts, ys):
            if not math.isfinite(y):
                continue
            h = 1e-6 * max(1.0, abs(x))
            d = (f64(f, x + h) - f64(f, x - h)) / (2 * h)
            if not math.isfinite(d) or abs(d) * max(1.0, abs(x)) > 50 * max(1.0, abs(y)):
                return "skip steep"
        if any(near_tie(v) for x, y in zip(ts, ys) if math.isfinite(y) for v in (x, y)):
            return "skip tie"
        return None
    if kind in ("list", "cplx", "polar"):
        a = spec[1]
        def z(t):
            if kind == "polar":
                r = f64(a, t)
                return complex(r * math.cos(t), r * math.sin(t))
            return complex(f64(a[0], t), f64(a[1], t))
        zs = [z(t) for t in ts]
        if any(abs(zs[k + 1] - zs[k]) > 1.5 for k in range(len(zs) - 1)):
            return "skip far"
        if any(near_tie(v) for p in zs for v in (p.real, p.imag)):
            return "skip tie"
    return None


def near_tie(v):
    a = abs(v)
    if a < 1.0 or not math.isfinite(a):
        return False
    unit = 10.0 ** (math.floor(math.log10(a)) - 11.0)
    delta = abs(math.modf(a / unit)[0] - 0.5)
    return delta * unit + 5e-12 * (a - unit * 1e11) < 3e-13 * a
