"""Retrain the ranking network on full-width labels and count what its shortlist misses.

tasks SPLIT_OF_USE COUNT    positions to label, for `quiet_lab label`
train WORK MODEL BENCH      fit every variant on results/labels.jsonl.xz and test on results/test_labels.jsonl.xz

Needs numpy and torch. WORK holds games.jsonl (lab.py games for study and example) and receives the inputs,
MODEL is a rank 1 checkpoint and BENCH the quiet_lab binary.
"""

import argparse
import hashlib
import json
import lzma
import random
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_four_20261231"))

DENSE = list(range(49))
EXACT = list(range(49, 59))
PROBE = list(range(59, 69))
WIDTH = 69
# The columns that change when a piece can be seen as defended.
DEFENDED = [10, 13, 16, 19, 20, 33, 34, 40, 42, 43, 44, 45, 47, 48, 49, 50, 51, 54, 55, 56]
FIXED = [WIDTH + c for c in DENSE + EXACT]
VARIANTS = {
    # name: (columns, start from the leader's network)
    "leader's inputs": (DENSE + EXACT, True),
    "+ defended pieces": (DENSE + EXACT + [WIDTH + c for c in DEFENDED], True),
    "+ probe": (DENSE + EXACT + PROBE, True),
    "+ both": (DENSE + EXACT + PROBE + [WIDTH + c for c in DEFENDED], True),
    "from zero, leader's inputs": (DENSE + EXACT, False),
    "from zero, defended fixed": (FIXED, False),
    "from zero, + probe": (DENSE + EXACT + PROBE, False),
    "from zero, defended fixed + probe": (FIXED + PROBE, False),
}
SHAPES = {
    "mu": "mu",
    "sd": "sd",
    "pe": "pe.weight",
    "se": "se.weight",
    "w1": "net.0.weight",
    "b1": "net.0.bias",
    "w2": "net.2.weight",
    "b2": "net.2.bias",
    "w3": "net.4.weight",
    "b3": "net.4.bias",
}


def fold(pair):
    """Pairs in folds 0 and 1 are only tested on."""
    return int(hashlib.sha256(str(pair).encode()).hexdigest(), 16) % 5


def tasks(args):
    """Random turns. Half first play a move the leader ranks in its top 25, as a search would."""
    import kit

    games = [
        (f"slot{g['slot']}", g["plies"])
        for g in kit.index()["games"]
        if (args.use == "test" and g["split"] == "study" and fold(g["pair"]) < 2)
        or (args.use == "train" and (g["split"] == "example" or (g["split"] == "study" and fold(g["pair"]) > 1)))
    ]
    rng = random.Random(7)
    for _ in range(args.count):
        game, plies = rng.choice(games)
        if min(plies - 2, 700) >= 20:
            task = {"game": game, "ply": rng.randint(12, min(plies - 2, 700))}
            if rng.random() < 0.5:
                task["off"] = min(rng.randrange(25), rng.randrange(25))
            print(json.dumps(task))


def targets(label):
    """One score a move. The deepest pass is averaged with the one before it to damp the odd-even swing."""
    import numpy as np

    shallow = np.array(label["d2"], float)
    wide, scores = label["deep"][0]
    value = shallow + np.median(np.array(scores) - shallow[wide])
    value[wide] = scores
    if len(label["deep"]) > 1:
        few, deepest = label["deep"][1]
        shift = np.median(np.array(deepest) - value[few])
        value += shift
        value[few] = (value[few] + deepest) / 2
    value = np.clip(value, -30000, 30000)
    unseen = np.ones(len(value), bool)
    unseen[wide] = False
    value[unseen] = np.minimum(value[unseen], value[~unseen].max() - 150)
    return value, unseen


