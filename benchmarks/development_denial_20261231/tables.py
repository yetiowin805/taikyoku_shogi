"""Print the tables of the study from the files beside this one. Needs numpy, pandas,
statsmodels and, for `learn`, scikit-learn."""

import sys
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent
HORIZONS = (8, 16, 32, 60, 100)
NAMES = {
    "deny": "Deny a promotion that is ready",
    "promote_cs": "Promote a Chariot Soldier now",
    "promote_fk": "Promote a Free King now",
    "walk": "Advance a walker",
    "fk_clear": "Clear a path for a Free King",
    "cs_clear": "Clear a path for a Chariot Soldier",
    "guard": "Cut a runner's safe route early",
}


def error(values, games):
    """Standard error of a mean, clustered by game."""
    off = values - values.mean()
    return np.sqrt((off.groupby(games).sum() ** 2).sum()) / len(values)


def lives():
    """What became of the pieces that started the game."""
    d = pd.read_csv(HERE / "lives.csv.xz")
    d["promoted"] = d.promo_at <= d["last"]
    d["taken"] = (d.dead_at <= d["last"]) & ~d.promoted
    d["taken_unmoved"] = d.taken & (d.moves == 0)
    print(d.groupby("piece")[["promoted", "taken", "taken_unmoved"]].mean().mul(100).round().to_string())


def promotions():
    """The most frequent valuable promotions, and the next 60 plies."""
    d = pd.read_csv(HERE / "promotions.csv.xz")
    d["taken_next"] = d.plies_until_taken == 1
    d["taken_60"] = d.plies_until_taken <= 60
    t = d.groupby("piece").agg(
        n=("slot", "size"),
        gain=("gain", "first"),
        ply=("ply", "median"),
        net_capture=("net_capture", "mean"),
        taken_next=("taken_next", "mean"),
        taken_60=("taken_60", "mean"),
        net_captures_60=("net_captures_60", "mean"),
    )
    print(t.sort_values("n", ascending=False).round(2).to_string())


def walkers():
    """Does an advanced walker promote and live ten more plies? With and without a safe route."""
    import statsmodels.api as sm

    every = pd.read_csv(HERE / "walkers.csv.xz")
    for split, d in every[every.ply < every["last"] - 1].groupby("split", sort=False):
        d = d.assign(
            good=((d.promo_at <= d["last"]) & (d.dead_at - d.promo_at > 10)).astype(int),
            cut=(d.safe_route > 14).astype(int),
            ahead=np.where(d.black == 1, d["lead"], -d["lead"]) / 1000,
            ranks=(d.height - 19) / 10,
            own_turn=(d.turn_black == d.black).astype(int),
            pieces=d.pieces / 100,
        )
        print(f"{split}: {len(d)} boards and pieces, {d.slot.nunique()} games")
        print(d.groupby([pd.cut(d.height, [12, 15, 18, 21, 24]), "cut"], observed=True).good.agg(["mean", "size"]))
        x = pd.concat(
            [d[["cut", "ranks", "ahead", "attacked", "own_turn", "pieces"]], pd.get_dummies(d.piece).iloc[:, 1:]],
            axis=1,
        )
        x = sm.add_constant(x.astype(float), has_constant="add")
        fit = sm.GLM(d.good, x, family=sm.families.Binomial()).fit(cov_type="cluster", cov_kwds={"groups": d.slot})
        print(pd.DataFrame({"b": fit.params, "z": fit.tvalues}).round(2).T.to_string())


def threats():
    """Safe promotions worth 160 or more that the opponent has just made available."""
    d = pd.read_csv(HERE / "threats.csv.xz")
    d = d[d.split == "study"].sort_values(["slot", "piece", "file", "rank", "ply"])
    key = ["slot", "piece", "file", "rank", "black"]
    d = d[(d.groupby(key).ply.diff() != 2) & (d.gain >= 160) & (d.in_check == 0)]
    kind = np.select([d.took_it == 1, d.captures > 0], ["took the piece", "another capture"], "quiet")
    print(f"{len(d)} threats in 331 games")
    print(d.assign(kind=kind).pivot_table(index="kind", columns="remains", values="ply", aggfunc="size"))
    print(f"promoted next move if left standing: {d[d.remains == 1].done.mean():.2f}")


