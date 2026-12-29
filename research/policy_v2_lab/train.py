"""Train, score and export the study's move networks. Run `python3 lab.py features SET...` first.

    python3 train.py fit NAME --sets v1,gn0,gn1,gn2,gn3,op --exact --seed 0
    python3 train.py evaluate gta networks/gn_s0 networks/x8big_s0 work/nets/NAME
    python3 train.py export networks/x8big_s0 networks/x8big_s1 --out work/x8big.bin

`evaluate` prints the loss at 5, 10, 20 and 30: how many points the best of a network's first K moves falls
behind the best legal move, capped at 400 per position. `export` writes the file that the engine's `xw=` reads.
"""

import argparse
from pathlib import Path

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

from lab import HERE, SETS, WORK, labels

DENSE = 49  # v1's inputs per move
EXACT = 8  # exact captures available to both sides after the move
CAP = 400


def load(name, exact):
    """Inputs, identities, first row of each position, search scores and position rows of one set."""
    rows = labels(name)
    offsets = np.r_[0, np.cumsum([len(r["v"]) for r in rows])]
    table = np.memmap(SETS / f"{name}.bin", mode="r", dtype="<f4").reshape(-1, DENSE + 5)
    assert offsets[-1] == len(table), name
    x = np.asarray(table[:, :DENSE])
    if exact:
        x = np.concatenate((x, np.fromfile(SETS / f"{name}.x8", "<f4").reshape(-1, EXACT)), 1)
    y = np.concatenate([np.asarray(r["v"], np.float64) for r in rows])
    y = np.clip(y, -20000, 20000).astype(np.float32)
    return x, np.asarray(table[:, DENSE:]).astype(np.int32), offsets, y, rows


class Net(nn.Module):
    """v1's network, with room for extra inputs."""

    def __init__(self, inputs, hidden=128, hidden2=32):
        super().__init__()
        self.register_buffer("mu", torch.zeros(inputs))
        self.register_buffer("sd", torch.ones(inputs))
        self.pe = nn.Embedding(2048, 24)
        self.se = nn.Embedding(1296, 12)
        self.net = nn.Sequential(
            nn.Linear(inputs + 96, hidden), nn.ReLU(), nn.Linear(hidden, hidden2), nn.ReLU(), nn.Linear(hidden2, 1)
        )

    def forward(self, x, ids):
        pieces = self.pe(ids[..., :3]).flatten(-2)
        squares = self.se(ids[..., 3:]).flatten(-2)
        return self.net(torch.cat(((x - self.mu) / self.sd, pieces, squares), -1)).squeeze(-1)


def read_net(path):
    state = torch.load(f"{path}.pt")
    net = Net(len(state["mu"]), state["net.0.weight"].shape[0], state["net.2.weight"].shape[0])
    net.load_state_dict(state)
    return net


def losses(net, x, ids, offsets, y, ks=(5, 10, 20, 30)):
    x = torch.tensor(x[:, : len(net.mu)])
    ids = torch.tensor(ids, dtype=torch.long)
    out = []
    for a, b in zip(offsets[:-1], offsets[1:], strict=True):
        with torch.no_grad():
            order = np.argsort(-net(x[a:b], ids[a:b]).numpy(), kind="stable")
        v = y[a:b]
        out.append([min(CAP, v.max() - v[order[:k]].max()) for k in ks])
    return np.asarray(out)


