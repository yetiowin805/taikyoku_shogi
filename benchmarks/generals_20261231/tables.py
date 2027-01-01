"""Print the tables of the README. `tables.py SECTION` prints one: winners, ledger, forecast, placement,
value, inherit, trades, matches or overlook. Needs numpy, pandas, scikit-learn and statsmodels."""

import json
import lzma
import sys
from pathlib import Path

import numpy as np
import pandas as pd
import statsmodels.api as sm
from sklearn.linear_model import LinearRegression
from sklearn.model_selection import GroupKFold, cross_val_predict

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_four_20261231"))
import kit  # noqa: E402  (lives in the shared research folder)

GG = "GreatGeneral"
PRICE = 854.787
STEPS = ["d2", "d8", "d16", "d32", "d60"]


def fit(y, x, groups):
    """Least squares on winsorized outcomes, errors clustered by game."""
    y = y.clip(*y.quantile([0.01, 0.99]))
    return sm.OLS(y, x).fit(cov_type="cluster", cov_kwds={"groups": groups})


def cell(model, name):
    return f"{model.params[name]:+.0f} (t {model.tvalues[name]:.1f})"


def events():
    """One row a move, with values at the agents' prices."""
    with lzma.open(kit.HERE / "controls.json.xz", "rt") as f:
        price = next(iter(json.load(f)["models"].values()))["weights"]["piece"]
    rows = []
    for (meta, game), (_, history) in zip(kit.games(), kit.events(), strict=True):
        last = {}
        for move, event in zip(game["moves"], history, strict=True):
            net = sum(price[v["piece"]] * (1 if v["color"] != move["color"] else -1) for v in event["removed"])
            count = sum(v["color"] != move["color"] for v in event["removed"])
            index = len(rows)
            rows.append(
                dict(slot=meta["slot"], pair=meta["pair"], result=meta["result"], ply=event["ply"])
                | dict(taken=sum(price[v["piece"]] for v in event["removed"] if v["color"] != move["color"]))
                | dict(sign=1 if move["color"] == "Black" else -1, piece=event["piece"], count=count, net=net)
                | dict(lost=0 if event["survives"] else price[event["piece"]], score=move.get("eval") or 0)
                | dict(route=event["route"], died="", risked=price[event["piece"]])
            )
            for v in event["removed"]:
                if v["color"] != move["color"] and v["piece"] == GG and v["uid"] in last:
                    turn, at = last[v["uid"]]
                    rows[at]["died"] = "next" if turn == event["ply"] - 1 else "later"
            last[event["uid"]] = (event["ply"], index)
    return pd.DataFrame(rows)


def winners(e):
    rows = []
    for _, g in e.groupby("slot"):
        won = {"BlackWins": 1, "WhiteWins": -1}.get(g.result.iloc[0], 0)
        end = len(g)
        while end and won * g.score.iloc[end - 1] >= 500_000:
            end -= 1
        if not won or end < 300:
            continue
        general, window = g.piece == GG, g.ply.between(101, 300)
        net = g.sign * (g.net - g.lost)
        rows.append(
            dict(pair=g.pair.iloc[0], won=won, count=(g.sign * g["count"])[general & window].sum())
            | dict(other_count=(g.sign * g["count"])[~general & window].sum(), value=net[general & window].sum())
            | dict(other_value=net[~general & window].sum(), lead100=net[g.ply <= 100].sum())
        )
    d = pd.DataFrame(rows)
    print(f"{len(d)} decisive games with 300 plies before the mate scores. Plies 101-300 unless noted.")
    for name in ("count", "other_count", "value", "other_value", "lead100"):
        x = d[name] * d.won
        print(f"  {name:12} winner more {(x > 0).sum()}, fewer {(x < 0).sum()}, correlation {d[name].corr(d.won):.2f}")
    for names in (["lead100", "value", "other_value"], ["lead100", "value", "other_value", "count", "other_count"]):
        x = sm.add_constant(d[names] / d[names].std())
        m = sm.OLS(d.won, x).fit(cov_type="cluster", cov_kwds={"groups": d.pair})
        print("  result on", {n: f"{m.params[n]:.2f} (t {m.tvalues[n]:.1f})" for n in names}, f"R2 {m.rsquared:.2f}")
    m = sm.OLS(d.won, sm.add_constant(d[["lead100", "value", "other_value"]] / 1000)).fit()
    print("  per 1,000 points:", {n: f"{m.params[n]:.3f} +- {m.bse[n]:.3f}" for n in m.params.index})


