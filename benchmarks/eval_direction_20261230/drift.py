"""Does a feature predict what happens to the material later, once the tactics have settled?

The lead is material plus walking credit, Black minus White, at the 6CmW10 prices. If those
prices were right and position did not matter, nothing on the board would predict how the lead
moves from here. So anything that does is a missing piece of the evaluation, or a trace of who
was playing. Starting the clock 20 turns after the feature is read removes captures already in
the air.
"""

import csv
import lzma
import re
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent
BANDS = 5  # own ranks 1-5, 6-11, 12-18, 19-25, 26-36
PENALTY = 3e7  # best of six under five-fold cross-validation by game, old-rule games only


def state_names(source):
    """Every (type, promoted) state in the order of `PieceType`."""
    text = source.read_text()
    text = text[text.index("piece_types! {\n    King") :]
    types = re.findall(r"^    ([A-Z]\w+)\b", text[: text.index("\n}")], re.M)
    return [t + mark for t in types for mark in ("", "+")]


def positions():
    """One row per sampled position, Black's view. `old` rules: 1,156 games. `new`: 166."""
    with lzma.open(HERE / "positions.csv.xz", "rt") as f:
        return pd.read_csv(f)


def placements():
    """Piece states (type, then promoted), prices, and Black-minus-White counts per position."""
    with (HERE / "states.csv").open() as f:
        states = list(csv.DictReader(f))
    names = [s["state"] for s in states]
    price = np.array([float(s["price"]) for s in states])
    royal = np.array([s["royal"] == "1" for s in states])
    data = np.load(HERE / "placements.npz")
    return names, price, royal, data["counts"], data["majors"], data["small"]


def base(d, start):
    """What any evaluator already knows: lead, side to move, piece counts, ratings, and how many are left."""
    side = np.where(d.black_to_move == 1, 1.0, -1.0)
    left = d.pieces.values / 700.0
    counts = [d.n_major, d.n_mid, d.n_small, d.n_royal]
    return np.column_stack([np.ones(len(d)), start, start * left, side, side * left, *counts, d.elo, d.elo * left])


def window(d, first, last):
    """Rows still playing at both ends and not yet decided, the change of lead, and the lead at the start."""
    start = d.now if first == 0 else d[f"at{first}"]
    end = d[f"at{last}"]
    ok = np.array(start.notna() & end.notna() & (start.abs() < 2000))
    return ok, (end - start).clip(-3000, 3000).values, start.values


def agents(d):
    """+1 for the agent playing Black, -1 for White."""
    names = sorted(set(d.black) | set(d.white))
    column = {n: i for i, n in enumerate(names)}
    x = np.zeros((len(d), len(names)))
    np.add.at(x, (np.arange(len(d)), d.black.map(column)), 1)
    np.add.at(x, (np.arange(len(d)), d.white.map(column)), -1)
    return x[:, x.any(0)][:, 1:]


def ols(x, y, game):
    """Least squares with standard errors clustered by game."""
    inverse = np.linalg.pinv(x.T @ x)
    b = inverse @ x.T @ y
    scores = (y - x @ b)[:, None] * x
    _, row = np.unique(game, return_inverse=True)
    total = np.zeros((row.max() + 1, x.shape[1]))
    np.add.at(total, row, scores)
    return b, np.sqrt(np.diag(inverse @ (total.T @ total) @ inverse))


def slopes(d, features, first=20, last=170, controls=None, by_agent=False, mask=None):
    """Points of later lead per standard deviation of each feature, fitted together."""
    ok, y, start = window(d, first, last)
    if mask is not None:
        ok = ok & mask
    q = d[ok]
    x = [base(q, start[ok]), *[(q[f] / q[f].std()).values[:, None] for f in features]]
    if controls is not None:
        x.append(controls[ok])
    if by_agent:
        x.append(agents(q))
    b, se = ols(np.column_stack(x), y[ok], q.slot.values)
    k = x[0].shape[1]
    return b[k : k + len(features)], se[k : k + len(features)], int(ok.sum())


