"""Refit the small value model on subsets of the 26 board summaries. value_ablation.py [SEEDS] (needs out/value_inputs.npz)

If out/quiescence.jsonl exists, also ask what the summaries add to the capture search's own verdict.
"""

import json
import multiprocessing
import os
import sys

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

torch.set_num_threads(1)
seeds = int(sys.argv[1]) if len(sys.argv) > 1 else 3
z = dict(np.load("out/value_inputs.npz"))
Y, Z, tr, va, te, slot = z["Y"], z["Z"], z["tr"], z["va"], z["te"], z["slot"]
H = [1, 4, 16, 64, 256]
GROUPS = {
    "static score and royals": [0, 1, 2],
    "opponent's best capture after a pass": [3, 9, 22],
    "own best capture, counting only the landing square": [4, 11],
    "own moves after the exact best reply": [5, 6, 7, 8, 10],
    "counts of attacked and undefended pieces": [14, 15, 16, 17],
    "mobility": [12, 13],
    "average rank and spread": [18, 19, 20, 21],
    "safe moves and best new threat": [23, 24],
    "piece-count ratio": [25],
}
extra = {}
if os.path.exists("out/quiescence.jsonl"):
    at = {(int(s), int(i)): k for k, (s, i) in enumerate(zip(slot, z["i"], strict=True))}
    gain = np.full(len(Y), np.nan, np.float32)
    for line in open("out/quiescence.jsonl"):
        r = json.loads(line)
        gain[at[(r["slot"], r["i"])]] = np.clip(r["q"] - r["stat"], -1500, 1500)
    assert not np.isnan(gain).any()
    extra["q"] = np.stack([gain / 300, np.sign(gain) * np.log1p(np.abs(gain)) / 3], 1)
sd = Y[tr].std(0)
T = np.concatenate([Y / sd, Z[:, None]], 1).astype(np.float32)
Tt = torch.from_numpy(T)
games = np.unique(slot[te])
rows = [np.flatnonzero(slot[te] == g) for g in games]


def fit(cols, q, seed):
    X = np.concatenate([z["base"], z["glob"][:, cols]] + ([extra["q"]] if q else []), 1)
    mu, sg = X[tr].mean(0), X[tr].std(0) + 1e-6
    X = torch.from_numpy(((X - mu) / sg).clip(-6, 6).astype(np.float32))
    torch.manual_seed(seed)
    rng = np.random.default_rng(seed)
    net = nn.Sequential(
        nn.Linear(X.shape[1], 64), nn.ReLU(), nn.Dropout(0.2), nn.Linear(64, 64), nn.ReLU(), nn.Linear(64, T.shape[1])
    )
    steps = 6 * len(tr) // 64
    opt = torch.optim.AdamW(net.parameters(), lr=1e-3, weight_decay=0.05)
    sch = torch.optim.lr_scheduler.OneCycleLR(opt, 1.5e-3, total_steps=steps + 1, pct_start=0.1)

    def loss(o, t):
        a = F.smooth_l1_loss(o[:, :-1], t[:, :-1], reduction="none").sum(1)
        return a + F.binary_cross_entropy_with_logits(o[:, -1], t[:, -1], reduction="none")

    order = np.concatenate([rng.permutation(tr) for _ in range(7)])
    best = (1e9, None)
    for st in range(steps):
        b = order[st * 64 : (st + 1) * 64]
        e = loss(net(X[b]), Tt[b]).mean()
        opt.zero_grad()
        e.backward()
        opt.step()
        sch.step()
        if (st + 1) % (steps // 6) == 0:
            net.eval()
            with torch.no_grad():
                v = float(loss(net(X[va[::3]]), Tt[va[::3]]).mean())
                if v < best[0]:
                    best = (v, net(X[te]).numpy())
            net.train()
    return best[1]


def score(o):
    """Squared error at each horizon and log loss of the result, per test position."""
    p = np.clip(1 / (1 + np.exp(-o[:, -1])), 1e-7, 1 - 1e-7)
    t = T[te]
    return np.column_stack([(o[:, :-1] - t[:, :-1]) ** 2, -(t[:, -1] * np.log(p) + (1 - t[:, -1]) * np.log(1 - p))])


def job(a):
    cols, q, seed = a
    return score(fit(cols, q, seed))


every = list(range(26))
plan = [("material and piece count", [], False), ("all 26", every, False)]
plan += [("only " + n, c, False) for n, c in GROUPS.items()]
plan += [("without " + n, [k for k in every if k not in c], False) for n, c in GROUPS.items()]
lists = GROUPS["opponent's best capture after a pass"] + GROUPS["own best capture, counting only the landing square"]
counts = GROUPS["counts of attacked and undefended pieces"]
plan.append(("both sides' best capture", lists, False))
plan.append(("both sides' best capture and the counts", lists + counts, False))
if extra:
    plan.append(("capture search verdict only", [], True))
    plan.append(("capture search verdict and the counts", counts, True))
    plan.append(("capture search verdict and both sides' best capture", lists, True))
    plan.append(("capture search verdict and all 26", every, True))
with multiprocessing.get_context("fork").Pool(4) as pool:
    errors = pool.map(job, [(c, q, s) for _, c, q in plan for s in range(seeds)], chunksize=1)
out = [(n, np.mean(errors[k * seeds : (k + 1) * seeds], 0)) for k, (n, _, _) in enumerate(plan)]
var = T[te][:, :-1].var(0)
ref = {n: e for n, e in out}
rng = np.random.default_rng(0)
draws = [np.concatenate([rows[j] for j in rng.integers(0, len(rows), len(rows))]) for _ in range(500)]
print(json.dumps({"seeds": seeds, "horizons": H}))
for name, e in out:
    base = ref["capture search verdict only"] if name.startswith("capture search") else ref["all 26"]
    r2 = 1 - e[:, :-1].mean(0) / var
    d = [(base[b, 1] - e[b, 1]).mean() / var[1] for b in draws]
    d16 = [(base[b, 2] - e[b, 2]).mean() / var[2] for b in draws]
    ci = [round(float(np.quantile(x, k)), 3) for x in (d, d16) for k in (0.025, 0.975)]
    print(
        "RESULT",
        json.dumps(
            {
                "inputs": name,
                "r2": [round(float(x), 3) for x in r2],
                "log_loss": round(float(e[:, -1].mean()), 4),
                "r2_4_minus_ref_ci": ci[:2],
                "r2_16_minus_ref_ci": ci[2:],
            }
        ),
        flush=True,
    )
