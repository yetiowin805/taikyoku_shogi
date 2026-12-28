"""How much does the best of a policy's first k moves give away, judged by a deeper all-moves search? points_lost.py JUDGE MODELS..."""

import json
import os
import sys

import numpy as np
from data import Data, boot

da = Data()
ix = {(int(s), m["i"]): k for k, (s, m) in enumerate(zip(da.slot, da.meta, strict=False))}


def load(f):
    return {ix[(r["slot"], r["i"])]: np.array(r["v"], float) for r in map(json.loads, open(f))}


J = load(f"d/{sys.argv[1]}.out")
cap = 400.0
rng = np.random.default_rng(0)
P = {}
P["random"] = lambda i: rng.random(da.k[i])
P["engine order"] = lambda i: da.moves(i)["order"].astype(float)
P["one-reply exchange"] = lambda i: (lambda m: m["enemy"] - m["own"] - np.minimum(m["reply"], 5000))(
    da.moves(i)
).astype(float)
P["exchange + 0.1 threat"] = lambda i: (lambda m: m["enemy"] - m["own"] - np.minimum(m["reply"], 5000) + 0.1 * m["t2"])(
    da.moves(i)
).astype(float)
for n, f in (("search, 0 plies after move", "judge0"), ("search, 1 ply after move", "judge1")):
    if os.path.exists(f"d/{f}.out") and f != sys.argv[1]:
        q = load(f"d/{f}.out")
        if len(q) >= len(J) * 0.9:
            P[n] = lambda i, q=q: q[i] if i in q else None
for n in sys.argv[2:]:
    z = np.load(f"out/{n}.npz")
    off = np.concatenate([[0], np.cumsum(da.k[z["idx"]])])
    pos = {int(i): a for a, i in enumerate(z["idx"])}
    sc = z["sc"]
    P[n] = lambda i, off=off, pos=pos, sc=sc: sc[off[pos[i]] : off[pos[i] + 1]].astype(float)
ks = [1, 3, 5, 10, 20, 30, 50, 100]
pos_ids = sorted(J)
g = da.slot[pos_ids]
pl = np.array([min(cap, J[i].max() - J[i][da.t[i]]) for i in pos_ids])
print(
    f"{len(pos_ids)} positions; move played in the game: mean loss {pl.mean():.0f} ± {boot(pl, g):.0f}, within 20 points {np.mean(pl <= 20):.0%}; moves within 20 points of the best: median {np.median([(J[i] >= J[i].max() - 20).sum() for i in pos_ids]):.0f}; within 5: {np.median([(J[i] >= J[i].max() - 5).sum() for i in pos_ids]):.0f}"
)
print("mean loss (points, capped at 400) of the best move among the first k; share within 20 points at k=10, 30")
print(f"{'':28s}" + "".join(f"{k:>7d}" for k in ks))
out = {}
for n, f in P.items():
    R = []
    for i in pos_ids:
        s = f(i)
        if s is None:
            R.append([np.nan] * len(ks))
            continue
        o = np.lexsort((rng.random(len(s)), -s))
        v = np.maximum.accumulate(J[i][o])
        R.append([min(cap, J[i].max() - v[min(k, len(v)) - 1]) for k in ks])
    R = np.array(R)
    out[n] = R
    ok = ~np.isnan(R[:, 0])
    print(
        f"{n:28s}"
        + "".join(f"{x:7.1f}" for x in R[ok].mean(0))
        + f"  ±{boot(R[ok][:, 3], g[ok]):.0f} at 10  {np.mean(R[ok][:, 3] <= 20):.0%} {np.mean(R[ok][:, 5] <= 20):.0%}"
    )
np.savez(
    f"out/regret_{sys.argv[1]}.npz",
    pos_ids=pos_ids,
    **{k.replace(" ", "_").replace("/", "_"): v for k, v in out.items()},
)
