"""Rebuild the tables of the report. Needs numpy and pandas."""

import importlib.util
import json
import lzma
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
PRICES = {
    "HookMover": 1624,
    "Capricorn": 1326,
    "GreatGeneral": 855,
    "FreeKing": 691,
    "ViceGeneral": 577,
    "FlyingCrocodile": 498,
    "Tengu": 461,
    "Peacock": 402,
    "CrownPrince": 235,
    "ChariotSoldier": 94.5,
}


def rows(name):
    with lzma.open(HERE / name, "rt") as source:
        return [json.loads(line) for line in source]


def score(game):
    """Unfinished games go to the side ahead, with 500 points for a side that still has two royals."""
    if game["reason"] != "cap":
        return game["result"]
    lead = game["lead"] + 500 * ((game["own"][0] > 1) - (game["other"][0] > 1))
    return 1 / (1 + np.exp(-lead / 1400))


def mean(values):
    return 100 * np.mean(values), 100 * np.std(values, ddof=1) / len(values) ** 0.5


def removals():
    """What the owner loses when one piece is taken off, against the same position untouched."""
    positions = defaultdict(dict)
    for game in rows("removals.jsonl.xz"):
        removed = tuple(game["removed"]) if game["removed"] else None
        positions[game["set"], game["slot"], game["turn"]][removed] = game
    losses = defaultdict(lambda: defaultdict(list))
    for (group, *_), arms in positions.items():
        for removed, game in arms.items():
            if removed is None or None not in arms:
                continue
            kind, color = removed
            loss = score(arms[None]) - score(game)
            royals = game["royals"]
            own, enemy = royals if color == "Black" else royals[::-1]
            losses[group, kind]["all"].append(loss if color == "Black" else -loss)
            losses[group, kind][f"own royals {own}, enemy {enemy}"].append(loss if color == "Black" else -loss)
    late = {kind: v["all"] for (group, kind), v in losses.items() if group == "late"}
    unit = sum(sum(v) for v in late.values()) / sum(len(v) * PRICES[kind] for kind, v in late.items())
    print(f"Late positions: {100000 * unit:.1f} games in 100 for each 1,000 points of price")
    for (group, kind), parts in sorted(losses.items(), key=lambda item: (item[0][0], -PRICES[item[0][1]])):
        for name, values in sorted(parts.items()):
            if name != "all" and kind != "ChariotSoldier":
                continue
            loss, error = mean(values)
            points = f", {loss / 100 / unit:.0f} ± {error / 100 / unit:.0f} points" if group == "late" else ""
            print(
                f"  {group:7s}{kind:16s}{name:24s}n {len(values):3d}  price {PRICES[kind]:6.0f}  loss {loss:5.1f} ± {error:.1f}{points}"
            )


def fits():
    """Do separate late values predict the results of holdout games better?"""
    path = HERE.parent / "royal_attack_20261231" / "tables.py"
    spec = importlib.util.spec_from_file_location("royal_attack", path)
    study = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(study)
    b, w = study.panel()
    split = b.slot.map(lambda s: study.INDEX[s]["split"] if s in study.INDEX else "")
    keep = (b.lead.abs() < 4000) & (b.turns - b.turn > 20) & ((b.royals == 1) | (w.royals == 1))
    b, w, held = b[keep], w[keep], (split[keep] == "holdout").to_numpy()
    last_b, last_w = (b.royals == 1).to_numpy(float), (w.royals == 1).to_numpy(float)
    lead = b.lead.to_numpy(float) / 1000
    x = [lead, last_w - last_b, b.to_move.to_numpy(float) * 2 - 1, lead * b.old.to_numpy(float)]
    names = []
    y = b.result.map({"BlackWins": 1.0, "WhiteWins": 0.0}).fillna(0.5).to_numpy()
    print("\nRecorded games once a side is on its last royal")
    for label in ("lead only", "with late values"):
        if label != "lead only":
            for kind in study.MAJORS:
                ours, theirs = b[kind].to_numpy(float), w[kind].to_numpy(float)
                x += [ours * last_w - theirs * last_b, ours * last_b - theirs * last_w]
                names += [f"{kind}, enemy on last royal", f"{kind}, own last royal"]
        data = np.stack(x, 1)
        beta, error = study.fit(data[~held], y[~held], b.slot.to_numpy()[~held])
        p = 1 / (1 + np.exp(-data[held] @ beta))
        loss = -(y[held] * np.log(p) + (1 - y[held]) * np.log(1 - p)).mean()
        print(f"  {label}: log loss {loss:.4f} on {held.sum()} positions of {b.slot[held].nunique()} holdout games")
    slope = beta[0] + beta[3] / 2
    for name, value, err in zip(names, beta[4:], error[4:], strict=True):
        print(f"    {name:36s}{1000 * value / slope:7.0f} ± {1000 * err / slope:.0f}")


def matches():
    print("\nMatches against the agent with the Chariot Soldier price, 100 ms")
    groups = defaultdict(list)
    for game in rows("matches.jsonl.xz"):
        groups[game["match"]].append(game)
    for name, games in groups.items():
        starts = defaultdict(list)
        for game in games:
            starts[game["slot"], game["turn"]].append(score(game))
        value, error = mean([np.mean(v) for v in starts.values()])
        royal = Counter(g["result"] for g in games if g["reason"] == "royal")
        print(f"  {name}: {value:.1f} ± {error:.1f} over {len(starts)} starts, royals {royal[1]}/{royal[0]}")


def spare_royals():
    """Could the first spare royal still be held, and does holding it help?"""
    print("\nBefore the first spare royal is taken: the usual agent, and one that prices the spare 3,000 higher")
    choices = rows("spare_choices.jsonl.xz")
    for before in (1, 3, 5, 9, 15):
        here = [r for r in choices if r["before"] == before]
        held = [r for r in here if abs(r["guard"][1] - r["usual"][1]) <= 1500]
        other = [r["usual"][1] - r["guard"][1] for r in held if r["usual"][0] != r["guard"][0]]
        print(
            f"  {before:2d} plies before: {len(held)} of {len(here)} can be held, the usual agent plays "
            f"another move in {len(other)}, where holding costs a median of {np.median(other):.0f}"
        )
    games = rows("spare_replays.jsonl.xz")
    slots = defaultdict(lambda: defaultdict(list))
    for game in games:
        slots[game["slot"]][game["choice"]].append(score(game))
    hold = [np.mean(v["hold"]) for v in slots.values()]
    let_go = [np.mean(v["let go"]) for v in slots.values()]
    change, error = mean(np.array(hold) - np.array(let_go))
    print(
        f"  played out, {len(games)} games from {len(slots)} recorded games: hold {100 * np.mean(hold):.1f}, "
        f"let go {100 * np.mean(let_go):.1f}, difference {change:.1f} ± {error:.1f}"
    )


if __name__ == "__main__":
    removals()
    fits()
    matches()
    spare_royals()
