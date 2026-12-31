#!/usr/bin/env python3
"""Print the report's tables from the evidence beside this file. Needs numpy and pandas.

python3 tables.py            every table (about a minute)
python3 tables.py drift      one of them
"""

import lzma
import sys

import numpy as np
import pandas as pd

from drift import HERE, PENALTY, Terms, base, fit, new_score, ols, positions, ridge, slopes, transfer, window

PHASES = [(1, 50), (51, 150), (151, 400), (401, 800), (801, 9999)]


def read(name):
    path = HERE / name
    if name.endswith(".xz"):
        with lzma.open(path, "rt") as f:
            return pd.read_csv(f)
    return pd.read_csv(path)


def clustered(values, cluster):
    """Mean and its standard error when whole clusters are resampled together."""
    v, c = np.asarray(values, float), pd.Series(np.asarray(cluster))
    mean = v.mean()
    total = pd.Series(v - mean).groupby(c.values).sum()
    return mean, np.sqrt((total**2).sum()) / len(v)


def elo(p):
    return -400 * np.log10(1 / p - 1)


def matches():
    d = read("matches.csv")
    d["game"] = d.start.str.split("@").str[0]

    def line(name, g):
        pairs = g.groupby(["candidate", "limit", "start"]).score.agg(["mean", "size"]).reset_index()
        assert (pairs["size"] == 2).all(), "every opening is played with both colours"
        s, se = clustered(pairs["mean"], pairs.start.str.split("@").str[0])
        lead = clustered(g.candidate_lead, g.game)
        over = g[g.reason != "cap"]
        print(
            f"{name}: {len(g)} games, {100 * s:.1f}% ± {100 * se:.1f}, "
            f"Elo {elo(s):+.0f} ({elo(s - 1.96 * se):+.0f} to {elo(s + 1.96 * se):+.0f}), "
            f"lead {lead[0]:+.0f} ± {lead[1]:.0f}, depth {g.candidate_depth.mean():.2f} v {g.opponent_depth.mean():.2f}, "
            f"{len(over)} finished, {100 * over.score.mean():.0f}% of those won"
        )

    for (candidate, opponent, limit), g in d.groupby(["candidate", "opponent", "limit"], sort=False):
        line(f"{candidate} v {opponent}, {limit} a move", g)
    same_change = (d.candidate == "reply_fixed") | (d.opponent == "reply_table")
    line("new table for old, with and without the network", d[same_change])


def cost():
    d = read("speed.csv")
    wide = d.pivot(index=["slot", "turn"], columns="model")
    for a, b in (("reply_network", "reply_table"), ("reply_network", "reply_none"), ("v10", "table"), ("v10", "none")):
        time = np.log(wide.ms[a] / wide.ms[b])
        node = (wide.ms[a].sum() / wide.nodes[a].sum()) / (wide.ms[b].sum() / wide.nodes[b].sum())
        same = (wide.move[a] == wide.move[b]).mean()
        print(
            f"{a} v {b}: {len(wide)} positions, time ×{np.exp(time.median()):.2f}, "
            f"per node ×{node:.2f}, same move {100 * same:.0f}%"
        )


def stakes():
    """What a move costs if the evaluation called `truth` is exactly right."""
    d = read("stakes.csv")
    print("points per move if the first evaluation is right and the second one chooses, both at depth 3")
    for (truth, player, depth), g in d.groupby(["truth", "player", "player_depth"], sort=False):
        loss = g.loss.clip(-1500, 1500)
        mean, se = clustered(loss, g.slot)
        cells = [f"{loss[(g.turn >= lo) & (g.turn < hi)].mean():.0f}" for lo, hi in ((20, 60), (160, 200), (520, 560))]
        print(
            f"  {truth:8} right, {player:8} plays at depth {depth}: {mean:5.1f} ± {se:.1f}"
            f"  by turn 20/160/520: {'/'.join(cells):12} same move {100 * g.same.mean():.0f}%  n={len(g)}"
        )


def swing():
    """How far the score moves between odd and even depths, side to move's view."""
    d = read("swing.csv")
    d["score"] *= np.where(d.turn % 2 == 1, 1, -1)
    for (model, late), g in d[d.model != "new"].groupby(["model", d.turn >= 100], sort=False):
        w = g[g.score.abs() < 5000].pivot(index=["slot", "turn"], columns="depth", values="score").dropna()
        cells = []
        for a, b in ((1, 2), (3, 2)):
            mean, se = clustered(w[a] - w[b], w.index.get_level_values(0))
            cells.append(f"depth {a} minus {b}: {mean:+4.0f} ± {se:.0f}")
        print(f"  {model:8}{'turns 160+' if late else 'turns 20-59':12} " + ",  ".join(cells) + f"  n={len(w)}")


