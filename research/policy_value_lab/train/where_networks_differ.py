import sys

import numpy as np
from data import Data

da = Data()
A, B = sys.argv[1:3]
a, b = np.load(f"out/{A}.npz"), np.load(f"out/{B}.npz")
te = a["idx"]
g = da.slot[te]
d = (a["rank"] < 10).astype(float) - (b["rank"] < 10)
r = np.random.default_rng(0)
P = []
for i in te:
    m = da.moves(i)[da.t[i]]
    meta = da.meta[i]
    x, y = m["to"] % 36, m["to"] // 36
    near = 9
    if meta["prev"]:
        near = max(abs(int(x) - meta["prev"][1] % 36), abs(int(y) - meta["prev"][1] // 36))
    thr = min(meta["pass"][0], 1500)
    P.append((bool(m["flags"] >> 3 & 1), near, thr, sum(meta["np"]), float(m["mv0"]), float(m["t2"])))
P = np.array(P, float)
cap = P[:, 0] > 0
q = ~cap
S = {
    "all": cap | q,
    "captures": cap,
    "quiet": q,
    "quiet, our loss threatened >20": q & (P[:, 2] > 20),
    "quiet, nothing threatened": q & (P[:, 2] <= 20),
    "quiet, makes a threat >30": q & (P[:, 5] > 30),
    "quiet, no threat either way": q & (P[:, 2] <= 20) & (P[:, 5] <= 30),
    "over 5 squares from last move, quiet": q & (P[:, 1] > 5),
    "pieces >500": P[:, 3] > 500,
    "pieces 250-500": (P[:, 3] > 250) & (P[:, 3] <= 500),
    "pieces <=250": P[:, 3] <= 250,
}
u = np.unique(g)
for k, s in S.items():
    ix = [np.nonzero(s & (g == x))[0] for x in u]
    ix = [v for v in ix if len(v)]
    bs = [d[np.concatenate([ix[j] for j in r.integers(0, len(ix), len(ix))])].mean() for _ in range(500)]
    print(
        f"{k:40s} n={s.sum():6d}  {A} {(a['rank'][s] < 10).mean():.3f}  {B} {(b['rank'][s] < 10).mean():.3f}  diff {d[s].mean():+.3f} [{np.quantile(bs, 0.025):+.3f}, {np.quantile(bs, 0.975):+.3f}]"
    )
