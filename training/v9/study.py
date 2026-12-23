"""V9 outcome fits. Run in the frozen replay directory with one BLAS thread."""

import json
import time
from pathlib import Path

import numpy as np
from scipy.optimize import minimize
from scipy.special import expit

start = time.monotonic()
games = [line.strip().split("\t") for line in open("games.tsv")]
raw = np.loadtxt("pos.tsv")
slots = np.array([int(r[0]) for r in games])
g = np.searchsorted(slots, raw[:, 0])
assert np.array_equal(slots[g], raw[:, 0])
ply = raw[:, 1]
phase, h = np.unique(ply, return_inverse=True)
Q = len(phase)
n = len(games)


def index(x):
    return np.unique(x, return_inverse=True)[1]


pair = index(["|".join(sorted(r[3:5])) for r in games])
seed = index([r[2] for r in games])
players = index([r[j] for r in games for j in (3, 4)]).reshape(n, 2)
v8 = np.array([sum(q.startswith(("v8_", "v8x_")) for q in r[3:5]) for r in games])
new = slots > 15424
outcome = np.array([float(r[5]) for r in games])
y = outcome[g]
# New head-to-heads only for final testing. Earlier outcomes may have informed v8.
rng = np.random.default_rng(901)
test = new & (v8 > 0) & (rng.random(pair.max() + 1)[pair] < 0.38)
dev = (~test) & (rng.random(pair.max() + 1)[pair] < 0.17)


def outside(mask):
    return ~(np.isin(seed, seed[mask]) | np.isin(pair, pair[mask]))


dev &= outside(test)
fit = outside(test | dev)
np.savetxt("split.tsv", np.c_[slots, fit, dev, test], fmt="%d")
print("fit dev test", [(int(d.sum()), int((d & (v8 == 2)).sum())) for d in [fit, dev, test]], len(g), flush=True)


def per_game(w):
    return w / np.maximum(np.bincount(g, w, minlength=n)[g], 1e-10)


wt = per_game(np.ones(len(g)))


def player_adjust():
    # Training-only, out-of-matchup ridged Bradley-Terry estimate.
    est = np.zeros(n)
    fold = rng.integers(0, 5, pair.max() + 1)[pair]
    for j in range(5):
        m = fit & (fold != j)
        a, b = players[m].T

        def loss(z, a=a, b=b, m=m):
            t = z[a] - z[b] + z[-1]
            e = expit(t) - outcome[m]
            grad = np.bincount(a, e, minlength=len(z)) - np.bincount(b, e, minlength=len(z))
            grad[-1] = e.sum()
            return np.logaddexp(0, t).sum() - outcome[m] @ t + z @ z, grad + 2 * z

        z = minimize(loss, np.zeros(players.max() + 2), method="L-BFGS-B", jac=True).x
        a, b = players[fold == j].T
        est[fold == j] = z[a] - z[b]
    return est


skill = player_adjust()
defs = [r.split() for r in open("pieces.tsv")]
names = [r[1] for r in defs]
p = len(names)
par = json.load(open("v8_wide_balanced.json"))["weights"]["piece"]
base = np.array([80 if k == "FreeKingPromoted" else par[k] for k in names], float)
C = np.fromfile("counts.bin", dtype=np.uint8).reshape(len(g), 2, 320)[:, :, :p]
assert np.array_equal(C.sum((1, 2)), raw[:, 4])
diff = C[:, 0].astype(np.float32) - C[:, 1]
del raw
geo = np.fromfile("geometry.bin", dtype="<i4").reshape(len(g), 48).astype(float)
P = np.loadtxt("pos.tsv", usecols=(4, 5, 10))
original = diff @ base.astype(np.float32)
group = np.array(
    [
        0
        if r[3] == "1"
        else 1
        if r[4] == "1"
        else 2
        if r[5] == "1" and r[1] != "FreeKingPromoted"
        else 3
        if r[1] == "Shitennou"
        else 4
        if r[7] == "1"
        else 5
        for r in defs
    ]
)
ids = sorted(np.flatnonzero(group < 4).tolist(), key=lambda i: names[i])
assert len(ids) == 14
masks = np.stack(
    [group == t for t in range(6)] + [group >= 0, np.isin(group, [1, 2])] + [np.arange(p) == t for t in ids], axis=1
)
A, B = [C[:, i].astype(np.float32) @ masks.astype(np.float32) for i in range(2)]
del C
features = {}