def ledger(e):
    g = e[e.piece == GG].copy()
    sides = 2 * e.slot.nunique()
    g["phase"] = pd.cut(g.ply, [0, 50, 100, 200, 300, 500, 9999])
    print(g.groupby("phase", observed=True).net.agg(["size", "mean", "sum"]).round(1).to_string())
    lost = e[e.died != ""]
    traded = lost[lost.died == "next"]
    print(f"Great Generals taken after moving {len(lost)}, by the reply to their own move {len(traded)}")
    print(f"  of those, promoted on that move {(traded.piece != GG).sum()}")
    print(f"  median last sweep {traded.net.median():.0f}, last sweep under 50 in {(traded.net < 50).mean():.1%}")
    result = traded.net - traded.risked
    print(f"  per side per game: gained {result.clip(lower=0).sum() / sides:.0f} on trades that pay")
    print(f"  and lost {-result.clip(upper=0).sum() / sides:.0f} on trades that do not")
    print(f"Share of all enemy value taken by a Great General {g.taken.sum() / e.taken.sum():.0%}")
    to = g.route.str.rstrip("+").str.split("-").str[-1].str.split(",").str[1].astype(int)
    back = np.where(g.sign > 0, to, 35 - to) == 35
    big = (g.net >= 100) & (g.ply > 100) & (g.died != "next")
    print(f"Sweeps worth 100+ after ply 100 that were not recaptured at once: {big.sum()}")
    print(f"  landing on the enemy back rank {back[big].mean():.0%}")


def forecast():
    from sklearn.ensemble import HistGradientBoostingRegressor
    from sklearn.linear_model import RidgeCV
    from sklearn.pipeline import make_pipeline
    from sklearn.preprocessing import StandardScaler

    d = general_rows()
    simple = ["own_lead", "own_walk", "to_move", "pieces", "turn", "own_n", "foe_n", "own_gg", "foe_gg", "own_majors"]
    simple += [
        "foe_majors",
        "own_small",
        "foe_small",
        "own_royals",
        "foe_royals",
        "take_safe",
        "take_trade",
        "attacked",
    ]
    place = ["rank", "file", "quiet", "safe_quiet", "ray_enemy", "ray_own", "dirs_safe", "sum_safe"]
    place += ["next_safe", "next_mean", "launch", "foe_big_hit", "take_raw", "holes", "exposed"]
    ridge = make_pipeline(StandardScaler(), RidgeCV(np.logspace(0, 5, 12)))
    trees = HistGradientBoostingRegressor(
        max_iter=80, learning_rate=0.04, max_leaf_nodes=8, min_samples_leaf=60, l2_regularization=50, random_state=0
    )
    print("Share of variance explained on holdout matchups: ridge / trees")
    for y in ("take60", "take150", "change60", "change150"):
        rows = d.dropna(subset=[y])
        train, test = rows[rows.split != "holdout"], rows[rows.split == "holdout"]
        bounds = train[y].quantile([0.01, 0.99])
        a, b = train[y].clip(*bounds), test[y].clip(*bounds)
        out = []
        for names in (simple, simple + place):
            for model in (ridge, trees):
                p = model.fit(train[names], a).predict(test[names])
                out.append(1 - ((b - p) ** 2).sum() / ((b - a.mean()) ** 2).sum())
        print(f"  {y:9} without placement {out[0]:.1%} / {out[1]:.1%}, with {out[2]:.1%} / {out[3]:.1%}")
    controls = [x for x in simple if x not in ("own_n", "foe_n", "take_trade", "turn")]
    for low, high in ((0, 100), (100, 300), (300, 9999)):
        for y in ("take60", "change60"):
            rows = d[d.turn.between(low, high)].dropna(subset=[y])
            text = []
            for name in ("holes", "next_mean"):
                x = rows[[*controls, name]]
                x = sm.add_constant((x - x.mean()) / x.std())
                text.append(f"{name} {cell(fit(rows[y], x, rows.slot), name)}")
            print(f"  plies {low}-{high}, {y}, points per sd:", ", ".join(text))


