"""Second labelling pass: the best 40 moves of the one-ply pass, the first 30 of the hand rule, the move played and 8 random moves get a two-ply search."""

import json

import numpy as np
from data import Data

da = Data()
ix = {(int(s), m["i"]): k for k, (s, m) in enumerate(zip(da.slot, da.meta, strict=False))}
rng = np.random.default_rng(3)
L = []
with open("d/lab2c.jsonl", "w") as f:
    for r in map(json.loads, open("d/label1.out")):
        i = ix[(r["slot"], r["i"])]
        m = da.moves(i)
        v = np.array(r["v"], float)
        ex = (m["enemy"] - m["own"] - np.minimum(m["reply"], 5000) + 0.1 * m["t2"]).astype(float)
        t = rng.random(len(v))
        c = (
            {int(da.t[i])}
            | {int(x) for x in np.lexsort((t, -v))[:40]}
            | {int(x) for x in np.lexsort((t, -ex))[:30]}
            | {int(x) for x in rng.integers(0, len(v), 8)}
        )
        L.append(len(c))
        f.write(json.dumps({"slot": r["slot"], "i": r["i"], "c": sorted(c)}) + "\n")
print(len(L), "positions, candidates", np.mean(L).round(1))
