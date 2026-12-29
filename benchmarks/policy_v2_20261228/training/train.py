"""Portable policy_v1 trainer. Run in this directory with the released train.bin."""

import json
import lzma
import time
from pathlib import Path

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F


class Net(nn.Module):
    """The active MLP branch of the original lab Net, in initialization order."""

    def __init__(self, hid):
        super().__init__()
        self.register_buffer("mu", torch.zeros(49))
        self.register_buffer("sd", torch.ones(49))
        self.pe = nn.Embedding(2048, 24)
        self.se = nn.Embedding(1296, 12)
        self.net = nn.Sequential(nn.Linear(145, hid), nn.ReLU(), nn.Linear(hid, 32), nn.ReLU(), nn.Linear(32, 1))

    def forward(self, x, ids):
        v = (x - self.mu) / self.sd
        vec = torch.cat((v, self.pe(ids[..., :3]).flatten(-2), self.se(ids[..., 3:]).flatten(-2)), dim=-1)
        return self.net(vec).squeeze(-1)


def prepare(seed, off, y):
    rng = np.random.default_rng(seed)
    sets = []
    for a, b in zip(off[:-1], off[1:], strict=True):
        o = rng.permutation(b - a) + a
        o = o[np.argsort(-y[o], kind="stable")]
        sets.append((o[:32], o[32:]))

    def mini(q):
        sel = np.zeros((len(q), 96), int)
        adjust = np.full(sel.shape, -1.0e9, dtype=np.float32)
        for j, i in enumerate(q):
            best, other = sets[i]
            k = min(64, len(other))
            sel[j, : len(best)] = best
            adjust[j, : len(best)] = 0
            if k:
                sel[j, 32 : 32 + k] = rng.choice(other, k, replace=False)
                adjust[j, 32 : 32 + k] = np.log(len(other) / k)
        return torch.from_numpy(sel), torch.from_numpy(adjust), torch.from_numpy(y[sel] / 40)

    ret = []
    for _epoch in range(20):
        seq = rng.permutation(len(off) - 1)
        ret.extend(mini(seq[i : i + 24]) for i in range(0, len(off) - 1, 24))
    return ret


def train(name, h, seed, steps, features, ids):
    t = time.time()
    torch.manual_seed(seed)
    net = Net(hid=h)
    data = features
    # The original run trains fast last, masking the shared input in place.
    if name == "fast":
        data[:, [42, 48]] = 0
    net.mu.copy_(data.mean(0))
    net.sd.copy_(data.std(0).clamp(min=0.05))
    opt = torch.optim.AdamW(net.parameters(), lr=0.0015, weight_decay=0.02)
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, 0.0015, total_steps=len(steps) + 1, pct_start=0.1)
    for sel, adjust, tar in steps:
        s = net(data[sel], ids[sel]) + adjust
        loss = -(F.softmax(tar + adjust, -1) * F.log_softmax(s, -1)).sum(-1).mean()
        opt.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(), 1)
        opt.step()
        sched.step()
    assert torch.isfinite(loss)
    state = net.state_dict()
    keys = {
        "pe": "pe.weight",
        "se": "se.weight",
        "mu": "mu",
        "sd": "sd",
        "w1": "net.0.weight",
        "b1": "net.0.bias",
        "w2": "net.2.weight",
        "b2": "net.2.bias",
        "w3": "net.4.weight",
        "b3": "net.4.bias",
    }
    dest = {k: state[v].flatten().tolist() for k, v in keys.items()}
    dest.update(approx=True, after=True)
    with open("out/" + name + ".json", "w") as f:
        json.dump(dest, f)
    print(name, seed, round(time.time() - t, 2), flush=True)
    if name == "full":
        torch.save(state, "out/full.pt")


def main():
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    Path("out").mkdir(exist_ok=True)
    with lzma.open("train.out.xz", "rt") as stream:
        tr = [json.loads(line) for line in stream]
    with lzma.open("../positions.jsonl.xz", "rt") as stream:
        test_slots = {json.loads(line)["slot"] for line in stream}
    assert not {r["slot"] for r in tr} & test_slots
    assert len(tr) == len({(r["slot"], r["i"]) for r in tr})
    z = np.memmap("train.bin", mode="r", dtype="<f4").reshape(-1, 55)
    sizes = np.array([len(r["v"]) for r in tr])
    off = np.r_[0, np.cumsum(sizes)]
    assert len(z) == off[-1]
    features = torch.tensor(z[:, :49])
    ids = torch.tensor(z[:, 49:54], dtype=torch.long)
    y = np.clip(np.concatenate([r["v"] for r in tr]), -20000, 20000).astype(np.float32)

    steps = prepare(0, off, y)
    for name, h in [("full", 128), ("tiny", 32), ("fast", 32)]:
        train(name, h, 0, steps, features, ids)


if __name__ == "__main__":
    main()
