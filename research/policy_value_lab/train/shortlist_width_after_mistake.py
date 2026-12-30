"""What each search's shortlist gives away on positions one bad move off the games."""

import csv
import json

import numpy as np

D = "d/"
J = {(r["slot"], r["i"]): np.array(r["v"], float) for r in map(json.loads, open(D + "bad2.out"))}
rng = np.random.default_rng(0)
S = {}
cap = {}
for r in map(json.loads, open(D + "badf.out")):
    f = np.array(r["f"])
    u = np.sign(f) * np.expm1(np.abs(f) * 3)
    k = (r["slot"], r["i"])
    S.setdefault("hand rule", {})[k] = u[:, 0] + 0.1 * u[:, 1]
    cap[k] = f[:, 2] > 0
for n in ("av_noids_approx", "av_noids"):
    S[n] = {(r["slot"], r["i"]): np.array(r["v"], float) for r in map(json.loads, open(D + f"badp_{n}.out"))}
pos_ids = sorted(J)
g = np.array([k[0] for k in pos_ids])
u = np.unique(g)
rows = []


def ci(lost):
    return 1.96 * np.std(
        [lost[np.concatenate([np.nonzero(g == x)[0] for x in rng.choice(u, len(u))])].mean() for _ in range(300)]
    )


def rep(n, fk):
    K = [fk(k) for k in pos_ids]
    lost = np.array([min(400, J[k].max() - J[k][q].max()) if len(q) else 400 for k, q in zip(pos_ids, K, strict=False)])
    w = np.mean([len(q) for q in K])
    rows.append(
        [
            n,
            round(w),
            round(lost.mean(), 1),
            round(ci(lost)),
            round(100 * np.mean(lost <= 20)),
            round(100 * np.mean(lost >= 100)),
        ]
    )
    print(rows[-1])
    return lost


def capq(k, n, s):
    q = np.nonzero(~cap[k])[0]
    return np.concatenate([np.nonzero(cap[k])[0], q[np.argsort(-s[q], kind="stable")][:n]])


rep("captures only", lambda k: capq(k, 0, S["hand rule"][k]))
a = rep("captures + 30 random quiet", lambda k: capq(k, 30, rng.random(len(cap[k]))))
for n in S:
    rep(f"captures + 30 quiet by {n}", lambda k, n=n: capq(k, 30, S[n][k]))
    for q in (10, 20, 40, 60):
        b = rep(f"best {q} by {n}", lambda k, n=n, q=q: np.argsort(-S[n][k], kind="stable")[:q])
print("best move is a capture", np.mean([cap[k][J[k].argmax()] for k in pos_ids]))
w = csv.writer(open("out/shortlist_width_after_mistake.csv", "w", newline=""), lineterminator="\n")
w.writerow(["shortlist", "mean_moves", "mean_points_lost", "ci95", "within_20_pct", "over_100_pct"])
w.writerows(rows)
