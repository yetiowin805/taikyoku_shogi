"""What is a piece worth, and when? Read from replays in which random pieces were taken off the board.

values.py [REPLAYS BOARDS]     by default the files in results/

The removals are random, so what they do to the later lead is caused by them. Each fit predicts the later lead from
the pieces taken off and keeps what was on the board before as controls. Errors are clustered by recorded game.
"""

import csv
import json
import lzma
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"
MAJORS = """HookMover Capricorn GreatGeneral FreeKing Shitennou ViceGeneral FlyingCrocodile Tengu Peacock
FlyingGeneral FierceDragon BishopGeneral ChariotSoldier PrimordialDragon""".split()
ROYALS = ["King", "CrownPrince"]
KINDS = MAJORS + ROYALS
PLACE = {kind: i for i, kind in enumerate(KINDS)}
CAPTURERS = {"GreatGeneral", "ViceGeneral", "FlyingGeneral", "FlyingCrocodile", "BishopGeneral", "FierceDragon"}
CONTEXTS = [
    "crowding",
    "enemy Great Generals",
    "enemy Hook Movers",
    "enemy Tengu and Peacocks",
    "enemy Free Kings",
    "enemy range capturers",
    "enemy Soldiers and Shitennou",
    "enemy on last royal",
    "owner on last royal",
    "own other Great Generals",
    "own other Hook Movers",
    "own other range capturers",
    "another of its kind",
    "mobility, sd",
    "attacked",
    "8 ranks further up",
    "promoted",
]


def text(path):
    return lzma.open(path, "rt") if str(path).endswith(".xz") else open(path)


with text(RESULTS / "kinds.csv") as _f:
    _ROWS = list(csv.DictReader(_f))
NAMES = {int(r["number"]): r["kind"] for r in _ROWS}
PRICES = {r["kind"]: float(r["price"]) for r in _ROWS}


def price(kind, promoted):
    return 80.0 if kind == "FreeKing" and promoted else PRICES[kind]


def read_boards(path):
    """Pieces as kind, square, White, promoted, destinations, attacked. The last two are kept for majors only."""
    boards = {}
    with text(path) as f:
        for b in map(json.loads, f):
            b["pieces"] = [(NAMES[p[0]], *p[1:]) for p in b.pop("p")]
            boards[b["slot"], b["ply"]] = b
    return boards


class Side:
    """Black minus White facts of one set of pieces."""

    def __init__(self, pieces, scale):
        self.pieces = len(pieces)
        n = np.zeros((2, len(KINDS)))
        self.rest = 0.0
        for kind, _, white, promoted, *_ in pieces:
            if kind in PLACE:
                n[white, PLACE[kind]] += 1
            else:
                self.rest += (1 - 2 * white) * price(kind, promoted) / 100
        self.count = n[0] - n[1]
        self.crowding = float(np.clip((len(pieces) - 500) / 150, -1.5, 1.5))
        royals = n[:, len(MAJORS) :].sum(1)
        has = lambda side, *kinds: sum(n[side, PLACE[k]] for k in kinds)  # noqa: E731
        self.context = np.zeros((len(MAJORS), len(CONTEXTS)))
        for kind, square, white, promoted, reach, attacked in pieces:
            k = PLACE.get(kind, len(MAJORS))
            if k >= len(MAJORS):
                continue
            us, them = white, 1 - white
            rank = 35 - square // 36 if white else square // 36
            mean, spread = scale[kind]
            facts = [
                self.crowding,
                has(them, "GreatGeneral"),
                has(them, "HookMover", "Capricorn"),
                has(them, "Tengu", "Peacock"),
                has(them, "FreeKing"),
                has(them, *CAPTURERS) - 3,
                has(them, "ChariotSoldier", "Shitennou") - 1.5,
                royals[them] == 1,
                royals[us] == 1,
                has(us, "GreatGeneral") - (kind == "GreatGeneral"),
                has(us, "HookMover", "Capricorn") - (kind in ("HookMover", "Capricorn")),
                has(us, *CAPTURERS) - 3 - (kind in CAPTURERS),
                n[us, k] - 1,
                (reach - mean) / spread,
                attacked,
                (rank - 10) / 8,
                promoted,
            ]
            self.context[k] += (1 - 2 * white) * np.array(facts, float)


def lead(shot):
    black, white, royals, others = shot[:4]
    return black - white + 500 * (min(royals, 2) - min(others, 2))


