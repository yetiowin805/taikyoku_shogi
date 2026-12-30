"""Baselines without training: engine ordering, hand rule; and boosted trees on the same features."""

import numpy as np
from data import Data, boot, metrics, split, threat_rescue

da = Data()
tr, va, te = split(da)
g = da.slot[te]
print(
    "split",
    len(tr),
    len(va),
    len(te),
    "games",
    [len(np.unique(da.slot[q])) for q in (tr, va, te)],
    "mean moves",
    da.k.mean(),
    flush=True,
)
out = {}
rng = np.random.default_rng(0)


def rk(f):
    r = []
    for i in te:
        s = np.asarray(f(i), float)
        t = s[da.t[i]]
        r.append(int((s > t).sum() + rng.integers(0, max(1, (s == t).sum()))))
    return np.array(r)


for n, f in {
    "engine order": lambda i: da.moves(i)["order"],
    "reply only": lambda i: da.moves(i)["enemy"] - da.moves(i)["own"] - np.minimum(da.moves(i)["reply"], 5000),
    "threat+rescue": lambda i: threat_rescue(da, i),
    "random": lambda i: rng.random(da.k[i]),
}.items():
    r = rk(f)
    out[n] = r
    print(
        n,
        {k: round(v, 4) for k, v in metrics(r).items()},
        "±",
        round(boot(r < 10, g), 3),
        round(boot(r < 30, g), 3),
        flush=True,
    )
cap = np.array([bool((da.moves(i)["flags"][da.t[i]] >> 3) & 1) for i in te])
print("played move captures", cap.mean())
np.savez("out/base.npz", idx=te, cap=cap, **{k.replace(" ", "_").replace("+", "_"): v for k, v in out.items()})