def ridge(fixed, x, y, penalty):
    """Ridge on `x` after removing the unpenalized `fixed` columns from both sides."""
    q, _ = np.linalg.qr(fixed)
    x = x - q @ (q.T @ x)
    y = y - q @ (q.T @ y)
    return np.linalg.solve(x.T @ x + penalty * np.eye(x.shape[1]), x.T @ y)


def transfer(d, score, first=20, last=170, mask=None, outcome=False):
    """Slope of later lead on a score fitted elsewhere, its error, and the extra variance explained."""
    ok, y, start = window(d, first, last)
    if outcome:
        ok, y, start = (d.now.abs() < 2000).values, d.result.values * 2000.0, d.now.values
    if mask is not None:
        ok = ok & mask
    x, y, game = base(d[ok], start[ok]), y[ok], d.slot.values[ok]
    without = y - x @ ols(x, y, game)[0]
    x = np.column_stack([x, score[ok]])
    b, se = ols(x, y, game)
    return b[-1], se[-1], 100 * (1 - (y - x @ b).var() / without.var()), int(ok.sum())


class Terms:
    """Corrections to prices and places, scaled so that one penalty treats cheap and dear pieces alike."""

    def __init__(self, d):
        self.names, self.price, self.royal, counts, majors, small = placements()
        old = (d.source == "old").values
        seen = np.array([d.slot[old].values[counts[old, k] != 0] for k in range(len(self.names))], dtype=object)
        self.support = np.array([len(np.unique(s)) for s in seen])
        self.used = np.where((self.support >= 60) & (self.price > 0))[0]
        self.majors = np.where((self.price >= 240) & ~self.royal)[0]
        self.price_scale = 0.3 * self.price[self.used] + 2
        self.place_scale = np.concatenate(
            [np.repeat(0.3 * self.price[self.majors], BANDS), np.full(small.shape[1], 0.3)]
        )
        self.prices = counts[:, self.used] * self.price_scale
        self.places = np.hstack([majors, small]) * self.place_scale

    def split(self, w):
        """Points added to each state's price, and to each state in each band of ranks."""
        price = np.zeros(len(self.names))
        price[self.used] = w[: len(self.used)] * self.price_scale
        place = w[len(self.used) :] * self.place_scale
        table = np.zeros((len(self.names), BANDS))
        table[self.majors] = place[: len(self.majors) * BANDS].reshape(-1, BANDS)
        rest = place[len(self.majors) * BANDS :].reshape(2, BANDS)
        for k in range(len(self.names)):
            if not self.royal[k] and k not in self.majors:
                table[k] = rest[0 if self.price[k] >= 30 else 1] * self.price[k]
        return price, table


def fit(d, x, penalty, first=20, last=170, by_agent=False, mask=None, outcome=False):
    """Corrections learned from the old-rule games only."""
    ok, y, start = window(d, first, last)
    if outcome:
        ok, y, start = (d.now.abs() < 2000).values, d.result.values * 2000.0, d.now.values
    ok = ok & (d.source == "old").values
    if mask is not None:
        ok = ok & mask
    fixed = base(d[ok], start[ok])
    if by_agent:
        fixed = np.column_stack([fixed, agents(d[ok])])
    return ridge(fixed, x[ok], y[ok], penalty)


def late(pieces):
    """Weight of the late table: 0 with 700 pieces or more, 1 with 200 or fewer."""
    return np.clip((700 - pieces) / 500, 0, 1)


def new_columns(d, terms):
    """Prices, and places that fade as pieces leave."""
    return np.hstack([terms.prices, terms.places * (1 - late(d.pieces.values))[:, None]]).astype(float)


def corrections(d, terms):
    """Prices and places on top of the smoothed early table. Old-rule games only."""
    x = new_columns(d, terms)
    ok, y, start = window(d, 20, 170)
    ok = ok & (d.source == "old").values
    fixed = np.column_stack([base(d[ok], start[ok]), agents(d[ok])])
    return ridge(fixed, x[ok], (y - d.early.values)[ok], PENALTY)


def new_score(d, terms):
    """What the new tables add to the lead, Black's view."""
    return d.early.values + new_columns(d, terms) @ corrections(d, terms)
