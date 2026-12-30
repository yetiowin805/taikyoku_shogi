#!/usr/bin/env python3
"""Recompute the tables in README.md from the files next to it.

Run `python3 tables.py` for everything or name one section. Needs numpy and pandas.
"""

import json
import lzma
import sys
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).parent
HANDOFF = HERE.parent / "eval_handoff_20261229"
PHASES = [0, 50, 150, 400, 800, 10_000]


def records():
    """Yield (sample, slot, black, white, completed depths, Black's score)."""
    index = json.loads((HANDOFF / "index.json").read_text())
    games = {g["slot"]: g for g in index["games"]}
    with lzma.open(HANDOFF / "moves.jsonl.xz", "rt") as lines:
        for line in lines:
            row = json.loads(line)
            game = games[row["slot"]]
            yield "original", row["slot"], game["black"], game["white"], row["moves"]["completed_depth"], game["score"]
    with lzma.open(HANDOFF / "corrected.jsonl.xz", "rt") as lines:
        for line in lines:
            row = json.loads(line)
            depths = [move.get("completed_depth") for move in row["moves"]]
            slot = int(row["game_id"].removeprefix("slot"))
            yield "corrected", slot, row["black"]["model"], row["white"]["model"], depths, None


def clustered_mean(values, groups):
    """Mean and standard error, treating each game as one cluster."""
    values = np.asarray(values, float)
    frame = pd.DataFrame({"value": values, "group": np.asarray(groups)}).groupby("group").value
    mean = values.mean()
    return mean, np.sqrt(((frame.sum() - frame.size() * mean) ** 2).sum()) / len(values)


def clustered_ols(columns, target, groups):
    design = np.asarray(columns, float)
    inverse = np.linalg.inv(design.T @ design)
    beta = inverse @ design.T @ target
    codes = pd.factorize(groups)[0]
    scores = np.zeros((codes.max() + 1, design.shape[1]))
    np.add.at(scores, codes, design * (target - design @ beta)[:, None])
    return beta, np.sqrt(np.diag(inverse @ (scores.T @ scores) @ inverse))


def delays(moves):
    """Safe pieces given away for a net loss of 20+ while a threat of 100+ stayed on the board."""
    moves = moves.assign(given=moves.net_after_move - moves.landed_value)
    pending = (moves.was_attacked == 0) & (moves.threat_before >= 100) & (moves.given <= -20)
    return moves[pending & (moves.threat_after >= 0.8 * moves.threat_before)]


def sacrifices():
    turns = []
    for sample, slot, black, white, depths, _ in records():
        for turn, depth in enumerate(depths, 1):
            turns.append((sample, slot, turn, black if turn % 2 else white, depth or 0))
    turns = pd.DataFrame(turns, columns=["sample", "slot", "turn", "agent", "depth"])
    turns["depth"] = turns.depth.clip(upper=7).astype(int)
    losing = pd.read_csv(HERE / "losing_moves.csv.xz").merge(turns, on=["slot", "turn"])
    sides = 2 * turns.groupby("sample").slot.nunique()

    print("Net losses of 20+ by the reply, per side per game")
    print((losing.groupby("sample").net_after_reply.agg(["size", "sum"]).div(sides, axis=0)).round(1).to_string())
    delay = delays(losing)
    print("\nDelay sacrifices, per side per game, and what was pending before and after")
    table = delay.groupby("sample").given.agg(["size", "sum"]).div(sides, axis=0).round(1)
    print(table.join(delay.groupby("sample")[["threat_before", "threat_after"]].mean().round(0)).to_string())

    pending = losing[(losing.was_attacked == 0) & (losing.threat_before >= 100)]
    pending = pending[pending.net_after_move - pending.landed_value <= -20]
    left = (pending.threat_after / pending.threat_before).groupby(pending["sample"])
    print("Share with at least 80%, and with under 20%, of the threat left")
    print(left.agg([lambda x: (x >= 0.8).mean(), lambda x: (x < 0.2).mean()]).round(3).to_string(header=False))

    print("\nDelay sacrifices per 1,000 moves by completed depth")
    turns["group"] = np.where(turns.agent.str.startswith("pol2"), "corrected, policy_v2", turns["sample"])
    turns.loc[turns.group == "corrected", "group"] = "corrected, v10/v10x"
    keys = delay.merge(turns[["slot", "turn", "group"]], on=["slot", "turn"])
    rate = 1000 * keys.groupby(["group", "depth"]).size() / turns.groupby(["group", "depth"]).size()
    print(rate.unstack().drop(columns=0, errors="ignore").round(1).to_string())
    print(turns.groupby(["group", "depth"]).size().unstack().to_string())

    original = turns[(turns["sample"] == "original") & turns.depth.isin([3, 4])]
    held = delay.merge(original[["slot", "turn"]], on=["slot", "turn"])
    cuts = [pd.cut(original.turn, PHASES), original.depth]
    held_cuts = [pd.cut(held.turn, PHASES), held.depth]
    phase = 1000 * held.groupby(held_cuts, observed=True).size() / original.groupby(cuts, observed=True).size()
    print("\nThe same rate at depths 3 and 4, by turn")
    print(phase.unstack().round(1).to_string())

    print("\nPoints given away per 450 own moves by v10 and v10x agents, original sample")
    for base in ("6CmB", "AoB1", "AoShiL"):
        ours = turns.agent.str.match(rf"v10x?_{base}_") & (turns["sample"] == "original")
        lost = delay.agent.str.match(rf"v10x?_{base}_") & (delay["sample"] == "original")
        print(f"{base:7} {450 * delay.given[lost].sum() / ours.sum():.0f}")

    print("\nCostliest movers, points per side per game (original sample)")
    movers = delay[delay["sample"] == "original"].groupby(["piece", "promoted"]).given.agg(["size", "mean"])
    movers["per_side_game"] = movers["size"] * movers["mean"] / sides["original"]
    print(movers.sort_values("per_side_game").head(8).round(1).to_string())
    big = delay.value >= 240
    print(f"movers worth 240+: {big.mean():.1%} of moves, {delay.given[big].sum() / delay.given.sum():.1%} of points")