def general_rows():
    d = pd.read_csv(HERE / "generals.csv.xz")
    d = d[(d.piece == GG) & (d.lead.abs() < 4000)].copy()
    sign = np.where(d.color == "Black", 1, -1)
    d["own_lead"], d["own_walk"], d["to_move"] = sign * d.lead, sign * d.walk, (d.mover == d.color) * 1
    return d


def arm_rows():
    d = pd.read_csv(HERE / "arms.csv.xz")
    d["board"] = d.slot.astype(str) + "/" + d.turn.astype(str)
    d["now"] = d.take_safe.clip(upper=900)
    d["now_to_move"] = (d.mover == d.owner) * d.now
    d["edge"] = (d.file - 17.5).abs()
    return d


def placement():
    d = arm_rows()
    m = d[(d.arm != "gone") & (d.attacked == 0)]
    m = m[m.groupby("board").board.transform("size") > 1]
    ys = [*STEPS, "took"]
    print(f"{m.board.nunique()} boards, {len(m)} placements. Points per within-board sd, given the sweep available now")
    for name in ("rank", "edge", "safe_quiet", "ray_enemy", "next_mean"):
        x = m[["now", "now_to_move", name] + ys]
        x = x - x.groupby(m.board).transform("mean")
        text = [f"{y} {cell(fit(x[y], x[['now', 'now_to_move', name]] / x[name].std(), m.slot), name)}" for y in ys]
        print(f"  {name:10} sd {x[name].std():.0f}:", ", ".join(text))
    calm = m[m.now < 20]
    calm = calm[calm.groupby("board").board.transform("size") > 1]
    best = calm.loc[calm.groupby("board").next_mean.idxmax()].set_index("board")
    gain = best[STEPS] - calm.groupby("board")[STEPS].mean()
    print(f"  best next_mean against the average square, {len(gain)} boards with no sweep available:")
    print("   ", {h: f"{gain[h].mean():.0f} +- {gain[h].sem():.0f}" for h in STEPS})


def value():
    d = arm_rows()
    stay, gone = (d[d.arm == a].set_index("board") for a in ("stay", "gone"))
    v = stay[STEPS] - gone[STEPS]
    v["phase"] = pd.cut(stay.turn, [0, 60, 150, 300, 460])
    print("What owning the general is worth: board as it was, minus the same board without it")
    print("  all", {h: f"{v[h].mean():.0f} +- {v[h].sem():.0f}" for h in STEPS}, len(v))
    for phase, part in v.groupby("phase", observed=True):
        print(f"  plies {phase}", {h: f"{part[h].mean():.0f} +- {part[h].sem():.0f}" for h in STEPS}, len(part))
    for n, part in v.groupby(stay.foe_gg.clip(upper=1)):
        print(f"  enemy has a Great General: {bool(n)}", f"{part.d60.mean():.0f} +- {part.d60.sem():.0f}", len(part))


def inherit():
    d = arm_rows()
    names = ["slot", "turn", "color", "rank", "file", "take60", "change60", "pieces"]
    s = d[d.arm == "stay"].merge(general_rows()[names].rename(columns={"color": "owner"}))
    s = s.dropna(subset=["take60", "change60"])
    x = np.column_stack([np.ones(len(s)), s.now, s.now_to_move, s.turn, s.pieces, s.lead, s.attacked, s.foe_gg])

    def rest(y):
        return y - x @ np.linalg.lstsq(x, y, rcond=None)[0]

    print(f"{len(s)} boards, same general, recorded players against fresh ones, given lead, phase and the sweep now")
    print(f"  its captures over 60 plies: correlation {np.corrcoef(rest(s.took), rest(s.take60))[0, 1]:.2f}")
    print(f"  its side's lead over 60 plies: correlation {np.corrcoef(rest(s.d60), rest(s.change60))[0, 1]:.2f}")


