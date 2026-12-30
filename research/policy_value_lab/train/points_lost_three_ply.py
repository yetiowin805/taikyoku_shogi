"""As points_lost.py, with the 3-ply judge that scored only a union of candidates. points_lost_three_ply.py FILES(comma) MODELS... ; missing.jsonl lists first-30 moves not judged yet."""

import json
import sys

import numpy as np
from data import Data, boot

da = Data()
ix = {(int(s), m["i"]): k for k, (s, m) in enumerate(zip(da.slot, da.meta, strict=False))}
J = {}
for fn in sys.argv[1].split(","):
    for r in map(json.loads, open(f"d/{fn}.out")):
        i = ix[(r["slot"], r["i"])]
        v = J.setdefault(i, np.full(da.k[i], np.nan))
        v[r["c"]] = r["v"]
J2 = {ix[(r["slot"], r["i"])]: np.array(r["v"], float) for r in map(json.loads, open("d/judge2.out"))}
J1 = {ix[(r["slot"], r["i"])]: np.array(r["v"], float) for r in map(json.loads, open("d/judge1.out"))}
J1 = {i: v for i, v in J1.items() if i in J}
cap = 400.0
rng = np.random.default_rng(0)
P = {}
P["engine order"] = lambda i: da.moves(i)["order"].astype(float)


def ex(i, c):
    return (lambda m: m["enemy"] - m["own"] - np.minimum(m["reply"], 5000) + c * m["t2"])(da.moves(i)).astype(float)


P["one-reply exchange"] = lambda i: ex(i, 0)
P["exchange + 0.1 threat"] = lambda i: ex(i, 0.1)
if len(J1) >= len(J) * 0.95:
    P["search, 1 ply after move"] = lambda i: J1.get(i)
P["search, 2 plies after move"] = lambda i: J2[i]
for n in sys.argv[2:]:
    z = np.load(f"out/{n}.npz")
    off = np.concatenate([[0], np.cumsum(da.k[z["idx"]])])
    pos = {int(i): a for a, i in enumerate(z["idx"])}
    P[n] = lambda i, off=off, pos=pos, sc=z["sc"]: sc[off[pos[i]] : off[pos[i] + 1]].astype(float)
ks = [1, 3, 5, 10, 20, 30]
pos_ids = sorted(J)
g = da.slot[pos_ids]
B = {i: np.nanmax(J[i]) for i in pos_ids}
pl = np.array([min(cap, B[i] - J[i][da.t[i]]) for i in pos_ids])
print(
    f"{len(pos_ids)} positions; played move loses {pl.mean():.0f} ± {boot(pl, g):.0f}, within 20: {np.mean(pl <= 20):.0%}"
)
miss = {}
ref = None
print(f"{'':28s}" + "".join(f"{k:>7d}" for k in ks))
out = {"played": pl}
for n, f in P.items():
    R = []
    nm = 0
    for i in pos_ids:
        s = f(i)
        if s is None:
            R.append([np.nan] * len(ks))
            continue
        o = np.lexsort((rng.random(len(s)), -s))[:30]
        v = J[i][o]
        q = o[np.isnan(v)]
        nm += len(q)
        miss.setdefault(i, set()).update(int(x) for x in q)
        v = np.maximum.accumulate(np.where(np.isnan(v), -1e9, v))
        R.append([min(cap, B[i] - v[min(k, len(v)) - 1]) for k in ks])
    R = np.array(R)
    out[n] = R
    ok = ~np.isnan(R[:, 0])
    print(
        f"{n:28s}"
        + "".join(f"{x:7.1f}" for x in R[ok].mean(0))
        + f"  ±{boot(R[ok][:, 0], g[ok]):.0f} at 1, ±{boot(R[ok][:, 3], g[ok]):.0f} at 10; within 20 at 1/10/30: {np.mean(R[ok][:, 0] <= 20):.0%} {np.mean(R[ok][:, 3] <= 20):.0%} {np.mean(R[ok][:, 5] <= 20):.0%}; unjudged {nm / 30 / len(pos_ids):.1%}"
    )
np.savez(
    "out/regret3.npz",
    pos_ids=pos_ids,
    **{k.replace(" ", "_").replace(",", "").replace("+", "p"): v for k, v in out.items()},
)
with open("d/missing.jsonl", "w") as h:
    for i, c in miss.items():
        if c:
            h.write(
                json.dumps(
                    {"slot": int(da.slot[i]), "i": int(da.meta[i]["i"]), "c": sorted(c | {int(np.nanargmax(J[i]))})}
                )
                + "\n"
            )
