"""Paired difference in top-k between two trained scorers on the same held-out positions, resampling whole games. compare_imitation.py A B ..."""

import sys

import numpy as np
from data import Data

da = Data()
L = {n: np.load(f"out/{n}.npz") for n in sys.argv[1:]}
r = np.random.default_rng(0)
a = sys.argv[1]
for b in sys.argv[2:]:
    A, B = L[a], L[b]
    assert (A["idx"] == B["idx"]).all()
    g = da.slot[A["idx"]]
    u = np.unique(g)
    ix = [np.nonzero(g == x)[0] for x in u]
    s = []
    d = {
        **{f"top{k}": (A["rank"] < k).astype(float) - (B["rank"] < k) for k in (1, 10, 30)},
        "nll": A["nll"] - B["nll"],
    }
    for k, v in d.items():
        q = [np.concatenate([v[ix[j]] for j in r.integers(0, len(u), len(u))]).mean() for _ in range(1000)]
        s.append(f"{k} {v.mean():+.3f} [{np.quantile(q, 0.025):+.3f}, {np.quantile(q, 0.975):+.3f}]")
    print(f"{a} minus {b}: " + "; ".join(s))
