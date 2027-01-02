"""Learn piece and square values from the differences between moves of one board.

differences.py check LABELS                          share of the differences explained on unseen games
differences.py fit LABELS EARLY.f32 LATE.f32 OUT     add the correction to a pair of phase tables

Each line of LABELS is one board from `ctx siblings`: about eleven plausible moves with the static score after the move,
our own depth 2 search after the move, and the pieces that the move took away and put down. Scores are the mover's.
The target is search minus static score, compared with the board's other moves. What the moves have in common,
including who stands better, drops out.
"""

import csv
import json
import lzma
import sys
from pathlib import Path

import numpy as np
import scipy.sparse as sp
from scipy.sparse.linalg import lsmr

CONTEXT = Path(__file__).resolve().parent.parent / "piece_context_20270101"
with open(CONTEXT / "results" / "kinds.csv") as _f:
    KINDS = list(csv.DictReader(_f))
# Original and promoted copies of these move alike, so they share their entries.
ALIKE = "King GreatGeneral HookMover Tengu GreatStandard CeramicDove KirinMaster PhoenixMaster WoodenDove".split()
SHARED = np.array([k["kind"] in ALIKE for k in KINDS])
PRICE = np.array([float(k["price"]) or 20.0 for k in KINDS])
CLASS = np.digitize(PRICE, [5, 12, 30, 60, 120, 300, 700])
COPIES, SQUARES = 2 * len(KINDS), 1296
LIMIT = 400  # Larger differences are tactics that no square value can explain.
RIDGE = 1e4


class Moves:
    """One row a move, and for each piece taken away or put down its kind, square and sign, from its owner's side."""

    def __init__(self, path):
        row, copy, square, sign, facts = [], [], [], [], []
        opener = lzma.open if str(path).endswith(".xz") else open
        with opener(path, "rt") as f:
            boards = [b for b in map(json.loads, f) if len(b["moves"]) > 1]
        for number, board in enumerate(boards):
            mover = 0 if board["black"] else 1
            scores = [m["deep"] - m["static"] for m in board["moves"]]
            middle = np.median(scores)
            for move, score in zip(board["moves"], scores, strict=True):
                for direction, pieces in ((-1, move["gone"]), (1, move["new"])):
                    for kind, at, white, promoted in pieces:
                        row.append(len(facts))
                        copy.append(2 * kind + (promoted and not SHARED[kind]))
                        square.append(1295 - at if white else at)
                        sign.append(direction if white == mover else -direction)
                facts.append((number, board["slot"], board["pieces"], score - middle))
        board, slot, pieces, target = np.array(facts).T
        x = columns(np.array(row), np.array(copy), np.array(square), np.array(sign, float), pieces)
        keep = np.abs(target) < LIMIT
        self.slot = slot[keep].astype(int)
        group = np.unique(board[keep], return_inverse=True)[1]
        self.x, self.y = within(x[keep], target[keep], group)


def late(pieces):
    return np.clip((700 - np.asarray(pieces)) / 500, 0, 1)


def columns(row, copy, square, sign, pieces):
    """Values by price class and by kind, from coarse to fine. The scale of each part is its expected size in points."""
    weight = late(pieces)[row]
    rank, file = square // 36, square % 36
    edge = np.minimum(file, 35 - file)
    price = CLASS[copy // 2]
    region = rank // 6 * 6 + file // 6
    parts = [
        (price * 36 + rank, 8 * 36, 10),
        (price * 18 + edge, 8 * 18, 6),
        (copy, COPIES, 15),
        (copy * 9 + rank // 4, COPIES * 9, 12),
        (copy * 36 + rank, COPIES * 36, 5),
        (copy * 36 + region, COPIES * 36, 8),
    ]
    rows, cols, values, width = [], [], [], 0
    for index, size, scale in parts:
        for phase in (1 - weight, weight):
            rows.append(row)
            cols.append(width + index)
            values.append(sign * scale * phase)
            width += size
    return sp.csr_matrix((np.concatenate(values), (np.concatenate(rows), np.concatenate(cols))), (len(pieces), width))


def within(x, y, group):
    """Subtract each board's average."""
    n = len(group)
    member = sp.csr_matrix((np.ones(n), (np.arange(n), group)))
    mean = sp.diags(1 / np.bincount(group)) @ member.T
    return x - member @ (mean @ x), y - (mean @ y)[group]


def solve(x, y):
    return lsmr(x, y, damp=RIDGE**0.5, atol=1e-5, btol=1e-5, maxiter=300)[0]


def check(path):
    moves = Moves(path)
    guess = np.zeros(len(moves.y))
    for half in (0, 1):
        test = moves.slot % 2 == half
        guess[test] = moves.x[test] @ solve(moves.x[~test], moves.y[~test])
    explained = 1 - ((moves.y - guess) ** 2).sum() / (moves.y**2).sum()
    slope = (guess @ moves.y) / (guess @ guess)
    print(f"{len(moves.y)} moves, differences of {moves.y.std():.0f} points, {100 * explained:.1f}% explained")
    print(f"slope {slope:.2f}, typical correction {guess.std():.0f} points")


def fit(path, early, later, out):
    moves = Moves(path)
    coefficients = solve(moves.x, moves.y)
    n = COPIES * SQUARES
    copy, square = np.repeat(np.arange(COPIES), SQUARES), np.tile(np.arange(SQUARES), COPIES)
    for name, old, pieces in (("early", early, 700), ("late", later, 200)):
        cells = columns(np.arange(n), copy, square, np.ones(n), np.full(n, pieces)) @ coefficients
        cells = cells.reshape(len(KINDS), 2, SQUARES)
        cells[SHARED, 1] = cells[SHARED, 0]
        table = np.fromfile(old, "<f4") + cells.reshape(-1).astype("<f4")
        table.tofile(Path(out) / f"{name}.f32")


if __name__ == "__main__":
    {"check": check, "fit": fit}[sys.argv[1]](*sys.argv[2:])
