"""Retrain a move-choosing network so that pieces that move alike share an embedding. Needs PyTorch, about 90 s a network.

shared_networks.py second|exact     in lab.py's work directory, with rows_study.bin and rows_holdout.bin from `ctx rows`

The positions the network was first trained on are not in the repository, so it learns from its own predecessor:
each board is shown with its history as it is and swapped, and the target is the average of the two answers.
Boards without any promoted copy keep the old answer.
"""

import csv
import json
import sys
import time
from pathlib import Path

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

ALIKE = "King GreatGeneral HookMover Tengu GreatStandard CeramicDove KirinMaster PhoenixMaster WoodenDove".split()
PROMOTED, ENEMY = 512, 1024
EPOCHS, BATCH = 4, 16
HIDDEN = 128


class Chooser(nn.Module):
    def __init__(self, weights, inputs):
        super().__init__()
        shapes = dict(pe=(2048, 24), se=(1296, 12), w1=(HIDDEN, inputs + 96), b1=(HIDDEN,))
        shapes |= dict(w2=(32, HIDDEN), b2=(32,), w3=(1, 32), b3=(1,))
        for name, shape in shapes.items():
            setattr(self, name, nn.Parameter(torch.tensor(weights[name], dtype=torch.float32).reshape(shape)))
        for name in ("mu", "sd"):
            self.register_buffer(name, torch.tensor(weights[name], dtype=torch.float32))

    def forward(self, x, ids):
        pieces, squares = self.pe[ids[:, :3]].flatten(1), self.se[ids[:, 3:]].flatten(1)
        v = torch.cat([(x - self.mu) / self.sd, pieces, squares], 1)
        v = F.relu(F.linear(v, self.w1, self.b1))
        v = F.relu(F.linear(v, self.w2, self.b2))
        return F.linear(v, self.w3, self.b3).squeeze(1)


class Boards:
    """Rows of 64 floats for every move of a board: 49 inputs, 5 piece and square numbers, 10 further inputs."""

    def __init__(self, path, inputs):
        self.data = np.memmap(path, dtype="<f4", mode="r")
        self.columns = [*range(49), *(range(54, 64) if inputs == 59 else ())]
        self.start = []
        at = 0
        while at < len(self.data):
            moves = int(self.data[at + 2])
            self.start.append((at + 3, moves))
            at += 3 + 64 * moves

    def __len__(self):
        return len(self.start)

    def __getitem__(self, i):
        at, moves = self.start[i]
        rows = np.asarray(self.data[at : at + 64 * moves]).reshape(-1, 64)
        return torch.from_numpy(rows[:, self.columns].copy()), torch.from_numpy(rows[:, 49:54].astype(np.int64))


def relabel(ids, table):
    return torch.cat([table[ids[:, :3]], ids[:, 3:]], 1)


def main():
    which = sys.argv[1]
    inputs = {"second": 49, "exact": 59}[which]
    torch.set_num_threads(2)
    torch.manual_seed(0)
    chance = np.random.default_rng(0)
    with open(Path(__file__).resolve().parent / "results" / "kinds.csv") as f:
        number = {r["kind"]: int(r["number"]) for r in csv.DictReader(f)}
    originals = torch.tensor([1 + number[k] + side for k in ALIKE for side in (0, ENEMY)])
    swapped, one = torch.arange(2048), torch.arange(2048)
    swapped[originals], swapped[originals + PROMOTED] = originals + PROMOTED, originals
    one[originals + PROMOTED] = originals

    policy = json.loads(Path("models/judge.json").read_text())["weights"]["policy_v1"]
    weights = policy["second"] if which == "second" else policy["exact"]["weights"]
    old, new = Chooser(weights, inputs), Chooser(weights, inputs)
    study, holdout = Boards("rows_study.bin", inputs), Boards("rows_holdout.bin", inputs)

    def opinion(x, ids):
        with torch.no_grad():
            return (old(x, ids) + old(x, relabel(ids, swapped))) / 2

    def test(name, answer):
        top, first, distance = [], [], []
        for i in range(len(holdout)):
            x, ids = holdout[i]
            if len(x) < 12:
                continue
            target = opinion(x, ids)
            with torch.no_grad():
                got = answer(x, ids)
            ten = got.topk(10).indices.tolist()
            top.append(len(set(ten) & set(target.topk(10).indices.tolist())) / 10)
            first.append(int(target.argmax()) in ten[:3])
            p = F.log_softmax(target, 0)
            distance.append(float((p.exp() * (p - F.log_softmax(got, 0))).sum()))
        text = f"top ten shared {np.mean(top):.3f}, its first choice in the first three {np.mean(first):.3f}"
        print(f"{which}, {name}: {text}, KL {np.mean(distance):.4f}", flush=True)

    # Start from the average of the two embeddings, weighted by how often each is seen.
    seen = torch.ones(2048)
    for i in range(800):
        seen += torch.bincount(study[i][1][:, :3].flatten(), minlength=2048)
    with torch.no_grad():
        a, b = seen[originals, None], seen[originals + PROMOTED, None]
        new.pe[originals] = (a * old.pe[originals] + b * old.pe[originals + PROMOTED]) / (a + b)
    test("old network with history swapped", lambda x, ids: old(x, relabel(ids, swapped)))
    test("embeddings averaged", lambda x, ids: new(x, relabel(ids, one)))

    steps = EPOCHS * (len(study) // BATCH)
    optimizer = torch.optim.AdamW(new.parameters(), lr=1e-4, weight_decay=0)
    schedule = torch.optim.lr_scheduler.OneCycleLR(optimizer, 1e-4, total_steps=steps + 1)
    began = time.time()
    for _ in range(EPOCHS):
        order = chance.permutation(len(study))
        for at in range(0, len(study) - BATCH + 1, BATCH):
            loss = 0
            for i in order[at : at + BATCH]:
                x, ids = study[i]
                target, got = opinion(x, ids), new(x, relabel(ids, one))
                if not torch.isin(ids[:, :3], originals + PROMOTED).any():
                    with torch.no_grad():
                        target = old(x, ids)
                loss = loss - (F.softmax(target, 0) * F.log_softmax(got, 0)).sum()
                loss = loss + 0.05 * F.mse_loss(got - got.mean(), target - target.mean())
            optimizer.zero_grad()
            (loss / BATCH).backward()
            nn.utils.clip_grad_norm_(new.parameters(), 1.0)
            optimizer.step()
            schedule.step()
    print(f"{steps} steps in {time.time() - began:.0f} s on {len(study)} boards")
    with torch.no_grad():
        new.pe[originals + PROMOTED] = new.pe[originals]
    test("retrained", new)
    for name, value in new.named_parameters():
        weights[name] = value.detach().flatten().tolist()
    Path(f"shared_{which}.json").write_text(json.dumps(weights))


if __name__ == "__main__":
    main()
