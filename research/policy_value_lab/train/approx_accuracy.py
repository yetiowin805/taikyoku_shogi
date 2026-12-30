import numpy as np
from data import D, Data

da = Data()
ap = [np.memmap(f"{D}p{s}.approx", "<f4", "r").reshape(-1, 2) for s in range(4)]
r = np.random.default_rng(1)
q = r.choice(len(da.meta), 3000, replace=False)
A = []
B = []
T = []
U = []
P = []
for i in q:
    m = da.meta[i]
    a = ap[da.shard[i]][m["off"] : m["off"] + m["k"]]
    v = da.moves(i)
    A.append(np.minimum(a[:, 0], 1500))
    B.append(np.minimum(v["reply"], 1500))
    T.append(a[:, 1])
    U.append(v["t2"])
    P.append(np.full(len(a), min(m["pass"][0], 1500)))
A, B, T, U, P = map(np.concatenate, (A, B, T, U, P))
e = np.abs(A - B)
print(
    "reply: exact within 1 point",
    np.mean(e <= 1).round(3),
    "within 20",
    np.mean(e <= 20).round(3),
    "too low by >20",
    np.mean(A < B - 20).round(3),
    "too high by >20",
    np.mean(A > B + 20).round(3),
    "corr",
    np.corrcoef(np.log1p(A), np.log1p(B))[0, 1].round(3),
)
print("pass value used for every move: within 20", np.mean(np.abs(P - B) <= 20).round(3))
ch = np.abs(P - B) > 20
print(
    "among moves that change the reply by >20:", ch.mean().round(3), "approx within 20", np.mean(e[ch] <= 20).round(3)
)
print(
    "threat: within 20",
    np.mean(np.abs(T - U) <= 20).round(3),
    "corr",
    np.corrcoef(np.log1p(T), np.log1p(U))[0, 1].round(3),
)