class Replays:
    def __init__(self, replays, boards):
        boards = read_boards(boards)
        reach = {k: [p[4] for b in boards.values() for p in b["pieces"] if p[0] == k] for k in MAJORS}
        scale = {k: (np.mean(v), np.std(v) + 1e-9) for k, v in reach.items()}
        before, rows = {}, []
        with text(replays) as f:
            for r in map(json.loads, f):
                key = r["slot"], r["ply"]
                if key not in before:
                    before[key] = Side(boards[key]["pieces"], scale)
                off = set(r["off"])
                after = Side([p for p in boards[key]["pieces"] if p[1] not in off], scale)
                leads = [lead(s) for s in r["shots"]]
                if r["end"] in ("B", "W"):
                    leads[-1] = np.clip(leads[-1] + (1500 if r["end"] == "B" else -1500), -6000, 6000)
                leads += [leads[-1]] * (5 - len(leads))
                side = 1 if r["black"] else -1
                rows.append((key, before[key], after, leads[:5], np.mean(r["static"]), side, r["depth"]))
        keys, old, new, leads, static, side, depth = zip(*rows, strict=True)
        get = lambda sides, name: np.array([getattr(s, name) for s in sides])  # noqa: E731
        self.slot, self.ply = np.array(keys).T
        self.leads, self.static, self.depth = np.array(leads), np.array(static), np.array(depth)
        self.was, self.now = get(old, "count"), get(new, "count")
        self.was_pieces, self.pieces = get(old, "pieces"), get(new, "pieces")
        self.crowding = get(new, "crowding")
        self.was_context, self.context = get(old, "context"), get(new, "context")
        rest, was_rest = get(new, "rest"), get(old, "rest")
        taken = rest - was_rest
        self.removed = self.now - self.was
        crowd = self.crowding
        self.controls = [taken, taken * crowd, self.was, was_rest, was_rest * crowd, np.array(side)]
        self.later = self.leads[:, 3:].mean(1)

    def fit(self, y, *columns, where=slice(None), removed=True):
        x = np.column_stack([*columns, *([self.removed] if removed else []), *self.controls])[where]
        x = x[:, np.abs(x).sum(0) > 0]
        y, slot = y[where], self.slot[where]
        inverse = np.linalg.inv(x.T @ x + 1e-6 * np.eye(x.shape[1]))
        b = inverse @ x.T @ y
        group = np.unique(slot, return_inverse=True)[1]
        total = np.zeros((group.max() + 1, x.shape[1]))
        np.add.at(total, group, x * (y - x @ b)[:, None])
        return b, np.sqrt(np.maximum(np.diag(inverse @ (total.T @ total) @ inverse), 0))


def main():
    files = sys.argv[1:] or [RESULTS / "replays.jsonl.xz", RESULTS / "boards.jsonl.xz"]
    r = Replays(*files)
    gap = r.later - r.static
    print(f"{len(r.slot)} replays from {len(np.unique(r.slot))} games, mean depth {r.depth.mean():.1f}\n")

    print("What each piece is worth on average, and what the agents' own score misses")
    (b, s), (c, t) = r.fit(r.later), r.fit(gap)
    for i, kind in enumerate(KINDS):
        extra = 500 if kind in ROYALS else 0
        print(
            f"  {kind:17s} table price {PRICES[kind]:5.0f}   measured {b[i] - extra:5.0f} ± {s[i]:3.0f}   missed {c[i]:5.0f} ± {t[i]:3.0f}"
        )

    general = PLACE["GreatGeneral"]
    was, removed = r.was[:, general], r.removed[:, general]
    print("\nA Great General by pieces left on the board")
    edges = [0, 300, 400, 500, 600, 700, 900]
    bins = np.stack([(r.pieces >= a) & (r.pieces < b) for a, b in zip(edges, edges[1:], strict=False)], 1)
    others = np.delete(r.removed, general, 1)
    b, s = r.fit(r.later, bins * removed[:, None], others, bins * was[:, None], removed=False)
    for i, (low, high) in enumerate(zip(edges, edges[1:], strict=False)):
        print(f"  {low:3d} to {high:3d}: {b[i]:5.0f} ± {s[i]:3.0f}")

    print("\nExtra points for each 150 pieces more on the board: thinned by us | as the game had it")
    found = (r.was_pieces - 500) / 150
    for kind in ("GreatGeneral", "HookMover", "ViceGeneral", "FreeKing", "Tengu", "ChariotSoldier"):
        k = PLACE[kind]
        thinned = r.now[:, k] * (r.pieces - r.was_pieces) / 150
        b, s = r.fit(r.later, thinned, r.removed[:, k] * found, r.was[:, k] * found)
        print(f"  {kind:17s} {b[0]:5.0f} ± {s[0]:3.0f} | {b[1]:5.0f} ± {s[1]:3.0f}")

    rows = []
    for k, kind in enumerate(MAJORS):
        for j, context in enumerate(CONTEXTS):
            # Every Shitennou and Flying Crocodile is promoted, so their history says nothing.
            if context == "promoted" and kind not in ("GreatGeneral", "HookMover", "Tengu"):
                continue
            change = r.context[:, k, j] - r.was_context[:, k, j]
            if (np.abs(change) > 1e-6).sum() < 100:
                continue
            fits = [r.fit(y, change, r.was_context[:, k, j]) for y in (r.static, r.later, gap)]
            halves = [r.fit(gap, change, r.was_context[:, k, j], where=r.slot % 2 == h)[0][0] for h in (0, 1)]
            rows.append((kind, context, *[(b[0], s[0]) for b, s in fits], halves))
    rows.sort(key=lambda x: -abs(x[4][0] / x[4][1]))
    print(f"\nThe largest of {len(rows)} context effects that the agents' own score misses, points for each unit")
    print("  piece, context: in the score | in the later lead | missed (t), in two halves of the games")
    for kind, context, *fits, halves in rows[:12]:
        score, later, missed = (f"{b:5.0f} ± {s:3.0f}" for b, s in fits)
        t = fits[2][0] / fits[2][1]
        print(f"  {kind:15s} {context:26s} {score} | {later} | {missed} ({t:4.1f})  {halves[0]:5.0f} {halves[1]:5.0f}")
    print("\nDoes promotion history matter? Promoted minus original, later lead")
    for kind, context, _, later, *_ in sorted(rows):
        if context == "promoted":
            print(f"  {kind:15s} {later[0]:5.0f} ± {later[1]:3.0f}")


if __name__ == "__main__":
    main()