def playouts():
    data = pd.read_csv(HERE / "playouts.csv")
    plies = [int(c.removeprefix("played_")) for c in data if c.startswith("played_") and c != "played_is_sacrifice"]
    picks = {
        "sacrifice": (data.played_is_sacrifice == 1) & (data.alternative_is_sacrifice == 0),
        "control": (data.played_is_sacrifice == 0) & (data.alternative_is_sacrifice == 0) & (data.same_move == 0),
    }
    print("Played move minus alternative, mover's material after N plies")
    for sample, pick in picks.items():
        rows = data[(data["sample"] == sample) & pick]
        cells = []
        for ply in plies:
            gap = (rows[f"played_{ply}"] - rows[f"alternative_{ply}"]).clip(-3000, 3000)
            mean, error = clustered_mean(gap, rows.slot)
            cells.append(f"{ply}: {mean:+.0f} ± {error:.0f}")
        print(f"{sample:10} n={len(rows)}  " + "  ".join(cells))


def fixed_depth():
    data = pd.read_csv(HERE / "fixed_depth.csv")
    print("Share of searches giving a safe piece away, against the base on the same positions")
    base = data[data.model == "base"].drop(columns="model")
    pairs = data[data.model != "base"].merge(base, on=["sample", "slot", "turn", "depth"], suffixes=("", "_base"))
    table = pairs.groupby(["sample", "model", "depth"]).agg(
        positions=("sacrifice", "size"),
        base=("sacrifice_base", "mean"),
        trial=("sacrifice", "mean"),
        base_nodes=("nodes_base", "mean"),
        trial_nodes=("nodes", "mean"),
    )
    table["cost"] = table.trial_nodes / table.base_nodes - 1
    print(table.round(3).to_string())
    print("\nThe base alone on the first 60 played sacrifices, by depth")
    keep = base[base["sample"] == "played sacrifice"]
    deep = keep.loc[keep.depth == 4, ["slot", "turn"]]
    print(keep.merge(deep, on=["slot", "turn"]).groupby("depth").sacrifice.agg(["size", "mean"]).round(3).to_string())


RECIPE = {
    "base AoB1": lambda base, name: base == "AoB1",
    "base AoShiL": lambda base, name: base == "AoShiL",
    "walking credit": lambda base, name: walks(name),
    "network 10%": lambda base, name: "P10" in name or name in ("BLOCK", "DENSE"),
    "network 3%": lambda base, name: "P03" in name,
    "walking x network 10%": lambda base, name: walks(name) and ("P10" in name or name in ("BLOCK", "DENSE")),
    "network 10% x AoShiL": lambda base, name: base == "AoShiL" and ("P10" in name or name in ("BLOCK", "DENSE")),
    "credit 20%, not 40%": lambda base, name: name == "W20",
    "credit 80%, not 40%": lambda base, name: name == "W80",
    "credit quadratic": lambda base, name: walks(name) and "Q" in name,
    "Chariot Soldier credit": lambda base, name: name in ("W40C", "C40_P10", "CQ40_P10", "C20_P10"),
    "Great General 1,300": lambda base, name: "GG1300" in name,
    "Great General 1,700": lambda base, name: "GG1700" in name,
    "Great General 2,200": lambda base, name: "GG2200" in name,
    "walking x Great General 1,700": lambda base, name: walks(name) and "GG1700" in name,
    "Prince": lambda base, name: name == "Prince",
}


