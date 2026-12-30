"""Training values: the two-ply value where we have it, otherwise the one-ply value held at least 150 below the best."""

import json

import numpy as np

A = {(r["slot"], r["i"]): r for r in map(json.loads, open("d/label1.out"))}
n = 0
with open("d/label2.out", "w") as f:
    for r in map(json.loads, open("d/lab2.out")):
        b = A[(r["slot"], r["i"])]
        v = np.minimum(np.array(b["v"]), max(r["v"]) - 150)
        v[r["c"]] = r["v"]
        f.write(json.dumps({"slot": r["slot"], "i": r["i"], "v": v.tolist()}) + "\n")
        n += 1
print(n)
