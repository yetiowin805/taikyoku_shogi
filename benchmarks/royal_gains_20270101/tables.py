"""Rebuild the tables of the report. Needs numpy and pandas."""

import importlib.util
import json
import lzma
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent


def rows(name):
    with lzma.open(HERE / name, "rt") as source:
        return [json.loads(line) for line in source]


def score(game, spare=500):
    """Unfinished games go to the side ahead, with SPARE points for a side that still has two royals."""
    if game["reason"] != "cap":
        return game["result"]
    lead = game["lead"] + spare * ((game["own"][0] > 1) - (game["other"][0] > 1))
    return 1 / (1 + np.exp(-lead / 1400))


def line(games, spare=500):
    starts = defaultdict(list)
    for game in games:
        starts[game["slot"], game["turn"]].append(score(game, spare))
    x = np.array([np.mean(v) for v in starts.values() if len(v) == 2])
    return f"{100 * x.mean():.1f} ± {100 * x.std(ddof=1) / len(x) ** 0.5:.1f} over {len(x)} starts"


def late_prices():
    """Results on the lead, with separate values for each major piece once a side is on its last royal."""
    path = HERE.parent / "royal_attack_20261231" / "tables.py"
    spec = importlib.util.spec_from_file_location("royal_attack", path)
    study = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(study)
    b, w = study.panel()
    keep = (b.lead.abs() < 4000) & (b.turns - b.turn > 20)
    b, w = b[keep], w[keep]
    last_b, last_w = (b.royals == 1).to_numpy(float), (w.royals == 1).to_numpy(float)
    lead = b.lead.to_numpy(float) / 1000
    late = ((700 - b.n) / 500).clip(0, 1).to_numpy(float)
    names = ["level", "lead", "spare royal", "lead, both on last", "to move"]
    x = [np.ones(len(b)), lead, last_w - last_b, last_w * last_b * lead, b.to_move.to_numpy(float) * 2 - 1]
    for kind in study.MAJORS:
        ours, theirs = b[kind].to_numpy(float), w[kind].to_numpy(float)
        names += [kind, f"{kind}, enemy on last royal", f"{kind}, own last royal", f"{kind}, thin board"]
        x += [ours - theirs, ours * last_w - theirs * last_b, ours * last_b - theirs * last_w, (ours - theirs) * late]
    y = b.result.map({"BlackWins": 1.0, "WhiteWins": 0.0}).fillna(0.5).to_numpy()
    beta, error = study.fit(np.stack(x, 1), y, b.slot.to_numpy())
    print("\nValue beyond the price once a side is on its last royal")
    for name, value, err in zip(names, beta, error, strict=True):
        if "last royal" in name:
            print(f"  {name:36s}{1000 * value / beta[1]:7.0f} ± {1000 * err / beta[1]:.0f}")


def main():
    matches = defaultdict(list)
    for game in rows("matches.jsonl.xz"):
        matches[game["match"], game["ms"]].append(game)
    for (name, ms), games in matches.items():
        royal = Counter(g["result"] for g in games if g["reason"] == "royal")
        ends = Counter(g["reason"] for g in games)
        kept = [np.mean([g[side][0] for g in games]) for side in ("own", "other")]
        print(f"{name}, {ms} ms: {line(games)}, {line(games, 0)} without the spare bonus")
        print(f"  last royals taken/lost {royal[1]}/{royal[0]}, {dict(ends)}, royals left {kept[0]:.2f}/{kept[1]:.2f}")
        if "phases" in games[0]:
            share = np.sum([g["phases"] for g in games], axis=0)
            print(f"  plies with two spares, last royal, hunted last royal: {np.round(share / share.sum(), 2)}")

    spares = rows("spares.jsonl.xz")
    close = [r for r in spares if abs(r["static"]) < 1500]
    print(
        f"\n{len(spares)} games where one side lost its spare first, median ply {np.median([r['i'] for r in spares]):.0f}"
    )
    print(f"  the taker was taken back in {sum(r['retaken'] for r in spares)}")
    print(f"  median price of the taker {np.median([r['price'] for r in spares if r['retaken']]):.0f}")
    print(f"  median change in material {np.median([r['net'] for r in spares]):.0f}")
    print(f"  {len(close)} within 1,500 points: loser scored {np.mean([r['win'] for r in close]):.3f}, ", end="")
    print(f"the lead predicts {np.mean([1 / (1 + np.exp(-r['static'] / 1000)) for r in close]):.3f}")
    late_prices()


if __name__ == "__main__":
    main()
