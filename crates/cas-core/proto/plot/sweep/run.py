"""run.py <cmd> <count> <seed>: batch the generator in ONE libgiac process, classify giac's answers."""
import re
import sys
import random
from collections import Counter
from ctypes import CDLL, c_char_p
import mpmath as mp
import gen

g = CDLL("libgiac.so.0")
g.caseval.restype = c_char_p
g.caseval.argtypes = [c_char_p]


def giac(s):
    out = g.caseval(s.encode())
    return out.decode(errors="replace") if out is not None else None


def sample(t):
    t = t.strip()
    if t.startswith("(") and ")/" in t:
        inner, d = t[1:].split(")/", 1)
        z = sample(inner)
        return z / float(d)
    re_, im = 0.0, 0.0
    start = 0
    for k in range(1, len(t) + 1):
        if not (k == len(t) or (t[k] in "+-" and t[k - 1] not in "eE")):
            continue
        term, start = t[start:k], k
        sgn, body = (-1.0, term[1:]) if term[0] == "-" else ((1.0, term[1:]) if term[0] == "+" else (1.0, term))
        if body == "i":
            im += sgn
        elif body.endswith("*i"):
            im += sgn * float(body[:-2].replace("infinity", "inf"))
        elif body.startswith("i*"):
            im += sgn * float(body[2:])
        else:
            re_ += sgn * float(body.replace("infinity", "inf"))
    return complex(re_, im)


def prims(ans):
    s = ans.strip('"')
    out = []
    for part in s.split("pnt(pnt[")[1:]:
        kind = re.match(r"(\w+)", part).group(1)
        groups = re.findall(r"\[([^\[\]]*)\]", part)
        pts = [sample(x) for x in groups[-1].split(",")] if groups and groups[-1] else []
        if kind == "curve":
            out.append(("curve", pts))
        else:
            out.append((kind, pts))
    return out


def grid_func(lo, hi, st):
    lo, hi = lo / 10, hi / 10
    n = st[1] if st[0] == "n" else int((hi - lo) / st[1] + 0.5)
    step = (hi - lo) / n
    xs, x = [], lo
    while x < hi + step / 2 and len(xs) < n + 1:
        xs.append(x)
        x += step
    return xs


def grid_param(lo, hi, st):
    lo, hi = lo / 10, hi / 10
    if st[0] == "n":
        n, h = st[1], (hi - lo) / st[1]
    else:
        h = st[1]
        n = int((hi - lo) / h + 0.5)
    ts, t = [], lo
    for _ in range(n + 1):
        ts.append(t)
        t += h
    return ts


def real(v):
    if isinstance(v, mp.mpc):
        if v.imag != 0:
            return None
        v = v.real
    if not mp.isfinite(v):
        return None
    return v


def point(kind, f, t):
    t = mp.mpf(t)
    if kind == "func":
        y = real(gen.value(f, t))
        return None if y is None else mp.mpc(t, y)
    if kind == "list":
        a, b = real(gen.value(f[0], t)), real(gen.value(f[1], t))
        return None if a is None or b is None else mp.mpc(a, b)
    if kind == "cplx":
        z = gen.value(f[0], t) + 1j * gen.value(f[1], t)
    else:
        z = gen.value(f, t) * mp.expj(t)
    z = mp.mpc(z)
    return z if mp.isfinite(z.real) and mp.isfinite(z.imag) else None


def hidden_gap(kind, f, a, b):
    """A sample strictly between two defined neighbours that is undefined or huge."""
    for j in range(1, 64):
        p = point(kind, f, mp.mpf(a) + (mp.mpf(b) - mp.mpf(a)) * j / 64)
        if p is None or abs(p) > 1e8:
            return True
    return False


def tol_ok(gv, tv):
    return abs(gv - tv) <= 5e-12 * max(1.0, abs(gv))


