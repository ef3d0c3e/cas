"""seqwin.py <count> <seed>: plotseq window + cobweb start, our rule (mirrored) vs giac, with the T3.c2 skip."""
import re
import sys
import random
from collections import Counter
from fractions import Fraction
import math
import run
import gen


def ours(m, u0, n, win):
    fn = lambda x: eval(m.replace("sqrt", "math.sqrt").replace("cos", "math.cos").replace("sin", "math.sin").replace("atan", "math.atan"), {"math": math, "x": x})
    us = [float(u0)]
    for _ in range(n):
        us.append(fn(us[-1]))
    if win:
        a, b = min(win), max(win)
    else:
        lo, hi = min(us), max(us)
        d = hi - lo
        if d < 1e-12:
            d = max(abs(hi) + abs(lo), 1.0)
        a, b = lo - 0.1 * d, hi + 0.1 * d
    y0 = 0.0 if a < 0 < b else a
    return a, b, y0


def skipped(m, u0, n, win):
    """Exact: map x/k+c, no window, some u_j == k for j < n (giac's pre-pass rdiv(k.0, k) = exact 1)."""
    mm = re.fullmatch(r"x/(\d)([+-]\d)", m)
    if win or not mm:
        return False
    k, c = int(mm.group(1)), int(mm.group(2))
    u = Fraction(u0)
    for _ in range(n):
        if u == k:
            return True
        u = u / k + c
    return False


def main():
    count, seed = int(sys.argv[1]), int(sys.argv[2])
    r = random.Random(seed)
    c, ex = Counter(), {}
    for _ in range(count):
        inp, spec = gen.plotseq(r)
        m, u0, n, win = spec[1:]
        ans = run.giac(f"string({inp})")
        if ans is None or "pnt" not in ans:
            cl = "error"
        else:
            ps = run.prims(ans)
            (ga, _), (gb, _) = [(z.real, z) for z in ps[1][1]]
            gy0 = ps[2][1][0].imag
            a, b, y0 = ours(m, u0, n, win)
            same = all(run.tol_ok(g, o) for g, o in ((ga, a), (gb, b), (gy0, y0)))
            sk = skipped(m, u0, n, win)
            cl = ("skip " if sk else "") + ("same" if same else "DIFF")
            if not same or sk:
                ex.setdefault(cl, []).append((inp, (ga, gb, gy0), (a, b, y0)))
        c[cl] += 1
    print(dict(c))
    for cl, rows in ex.items():
        for row in rows[:5]:
            print(" ", cl, *row)


if __name__ == "__main__":
    main()
