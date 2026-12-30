"""Train one configuration on played moves. python train.py NAME key=value ..."""

import json
import sys
import time

import data
import numpy as np
import torch
import torch.nn.functional as F
from data import Data, boot, metrics, split
from net import Net, collate

name = sys.argv[1]
kv = dict(a.split("=", 1) for a in sys.argv[2:])
torch.set_num_threads(int(kv.pop("threads", 1)))
games, epochs, seed = int(kv.pop("games", 0)), float(kv.pop("epochs", 4)), int(kv.pop("seed", 0))
lr, bs, M = float(kv.pop("lr", 1.5e-3)), int(kv.pop("bs", 48)), int(kv.pop("M", 96))
data.APPROX = bool(int(kv.pop("approx", 0)))
maxmin = float(kv.pop("maxmin", 60))
labels, tau, init, npos, hard = (
    kv.pop("labels", ""),
    float(kv.pop("tau", 40)),
    kv.pop("init", ""),
    int(kv.pop("npos", 0)),
    int(kv.pop("hard", 0)),
)
cfg = {
    k: (v if k == "board" else bool(int(v)) if k in ("after", "ids", "squares", "rays", "glob", "linear") else int(v))
    for k, v in kv.items()
}
torch.manual_seed(seed)
rng = np.random.default_rng(seed)
da = Data()
tr, va, te = split(da)
if games:
    u = np.unique(da.slot[tr])
    np.random.default_rng(100 + seed).shuffle(u)
    tr = tr[np.isin(da.slot[tr], u[:games])]
AV = {}
if labels:
    ix = {(int(s), m["i"]): k for k, (s, m) in enumerate(zip(da.slot, da.meta, strict=False))}
    for line in open(f"d/{labels}.out"):
        r = json.loads(line)
        AV[ix[(r["slot"], r["i"])]] = np.clip(np.array(r["v"], np.float32), -20000, 20000)
    tr = np.array([i for i in AV if da.slot[i] in set(da.slot[tr])])
    if npos:
        tr = tr[:npos]
net = Net(**cfg)
need = net.o
x, _ = collate(da, rng.choice(tr, 256, replace=False), need, 64, rng)
v = x["dense"][x["mask"]]
net.mu.copy_(v.mean(0))
net.sd.copy_(v.std(0).clamp(min=0.05))
if init:
    net.load_state_dict(torch.load(f"out/{init}.pt")["sd"])
npar = sum(p.numel() for p in net.parameters())
opt = torch.optim.AdamW(net.parameters(), lr=lr, weight_decay=0.02)
steps = int(epochs * len(tr) / bs)
sched = torch.optim.lr_scheduler.OneCycleLR(opt, lr, total_steps=steps + 1, pct_start=0.1)


def evaluate(idx):
    net.eval()
    nll, rank, sc = [], [], []
    with torch.no_grad():
        for a in range(0, len(idx), 16):
            q = idx[a : a + 16]
            x, sels = collate(da, q, need)
            s = net(x).masked_fill(~x["mask"], -1e9)
            lp = F.log_softmax(s, -1).numpy()
            for j, i in enumerate(q):
                t = da.t[i]
                nll.append(-lp[j, t])
                rank.append(int((lp[j, : da.k[i]] > lp[j, t]).sum()))
                sc.append(lp[j, : da.k[i]].astype(np.float16))
    net.train()
    return np.array(nll), np.array(rank), sc


t0 = time.time()
hist = []
vs = va[:: max(1, len(va) // 1500)]
order = np.concatenate([rng.permutation(tr) for _ in range(int(np.ceil(epochs)) + 1)])
run = 0.0
for st in range(steps):
    q = order[st * bs : (st + 1) * bs]
    keep = {i: np.argpartition(-AV[i], min(31, da.k[i] - 1))[:32] for i in q} if labels and not hard else None
    nk = 1 if keep is None else 32
    x, sels = collate(da, q, need, M, rng, keep=keep)
    s = net(x)
    corr = torch.from_numpy(
        np.log(np.maximum((da.k[q] - nk) / np.maximum(np.array([len(c) for c in sels]) - nk, 1), 1.0)).astype(
            np.float32
        )
    )[:, None]
    s = torch.cat([s[:, :nk], s[:, nk:] + corr], 1).masked_fill(~x["mask"], -1e9)
    if keep is None:
        loss = F.cross_entropy(s, torch.zeros(len(q), dtype=torch.long))
    else:
        tg = np.full(s.shape, -1e9, np.float32)
        for j, i in enumerate(q):
            v = AV[i][sels[j]]
            tg[j, : len(v)] = (v - v.max()) / tau + (np.arange(len(v)) >= nk) * corr[j, 0].item()
        loss = -(torch.softmax(torch.from_numpy(tg), -1) * F.log_softmax(s, -1)).sum(-1).mean()
    opt.zero_grad()
    loss.backward()
    torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
    opt.step()
    sched.step()
    run = loss.item() if st == 0 else 0.99 * run + 0.01 * loss.item()
    if st == 20:
        print(name, "params", npar, "steps", steps, "s/step", round((time.time() - t0) / 21, 3), flush=True)
    if (st + 1) % max(1, steps // 6) == 0:
        n, r, _ = evaluate(vs)
        hist.append([st + 1, round(run, 4), round(float(n.mean()), 4), round(float((r < 10).mean()), 4)])
        print(name, hist[-1], int(time.time() - t0), flush=True)
    if time.time() - t0 > maxmin * 60:
        print("time limit", st)
        break
n, r, sc = evaluate(te)
g = da.slot[te]
m = metrics(r)
res = {
    "name": name,
    "params": npar,
    "train_games": len(np.unique(da.slot[tr])),
    "train_pos": len(tr),
    "steps": st + 1,
    "sec": int(time.time() - t0),
    "nll": float(n.mean()),
    "nll_ci": boot(n, g),
    **m,
    "top10_ci": boot(r < 10, g),
    "top30_ci": boot(r < 30, g),
    "hist": hist,
}
print("RESULT", json.dumps(res), flush=True)
np.savez_compressed(f"out/{name}.npz", idx=te, nll=n, rank=r, sc=np.concatenate(sc))
torch.save({"cfg": need, "kv": cfg, "sd": net.state_dict()}, f"out/{name}.pt")
