import json

import numpy as np
from data import Data

da = Data()
ix = {(int(s), m["i"]): k for k, (s, m) in enumerate(zip(da.slot, da.meta, strict=False))}
for n in ("mlp_ids", "mlp_ids_cheap"):
    z = np.load(f"out/{n}.npz")
    off = np.concatenate([[0], np.cumsum(da.k[z["idx"]])])
    pos = {int(i): a for a, i in enumerate(z["idx"])}
    e = []
    tf = []
    ts = []
    ag = []
    for line in open(f"d/par_{n}.out"):
        r = json.loads(line)
        i = ix[(r["slot"], r["i"])]
        a = pos[i]
        p = z["sc"][off[a] : off[a + 1]].astype(float)
        v = np.array(r["v"])
        v = v - np.log(np.exp(v - v.max()).sum()) - v.max()
        q = p > -15
        e.append(np.abs(p - v)[q].max())
        tf.append(r["tf"] / len(v))
        ts.append(r["ts"] / len(v))
        ag.append(np.argmax(p) == np.argmax(v))
    print(
        n,
        "max log-prob gap: median",
        np.median(e).round(3),
        "90%",
        np.quantile(e, 0.9).round(3),
        "same top move",
        np.mean(ag),
        "features us/move",
        np.median(tf).round(3),
        "net us/move",
        np.median(ts).round(3),
    )