def branches(name="branches.csv.xz"):
    """The best move inside a class against the best one outside it, both played on."""
    every = pd.read_csv(HERE / name)

    def row(label, d):
        cells = []
        for h in [h for h in HORIZONS if f"x{h}_i" in d]:
            v = (d[f"x{h}_i"] - d[f"x{h}_o"]).clip(-4000, 4000)
            cells.append(f"{h}: {v.mean():.0f}±{error(v, d.slot):.0f}")
        print(f"{label:46s} n={len(d):3d} engine {d.gap.mean():5.0f} | " + " | ".join(cells))

    for kind, label in NAMES.items():
        d = every[every.cls == kind]
        if len(d):
            row(label, d)
            for title, part in (
                ("worse by 60+", d[d.gap < -60]),
                ("within 60", d[d.gap.abs() <= 60]),
                ("better by 60+", d[d.gap > 60]),
            ):
                if len(part) >= 30:
                    row(f"  engine calls it {title}", part)


def slow():
    """The same comparison with ten times the thinking time."""
    branches("branches_500ms.csv")


def elo(score):
    return -400 * np.log10(1 / score - 1)


def matches():
    """Games against the parent, both colors from each start."""
    d = pd.read_csv(HERE / "matches.csv")
    for (split, ms, name), g in d.groupby(["split", "ms", "candidate"], sort=False):
        pairs = g.groupby("start").score.mean()
        mean, se = pairs.mean(), pairs.sem()
        royal = g[g.reason == "royal"].score
        print(
            f"{split} {ms} ms {name}: {len(g)} games, {100 * mean:.1f}% ± {100 * se:.1f}, "
            f"Elo {elo(mean):+.0f} ({elo(mean - 1.96 * se):+.0f} to {elo(mean + 1.96 * se):+.0f}), "
            f"royals {(royal > 0.5).sum()} to {(royal < 0.5).sum()}, "
            f"depth {g.candidate_depth.mean():.2f} against {g.opponent_depth.mean():.2f}, "
            f"promotion gains {g.promoted.mean():.0f} against {g.promoted_against.mean():.0f}"
        )


def regret():
    """What a better price could win: the best shift of the class's score, fitted on the same positions."""
    d = pd.read_csv(HERE / "branches.csv.xz")
    for kind, g in d.groupby("cls", sort=False):
        cells = []
        for h in (16, 32, 100):
            gain = (g[f"x{h}_i"] - g[f"x{h}_o"]).clip(-4000, 4000)
            now = gain.where(g.gap >= 0, 0).mean()
            shifts = {b: gain.where(g.gap + b >= 0, 0).mean() - now for b in range(-400, 401, 50)}
            best = max(shifts, key=shifts.get)
            cells.append(f"{h}: {shifts[best]:.0f} at {best:+d}")
        against = g[g.gap < 0]
        v = (against.x16_i - against.x16_o).clip(-4000, 4000)
        print(
            f"{NAMES[kind]:36s} {' | '.join(cells)} | turned down {len(against)}: {v.mean():+.0f}±{error(v, against.slot):.0f}"
        )


def ready():
    """Depth-4 score beyond the static score, per point of the best ready promotion of each side."""
    import statsmodels.api as sm

    d = pd.read_csv(HERE / "ready.csv")
    d = d[d.score.abs() < 20000]
    fit = sm.OLS((d.score - d.static).clip(-2000, 2000), sm.add_constant(d[["mine", "his"]]))
    fit = fit.fit(cov_type="cluster", cov_kwds={"groups": d.slot})
    print(len(d), pd.DataFrame({"b": fit.params, "se": fit.bse}).round(2).T.to_string())