def swaps():
    """The same trapped major put on an open square or on another closed one."""
    d = read("swaps.csv.xz")
    board = ["slot", "turn", "price", "horizon", "arm"]
    mean_of_both = d.groupby(board, as_index=False).change.mean().assign(model="both agents")
    for model, g in pd.concat([d, mean_of_both]).groupby("model", sort=False):
        w = g.pivot(index=["slot", "turn", "price", "horizon"], columns="arm", values="change").reset_index()
        w["gain"] = (w.free - w.placebo).clip(-3000, 3000)
        cells = []
        for h, q in w.groupby("horizon"):
            mean, se = clustered(q.gain, q.slot)
            cells.append(f"{h}: {mean:+.0f} ± {se:.0f}")
        print(
            f"  {model}: {len(w) // w.horizon.nunique()} boards, mean price {w.price.mean():.0f}; plies, "
            + ", ".join(cells)
        )


def moved(d, first, last):
    """Change of lead between two plies of a continuation, Black's view."""
    at = lambda h: d.start + d.walk0 if h == 0 else d[f"m{h}"] + d[f"w{h}"]  # noqa: E731 - used twice, next line
    return (at(last) - at(first)).clip(-3000, 3000)


def shared(w, known, game, repeats=300):
    """Variance of the mean continuation that two agents have in common once `known` is accounted for."""
    x = np.column_stack([np.ones(len(w)), known])
    styles = w.columns.get_level_values(0)
    first = np.asarray(styles == styles[0])
    groups = [np.where(game == g)[0] for g in np.unique(game)]
    rng, out = np.random.default_rng(0), []
    for i in range(repeats + 1):
        rows = (
            np.arange(len(w))
            if i == 0
            else np.concatenate([groups[j] for j in rng.integers(0, len(groups), len(groups))])
        )
        y, z = w.values[rows], x[rows]
        rest = y - (z @ np.linalg.lstsq(z, y.mean(1), rcond=None)[0])[:, None]
        cross = (rest[:, first].mean(1) * rest[:, ~first].mean(1)).mean()
        out.append(cross * len(rows) / (len(rows) - x.shape[1]))
    return out[0], np.array(out[1:])


def playouts():
    """How much of the material to come does the position decide, and how much of that can we see?"""
    d = read("playouts.csv.xz")
    s = read("swing.csv").set_index(["model", "depth", "slot", "turn"]).sort_index()
    none, network, new = (s.loc[k] for k in (("none", 3), ("v10", 3), ("new", 1)))
    side = pd.Series(np.where(none.index.get_level_values(1) % 2 == 1, 1.0, -1.0), none.index)
    left = d.groupby(["slot", "turn"]).pieces.first() / 700
    terms = pd.DataFrame({"lead": none.static, "side": side, "lead late": none.static * left, "side late": side * left})
    extra = {
        "nothing": [],
        "lead, side to move, pieces left": [],
        "and the network": [network.static - none.static],
        "and the new tables": [new.static - none.static],
        "and the depth-3 score": [none.score.clip(-5000, 5000)],
    }
    for first, last in ((0, 100), (16, 100)):
        w = (
            d.assign(y=moved(d, first, last))
            .pivot(index=["slot", "turn"], columns=["style", "rep"], values="y")
            .dropna()
        )
        total = ((w - w.mean()) ** 2).mean().mean()
        own = np.mean([np.cov(w[k].values.T)[np.triu_indices(3, 1)].mean() for k in w.columns.levels[0]])
        print(
            f"plies {first} to {last}: sd {total**0.5:.0f}, {100 * own / total:.0f}% repeats when the same agent replays it"
        )
        for label, columns in extra.items():
            known = np.zeros((len(w), 0)) if label == "nothing" else terms.loc[w.index].values
            known = np.column_stack([known, *[c.loc[w.index].values for c in columns]])
            v, draws = shared(w, known, w.index.get_level_values(0).values)
            se = np.std(draws)
            print(
                f"  decided by the position, given {label:32}{100 * v / total:4.0f}% ± {100 * se / total:.0f}  sd {max(v, 0) ** 0.5:.0f}"
            )


