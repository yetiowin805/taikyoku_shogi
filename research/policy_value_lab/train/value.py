"""What about the future can be predicted from a position, beyond the material lead? value.py ARCH [games]"""

import json
import sys
import time

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F
from data import Data, boot, lg, split

arch = sys.argv[1]
games = int(sys.argv[2]) if len(sys.argv) > 2 else 0
seed = int(sys.argv[3]) if len(sys.argv) > 3 else 0
torch.set_num_threads(1)
torch.manual_seed(seed)
H = [1, 4, 16, 64, 256]
da = Data()
tr, va, te = split(da)
G = {
    r["slot"]: {**r, "result": r["result"].replace("Some(", "").rstrip(")")}
    for r in map(json.loads, open("d/mat.jsonl"))
}
n = len(da.meta)
Y = np.zeros((n, len(H)), np.float32)
W = np.ones((n, len(H)), np.float32)
Z = np.zeros(n, np.float32)
base = np.zeros((n, 3), np.float32)
glob = np.zeros((n, 26), np.float32)
for i, m in enumerate(da.meta):
    g = G[m["slot"]]
    s = 1 if m["black"] else -1
    t = m["i"]
    M = g["m"]
    now = s * M[t]
    for j, h in enumerate(H):
        Y[i, j] = np.clip(s * M[min(t + h, len(M) - 1)] - now, -1500, 1500)
    Z[i] = {"BlackWins": 0.5 + s / 2, "WhiteWins": 0.5 - s / 2}.get(g["result"], 0.5)
    base[i] = (now / 1000, g["n"][t] / 400 - 1, now / 1000 * 400 / g["n"][t])
if arch != "base":
    for i, m in enumerate(da.meta):
        q = da.moves(i)
        b = da.board(i)
        ta = b["c1"][q["to"]] > 0
        net = q["enemy"] - q["own"] - np.where(ta, q["mv1"], 0)
        two = q["enemy"] - q["own"] - np.minimum(q["reply"], 1500)
        two = np.sort(two)[::-1]
        ps = min(m["pass"][0], 1500)
        occ = b["occ"]
        mine = (occ > 0) & (occ < 1024)
        his = occ >= 1024
        y = np.arange(1296) // 36
        glob[i] = [
            (1 if m["black"] else -1) * m["stat"] / 1000,
            m["roy"][0],
            m["roy"][1],
            lg(np.float32(ps)),
            lg(net.max()),
            lg(two[0]),
            lg(two[min(1, len(two) - 1)]),
            lg(two[min(9, len(two) - 1)]),
            lg(np.median(two)),
            ps / 300,
            max(two[0], -1500) / 300,
            max(net.max(), 0) / 300,
            np.log(m["k"]),
            np.log1p(b["c1"].sum()),
            (mine & (b["c1"] > 0)).sum() / 20,
            (his & (b["c0"] > 0)).sum() / 20,
            (mine & (b["c1"] > 0) & (b["c0"] == 0)).sum() / 10,
            (his & (b["c0"] > 0) & (b["c1"] == 0)).sum() / 10,
            y[mine].mean() / 18,
            y[his].mean() / 18,
            y[mine].std() / 10,
            y[his].std() / 10,
            m["pass"][2],
            (q["flags"] >> 5 & 1).mean(),
            q["t2"].max() / 300,
            m["np"][0] / m["np"][1] - 1,
        ]
if arch == "dense":  # value_ablation.py reads these
    np.savez(
        "out/value_inputs.npz",
        base=base,
        glob=glob,
        Y=Y,
        Z=Z,
        tr=tr,
        va=va,
        te=te,
        slot=da.slot,
        i=[m["i"] for m in da.meta],
    )
if games:
    u = np.unique(da.slot[tr])
    np.random.default_rng(100 + seed).shuffle(u)
    tr = tr[np.isin(da.slot[tr], u[:games])]
sd = Y[tr].std(0)
T = np.concatenate([Y / sd, Z[:, None]], 1)
K = T.shape[1]
X = np.concatenate([base, glob], 1) if arch != "base" else base
mu, sg = X[tr].mean(0), X[tr].std(0) + 1e-6
X = ((X - mu) / sg).clip(-6, 6)