def leaf():
    """What a depth-4 search sees beyond the leaf score, credits included, when one side or the other has something ready."""
    import statsmodels.api as sm

    d = pd.read_csv(HERE / "leaf.csv.xz")
    d = d[(d.deep.abs() < 20000) & (d.one.abs() < 20000)]
    for name in ("static", "base"):
        print(f"{len(d)} boards, depth 4 less the {name} score: sd {(d.deep - d[name]).std():.0f}")
    x = d[[c for c in d if c[:2] in ("m_", "h_")]].clip(upper=900).assign(pieces=d.pieces / 100)
    y = (d.deep - d.base).clip(-1500, 1500)
    fit = sm.OLS(y, sm.add_constant(x)).fit(cov_type="cluster", cov_kwds={"groups": d.slot})
    table = pd.DataFrame(dict(b=fit.params, se=fit.bse, t=fit.tvalues, present=(x > 0).mean()))
    print(f"R2 {fit.rsquared:.3f}")
    print(table.sort_values("t", key=abs, ascending=False).head(10).round(2).to_string())


def preferences(d):
    """What one full dose of each preference is worth, when both players have random ones."""
    import statsmodels.api as sm

    names = [c[:-2] for c in d if c.endswith("_a") and f"{c[:-2]}_b" in d and c != "depth_a"]
    x = pd.DataFrame({n: (d[f"{n}_a"] - d[f"{n}_b"]) / max(d[f"{n}_a"].max(), -d[f"{n}_a"].min()) for n in names})
    x = sm.add_constant(x)
    how = dict(cov_type="cluster", cov_kwds={"groups": pd.factorize(d.start)[0]})
    score, lead = sm.OLS(d.score, x).fit(**how), sm.OLS(d.lead_a.clip(-3000, 3000), x).fit(**how)
    print(f"{len(d)} games, depth {d.depth_a.mean():.2f}")
    for n in names:
        print(
            f"{n:12s} score {100 * score.params[n]:+.1f} ± {100 * score.bse[n]:.1f}, Elo {695 * score.params[n]:+.0f} ± "
            f"{695 * score.bse[n]:.0f}, final lead {lead.params[n]:+.0f} ± {lead.bse[n]:.0f}"
        )


def screen():
    """Random preferences on both sides: what one full dose is worth."""
    preferences(pd.read_csv(HERE / "screen.csv.xz"))


def screen2():
    """The later screens, on phase tables with both ready credits."""
    for name, d in pd.read_csv(HERE / "screen2.csv.xz").groupby("round"):
        print(name)
        preferences(d.dropna(axis=1, how="all"))


def surgery():
    """Change one side's board, then the other's, and play both on. Points for the side whose board changed."""
    d = pd.read_csv(HERE / "surgery.csv.xz")
    for change, g in d.groupby("change", sort=False):
        cells = []
        for h in ("static", 16, 32, 60, 100):
            y = g[h] if h == "static" else g[f"m{h}"] + g[f"w{h}"]
            p = g.assign(y=y.clip(-6000, 6000)).pivot(index=["slot", "ply"], columns="side", values="y").dropna()
            if len(p):
                v = (p.b - p.w) / 2
                n = len(p)
                cells.append(f"{h}: {v.mean():+.0f}±{error(v, pd.Series(p.index.get_level_values(0), p.index)):.0f}")
        print(f"{change:10s} n={n:3d} " + " | ".join(cells))


COUNTS = "crowd slider_rank infantry_rank holes zone free_king_rank vice_rank major_rank near_king space major_mobile"