def walks(name):
    tags = ("W20", "W40", "W80", "C40", "Q40", "C20", "FG60", "S20", "BLOCK", "DENSE")
    return "Order" not in name and any(tag in name for tag in tags)


def recipes(agent_sd=75, effect_sd=100, anchor_sd=60):
    """Bradley-Terry with recipe effects. Older agents stay near their published ratings."""
    index = json.loads((HANDOFF / "index.json").read_text())
    names = sorted({game[side] for game in index["games"] for side in ("black", "white")})
    parts = [name.split("_", 2) for name in names]
    study = np.array([part[0] in ("v10", "v10x", "v8x5") and part[1] in ("6CmB", "AoB1", "AoShiL") for part in parts])
    effects = [
        [float(ours and test(part[1], part[2])) for test in RECIPE.values()]
        for ours, part in zip(study, parts, strict=True)
    ]
    # Parameters: one offset per agent, Black's advantage, the study mean, recipe effects.
    size = len(names)
    prior = np.r_[np.where(study, agent_sd, anchor_sd), 1e4, 500, np.full(len(RECIPE), effect_sd)]
    ratings = np.c_[np.eye(size), np.zeros(size), study, effects]
    base = np.where(study, 2000, [index["ratings"][name][1] for name in names])
    place = {name: i for i, name in enumerate(names)}
    black = [place[game["black"]] for game in index["games"]]
    white = [place[game["white"]] for game in index["games"]]
    score = np.array([game["score"] for game in index["games"]])
    design = ratings[black] - ratings[white]
    design[:, size] = 1
    scale = np.log(10) / 400
    theta = np.zeros(len(prior))
    for _ in range(30):
        chance = 1 / (1 + np.exp(-scale * (base[black] - base[white] + design @ theta)))
        gradient = scale * design.T @ (score - chance) - theta / prior**2
        weight = scale**2 * chance * (1 - chance)
        inverse = np.linalg.inv((design * weight[:, None]).T @ design + np.diag(prior**-2.0))
        theta += inverse @ gradient
    print("Effect of each ingredient, Elo ± posterior standard deviation")
    for i, name in enumerate(RECIPE, size + 2):
        agents = int(sum(row[i - size - 2] for row in effects))
        print(f"{name:30} {theta[i]:+5.0f} ± {np.sqrt(inverse[i, i]):.0f}   agents {agents}")
    print(f"Black {theta[size]:+.0f}")


def prices():
    data = pd.read_csv(HERE / "price_drift.csv")
    windows = ["21_200", "201_500", "501_1200"]
    z = pd.concat([data[f"drift_{w}"] / data[f"se_{w}"] for w in windows])
    print(f"{len(data)} pieces, share of estimates beyond two standard errors: {(z.abs() > 2).mean():.1%}")
    data["combined"] = sum((data[f"drift_{w}"] / data[f"se_{w}"]).fillna(0) for w in windows) / np.sqrt(3)
    big = data[(data.price >= 90) & (data.combined.abs() > 2.5)]
    print(big.sort_values("combined").round(1).to_string(index=False))


def residual():
    index = json.loads((HANDOFF / "index.json").read_text())
    games = {g["slot"]: g for g in index["games"]}
    rating = {name: value[1] for name, value in index["ratings"].items()}
    data = pd.read_csv(HERE / "positions.csv.xz")
    gap = data.slot.map(lambda slot: rating[games[slot]["black"]] - rating[games[slot]["white"]]) / 400
    data["rating"] = gap.clip(-3, 3) * np.where(data.turn % 2, 1, -1)
    print("Network scale that best predicts the mover's later material change, % ± standard error")
    print(f"correlation of the raw network output with walk credit: {data.network.corr(data.walk_credit):.2f}")
    for low, high in zip(PHASES, PHASES[1:], strict=False):
        rows = data[(data.turn > low) & (data.turn <= high)]
        cells = []
        for ply in (20, 60, 150, 300):
            columns = np.c_[np.ones(len(rows)), rows[["material", "rating", "walk_credit", "network"]]]
            beta, error = clustered_ols(columns, rows[f"change_{ply}"].clip(-6000, 6000).values, rows.slot)
            cells.append(f"{ply}: {100 * beta[-1]:.1f} ± {100 * error[-1]:.1f}")
        print(f"turns {low + 1}-{high} n={len(rows)} pieces={rows.pieces.median():.0f}  " + "  ".join(cells))


