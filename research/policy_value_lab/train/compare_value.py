"""Paired comparison of the value models on held-out games. compare_value.py NAME..."""

import sys

import numpy as np
from data import Data

da = Data()
r = np.random.default_rng(0)
H = [1, 4, 16, 64, 256]


def ll(z):
    p = 1 / (1 + np.exp(-z["o"][:, -1]))
    t = z["t"][:, -1]
    return -(t * np.log(p + 1e-7) + (1 - t) * np.log(1 - p + 1e-7))


L = {n: np.load(f"out/val_{n}.npz") for n in sys.argv[1:]}
a = sys.argv[1]
g = da.slot[L[a]["idx"]]
u = np.unique(g)
ix = [np.nonzero(g == x)[0] for x in u]
B = [np.concatenate([ix[j] for j in r.integers(0, len(u), len(u))]) for _ in range(500)]
for n, z in L.items():
    t = z["t"][:, :-1]
    e = (z["o"][:, :-1] - t) ** 2
    e0 = (L[a]["o"][:, :-1] - t) ** 2
    v = t.var(0)
    s = [
        f"{h}: {1 - e[:, j].mean() / v[j]:.3f} (vs {a} {(e0[:, j] - e[:, j]).mean() / v[j]:+.3f} [{np.quantile([(e0[b, j] - e[b, j]).mean() / v[j] for b in B], 0.025):+.3f}, {np.quantile([(e0[b, j] - e[b, j]).mean() / v[j] for b in B], 0.975):+.3f}])"
        for j, h in enumerate(H)
    ]
    d = ll(L[a]) - ll(z)
    print(
        n,
        "| R2",
        "; ".join(s),
        f"| log loss {ll(z).mean():.4f}, gain {d.mean():+.4f} [{np.quantile([d[b].mean() for b in B], 0.025):+.4f}, {np.quantile([d[b].mean() for b in B], 0.975):+.4f}]",
    )