COUNTS = [
    "stuck_major",
    "major_back",
    "safe_major",
    "promo_total",
    "take",
    "mob_mid",
    "royal_hits",
    "space",
    "attacked",
]
TAKEOVER = ["net", "smooth", "rest", "new", "fitted", "stuck_major", "safe_major", "major_back", "promo_total"]


def takeover():
    """The drift test again, but with fresh players on both sides from the moment the feature is read."""
    d = positions()
    d = d.assign(rest=d.table - d.smooth, new=new_score(d, Terms(d)))
    d = d.assign(fitted=d.new - d.early)[d.source == "new"].set_index(["slot", "turn"])
    c = read("takeover.csv.xz")
    print("later lead per standard deviation (t); the recorded column uses the same boards")
    for first, last in ((0, 100), (16, 100)):
        w = c.assign(y=moved(c, first, last)).pivot(index=["slot", "turn"], columns="style", values="y").dropna()
        q = d.loc[w.index].reset_index()
        x = base(q, q.now.values)
        print(
            f"plies {first} to {last}, {len(w)} boards, {q.slot.nunique()} games"
            + "".join(f"{s:>18}" for s in [*w.columns, "both"])
        )
        for f in TAKEOVER:
            column = (q[f] / q[f].std()).values
            cells = []
            for y in (*w.values.T, w.values.mean(1)):
                b, se = ols(np.column_stack([x, column]), y, q.slot.values)
                cells.append(f"{b[-1]:.0f} ({b[-1] / se[-1]:.1f})")
            r = slopes(q, [f], 0 if first == 0 else 20, 170)
            print(
                f"  {f:14}sd {q[f].std():6.0f}"
                + "".join(f"{v:>18}" for v in cells)
                + f"   recorded {r[0][0]:.0f} ({r[0][0] / r[1][0]:.1f})"
            )
        y, column, game = w.values.mean(1), (q.new / q.new.std()).values, q.slot.values
        without = {}
        for agent in sorted({*q.black, *q.white}):
            keep = ((q.black != agent) & (q.white != agent)).values
            b, se = ols(np.column_stack([x, column])[keep], y[keep], game[keep])
            without[agent] = (b[-1], b[-1] / se[-1], (~keep).sum())
        agent = min(without, key=lambda k: without[k][0])
        print("  new tables without the games of {}: {:.0f} ({:.1f}), {} boards fewer".format(agent, *without[agent]))
        total = ((w - w.mean()) ** 2).mean().mean()
        alone, draws = shared(w, x[:, 1:], game)
        print(
            f"  shared by both agents, given the lead: {100 * alone / total:.1f}% ± {100 * np.std(draws) / total:.1f}, sd {max(alone, 0) ** 0.5:.0f}"
        )
        for label, f in (
            ("network", ["net"]),
            ("new tables", ["new"]),
            ("new tables and nine counts", ["new", *COUNTS]),
        ):
            v, rest = shared(w, np.column_stack([x[:, 1:], q[f] / q[f].std()]), game)
            print(
                f"    explained by the {label}: {100 * (alone - v) / total:.1f}% ± {100 * np.std(draws - rest) / total:.1f}"
            )


def network():
    d = positions()
    new = d[d.source == "new"]
    print("turns       positions   side-free sd   side-to-move bonus")
    for lo, hi in PHASES:
        q = new[(new.turn >= lo) & (new.turn <= hi)]
        print(f"{lo:4}-{hi:<6}{len(q):9}{q.net.std():14.0f}{q.tempo.mean():18.0f}")
    parts = {
        "network at 10%": d.net,
        "its piece-square table": d.table,
        "the table, smoothed": d.smooth,
        "square-by-square remainder": d.table - d.smooth,
        "what no table reproduces": d.net - d.table,
        "new tables": new_score(d, Terms(d)),
    }
    old, fresh, held = d.source == "old", (d.source == "new") & (d.split != "holdout"), d.split == "holdout"
    print("slope of later lead (t): 1 means a point now is worth a point later. Winner: t only")
    print(
        f"{'':28}{'sd':>5}{'old games':>14}{'new games':>14}{'extra variance':>16}{'holdout':>14}{'winner old, new':>17}"
    )
    for label, x in parts.items():
        x = np.asarray(x)
        lead = [transfer(d, x, mask=m.values) for m in (old, fresh, held)]
        won = [transfer(d, x, mask=m.values, outcome=True) for m in (old, fresh)]
        cells = [f"{r[0]:.2f} ({r[0] / r[1]:.1f})" for r in lead]
        print(
            f"{label:28}{x.std():5.0f}{cells[0]:>14}{cells[1]:>14}{lead[1][2]:15.1f}%{cells[2]:>14}"
            + "".join(f"{w[0] / w[1]:8.1f}" for w in won)
        )
    print("the smoothed table and the remainder together, old games")
    d = d.assign(rest=d.table - d.smooth)
    for lo, hi in ((1, 50), (51, 150), (151, 400), (401, 9999)):
        m = (old & d.turn.between(lo, hi)).values
        b, se, _ = slopes(d, ["smooth", "rest"], mask=m)
        print(
            f"  turns {lo}+: smoothed {b[0]:+4.0f} ({b[0] / se[0]:.1f}), remainder {b[1]:+4.0f} ({b[1] / se[1]:.1f}) points per sd"
        )


