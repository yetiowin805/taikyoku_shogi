"""One plausible mistake per judged position: among the network's first 30, a move the 2-ply judge puts 60 to 400 points below the best."""

import json

import numpy as np
from data import Data

da = Data()
ix = {(int(s), m["i"]): k for k, (s, m) in enumerate(zip(da.slot, da.meta, strict=False))}
rng = np.random.default_rng(11)
z = np.load("out/mlp_ids.npz")
off = np.concatenate([[0], np.cumsum(da.k[z["idx"]])])
pos = {int(i): a for a, i in enumerate(z["idx"])}
n = 0
with open("d/bad.jsonl", "w") as f:
    for r in map(json.loads, open("d/judge2.out")):
        i = ix[(r["slot"], r["i"])]
        v = np.array(r["v"], float)
        s = z["sc"][off[pos[i]] : off[pos[i] + 1]]
        c = [int(x) for x in np.argsort(-s)[:30] if 60 <= v.max() - v[x] < 400]
        if c:
            n += 1
            f.write(json.dumps({"slot": r["slot"], "i": r["i"], "x": int(rng.choice(c))}) + "\n")
print(n)