def trades():
    d = pd.read_csv(HERE / "trades.csv.xz")
    d["board"] = d.slot.astype(str) + "/" + d.turn.astype(str)
    played, other = (d[d.arm == a].set_index("board") for a in ("played", "other"))
    print(f"{len(played)} trades. A Great General at 1,800 would play {played.same.mean():.0%} of them too")
    played, other = played[played.same == 0], other[other.same == 0]
    rng = np.random.default_rng(1)
    for name, keep in (("all", played.turn > 0), ("ply <= 60", played.turn <= 60), ("ply > 60", played.turn > 60)):
        slots = played.slot[keep]
        blocks = [np.flatnonzero((slots == s).values) for s in slots.unique()]
        for k in (16, 32, 60, 100):
            lead = (other[f"l{k}"] - played[f"l{k}"])[keep].clip(-4000, 4000).values
            held = (other[f"g{k}"] - played[f"g{k}"])[keep].values
            net = lead + PRICE * held
            draws = [
                np.concatenate([blocks[j] for j in rng.integers(0, len(blocks), len(blocks))]) for _ in range(2000)
            ]
            with np.errstate(divide="ignore", invalid="ignore"):
                even = np.nanpercentile([-lead[i].mean() / held[i].mean() for i in draws], [5, 95])
            print(
                f"  {name}, {keep.sum()} boards, after {k}: declining gains {net.mean():.0f}"
                f" +- {net.std() / len(net) ** 0.5:.0f}, break-even price {-lead.mean() / held.mean():.0f}"
                f" [{even[0]:.0f}, {even[1]:.0f}]"
            )


def matches():
    d = pd.read_csv(HERE / "matches.csv")
    for name, part in d.groupby("candidate"):
        pairs = part.groupby("start").agg(score=("score", "mean"), games=("score", "size"))
        pairs = pairs[pairs.games == 2].score
        full = part[part.start.isin(pairs.index)]
        ended = full[full.reason == "royal"]
        print(
            f"  {name}: {pairs.mean():.1%} +- {pairs.sem():.1%} over {len(pairs)} starts, both colours."
            f" Depth {full.candidate_depth.mean():.2f} against {full.opponent_depth.mean():.2f}."
            f" Royals taken {(ended.score == 1).sum()}, lost {(ended.score == 0).sum()}."
            f" Great Generals at the end {full.candidate_gg.mean():+.2f}. Lead {full.candidate_lead.mean():+.0f}"
        )
        turn = pairs.index.str.split("@").str[1].astype(int)
        for low, high in ((20, 60), (61, 150), (151, 300)):
            p = pairs[(turn >= low) & (turn <= high)]
            print(f"    from plies {low}-{high}: {p.mean():.1%} +- {p.sem():.1%}, {len(p)} starts")


def overlook():
    d = pd.read_csv(HERE / "overlook.csv")
    d["gain"] = (d.deep_best - d.deep_choice).clip(-1500, 1500)
    ahead = np.where(d.same == 1, 0, d.scan_best - d.scan_choice)
    print(f"{len(d)} turns, one a game. The agent moved a Great General in {d.choice_general.mean():.0%}")
    for least in (20, 100):
        g = d[ahead >= least].gain
        print(
            f"  another general move is {least}+ better at depth 3: {len(g)} turns,"
            f" {g.mean():.0f} +- {g.sem():.0f} better at depth 5, better at all in {(g > 0).mean():.0%}"
        )
    d["missed"] = ahead >= 100
    for name, part in pd.read_csv(HERE / "root_width.csv").groupby("candidate"):
        part = part.merge(d[["slot", "turn", "missed"]])
        gain = (part.value_b - part.value_a).clip(-1500, 1500)
        hit = gain[part.missed]
        print(
            f"  {name}: same move {(part.a == part.b).mean():.0%}, gain {gain.mean():.1f} +- {gain.sem():.1f},"
            f" on those {len(hit)} turns {hit.mean():.0f} +- {hit.sem():.0f}"
        )
    again = pd.read_csv(HERE / "recheck.csv").merge(d, on=["slot", "turn"])
    for (limit, missed), g in again.groupby(["limit", "missed"]):
        over = (g.score - g.deep_choice).clip(-1500, 1500)
        print(
            f"  {limit} ms, {'missed' if missed else 'other'} ({len(g)}): own score above the depth-5 value of the"
            f" choice by {over.mean():.0f} +- {over.sem():.0f}. Same choice {(g.move == g.choice).mean():.0%},"
            f" the general move {(g.move == g.best).mean():.0%}"
        )