def moves():
    """Moves that v10 plays only with, or only without, its network, on the 93 reserved positions at depth 3."""
    d = read("moves.csv")
    for model, g in d[d.capture == 0].groupby("model", sort=False):
        gain = ", ".join(f"{f} {g[f].mean():+.1f}" for f in ("table", "smooth", "remainder"))
        print(f"  {len(g)} quiet moves by {model}: mean change of {gain}")
    d = positions()
    d = d.assign(new=new_score(d, Terms(d)))
    print("the counterexample")
    print(
        d[(d.slot == 20878) & (d.turn == 87)][["now", "net", "new", "major_back", "at80", "at170"]].to_string(
            index=False
        )
    )
    level = d[(d.source == "new") & (d.split != "holdout") & (d.now.abs() < 800) & d.at170.notna()]
    for f, strong in (("new", 350), ("net", 450)):
        q = level[level[f].abs() > strong]
        right = np.sign(q.at170 - q.at20) == np.sign(q[f])
        once = right.groupby(q.slot).first()
        print(
            f"  leads under 800, {f} over {strong}: {len(q)} boards, {100 * right.mean():.0f}% moved its way;", end=" "
        )
        print(f"first of each game {100 * once.mean():.0f}% of {len(once)}")


def style():
    """Does a term follow the player? The same two agents, colours reversed, same stage of the game."""
    d = positions()
    d = d.assign(rest=d.table - d.smooth, new=new_score(d, Terms(d)))
    edges = [0, 60, 150, 300, 600]
    d = d.assign(stage=pd.cut(d.turn, edges, labels=False)).dropna(subset=["stage"])
    terms = {"net": "network at 10%", "smooth": "its table, smoothed", "rest": "the remainder", "new": "new tables"}
    g = d.groupby(["source", "slot", "black", "white", "stage"])[list(terms)].mean().reset_index()
    swapped = ["source", "white", "black", "stage"]
    m = g.merge(g, left_on=["source", "black", "white", "stage"], right_on=swapped, suffixes=("", "_back"))
    m = m[m.slot_back - m.slot == 1]
    print("correlation between the two games of a pair, seen from the same agent, by turns " + str(edges))
    for source, q in m.groupby("source"):
        print(f"  {source} games, {q.slot.nunique()} pairs")
        for c, label in terms.items():
            cells = [f"{np.corrcoef(z[c], -z[c + '_back'])[0, 1]:6.2f}" for _, z in q.groupby("stage")]
            print(f"    {label:22}" + "".join(cells))


FEATURES = {
    "net": "network at 10%",
    "safe_major": "safe moves of major pieces",
    "stuck_major": "value of majors with few safe moves",
    "major_back": "value of majors on own first 11 ranks",
    "mob_mid": "moves of middling pieces",
    "promo_total": "pieces close to promoting",
    "take": "best capture available",
}


