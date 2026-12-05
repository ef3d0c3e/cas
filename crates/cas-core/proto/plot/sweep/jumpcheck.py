"""jumpcheck.py <count> <seed>: plotfunc draws in ONE libgiac process; does the plot.cc:1685-1707 mirror catch every split?"""
import math
import os
import random
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen  # noqa: E402
import run  # noqa: E402


def gap_runs(ys):
    out, k = [], 0
    for y in ys:
        if math.isfinite(y):
            k += 1
        elif k:
            out.append(k)
            k = 0
    if k:
        out.append(k)
    return out


def splits(f, xs, step):
    """plot.cc:1685-1707: 4|dy| > ymax-ymin (window from [-5,5]) and the midpoint off [oldj,j]."""
    lo, hi, prev = -5.0, 5.0, None
    for x, y in zip(xs, [gen.f64(f, x) for x in xs]):
        if not math.isfinite(y):
            prev = None
            continue
        lo, hi = min(lo, y), max(hi, y)
        if prev is not None and 4.0 * abs(prev - y) > (hi - lo) * (1.0 - 1e-9):
            m = gen.f64(f, x - step / 2.0)
            a, b = min(prev, y), max(prev, y)
            tol = 1e-9 * max(1.0, abs(a), abs(b))
            if not (math.isfinite(m) and a + tol <= m <= b - tol):
                return True
        prev = y
    return False


def main():
    count, seed = int(sys.argv[1]), int(sys.argv[2])
    r = random.Random(seed)
    c, ex = Counter(), []
    for _ in range(count):
        inp, spec = gen.plotfunc(r)
        _, f, lo, hi, st = spec
        xs = run.grid_func(lo, hi, st)
        step = xs[1] - xs[0] if st[0] == "h" else (hi - lo) / 10 / st[1]
        if st[0] == "h":
            n = int((hi - lo) / 10 / st[1] + 0.5)
            step = (hi / 10 - lo / 10) / n
        else:
            step = (hi / 10 - lo / 10) / st[1]
        ys = [gen.f64(f, x) for x in xs]
        if not any(math.isfinite(y) for y in ys):
            c["none real"] += 1
            continue
        ans = run.giac(f"string({inp})")
        if ans is None or "curve" not in ans:
            c["no curve"] += 1
            continue
        got = [len(p[1]) for p in run.prims(ans) if p[0] == "curve"]
        split = got != gap_runs(ys)
        pred = splits(f, xs, step)
        sk = gen.skip(spec, xs)
        c[f"giac_split={split} pred={pred}"] += 1
        if pred:
            c[f"pred skips, other skip={sk}"] += 1
        if split != pred:
            ex.append((inp, got, gap_runs(ys), pred, sk))
            c[f"mismatch, other skip={sk}"] += 1
    print(dict(sorted(c.items())))
    for row in ex[:12]:
        print(" ", row)


if __name__ == "__main__":
    main()
