"""Refit the piece-square tables to continuations recorded by lab.patch's `roll` program.

fit_table.py CONTINUATIONS EARLY.f32 LATE.f32 OUT_PREFIX [--placement]

Each board is played on for 100 plies by two agents. The fit predicts the average later lead, beyond the
search score, from counts, rank and distance from the centre file for each kind of piece. It prints the
five-fold result, which keeps each recorded game on one side, and writes corrected tables.
--placement leaves the average value of every kind of piece alone.
"""

import sys
from collections import defaultdict

import numpy as np

HEADER = 14
MAGIC = 0x52474C52
PENALTY = 1000.0
RANK = np.arange(1296) // 36
FILE = np.arange(1296) % 36
BASIS = np.stack([np.ones(1296), (RANK - 12) / 12, ((RANK - 12) / 12) ** 2 - 0.5, np.abs(FILE - 17.5) / 9 - 1])


def read(path):
    """Snapshots of each continuation: (board, agent) to {ply: (slot, winner, lead, score, pieces)}."""
    data = np.fromfile(path, "<u4")
    games, at = defaultdict(dict), 0
    while at + HEADER <= len(data):
        head = data[at : at + HEADER]
        if head[0] != MAGIC:
            raise ValueError(f"bad record at word {at}")
        end = at + HEADER + int(head[13])
        if end > len(data):
            break
        board, agent, ply, _, ending, slot = (int(x) for x in head[1:7])
        lead, score, _ = head[10:13].copy().view("<f4").astype(float)
        games[board, agent][ply] = (slot or 10**6 + board, ending & 3, lead, score, data[at + HEADER : end])
        at = end
    return games


def samples(games):
    rows = []
    for (board, agent), shots in games.items():
        plies = sorted(shots)
        leads = [shots[p][2] for p in plies]
        winner = shots[plies[-1]][1]
        if winner:
            leads[-1] = float(np.clip(leads[-1] + (1500 if winner == 1 else -1500), -4000, 4000))
        leads += [leads[-1]] * (6 - len(leads))
        for i, ply in enumerate(plies):
            slot, _, lead, score, pieces = shots[ply]
            if ply % 20 == 0 and ply <= 60 and abs(score) <= 2000:
                later = np.mean(leads[i + 2 :]) if i < 4 else leads[-1]
                rows.append(
                    (board, agent, ply, slot, lead, score, np.clip(later - score, -1500, 1500), pieces.astype(int))
                )
    return rows


def squares(pieces):
    """Kind, square seen from its owner's side, and +1 for Black."""
    white = (pieces >> 11) & 1
    square = pieces & 2047
    return pieces >> 12, np.where(white == 1, 1295 - square, square), 1 - 2 * white


def solve(x, y):
    return np.linalg.solve(x.T @ x + PENALTY * np.eye(x.shape[1]), x.T @ y)


def main():
    placement = "--placement" in sys.argv
    source, early, late, out = [a for a in sys.argv[1:] if a != "--placement"]
    rows = samples(read(source))
    slot = np.array([r[3] for r in rows])
    lead, score, y = (np.array([r[i] for r in rows]) for i in (4, 5, 6))
    phase = np.clip((700 - np.array([len(r[7]) for r in rows])) / 500, 0, 1)
    kinds = sorted({int(k) for r in rows for k in np.unique(r[7] >> 12)})
    index = {k: i for i, k in enumerate(kinds)}
    n = len(kinds)
    x = np.zeros((len(rows), 2, 4, n))
    seen = np.zeros((2, n, 1296))
    for i, row in enumerate(rows):
        kind, square, sign = squares(row[7])
        kind = np.array([index[k] for k in kind])
        for b in range(4):
            total = np.bincount(kind, BASIS[b, square] * sign, n)
            x[i, 0, b], x[i, 1, b] = total * (1 - phase[i]), total * phase[i]
        np.add.at(seen[0], (kind, square), 1 - phase[i])
        np.add.at(seen[1], (kind, square), phase[i])
    used = np.sqrt((x**2).mean(0)) > 1e-3
    if placement:
        used[:, 0] = False
    base = np.stack([np.ones(len(y)), score / 500, lead / 500, score / 500 * phase], 1) * 100
    full = np.hstack([base, x[:, used]])
    fold = (slot * 7919) % 5

    def held_out(features):
        guess = np.zeros(len(y))
        for k in range(5):
            train = fold != k
            guess[~train] = features[~train] @ solve(features[train], y[train])
        return guess

    plain, guess = held_out(base), held_out(full)
    change = guess - plain
    group = np.unique(slot, return_inverse=True)[1]
    top, bottom = np.bincount(group, change * (y - plain)), np.bincount(group, change**2)
    slope = top.sum() / bottom.sum()
    error = np.sqrt(((top - slope * bottom) ** 2).sum()) / bottom.sum()
    explained = 1 - ((y - guess) ** 2).sum() / ((y - plain) ** 2).sum()
    first = defaultdict(dict)
    for (board, agent, ply, *_), value in zip(rows, y, strict=True):
        if ply == 0:
            first[board][agent] = value
    both = np.array([[v[0], v[1]] for v in first.values() if len(v) == 2])
    print(
        f"{len(first)} boards, {len(rows)} positions; two agents from one board agree with r {np.corrcoef(both.T)[0, 1]:.2f}"
    )
    print(f"explains {100 * explained:.1f}% of what the search misses on unseen games, slope {slope:.2f} ± {error:.2f}")

    weights = np.zeros((2, 4, n))
    weights[used] = solve(full, y)[4:]
    for part, path in enumerate((early, late)):
        table = np.fromfile(path, "<f4").astype(float)
        for i, kind in enumerate(kinds):
            values = weights[part, :, i] @ BASIS
            if placement:
                values -= (values * seen[part, i]).sum() / max(seen[part, i].sum(), 1e-9)
            table[kind * 1296 : (kind + 1) * 1296] += values
        table.astype("<f4").tofile(f"{out}_{('early', 'late')[part]}.f32")


if __name__ == "__main__":
    main()