def drift():
    d = positions()
    old, new = (d.source == "old").values, ((d.source == "new") & (d.split != "holdout")).values
    cell = lambda r, i=0: f"{r[0][i]:6.0f} ({r[0][i] / r[1][i]:4.1f})"  # noqa: E731 - used in four places below
    print("points of later lead per standard deviation (t). Turns after the reading: 20 to 170 unless given")
    print(f"{'':40}{'old games':>14}{'80 to 320':>14}{'new games':>14}{'together':>14}{'+ agents':>14}")
    terms = Terms(d)
    majors = np.isin(terms.used, terms.majors)
    fixed = terms.prices[:, majors].astype(float)
    names = list(FEATURES)
    joint = slopes(d, names, controls=fixed, mask=old)
    by_agent = slopes(d, names, controls=fixed, mask=old, by_agent=True)
    for i, f in enumerate(names):
        one = [slopes(d, [f], mask=old), slopes(d, [f], 80, 320, mask=old), slopes(d, [f], mask=new)]
        cells = [*map(cell, one), cell(joint, i), cell(by_agent, i)]
        print(f"{FEATURES[f]:40}" + "".join(f"{c:>14}" for c in cells))
    print("'together' also holds the number of every major piece fixed")
    for f in ("net", "stuck_major"):
        r = [slopes(d, [f], mask=old & (d.turn.between(lo, hi)).values) for lo, hi in PHASES]
        print(
            f"{FEATURES[f]:40}by phase: "
            + ", ".join(f"{lo}+: {cell(x).strip()}" for (lo, _), x in zip(PHASES, r, strict=True))
        )


def prices():
    d = positions()
    t = Terms(d)
    tests = {"new games": (d.source == "new") & (d.split != "holdout"), "holdout": d.split == "holdout"}
    sets = {"prices": t.prices, "places": t.places, "prices and places": np.hstack([t.prices, t.places])}
    for name, mask in tests.items():
        print(f"{name}: slope of later lead on a correction fitted to old games, and the extra variance explained")
        for label, x in sets.items():
            w = fit(d, x.astype(float), PENALTY, by_agent=True)
            b, se, r2, n = transfer(d, x @ w, mask=mask.values)
            print(f"  {label:20}{b:6.2f} ± {se:.2f}  {r2:5.2f}%  n={n}")
        b, se, r2, n = transfer(d, d.net.values, mask=mask.values)
        print(f"  {'network at 10%':20}{b:6.2f} ± {se:.2f}  {r2:5.2f}%  n={n}")
    x = sets["prices and places"]
    price, place = t.split(fit(d, x.astype(float), PENALTY, by_agent=True))
    print("points added on own ranks 1-5, 6-11, 12-18, 19-25, 26-36")
    for k in t.majors:
        if t.support[k] >= 200:
            print(f"  {t.names[k]:18}{t.price[k]:6.0f}  " + " ".join(f"{price[k] + v:+5.0f}" for v in place[k]))