def leaves():
    data = pd.read_csv(HERE / "positions.csv.xz")
    kinds = ["cheaper_take", "dearer_take", "sweep", "two_leg"]
    best = data[kinds].max(axis=1)
    seen = data.leaf_gain.clip(0, 5000)
    hidden = (best >= 100) & (seen < 0.2 * best)
    print(f"net capture of 100+ available: {(best >= 100).mean():.1%}; leaf sees under 20% of it: ", end="")
    print(f"{hidden.sum() / (best >= 100).sum():.1%}; median hidden size {best[hidden].median():.0f}")
    print(
        "kind of the largest hidden capture:",
        data.loc[hidden, kinds].idxmax(axis=1).value_counts(True).round(2).to_dict(),
    )
    for low, high in zip(PHASES, PHASES[1:], strict=False):
        pick = (data.turn > low) & (data.turn <= high)
        columns = np.c_[np.ones(pick.sum()), data.material[pick], seen[pick], (best - seen).clip(lower=0)[pick]]
        beta, error = clustered_ols(columns, data.change_20[pick].clip(-4000, 4000).values, data.slot[pick])
        print(
            f"turns {low + 1}-{high}: value realized after 20 plies, "
            f"seen {beta[2]:.2f} ± {error[2]:.2f}, hidden {beta[3]:.2f} ± {error[3]:.2f}"
        )


def promotions():
    data = pd.read_csv(HERE / "piece_lives.csv").set_index("piece")
    names = ["FireGeneral", "PoisonousSerpent", "WaterGeneral", "OldKite", "ChariotSoldier"]
    rows = data.loc[names].copy()
    rows["promotion_rate"] = (rows.promoted / rows.pieces).round(3)
    rows["lost_at_once"] = (rows.lost_next_ply_after_promotion / rows.promoted).round(3)
    rows["lost_in_100"] = (rows.lost_within_100 / rows.promoted).round(3)
    print(rows[["promoted_price", "promotion_rate", "lost_at_once", "lost_in_100", "mean_loot_after_promotion"]])
    progress = pd.read_csv(HERE / "walk_progress.csv")
    progress = progress[progress.side_has_walking_credit == 1]
    progress["rate"] = progress.later_promoted / progress.pieces_reaching
    print("Share that later promotes, by first arrival at each stretch of the walk (sides with walking credit)")
    print(progress.pivot(index="piece", columns="progress_percent", values="rate").round(2).to_string())
    slow = data[data.slow_tail == 1]
    gain = slow.promoted_price - slow.price
    print(f"{len(slow)} slower types: {(gain * slow.per_side).sum():.0f} points a side on paper, ", end="")
    print(f"{(gain * slow.promoted).sum() / 1156:.1f} realized per game by both sides")
    majors = ["GreatGeneral", "HookMover", "Capricorn", "ViceGeneral", "Tengu"]
    print(data.loc[majors, ["price", "median_capture_turn", "mean_loot", "share_no_loot"]].to_string())


def matches():
    data = pd.read_csv(HERE / "matches.csv")
    for (candidate, opponent, limit), rows in data.groupby(["candidate", "opponent", "limit"]):
        pairs = rows.groupby("start").score.agg(["mean", "size"])
        pairs = pairs[pairs["size"] == 2]["mean"]
        score = rows.score.mean()
        error = pairs.std() / np.sqrt(len(pairs))
        slope = 400 / np.log(10) / (score * (1 - score))
        print(
            f"{candidate:18} vs {opponent:10} {limit:8} games {len(rows):3}  score {score:.3f} ± {error:.3f}  "
            f"Elo {400 * np.log10(score / (1 - score)):+.0f} ± {slope * error:.0f}  "
            f"depth {rows.candidate_depth.mean():.2f}/{rows.opponent_depth.mean():.2f}"
        )


SECTIONS = {
    f.__name__: f for f in (sacrifices, playouts, fixed_depth, matches, recipes, residual, prices, promotions, leaves)
}

if __name__ == "__main__":
    pd.set_option("display.width", 200, "display.max_columns", 30)
    for name in sys.argv[1:] or SECTIONS:
        print(f"\n== {name}")
        SECTIONS[name]()
