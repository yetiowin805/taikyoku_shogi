"""Print the match and cost tables of the combination study. Needs numpy and pandas."""

from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent


def matches():
    games = pd.read_csv(HERE / "matches.csv")
    for (ms, candidate, opponent), g in games.groupby(["ms_per_move", "candidate", "opponent"], sort=False):
        starts = g.groupby(["slot", "ply"]).score.agg(["mean", "size"])
        starts = starts[starts["size"] == 2]["mean"]
        # Starts from the same recorded game are not independent.
        source = starts - starts.mean()
        error = np.sqrt((source.groupby("slot").sum() ** 2).sum()) / len(starts)
        royal = g[g.reason == "royal"].score
        print(
            f"{ms} ms  {candidate} v {opponent}: {len(starts)} starts, {100 * starts.mean():.1f}% ± {100 * error:.1f}, "
            f"last royals {(royal == 1).sum()}-{(royal == 0).sum()}, draws {(g.reason == 'draw').sum()}, "
            f"unfinished {g.reason.isin(['cap', 'lead']).mean():.0%}, depth {g.depth.mean():.2f} v {g.opponent_depth.mean():.2f}"
        )
    pairs = games[games.opponent == "captures+promotions"].groupby(["slot", "ply", "candidate"]).score.mean().unstack()
    gap = (pairs["captures+promotions+soldier"] - pairs["captures+promotions+price"]).dropna()
    print(f"soldier alone minus the full price, same starts: {100 * gap.mean():.1f} ± {100 * gap.sem():.1f}")


def cost():
    searches = pd.read_csv(HERE / "depth3.csv")
    for engine, rows in searches.groupby("engine"):
        parent = rows[rows.agent == "parent"].set_index(["slot", "ply"]).sort_index()
        for agent, g in rows.groupby("agent", sort=False):
            g = g.set_index(["slot", "ply"]).sort_index()
            ratio = {k: g[k] / parent[k] for k in ("us", "nodes")}
            mean = {k: np.exp(np.log(v).mean()) for k, v in ratio.items()}
            print(
                f"{engine}  {agent}: time x{mean['us']:.2f}, nodes x{mean['nodes']:.2f}, worst nodes x{ratio['nodes'].max():.1f}, "
                f"same move {(g.move == parent.move).mean():.0%}"
            )


if __name__ == "__main__":
    matches()
    cost()