def ready():
    """How much of what a depth-4 search adds to the static score is visible at once?"""
    d = pd.read_csv(HERE / "ready.csv")
    gap = (d.score - d.static).clip(-1500, 1500)
    d = d.clip(upper=900).assign(slot=d.slot)
    print(f"{len(d)} boards of {d.slot.nunique()} games. Gap {gap.mean():.0f}, sd {gap.std():.0f}")
    sets = {
        "Great General sweeps": ["gg_us", "gg_them"],
        "all sweeps": ["us_sweep", "them_sweep"],
        "major captures": ["us_rest240", "them_rest240"],
        "sweeps and majors, mover": ["us_sweep", "them_sweep", "us_rest240"],
        "sweeps and majors": ["us_sweep", "them_sweep", "us_rest240", "them_rest240"],
    }
    for name, columns in sets.items():
        guess = cross_val_predict(LinearRegression(), d[columns], gap, groups=d.slot, cv=GroupKFold(10))
        share = 1 - ((gap - guess) ** 2).sum() / ((gap - gap.mean()) ** 2).sum()
        fit = sm.OLS(gap, sm.add_constant(d[columns])).fit(cov_type="cluster", cov_kwds={"groups": d.slot})
        parts = ", ".join(f"{k} {v:.2f} +- {fit.bse[k]:.2f}" for k, v in fit.params.items())
        print(f"  {name}: {share:.0%} explained. {parts}")


def vice():
    """What its owner loses when a Vice General is taken off the board."""
    d = pd.read_csv(HERE / "vice_arms.csv")
    for low, high in ((0, 999), (20, 50), (51, 300)):
        part = d[d.turn.between(low, high)].pivot(index=["slot", "turn"], columns="arm")
        for horizon in (8, 16, 32, 60):
            loss = (part[f"d{horizon}"].stay - part[f"d{horizon}"].gone).dropna()
            print(f"  plies {low}-{high}, after {horizon}: {loss.mean():.0f} +- {loss.sem():.0f}, {len(loss)} boards")


def ready_matches():
    d = pd.read_csv(HERE / "ready_matches.csv")
    for (name, shared), games in d.groupby(["series", "shared"], sort=False):
        whole = games.groupby("start").filter(lambda x: len(x) == 2)
        pairs = whole.groupby("start").score.mean()
        early = whole.groupby("start").lead120.mean().dropna()
        print(
            f"  {name}{' (two matches at once)' if shared else ''}, {games.ms.iloc[0]} ms:"
            f" {pairs.mean():.1%} +- {pairs.sem():.1%}, {len(pairs)} pairs of {len(games)} games."
            f" Lead {whole.candidate_lead.mean():+.0f}, depth {whole.candidate_depth.mean():.2f}"
            f" against {whole.opponent_depth.mean():.2f}. Ends {whole.reason.value_counts().to_dict()}"
            + (f". Lead at ply 120 {early.mean():+.0f} +- {early.sem():.0f}" if len(early) else "")
        )


def main():
    wanted = sys.argv[1:] or [
        "winners",
        "ledger",
        "forecast",
        "placement",
        "value",
        "inherit",
        "trades",
        "matches",
        "overlook",
        "ready",
        "ready_matches",
        "vice",
    ]
    moves = events() if {"winners", "ledger"} & set(wanted) else None
    for name in wanted:
        print(f"\n== {name}")
        globals()[name](*([moves] if name in ("winners", "ledger") else []))


if __name__ == "__main__":
    main()