class V(nn.Module):
    def __init__(s, d=32):
        super().__init__()
        s.x = nn.Linear(X.shape[1], 64)
        m = 64
        if arch in ("nnue", "cnn", "ray"):
            if arch == "nnue":
                s.p, s.q = nn.Embedding(2048, 128, padding_idx=0), nn.Embedding(1296, 128)
                s.r = nn.Embedding(4 * 1296, 128)
                m += 128
            else:
                from net import Net

                s.n = Net(board=arch, d=d, layers=3, ids=False, squares=False)
                m += 2 * d
        s.o = nn.Sequential(nn.Dropout(0.2), nn.Linear(m, 64), nn.ReLU(), nn.Linear(64, K))

    def forward(s, x, b):
        z = [F.relu(s.x(x))]
        if arch == "nnue":
            oc = b["occ"]
            w = (oc > 0)[..., None]
            cl = (oc >= 1024).long() * 2 + b["big"]
            z.append(
                torch.tanh((F.relu(s.p(oc) + s.q.weight[None] + s.r(cl * 1296 + torch.arange(1296))) * w).sum(1) / 60)
            )
        elif arch in ("cnn", "ray"):
            h = s.n.encode(b)
            own = ((b["occ"] > 0) & (b["occ"] < 1024))[..., None]
            op = (b["occ"] >= 1024)[..., None]
            z += [(h * own).sum(1) / 150, (h * op).sum(1) / 150]
        return s.o(torch.cat(z, -1))


val = np.zeros(2048)
for i in tr[:3000]:
    q = da.moves(i)
    val[q["mover"]] = q["mv0"]
val[1024:] = val[:1024]


def batch(q):
    b = {}
    if arch in ("nnue", "cnn", "ray"):
        bd = [da.board(i) for i in q]
        oc = np.stack([x["occ"] for x in bd]).astype(np.int64)
        b["occ"] = torch.from_numpy(oc)
        b["big"] = torch.from_numpy((val[oc] >= 100).astype(np.int64))
        b["side"] = torch.from_numpy(
            np.stack(
                [
                    np.stack(
                        [np.log1p(x["c0"]), np.log1p(x["c1"]), x["m0"] / 100, x["m1"] / 100, x["c0"] > 0, x["c1"] > 0],
                        -1,
                    )
                    for x in bd
                ]
            ).astype(np.float32)
        )
    if arch == "ray":
        from net import NB

        r = np.stack([da.rays(i) for i in q])
        d = r["d"].astype(np.int64)
        b["rdist"] = torch.from_numpy(d)
        b["nbr"] = torch.from_numpy(
            np.where(r["o"] > 0, np.arange(1296)[None, :, None] + d * NB.numpy()[None, None], 1296)
        )
    return torch.from_numpy(X[q].astype(np.float32)), b


net = V()
rng = np.random.default_rng(seed)
ep = {"base": 6, "dense": 6}.get(arch, 3)
bs = 64
steps = ep * len(tr) // bs
opt = torch.optim.AdamW(net.parameters(), lr=1e-3, weight_decay=0.05)
sch = torch.optim.lr_scheduler.OneCycleLR(opt, 1.5e-3, total_steps=steps + 1, pct_start=0.1)
Tt = torch.from_numpy(T.astype(np.float32))
t0 = time.time()


def lossf(o, t):
    return F.smooth_l1_loss(o[:, :-1], t[:, :-1], reduction="none").sum(1) + F.binary_cross_entropy_with_logits(
        o[:, -1], t[:, -1], reduction="none"
    )


def run(q):
    net.eval()
    o = []
    with torch.no_grad():
        for a in range(0, len(q), 128):
            o.append(net(*batch(q[a : a + 128])).numpy())
    net.train()
    return np.concatenate(o)


best = (1e9, None)
order = np.concatenate([rng.permutation(tr) for _ in range(ep + 1)])
for st in range(steps):
    q = order[st * bs : (st + 1) * bs]
    loss = lossf(net(*batch(q)), Tt[q]).mean()
    opt.zero_grad()
    loss.backward()
    opt.step()
    sch.step()
    if (st + 1) % (steps // 6) == 0:
        v = va[::3]
        e = float(lossf(torch.from_numpy(run(v)), Tt[v]).mean())
        print(arch, st + 1, round(e, 4), int(time.time() - t0), flush=True)
        if e < best[0]:
            best = (e, {k: x.clone() for k, x in net.state_dict().items()})
net.load_state_dict(best[1])
o = run(te)
t = T[te]
g = da.slot[te]
r2 = [float(1 - ((o[:, j] - t[:, j]) ** 2).mean() / t[:, j].var()) for j in range(K - 1)]
p = 1 / (1 + np.exp(-o[:, -1]))
ll = -(t[:, -1] * np.log(p + 1e-7) + (1 - t[:, -1]) * np.log(1 - p + 1e-7))
print(
    "RESULT",
    json.dumps(
        {
            "arch": arch,
            "games": len(np.unique(da.slot[tr])),
            "seed": seed,
            "r2": dict(zip(map(str, H), [round(x, 4) for x in r2], strict=False)),
            "sd": [round(float(x)) for x in sd],
            "outcome_ll": round(float(ll.mean()), 4),
            "ll_ci": round(boot(ll, g), 4),
            "outcome_mse": round(float(((p - t[:, -1]) ** 2).mean()), 4),
        }
    ),
    flush=True,
)
np.savez_compressed(f"out/val_{arch}_{games}_{seed}.npz", idx=te, o=o, t=t)
