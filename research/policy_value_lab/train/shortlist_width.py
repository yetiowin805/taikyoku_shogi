"""What does each search's own shortlist give away, at its real width? shortcmp.py"""

import json

import numpy as np
from data import Data, boot

da = Data()
ix = {(int(s), m["i"]): k for k, (s, m) in enumerate(zip(da.slot, da.meta, strict=False))}
J = {}
for f in ("judge2",):
    for r in map(json.loads, open(f"d/{f}.out")):
        J[ix[(r["slot"], r["i"])]] = np.array(r["v"], float)
pos_ids = sorted(J)
g = da.slot[pos_ids]
rng = np.random.default_rng(0)
S = {}
for n in ("av_approx", "av_ids", "av_ft_cnn", "rule"):
    if n == "rule":
        S[n] = {
            i: (lambda m: (m["enemy"] - m["own"] - np.minimum(m["reply"], 5000) + 0.1 * m["t2"]).astype(float))(
                da.moves(i)
            )
            for i in pos_ids
        }
        continue
    z = np.load(f"out/{n}.npz")
    off = np.concatenate([[0], np.cumsum(da.k[z["idx"]])])
    pos = {int(i): a for a, i in enumerate(z["idx"])}
    S[n] = {i: z["sc"][off[pos[i]] : off[pos[i] + 1]].astype(float) for i in pos_ids}


def loss(i, keep):
    return min(400.0, J[i].max() - J[i][keep].max()) if len(keep) else 400.0


res = {}


def rep(name, fk):
    k = [fk(i) for i in pos_ids]
    lost = np.array([loss(i, q) for i, q in zip(pos_ids, k, strict=False)])
    w = np.array([len(q) for q in k])
    res[name] = lost
    print(
        f"{name:42s} moves {w.mean():5.0f} (median {np.median(w):.0f})  loses {lost.mean():5.1f} ± {boot(lost, g):.0f}  within 20: {np.mean(lost <= 20):.0%}  over 100: {np.mean(lost >= 100):.0%}"
    )


def quietcap(i, n, s=None):
    m = da.moves(i)
    c = np.nonzero((m["enemy"] > 0) | (m["own"] > 0))[0]
    q = np.nonzero((m["enemy"] == 0) & (m["own"] == 0))[0]
    o = m["order"].astype(float) if s is None else s[i]
    return np.concatenate([c, q[np.lexsort((rng.random(len(q)), -o[q]))][:n]])


rep("captures only", lambda i: quietcap(i, 0))
rep("today: captures + 30 quiet by order", lambda i: quietcap(i, 30))
rep("captures + 100 quiet by order", lambda i: quietcap(i, 100))
for n in ("rule", "av_approx"):
    for k in (10, 30):
        rep(f"captures + {k} quiet by {n}", lambda i, k=k, n=n: quietcap(i, k, S[n]))
for n in S:
    for k in (10, 20, 40, 60):
        rep(f"best {k} by {n}", lambda i, k=k, n=n: np.argsort(-S[n][i], kind="stable")[:k])
a, b = res["today: captures + 30 quiet by order"], res["best 10 by av_approx"]
d = b - a
print("best 10 av_approx minus today", round(d.mean(), 1), "±", round(boot(d, g), 1))
b = res["best 40 by av_approx"]
d = b - a
print("best 40 av_approx minus today", round(d.mean(), 1), "±", round(boot(d, g), 1))