def inputs(name, work, model, bench, every_move):
    """Inputs as the engine computes them, without and with the fix, side by side."""
    import numpy as np

    with lzma.open(HERE / "results" / f"{name}.jsonl.xz", "rt") as f:
        labels = [json.loads(line) for line in f]
    rng = random.Random(5)
    lines, goal, log_weight, start = [], [], [], [0]
    for label in labels:
        value, unseen = targets(label)
        rest = [int(i) for i in np.nonzero(unseen)[0]]
        rows = list(label["deep"][0][0])
        weight = [0.0] * len(rows)
        if every_move:
            rows, weight = list(range(len(value))), [0.0] * len(value)
        elif rest:
            rng.shuffle(rest)
            picked = rest[:130]
            rows += picked
            weight += [float(np.log(len(rest) / len(picked)))] * len(picked)
        lines.append({k: label[k] for k in ("game", "ply", "then") if k in label} | {"rows": rows})
        goal.extend(value[rows])
        log_weight.extend(weight)
        start.append(len(goal))
    task_file, version_file = work / f"{name}.tasks", work / "versions.json"
    task_file.write_text("".join(json.dumps(line) + "\n" for line in lines))
    versions = [{"name": s, "model": str(model), "sw": s} for s in ("", "fd=1")]
    version_file.write_text(json.dumps(versions))
    command = [bench, "feat", work / "games.jsonl", task_file, version_file, "0", "1"]
    raw = subprocess.run(command, check=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL).stdout
    raw = np.frombuffer(raw, "<f4").reshape(-1, WIDTH + 5)
    sides = [np.empty((start[-1], WIDTH + 5), np.float32) for _ in versions]
    at = 0
    for a, b in zip(start, start[1:], strict=False):
        for side in sides:
            side[a:b] = raw[at : at + b - a]
            at += b - a
    x = np.concatenate([side[:, :WIDTH] for side in sides], axis=1)
    groups = [label["game"] for label in labels]
    return x, sides[0][:, WIDTH:], np.array(goal, np.float32), np.array(log_weight, np.float32), start, groups