def col(op, i, j=0):
    a, b = A[:, i], B[:, i]
    u, v = A[:, j], B[:, j]
    if op == "first":
        return (a > 0).astype(float) - (b > 0)
    if op == "second":
        return (a > 1).astype(float) - (b > 1)
    if op == "adv":
        return np.sign(a - b)
    if op == "only":
        return (a > 0) * (b == 0) * 1.0 - (b > 0) * (a == 0)
    if op == "phase":
        return (a - b) * (np.minimum((u + v) / [4, 10, 16, 10, 200, 600, 700, 26][j], 1) - 0.5)
    if op == "own":
        return ((a > 0) & (u > 0)) * 1.0 - ((b > 0) & (v > 0))
    if op == "opp":
        return ((a > 0) & (v > 0)) * 1.0 - ((b > 0) & (u > 0))
    if op == "enemy":
        return a * np.minimum(v / [2, 5, 8, 5, 100, 300, 350, 13][j], 1) - b * np.minimum(
            u / [2, 5, 8, 5, 100, 300, 350, 13][j], 1
        )
    if op == "geo":
        return geo[:, 8 * i + j]
    raise ValueError(op)


# Relative material scale is anchored to v8. Only calibration depends on landmark.
sd = np.array([np.clip(np.std(original[fit[g] & (h == i)]), 500, 4000) for i in range(Q)])


def solve(score, X, w, pen, bounds, offset):
    ix = np.flatnonzero((w > 0) & fit[g])
    u = w[ix]
    u = u / u.sum()
    t = h[ix]
    Y = y[ix]
    f = score[ix] / sd[t]
    Z = np.array(X[ix], dtype=float, order="C")
    Z /= sd[t, None]
    scale = np.clip(np.sqrt(0.002 / (np.einsum("i,ij,ij->j", u, Z, Z) + pen)), 0.02, 100.0)
    Z *= scale
    l2 = pen * scale**2
    off = skill[g[ix]] * offset

    def fn(x):
        c, z, k = x[: -2 * Q], x[-2 * Q : -Q], x[-Q:]
        slope = np.exp(k)[t]
        mat = (f + Z @ c) * slope
        eta = z[t] + mat + off
        d = (expit(eta) - Y) * u
        return u @ (np.logaddexp(0, eta) - Y * eta) + 0.5 * (c * l2) @ c, np.r_[
            Z.T @ (d * slope) + c * l2, np.bincount(t, d, minlength=Q), np.bincount(t, d * mat, minlength=Q)
        ]

    out = minimize(
        fn,
        np.zeros(Z.shape[1] + 2 * Q),
        jac=True,
        method="L-BFGS-B",
        bounds=list(bounds / scale[:, None]) + [(-6, 6)] * (2 * Q),
        options=dict(maxiter=220, ftol=3e-9, gtol=2e-6),
    )
    if not out.success:
        print("solver", out.message, flush=True)
    return out.x[: -2 * Q] * scale, out.x[-2 * Q : -Q], np.exp(out.x[-Q:]) / sd


def calibrate(score):
    _, z, k = solve(score, np.empty((len(g), 0)), wt, np.zeros(0), np.empty((0, 2)), 0.0)
    return expit(z[h] + score * k[h])


def average(v, d):
    return float(np.average(v[d], weights=wt[d]))


def game_errors(pred):
    return np.bincount(g, weights=wt * (pred - y) ** 2, minlength=n)


root = Path("fits")
root.mkdir(exist_ok=True)
old = calibrate(original)
old_err = game_errors(old)
scores = {}
major = range(8, 22)
families = [0, 1, 2, 3, 7]


