"""Refit the policy_v5.1 tables so that pieces that move alike share their entries. Writes shared_early.f32 and shared_late.f32.

The fit and its evidence are those of benchmarks/eval_direction_20261230, where the live tables come from.
shared_tables.py EARLY.f32 LATE.f32     the live tables, unpacked from benchmarks/policy_seven_20270101
"""

import sys
from pathlib import Path

import numpy as np

FITTED = Path(__file__).resolve().parent.parent / "eval_direction_20261230"
sys.path.insert(0, str(FITTED))
import drift  # noqa: E402  The path above has to be set first.

# Kinds that are on the board at the start, cannot promote, and are also what another piece promotes to.
ALIKE = "King GreatGeneral HookMover Tengu GreatStandard CeramicDove KirinMaster PhoenixMaster WoodenDove".split()
SQUARES = 1296
BAND = np.searchsorted([4, 10, 17, 24], np.arange(SQUARES) // 36)
NEAR = np.exp(-((np.arange(36)[:, None] - np.arange(36)) ** 2) / 18.0)


def blur(x):
    return np.einsum("ab,kbc,cd->kad", NEAR, x.reshape(-1, 36, 36), NEAR).reshape(-1, SQUARES)


def expand(prices, places):
    """The late table, which holds prices only, and what the fit adds to the early one."""
    late = np.repeat(prices[:, None], SQUARES, 1)
    return late, late + places[:, BAND]


def share_columns(terms, pairs):
    """A matrix that gives both copies one price and one set of places."""
    used, majors = list(terms.used), list(terms.majors)
    z = np.eye(len(used) + 5 * len(majors) + 10)
    gone = []

    def join(a, b):
        z[b] = 0
        z[b, a] = 1
        gone.append(b)

    for original, promoted in pairs:
        if original in used and promoted in used:
            join(used.index(original), used.index(promoted))
        if original in majors and promoted in majors:
            for band in range(5):
                start = len(used) + band
                join(start + 5 * majors.index(original), start + 5 * majors.index(promoted))
    return np.delete(z, gone, axis=1)


def main():
    old = [np.fromfile(f, "<f4").reshape(-1, SQUARES).astype(float) for f in sys.argv[1:3]]
    games = drift.positions()
    terms = drift.Terms(games)
    seen = np.load(FITTED / "placements.npz")["seen"].astype(float)
    number = {name: i for i, name in enumerate(terms.names)}
    pairs = [(number[k], number[k + "+"]) for k in ALIKE]
    floor = -0.75 * terms.price[:, None]
    fit = drift.corrections(games, terms)
    late, correction = expand(*terms.split(fit))
    print("late table reproduced, largest difference", np.abs(np.maximum(late, floor) - old[1]).max())

    # The early table is a smoothed network plus the correction. Smooth it again over the visits of both copies.
    network = old[0] - correction
    visits = blur(seen[0])
    joined = network.copy()
    for o, p in pairs:
        joined[[o, p]] = (network[o] * visits[o] + network[p] * visits[p]) / (visits[o] + visits[p])

    # That moves the starting point of the fit, by band of ranks where the evidence has it.
    counts, majors = drift.placements()[3:5]
    moved = np.zeros(len(games))
    for k in (k for pair in pairs for k in pair):
        change = joined[k] - network[k]
        if k in terms.majors:
            bands = [np.average(change[BAND == b], weights=seen[0][k][BAND == b]) for b in range(5)]
            moved += majors.reshape(len(games), -1, 5)[:, list(terms.majors).index(k)] @ bands
        else:
            moved += counts[:, k] * np.average(change, weights=seen[0][k])
    early = games.early.values + moved * (1 - drift.late(games.pieces.values))

    columns = drift.new_columns(games, terms)
    used = list(terms.used)
    for o, p in pairs:
        if o in used and p not in used:
            columns[:, used.index(o)] += counts[:, p] * terms.price_scale[used.index(o)]
    share = share_columns(terms, pairs)
    shifted = games.copy()
    shifted["early"] = early
    rows, later, start = drift.window(shifted, 20, 170)
    rows &= (games.source == "old").values
    fixed = np.column_stack([drift.base(shifted[rows], start[rows]), drift.agents(shifted[rows])])
    target = (later - early)[rows]
    new_fit = share @ drift.ridge(fixed, (columns @ share)[rows], target, drift.PENALTY)
    prices, places = terms.split(new_fit)
    for o, p in pairs:
        prices[p], places[p] = prices[o], places[o]
    late, correction = expand(prices, places)
    new = [np.maximum(joined + correction, floor), np.maximum(late, floor)]

    print("average entry, original and promoted -> shared, early | late")
    for (o, p), kind in zip(pairs, ALIKE, strict=True):
        text = []
        for e in (0, 1):
            assert (new[e][o] == new[e][p]).all()
            weights = seen[e][o] + seen[e][p]
            a, b, c = (np.average(x, weights=weights) for x in (old[e][o], old[e][p], new[e][o]))
            text.append(f"{a:6.0f} {b:6.0f} -> {c:6.0f}")
        print(f"  {kind:14s}", " | ".join(text))
    rest = [i for i in range(len(terms.names)) if i not in sum(pairs, ())]
    for e, phase in enumerate(("early", "late")):
        change = (new[e] - old[e])[rest]
        size = np.sqrt(np.average(change**2, weights=seen[e][rest]))
        print(f"other pieces, {phase}: root mean square change {size:.2f}, largest {np.abs(change).max():.1f}")
        new[e].astype("<f4").tofile(f"shared_{phase}.f32")

    scores = {"split": games.early.values + drift.new_columns(games, terms) @ fit, "shared": early + columns @ new_fit}
    for name, score in scores.items():
        for split in ("all", "holdout"):
            mask = (games.source == "new").values & (split == "all" or (games.split == split).values)
            slope, error, explained, n = drift.transfer(games, score, mask=mask)
            print(f"newer games, {split}, {name}: slope {slope:.2f} ± {error:.2f}, explains {explained:.2f}%, n {n}")


if __name__ == "__main__":
    main()