def learn():
    """Does what one set of boards teaches about the later lead carry over to the other set?"""
    import statsmodels.api as sm

    d = pd.read_csv(HERE / "boards.csv.xz")
    sets = {}
    for source, g in d.groupby("source"):
        g = g.reset_index(drop=True)
        x = sm.add_constant(g[["static", "stm"]])
        y = g[["first", "second"]].mean(axis=1)
        rest = y - sm.OLS(y, x).fit().predict(x)
        both = g[["first", "second"]].sub(y - rest, axis=0)
        shared = np.cov(both.T)[0, 1]
        sets[source] = (g, x, y, rest, shared)
        print(f"{source}: {len(g)} boards, shared by both games beyond the static score: sd {shared**0.5:.0f}")
        for f in ("hanging", *COUNTS.split()):
            z = (g[f] - g[f].mean()) / g[f].std()
            fit = sm.OLS(y, x.assign(z=z)).fit(
                cov_type="cluster", cov_kwds={"groups": g.start.str.split("@").str[0].factorize()[0]}
            )
            print(f"  {f:15s} {fit.params.z:+.0f} points per sd (t {fit.tvalues.z:+.1f})")
    from sklearn.ensemble import GradientBoostingRegressor

    names = COUNTS.split()
    for a, b in (("fresh", "earlier"), ("earlier", "fresh")):
        trees = GradientBoostingRegressor(
            n_estimators=60, max_depth=2, learning_rate=0.05, subsample=0.5, random_state=0
        ).fit(sets[a][0][names], sets[a][3])
        guess, rest = trees.predict(sets[b][0][names]), sets[b][3]
        fit = sm.OLS(rest, sm.add_constant(guess)).fit(cov_type="HC1")
        share = np.cov(rest, guess)[0, 1] ** 2 / guess.var() / sets[b][4]
        print(
            f"fitted on {a}, tested on {b}: slope {fit.params.iloc[1]:.2f} ± {fit.bse.iloc[1]:.2f}, {100 * share:.0f}% of the shared part"
        )

    pilot(pd.concat([g.assign(rest=rest, shared=shared) for g, _, _, rest, shared in sets.values()], ignore_index=True))


def pilot(d):
    """Does the share explained on unseen games grow with the number of boards?"""
    import statsmodels.api as sm
    from sklearn.linear_model import RidgeCV
    from sklearn.model_selection import GroupKFold
    from sklearn.pipeline import make_pipeline
    from sklearn.preprocessing import StandardScaler

    names, games, rng = COUNTS.split(), d.start.str.split("@").str[0], np.random.default_rng(0)
    for size in (250, 500, 1000, len(d)):
        shares, guess = [], np.zeros(len(d))
        for _ in range(1 if size == len(d) else 6):
            for fit_on, test_on in GroupKFold(5).split(d, groups=games):
                if size < len(fit_on):
                    fit_on = rng.choice(fit_on, size, replace=False)
                model = make_pipeline(StandardScaler(), RidgeCV(alphas=np.logspace(0, 5, 30)))
                model.fit(d[names].iloc[fit_on], d.rest.iloc[fit_on])
                guess[test_on] = model.predict(d[names].iloc[test_on])
            shares.append(((d.rest**2).sum() - ((d.rest - guess) ** 2).sum()) / d.shared.sum())
        fit = sm.OLS(d.rest, sm.add_constant(guess)).fit(
            cov_type="cluster", cov_kwds={"groups": pd.factorize(games)[0]}
        )
        print(
            f"fitted on {min(size, int(0.8 * len(d)))} boards: {100 * np.mean(shares):.1f}% of the shared part, "
            f"slope {fit.params.iloc[1]:.2f} ± {fit.bse.iloc[1]:.2f}"
        )


SECTIONS = (
    lives,
    promotions,
    walkers,
    threats,
    branches,
    slow,
    regret,
    ready,
    leaf,
    screen,
    screen2,
    surgery,
    learn,
    matches,
)
if __name__ == "__main__":
    chosen = sys.argv[1:] or [s.__name__ for s in SECTIONS]
    for section in SECTIONS:
        if section.__name__ in chosen:
            print(f"\n== {section.__name__}: {section.__doc__.strip()}")
            section()