def trial(label, family, terms=(), sample="plain", reg=1.0, wide=False, anchor=base, offset=0.0, static=True):
    terms = list(dict.fromkeys(terms))
    for t in terms:
        if t not in features:
            features[t] = col(*t).astype(np.float32)
    use = [i for i in range(p) if names[i] not in ("Pawn", "FreeKingPromoted") and (wide or i in ids)] if static else []
    sizes = np.maximum(base[use], 10) * np.where(group[use] < 4, 0.24, 0.26)
    bound = np.array(
        [(-0.42 * v, 0.6 * v) if group[i] < 4 else (-0.28 * v, 0.36 * v) for i, v in zip(use, base[use], strict=True)]
    ).reshape(-1, 2)
    X = diff[:, use] * sizes.astype(np.float32)
    norm = np.array(
        [
            ([0.6, 0.4, 5, 1, 6, 9, 9, 10] if t[1] >= 4 else [3, 2, 28, 6, 40, 18, 18, 30])[t[2]]
            if t[0] == "geo"
            else 100
            if t[0] in ("phase", "enemy")
            else 105
            for t in terms
        ]
    )
    if terms:
        X = np.column_stack([X, np.stack([features[t] for t in terms], axis=1) * norm.astype(np.float32)])
    bounds = np.vstack((bound / sizes[:, None], np.tile([-1.6, 1.6], (len(terms), 1))))
    penalty = reg * np.r_[np.full(len(use), 0.000075), np.full(len(terms), 0.00016)]
    mult = np.ones(n)
    w = wt
    if sample == "fresh":
        mult = 1 + 8 * (v8 > 0) + 6 * (v8 == 2)
    if sample == "strong":
        mult = 1 + 30 * (v8 > 0) + 50 * (v8 == 2)
    if sample == "fine":
        mult = (v8 == 2).astype(float)
    if sample == "close":
        mult = 1 / (1 + skill**2)
    if sample == "balanced":
        w = per_game(1.0 + 3 * (np.abs(A[:, 7] - B[:, 7]) <= 1))
    if sample == "tactical":
        # Recently disturbed positions, extra weight for a major imbalance.
        w = per_game(((P[:, 1] == 1) & (P[:, 2] == 0)) * (1.0 + 3 * (A[:, 7] != B[:, 7])))
        mult = 1 + 8 * (v8 > 0)
    if sample == "quiet":
        w = per_game(((P[:, 1] >= 2) & (P[:, 2] == 1)).astype(float))
    if sample == "late":
        w = per_game((ply >= 450).astype(float))
    if sample == "pairs":
        # A reversed pair shares the weight of one observation; exclude incomplete pairs.
        keys = index([f"{u}/{v}" for u, v in zip(seed, pair, strict=True)])
        both = np.bincount(keys, (players[:, 0] < players[:, 1])) * np.bincount(keys, (players[:, 0] > players[:, 1]))
        mult = (both[keys] > 0) / np.bincount(keys)[keys]
    if sample == "competitive":
        w = per_game(1.0 + 4 * (np.abs(original) < 600))
    val = diff @ anchor.astype(np.float32)
    c, _, _ = solve(val, X, w * mult[g], penalty, bounds, offset)
    value = anchor.copy()
    value[use] += sizes * c[: len(use)]
    coeff = norm * c[len(use) :]
    score = val + X @ c.astype(np.float32)
    pred = calibrate(score)
    err = game_errors(pred)
    model = dict(
        piece=dict(zip(names, value.tolist(), strict=True)),
        identities=[names[t] for t in ids],
        terms=[[*t, k] for t, k in zip(terms, coeff.tolist(), strict=True)],
    )
    (root / (label + ".json")).write_text(json.dumps(model))
    # Rank on development only. Final holdout is read separately once nominations are frozen.
    d = dev[g]
    close = d & (np.abs(original) < 600)
    stat = [
        err[dev].mean(),
        err[dev & (v8 > 0)].mean(),
        average((pred - y) ** 2, close),
        average((pred - y) ** 2, d & (ply <= 150)),
        average((pred - y) ** 2, d & (ply >= 450)),
        average(np.abs(score - original), d),
        average(((score > 0) != (original > 0)).astype(float), d),
    ]
    scores[label] = (family, *stat)
    print(label, *[round(v, 6) for v in stat], round(time.monotonic() - start), flush=True)
    np.save(root / (label + ".npy"), score[dev[g]])
    return value