def targets():
    d = positions()
    t = Terms(d)
    x = t.prices.astype(float)
    pair = d.slot.values // 2
    chosen = np.random.default_rng(1).permutation(np.unique(pair[d.source == "old"]))
    half = np.isin(pair, chosen[: len(chosen) // 2])
    family = (d.black.str.contains("AoShiL|AoB1") | d.white.str.contains("AoShiL|AoB1")).values
    new = ((d.source == "new") & (d.split != "holdout")).values
    use = np.abs(x).mean(0) * np.isin(t.used, t.majors)
    agree = lambda a, b: np.corrcoef((a * use)[use > 0], (b * use)[use > 0])[0, 1]  # noqa: E731
    print("price corrections fitted to     halves agree   agent families agree   later lead t   winner t")
    kinds = {"the winner": dict(outcome=True), "lead 0 to 170": dict(first=0), "lead 20 to 170": {}}
    for label, kind in (kinds | {"lead 80 to 320": dict(first=80, last=320)}).items():
        part = [fit(d, x, PENALTY / 2, mask=m, **kind) for m in (half, ~half, family, ~family)]
        w = fit(d, x, PENALTY, **kind)
        lead, winner = transfer(d, x @ w, mask=new), transfer(d, x @ w, mask=new, outcome=True)
        print(
            f"{label:30}{agree(*part[:2]):12.2f}{agree(*part[2:]):20.2f}"
            f"{lead[0] / lead[1]:18.1f}{winner[0] / winner[1]:12.1f}"
        )


def capacity():
    """Would more games or a nonlinear model find more? Fitted on old games, tested on new ones."""
    d = positions()
    terms = Terms(d)
    old, new = (d.source == "old").values, ((d.source == "new") & (d.split != "holdout")).values
    games = np.unique(d.slot[old])
    rng = np.random.default_rng(3)
    print("extra variance explained by price corrections, and by prices and places, from this many games")
    prices = terms.prices.astype(float)
    both = np.hstack([prices, terms.places])
    for share in (0.1, 0.4, 0.7, 1.0):
        cells = []
        for x in (prices, both):
            runs = []
            for _ in range(1 if share == 1 else 4):
                mask = old & d.slot.isin(rng.permutation(games)[: int(share * len(games))]).values
                runs.append(transfer(d, x @ fit(d, x, PENALTY * share, mask=mask), mask=new)[2])
            cells.append(f"{np.mean(runs):5.2f}%")
        print(f"  {int(share * len(games)):5}" + "".join(f"{c:>10}" for c in cells))

    try:
        from sklearn.ensemble import HistGradientBoostingRegressor
    except ImportError:
        print("  install scikit-learn for the comparison with trees")
        return
    majors = np.isin(terms.used, terms.majors)
    named = [*FEATURES, "tempo", "walk", "attacked", "adv_major", "royal_hits", "space"]
    x = np.hstack([prices[:, majors] / terms.price_scale[majors], d[named].values])
    ok, y, start = window(d, 20, 170)
    start, train = np.nan_to_num(start), ok & old
    fixed = base(d, start)
    rest = y - fixed @ ols(fixed[train], y[train], d.slot.values[train])[0]
    scaled = x / x[train].std(0).clip(1e-9)
    scores = {"linear": scaled @ ridge(fixed[train], scaled[train], y[train], 300)}
    left = d.pieces.values[:, None]
    here, mirrored = (np.hstack([sign * x, sign * start[:, None], left]) for sign in (1, -1))
    for leaves in (4, 12):
        trees = HistGradientBoostingRegressor(
            max_iter=150,
            learning_rate=0.05,
            max_leaf_nodes=leaves,
            min_samples_leaf=300,
            l2_regularization=10,
            random_state=0,
        )
        # Both colours, so that the trees cannot learn which side is Black.
        trees.fit(np.vstack([here[train], mirrored[train]]), np.concatenate([rest[train], -rest[train]]))
        scores[f"trees with {leaves} leaves"] = (trees.predict(here) - trees.predict(mirrored)) / 2
    print("the same 13 features and major piece counts")
    for label, score in scores.items():
        b, se, r2, _ = transfer(d, score, mask=new)
        print(f"  {label:22}{r2:5.2f}%  slope {b:.2f} ± {se:.2f}")


def sacrifices():
    d = read("losses.csv.xz")
    print(f"{len(d)} losses of 150+ still standing six plies later, {d.slot.nunique()} games, mean {d.loss.mean():.0f}")
    after = d.believed
    groups = {"score 100+ above material": after >= 100, "close": after.abs() < 100, "100+ below": after <= -100}
    for label, m in groups.items():
        q = d[m]
        cells = [clustered(q[c], q.slot) for c in ("next24", "next100")]
        print(
            f"  {label:28}{len(q):6}  loss {q.loss.mean():5.0f}  then "
            + ", ".join(f"{a:+.0f} ± {b:.0f}" for a, b in cells)
        )
    seen = d[after >= 100]
    back = (seen.next100 >= -0.5 * seen.loss).values
    print(
        f"  of the first group, {100 * back.mean():.0f}% won back at least half within 100 plies. AUC for which ones:",
        end=" ",
    )
    for label, x in (("size of the compensation", seen.believed), ("rating gap", seen.mover_elo)):
        rank = x.rank().values
        area = (rank[back].sum() - back.sum() * (back.sum() + 1) / 2) / (back.sum() * (~back).sum())
        print(f"{label} {area:.2f}", end="; ")
    print()
    p = positions()
    p = p[(p.split != "holdout")]
    p = p.assign(premium=p.search - p.material)
    p = p[p.premium.abs() < 1500]
    for h in ((20, 170), (80, 320)):
        b, se, n = slopes(p, ["premium"], *h)
        print(f"  search score minus material, turns {h}: {b[0]:.0f} per sd ({b[0] / se[0]:.1f}), n={n}")


SECTIONS = {
    f.__name__: f
    for f in (
        matches,
        cost,
        stakes,
        swing,
        network,
        moves,
        style,
        drift,
        prices,
        targets,
        capacity,
        swaps,
        playouts,
        takeover,
        sacrifices,
    )
}

if __name__ == "__main__":
    for name in sys.argv[1:] or SECTIONS:
        print(f"\n== {name}")
        SECTIONS[name]()