def fit(args):
    torch.set_num_threads(args.threads)
    data = [load(n, args.exact) for n in args.sets.split(",")]
    rng = np.random.default_rng(args.seed)
    positions = []
    base = 0
    for _, _, offsets, _, _ in data:
        positions += [(base + a, base + b) for a, b in zip(offsets[:-1], offsets[1:], strict=True)]
        base += offsets[-1]
    x = torch.tensor(np.concatenate([d[0] for d in data]))
    ids = torch.tensor(np.concatenate([d[1] for d in data]), dtype=torch.long)
    y = np.concatenate([d[3] for d in data])
    del data
    # every update sees a position's best 32 moves and a weighted sample of 64 others
    tops, rest = 32, 64
    pool = []
    for a, b in positions:
        order = rng.permutation(b - a) + a
        order = order[np.argsort(-y[order], kind="stable")]
        pool.append((order[:tops], order[tops:]))
    torch.manual_seed(args.seed)
    net = Net(x.shape[1], args.hidden, args.hidden2)
    used = torch.cat([x[a:b] for a, b in positions[:4000]])
    net.mu.copy_(used.mean(0))
    net.sd.copy_(used.std(0).clamp(min=0.05))
    del used
    batch = 24
    updates = int(np.ceil(len(positions) / batch))
    optimizer = torch.optim.AdamW(net.parameters(), lr=0.0015, weight_decay=0.02)
    schedule = torch.optim.lr_scheduler.OneCycleLR(
        optimizer, 0.0015, total_steps=args.epochs * updates + 1, pct_start=0.1
    )
    for _ in range(args.epochs):
        sequence = rng.permutation(len(positions))
        for start in range(0, len(positions), batch):
            chosen = sequence[start : start + batch]
            rows = np.zeros((len(chosen), tops + rest), int)
            weight = np.full(rows.shape, -1e9, np.float32)
            for j, p in enumerate(chosen):
                best, others = pool[p]
                k = min(rest, len(others))
                rows[j, : len(best)] = best
                weight[j, : len(best)] = 0
                if k:
                    rows[j, tops : tops + k] = rng.choice(others, k, replace=False)
                    weight[j, tops : tops + k] = np.log(len(others) / k)
            weight = torch.from_numpy(weight)
            target = torch.from_numpy(y[rows])
            rows = torch.from_numpy(rows)
            score = net(x[rows], ids[rows]) + weight
            goal = F.softmax(target / args.temperature + weight, -1)
            loss = -(goal * F.log_softmax(score, -1)).sum(-1).mean()
            optimizer.zero_grad()
            loss.backward()
            nn.utils.clip_grad_norm_(net.parameters(), 1)
            optimizer.step()
            schedule.step()
    out = WORK / "nets"
    out.mkdir(parents=True, exist_ok=True)
    torch.save(net.state_dict(), out / f"{args.name}.pt")
    print(args.name, len(positions), "positions, saved to", out)


def evaluate(args):
    nets = {p: read_net(p) for p in args.networks}
    exact = any(len(n.mu) > DENSE for n in nets.values())
    x, ids, offsets, y, rows = load(args.set, exact)
    ply = np.array([r["i"] for r in rows])
    for path, net in nets.items():
        loss = losses(net, x, ids, offsets, y)
        parts = [(0, 45), (45, 200), (200, 400), (400, 10**6)]
        phases = [loss[(ply >= a) & (ply < b), 1] for a, b in parts]
        print(
            f"{Path(path).name:14} loss at 5/10/20/30",
            loss.mean(0).round(1),
            "loss at 10 by phase",
            [round(float(p.mean()), 1) if len(p) else None for p in phases],
        )


def export(args):
    """Two exact-capture networks as raw float32, weights stored input-major."""
    with open(args.out, "wb") as f:
        for path in args.networks:
            state = torch.load(f"{path}.pt")
            for name in ("mu", "sd", "pe.weight", "se.weight"):
                f.write(state[name].numpy().astype("<f4").tobytes())
            for layer, transpose in ((0, True), (2, True), (4, False)):
                w = state[f"net.{layer}.weight"]
                w = w.T.contiguous() if transpose else w
                f.write(w.numpy().astype("<f4").tobytes())
                f.write(state[f"net.{layer}.bias"].numpy().astype("<f4").tobytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)
    p = commands.add_parser("fit")
    p.add_argument("name")
    p.add_argument("--sets", default="v1")
    p.add_argument("--exact", action="store_true", help="add the exact-capture inputs")
    p.add_argument("--seed", type=int, default=0)
    p.add_argument("--epochs", type=int, default=20)
    p.add_argument("--hidden", type=int, default=128)
    p.add_argument("--hidden2", type=int, default=32)
    p.add_argument("--temperature", type=float, default=40)
    p.add_argument("--threads", type=int, default=2)
    p.set_defaults(run=fit)
    p = commands.add_parser("evaluate")
    p.add_argument("set")
    p.add_argument("networks", nargs="+", help="paths without .pt")
    p.set_defaults(run=evaluate)
    p = commands.add_parser("export")
    p.add_argument("networks", nargs=2)
    p.add_argument("--out", default=HERE / "work/exact.bin")
    p.set_defaults(run=export)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