def experiments():
    print("Bal", old_err[dev].mean(), old_err[dev & (v8 > 0)].mean(), flush=True)
    for sample in ["plain", "fresh", "strong", "fine", "balanced", "quiet", "late", "competitive", "close", "pairs"]:
        for wide in (False, True):
            trial(
                ("wide" if wide else "ids") + sample,
                "static",
                sample=sample,
                wide=wide,
                reg=3 if sample == "fine" else 1,
            )
    for j, sample in enumerate(["plain", "fresh", "balanced", "competitive", "strong"]):
        trial(f"skill{j}", "static", sample=sample, offset=0.7, wide=True)

    def termset(ops, indices):
        return [(op, i, 0) for op in ops.split() for i in indices]

    nonlinear = [
        termset(o, k)
        for o, k in [
            ("first second", families),
            ("adv", major),
            ("first second", major),
            ("only", families),
            ("first adv only", [*families, *major]),
        ]
    ]
    dynamic = [
        [(op, i, j) for j in js for i in ii]
        for op, js, ii in [
            ("phase", [6], major),
            ("phase", [7, 6], families),
            ("enemy", [0, 2], families),
            ("phase", [1, 2], major),
            ("enemy", [6, 7], major),
        ]
    ]
    interaction = [
        [(op, i, j) for i in ii for j in jj if i != j and (op != "own" or i < j)]
        for op, ii, jj in [
            ("opp", families, families),
            ("own", major, major),
            ("opp", major, major),
            ("opp", major, families),
            ("own", families, families),
        ]
    ]
    # Include family x density of ordinary defenders.
    interaction[4] += [("enemy", i, 5) for i in [1, 2, 3]]
    geometry = [
        [("geo", i, j) for i in groups for j in js]
        for groups, js in [
            (range(6), [0, 1]),
            (range(1, 6), [2, 3, 4]),
            ([0], [5, 6, 7]),
            ([1, 2, 3], [5, 6, 7]),
            (range(6), range(5)),
            (range(4), range(8)),
        ]
    ]
    for fam, sets in [("count", nonlinear), ("phase", dynamic), ("pair", interaction), ("place", geometry)]:
        for k, terms in enumerate(sets):
            for j, (sm, r) in enumerate(
                [("plain", 1.0), ("fresh", 1.0), ("balanced", 0.5), ("competitive", 1.0), ("strong", 2.0)]
            ):
                trial(f"{fam}{k}{j}", fam, terms, sample=sm, reg=r, static=j != 0)

    def top(family):
        return min(
            (key for key in scores if scores[key][0] == family), key=lambda k: scores[k][1] + 0.25 * scores[k][3]
        )

    def best_terms(fam):
        return [tuple(t[:3]) for t in json.loads((root / (top(fam) + ".json")).read_text())["terms"]]

    block = list(map(best_terms, ["count", "phase", "pair", "place"]))
    print("mix inputs", [top(fam) for fam in ["count", "phase", "pair", "place"]], flush=True)
    for j, sub in enumerate([[0, 1], [0, 3], [1, 2], [1, 3], [0, 1, 2, 3]]):
        for k, sample in enumerate(["plain", "fresh", "balanced", "competitive"]):
            trial(f"mix{j}{k}", "mix", sum([block[v] for v in sub], []), sample=sample, wide=k == 2)
    with open("scores.tsv", "w") as f:
        for key, v in scores.items():
            print(key, *v, sep="\t", file=f)


if __name__ == "__main__":
    experiments()