def classify(inp, spec):
    ans = giac(f"string({inp})")
    kind = spec[0]
    if kind != "seq":
        sk = gen.skip(spec, grid_func(*spec[2:5]) if kind == "func" else grid_param(*spec[2:5]))
        if sk:
            return sk, None
    if ans is None or "pnt" not in ans:
        return "error/[]", ans
    ps = prims(ans)
    kind = spec[0]
    if kind == "seq":
        if [p[0] for p in ps][1:] != ["line", "line", "vector"]:
            return "items", [p[0] for p in ps]
        m, u0, n, win = spec[1:]
        fn = lambda x: eval(m.replace("sqrt", "mp.sqrt").replace("cos", "mp.cos").replace("sin", "mp.sin").replace("atan", "mp.atan"), {"mp": mp, "x": x})
        u = [mp.mpf(u0)]
        for _ in range(n):
            u.append(fn(u[-1]))
        y0 = 0 if win is None or win[0] < 0 < win[1] else win[0]
        want = [mp.mpc(u[0], y0)]
        for k in range(n):
            want += [mp.mpc(u[k], u[k + 1]), mp.mpc(u[k + 1], u[k + 1])]
        got = ps[2][1]
        if len(got) != len(want):
            return "cobweb count", (len(got), len(want))
        for gv, tv in list(zip(got, want))[1:]:
            if not (tol_ok(gv.real, float(tv.real)) and tol_ok(gv.imag, float(tv.imag))):
                return "tolerance", (gv, complex(tv))
        return "ok", None
    f, lo, hi, st = spec[1:]
    ts0 = grid_func(lo, hi, st) if kind == "func" else grid_param(lo, hi, st)
    sk = gen.skip(spec, ts0)
    if sk:
        return sk, None
    if any(p[0] == "group" for p in ps):
        return "class2 segment", ans[:80]
    ts = grid_func(lo, hi, st) if kind == "func" else grid_param(lo, hi, st)
    pts = [point(kind, f, t) for t in ts]
    want, run = [], []
    for p in pts:
        if p is None:
            if run:
                want.append(run)
            run = []
        else:
            run.append(p)
    if run:
        want.append(run)
    got = [p[1] for p in ps]
    if kind != "func":
        zs = [complex(p) for p in pts if p is not None]
        maxd = max((abs(zs[k + 1] - zs[k]) for k in range(len(zs) - 1)), default=0)
        tag = " d>1.5" if maxd > 1.5 else " d<=1.5"
    else:
        tag = ""
    if [len(r) for r in got] != [len(r) for r in want]:
        flat = sum(got, [])
        if len(flat) == sum(len(r) for r in want):
            return "class1 jump split" + tag, ([len(r) for r in got], [len(r) for r in want])
        return "count", ([len(r) for r in got], [len(r) for r in want])
    for gr, wr in zip(got, want):
        for gv, tv in zip(gr, wr):
            if not (tol_ok(gv.real, float(tv.real)) and tol_ok(gv.imag, float(tv.imag))):
                return "tolerance", (gv, complex(tv))
    for k in range(len(ts) - 1):
        if pts[k] is not None and pts[k + 1] is not None and hidden_gap(kind, f, ts[k], ts[k + 1]):
            return "hidden gap", ts[k]
    return "ok" + tag, None


def main():
    cmd, count, seed = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    r = random.Random(seed)
    make = getattr(gen, cmd)
    c, ex = Counter(), {}
    for _ in range(count):
        inp, spec = make(r)
        try:
            cl, info = classify(inp, spec)
        except Exception as e:  # noqa
            cl, info = "script " + type(e).__name__, str(e)[:80]
        c[cl] += 1
        if cl != "ok":
            ex.setdefault(cl, []).append((inp, info))
    print(cmd, dict(c))
    for cl, rows in ex.items():
        for inp, info in rows[:4]:
            print(f"  {cl}: {inp}  {info}")


if __name__ == "__main__":
    main()