def train(args):
    import numpy as np
    import torch
    from torch import nn
    from torch.nn import functional as F

    class Net(nn.Module):
        """The engine's ranking network."""

        def __init__(self, dense):
            super().__init__()
            self.dense = dense
            self.register_buffer("mu", torch.zeros(dense))
            self.register_buffer("sd", torch.ones(dense))
            self.pe = nn.Embedding(2048, 24)
            self.se = nn.Embedding(1296, 12)
            self.net = nn.Sequential(nn.Linear(dense + 96, 128), nn.ReLU(), nn.Linear(128, 32), nn.ReLU())
            self.net.append(nn.Linear(32, 1))

        def forward(self, x, ids):
            parts = ((x - self.mu) / self.sd, self.pe(ids[..., :3]).flatten(-2), self.se(ids[..., 3:]).flatten(-2))
            return self.net(torch.cat(parts, -1)).squeeze(-1)

        def normalize(self, x):
            """Standardize the inputs without changing what the network computes."""
            mean, spread = x.mean(0), x.std(0).clamp(min=0.05)
            weight = self.net[0].weight.data
            self.net[0].bias.data += (weight[:, : self.dense] * ((mean - self.mu) / self.sd)).sum(1)
            weight[:, : self.dense] *= spread / self.sd
            self.mu.copy_(mean)
            self.sd.copy_(spread)

    def leader(dense):
        """The leader's last network. Extra inputs start with no effect."""
        saved = json.loads(args.model.read_text())["weights"]["policy_v1"]["exact"]["weights"]
        net = Net(dense)
        state = net.state_dict()
        old = len(saved["mu"])
        for key, name in SHAPES.items():
            value = torch.tensor(saved[key], dtype=torch.float32)
            if key == "w1":
                value = value.reshape(128, old + 96)
                value = torch.cat((value[:, :old], torch.zeros(128, dense - old), value[:, old:]), 1)
            elif key in ("mu", "sd"):
                value = torch.cat((value, torch.full((dense - old,), float(key == "sd"))))
            state[name] = value.reshape(state[name].shape)
        net.load_state_dict(state)
        return net

    def fit(net, x, rate):
        order = np.random.default_rng(0)
        torch.manual_seed(0)
        count = len(start) - 1
        net.normalize(x[: start[min(3000, count)]])
        optimizer = torch.optim.AdamW(net.parameters(), lr=rate, weight_decay=0.02)
        steps = args.epochs * -(-count // 24)
        schedule = torch.optim.lr_scheduler.OneCycleLR(optimizer, rate, total_steps=steps + 1, pct_start=0.1)
        for _ in range(args.epochs):
            shuffled = order.permutation(count)
            for i in range(0, count, 24):
                batch = shuffled[i : i + 24]
                longest = max(start[p + 1] - start[p] for p in batch)
                rows = np.zeros((len(batch), longest), np.int64)
                weight = np.full(rows.shape, -1e9, np.float32)
                for j, p in enumerate(batch):
                    size = start[p + 1] - start[p]
                    rows[j, :size] = np.arange(start[p], start[p + 1])
                    weight[j, :size] = log_weight[start[p] : start[p + 1]]
                weight = torch.from_numpy(weight)
                wanted = F.softmax(torch.from_numpy(goal[rows] / 40) + weight, -1)
                loss = -(wanted * F.log_softmax(net(x[rows], ids[rows]) + weight, -1)).sum(-1).mean()
                optimizer.zero_grad()
                loss.backward()
                nn.utils.clip_grad_norm_(net.parameters(), 1)
                optimizer.step()
                schedule.step()
        return net

    def missed(net, x):
        """Points between the best move and the best one in the first 10, 20 and 30, capped at 300."""
        with torch.no_grad():
            score = net(x, test_ids).numpy()
        table = []
        for a, b in zip(test_start, test_start[1:], strict=False):
            ranked = test_goal[a:b][np.argsort(-score[a:b], kind="stable")]
            table.append([min(300, ranked.max() - ranked[:k].max()) for k in (10, 20, 30)])
        return np.array(table)

    def show(name, table):
        print(f"{name:34s}", "  ".join(f"{v:5.1f}" for v in table.mean(0)), end="")
        better = base - table
        draws = np.random.default_rng(0).integers(0, len(clusters), (2000, len(clusters)))
        means = [better[np.concatenate([clusters[i] for i in draw])].mean(0) for draw in draws]
        low, high = np.percentile(means, [2.5, 97.5], axis=0)
        print(
            "   gain at 10 and 20:",
            ", ".join(f"{better.mean(0)[i]:+.1f} [{low[i]:+.1f}, {high[i]:+.1f}]" for i in (0, 1)),
        )

    x, ids, goal, log_weight, start, _ = inputs("labels", args.work, args.model, args.bench, False)
    test_x, test_ids, test_goal, _, test_start, groups = inputs("test_labels", args.work, args.model, args.bench, True)
    x, ids, test_x, test_ids = (torch.from_numpy(t) for t in (x, ids, test_x, test_ids))
    ids, test_ids = ids.long(), test_ids.long()
    clusters = [np.nonzero(np.array(groups) == g)[0] for g in dict.fromkeys(groups)]
    print(len(start) - 1, "training positions,", len(groups), "test positions. Points missed in the first 10, 20, 30")
    untouched = leader(len(DENSE + EXACT))
    base = missed(untouched, test_x[:, DENSE + EXACT])
    show("leader", base)
    show("leader, defended fixed", missed(untouched, test_x[:, FIXED]))
    for name, (columns, warm) in VARIANTS.items():
        torch.manual_seed(0)
        net = fit(leader(len(columns)) if warm else Net(len(columns)), x[:, columns], 5e-4 if warm else 1.5e-3)
        show(name, missed(net, test_x[:, columns]))
        state = net.state_dict()
        saved = {key: state[part].flatten().tolist() for key, part in SHAPES.items()}
        (args.work / f"{name.replace(' ', '_')}.json").write_text(json.dumps(saved))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)
    command = commands.add_parser("tasks")
    command.add_argument("use", choices=("train", "test"))
    command.add_argument("count", type=int)
    command.set_defaults(run=tasks)
    command = commands.add_parser("train")
    command.add_argument("work", type=Path)
    command.add_argument("model", type=Path)
    command.add_argument("bench", type=Path)
    command.add_argument("--epochs", type=int, default=8)
    command.set_defaults(run=train)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
