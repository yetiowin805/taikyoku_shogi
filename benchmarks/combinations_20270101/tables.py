"""Print the match and cost tables of the combination study. Needs numpy and pandas."""

from itertools import combinations
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent


PARTS = ("captures", "promotions", "soldier", "formation", "safe")


def matches(folder=HERE, screens=(7,)):
    games = pd.read_csv(folder / "matches.csv")
    games = games[~games["round"].isin(screens)]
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


def soldier():
    games = pd.read_csv(HERE / "matches.csv")
    pairs = games[games.opponent == "captures+promotions"].groupby(["slot", "ply", "candidate"]).score.mean().unstack()
    gap = (pairs["captures+promotions+soldier"] - pairs["captures+promotions+price"]).dropna()
    print(f"soldier alone minus the full price, same starts: {100 * gap.mean():.1f} ± {100 * gap.sem():.1f}")


def screen(folder=HERE, number=7, parts=PARTS):
    """What each part adds when both sides have a random set of parts, in points out of 100."""
    games = pd.read_csv(folder / "matches.csv")
    games = games[games["round"] == number]
    starts = games.groupby(["slot", "ply", "candidate", "opponent"]).score.agg(["mean", "size"]).reset_index()
    starts = starts[starts["size"] == 2]
    has = {
        (side, p): starts[side].map(lambda x, p=p: p in x.split("+"))
        for side in ("candidate", "opponent")
        for p in parts
    }
    edge = lambda *ps: np.prod([has["candidate", p] for p in ps], 0) - np.prod([has["opponent", p] for p in ps], 0)  # noqa: E731
    groups = [np.flatnonzero(starts.slot == slot) for slot in starts.slot.unique()]

    def fit(terms):
        x, y = np.column_stack([edge(*t) for t in terms]).astype(float), starts["mean"].to_numpy() - 0.5
        inverse = np.linalg.inv(x.T @ x)
        b = inverse @ x.T @ y
        e = y - x @ b
        # Starts from the same recorded game are not independent.
        middle = sum(np.outer(v, v) for v in (x[i].T @ e[i] for i in groups))
        return b, np.sqrt(np.diag(inverse @ middle @ inverse) * len(y) / (len(y) - len(b)))

    alone = [(p,) for p in parts]
    print(f"random sets: {len(starts)} starts")
    for p, b, error in zip(parts, *fit(alone), strict=True):
        print(f"  {p}: {100 * b:+.1f} ± {100 * error:.1f}")
    for pair in combinations(parts, 2):
        b, error = fit([*alone, pair])
        print(f"  {' and '.join(pair)} together, beyond their sum: {100 * b[-1]:+.1f} ± {100 * error[-1]:.1f}")


def recheck():
    """Boards agent 1 believed lost, one of the loser's last eight turns each. A second look sometimes finds a way out."""
    lost = pd.read_csv(HERE / "recheck.csv")
    out = lost[lost.score_recheck > -500_000]
    played = out.dropna(subset="played_on_recheck")
    print(
        f"recheck: {len(lost)} boards believed lost in {lost.slot.nunique()} games, a way out on {len(out)} in {out.slot.nunique()} games; "
        f"played on from {len(played)}: {100 * played.played_on_recheck.mean():.1f}% with it, {100 * played.played_on_plain.mean():.1f}% without"
    )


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
    soldier()
    screen()
    recheck()
    cost()
