"""Moves worth a deeper look: the first 30 of each policy, the best 12 of the 2-ply judge, the move played, 8 random ones."""

import json

import numpy as np
from data import Data

da = Data()
ix = {(int(s), m["i"]): k for k, (s, m) in enumerate(zip(da.slot, da.meta, strict=False))}
rng = np.random.default_rng(7)
J = {ix[(r["slot"], r["i"])]: np.array(r["v"], float) for r in map(json.loads, open("d/judge2.out"))}
M = []
for n in ("mlp_ids", "mlp_ids_cheap", "mlp_after", "lin_after", "mlp_glob"):
    z = np.load(f"out/{n}.npz")
    M.append((z["sc"], np.concatenate([[0], np.cumsum(da.k[z["idx"]])]), {int(i): a for a, i in enumerate(z["idx"])}))
L = []
with open("d/cand.jsonl", "w") as f:
    for i in J:
        m = da.moves(i)

        def r(s, k):
            return np.lexsort((rng.random(len(s)), -s))[:k]

        ex = (m["enemy"] - m["own"] - np.minimum(m["reply"], 5000)).astype(float)
        c = {int(da.t[i])}
        c |= (
            {int(x) for x in r(ex, 30)}
            | {int(x) for x in r(ex + 0.1 * m["t2"], 30)}
            | {int(x) for x in r(m["order"].astype(float), 30)}
            | {int(x) for x in r(J[i], 12)}
            | {int(x) for x in rng.integers(0, da.k[i], 8)}
        )
        for sc, off, pos in M:
            c |= {int(x) for x in r(sc[off[pos[i]] : off[pos[i] + 1]].astype(float), 30)}
        L.append(len(c))
        f.write(json.dumps({"slot": int(da.slot[i]), "i": int(da.meta[i]["i"]), "c": sorted(c)}) + "\n")
print(len(L), "positions; candidates per position: mean", np.mean(L).round(1), "max", max(L))
