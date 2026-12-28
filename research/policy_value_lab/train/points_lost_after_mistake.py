"""Shortlist quality on positions reached by a mistake. points_lost_after_mistake.py JUDGE"""

import json
import sys

import numpy as np

D = "d/"
J = {(r["slot"], r["i"]): np.array(r["v"], float) for r in map(json.loads, open(D + sys.argv[1] + ".out"))}
rng = np.random.default_rng(0)
P = {}
N = ("mlp_ids", "mlp_ids_cheap", "mlp_approx", "av_noids", "av_noids_approx", "av_ft")
for n in N:
    P[n] = {}
    for r in map(json.loads, open(D + f"badp_{n}.out")):
        k = (r["slot"], r["i"])
        P[n][k] = np.array(r["v"], float)
        if n == "mlp_ids":
            f = np.array(r["f"])
            u = np.sign(f) * np.expm1(np.abs(f) * 3)
            P.setdefault("one-reply exchange", {})[k] = u[:, 0]
            P.setdefault("exchange + 0.1 threat", {})[k] = u[:, 0] + 0.1 * u[:, 1]
P["random"] = {k: rng.random(len(v)) for k, v in J.items()}
pos_ids = sorted(J)
g = np.array([k[0] for k in pos_ids])
ks = [1, 3, 5, 10, 20, 30]
u = np.unique(g)
print(len(pos_ids), "positions")
print(" " * 24 + "".join(f"{k:7d}" for k in ks))
for n in ("random", "one-reply exchange", "exchange + 0.1 threat", *N):
    R = []
    for k in pos_ids:
        s = P[n][k]
        assert len(s) == len(J[k])
        v = np.maximum.accumulate(J[k][np.lexsort((rng.random(len(s)), -s))])
        R.append([min(400, v[-1] - v[min(q, len(v)) - 1]) for q in ks])
    R = np.array(R)
    b = [R[np.concatenate([np.nonzero(g == x)[0] for x in rng.choice(u, len(u))]), 3].mean() for _ in range(500)]
    print(
        f"{n:24s}"
        + "".join(f"{x:7.1f}" for x in R.mean(0))
        + f"  ±{1.96 * np.std(b):.0f} at 10; within 20 at 10/30: {np.mean(R[:, 3] <= 20):.0%} {np.mean(R[:, 5] <= 20):.0%}"
    )
