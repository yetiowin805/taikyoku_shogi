"""Rebuild every table of the report from the files beside this script. Needs numpy and pandas."""

import json
import lzma
import sys
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_four_20261231"))
import kit  # noqa: E402  The path above has to be set first.

INDEX = {game["slot"]: game for game in kit.index()["games"]}
MAJORS = [
    "Shitennou",
    "ChariotSoldier",
    "HookMover",
    "Capricorn",
    "GreatGeneral",
    "ViceGeneral",
    "FreeKing",
    "Tengu",
    "Peacock",
    "RainDemon",
    "FlyingCrocodile",
    "GreatEagle",
]


def rows(name):
    with lzma.open(HERE / name, "rt") as source:
        return [json.loads(line) for line in source]


def mean(values):
    x = np.asarray(values, dtype=float)
    return f"{100 * x.mean():.1f} ± {100 * x.std(ddof=1) / len(x) ** 0.5:.1f}"


def fit(x, y, groups):
    """Logistic regression for scores of 0, 0.5 and 1. Errors are clustered by game."""
    beta = np.zeros(x.shape[1])
    ridge = 1e-6 * np.eye(x.shape[1])
    for _ in range(40):
        p = 1 / (1 + np.exp(-x @ beta))
        hessian = (x * (p * (1 - p))[:, None]).T @ x + ridge
        step = np.linalg.solve(hessian, x.T @ (y - p) - ridge @ beta)
        beta += step
        if abs(step).max() < 1e-8:
            break
    _, codes = np.unique(groups, return_inverse=True)
    scores = np.zeros((codes.max() + 1, x.shape[1]))
    np.add.at(scores, codes, x * (y - p)[:, None])
    inverse = np.linalg.inv(hessian)
    return beta, np.sqrt(np.diag(inverse @ (scores.T @ scores) @ inverse))


def panel():
    sides = pd.read_csv(HERE / "value.csv.xz")
    black = sides[sides.side == 0].reset_index(drop=True)
    white = sides[sides.side == 1].reset_index(drop=True)
    assert (black.slot == white.slot).all() and (black.turn == white.turn).all()
    return black, white


def regression(black, white, label):
    keep = (black.lead.abs() < 4000) & (black.turns - black.turn > 20) & (black.turn >= 100)
    b, w = black[keep], white[keep]
    last = {"b": (b.royals == 1).astype(int), "w": (w.royals == 1).astype(int)}
    x = {"lead": b.lead / 1000, "tempo": b.to_move * 2 - 1}
    if b.old.nunique() > 1:
        x["lead, old games"] = x["lead"] * b.old
    x["spare royal"] = last["w"] - last["b"]
    for kind in MAJORS:
        x[kind] = b[kind] - w[kind]
    for kind in ("Shitennou", "ChariotSoldier", "HookMover", "Tengu", "FreeKing", "GreatGeneral"):
        x[f"{kind}, enemy on last royal"] = b[kind] * last["w"] - w[kind] * last["b"]
    x = pd.DataFrame(x).astype(float)
    y = b.result.map({"BlackWins": 1.0, "WhiteWins": 0.0}).fillna(0.5).to_numpy()
    beta, error = fit(x.to_numpy(), y, b.slot.to_numpy())
    slope = beta[0] + (beta[2] / 2 if "lead, old games" in x else 0)
    print(f"\nRegression, {label}: {len(y)} positions, {b.slot.nunique()} games. Points beyond the price.")
    for name, value, err in zip(x.columns, beta, error, strict=True):
        if "last" in name or name in ("Shitennou", "ChariotSoldier"):
            print(f"  {name:36s}{1000 * value / slope:7.0f} ± {1000 * err / slope:.0f}")


def promotions():
    events = [r for r in rows("promotions.jsonl.xz") if r["surv"] and abs(r["static"]) < 3000]
    rng = np.random.default_rng(1)

    def extra(static, score):
        low, high = -6000.0, 6000.0
        for _ in range(30):
            middle = (low + high) / 2
            if np.mean(1 / (1 + np.exp(-(static + middle) / 1000))) < score.mean():
                low = middle
            else:
                high = middle
        return low

    print("\nChariot Soldier promotions, static lead within 3,000. Points beyond the pre-move static score.")
    for split in ("study", "holdout", "all"):
        for royals in (1, 2):
            for kept in (False, True):
                chosen = [
                    r
                    for r in events
                    if r["royals"] == royals
                    and split in ("all", r["split"])
                    and not (kept and r["gone"] and r["gone"] - r["ply"] <= 2)
                ]
                games = defaultdict(list)
                for i, r in enumerate(chosen):
                    games[r["slot"]].append(i)
                static = np.array([r["static"] for r in chosen], dtype=float)
                score = np.array([r["win"] for r in chosen], dtype=float)
                groups = list(games.values())
                draws = []
                for _ in range(200):
                    pick = np.concatenate([groups[i] for i in rng.integers(len(groups), size=len(groups))])
                    draws.append(extra(static[pick], score[pick]))
                print(
                    f"  {split:8s}enemy royals {royals}, {'survives 2 plies' if kept else 'all':17s}"
                    f"n {len(chosen):4d}  score {score.mean():.3f}  extra {extra(static, score):6.0f} ± {np.std(draws):.0f}"
                )
    for royals in (1, 2):
        chosen = [r for r in rows("promotions.jsonl.xz") if r["royals"] == royals]
        ends = sum(r["fin"] for r in chosen)
        print(
            f"  all leads, enemy royals {royals}: {ends} of {len(chosen)} promoted pieces later made the winning move"
        )


def removal():
    pairs = defaultdict(dict)
    for r in rows("removal.jsonl.xz"):
        pairs[r["slot"], r["turn"], r["black"]]["without" if r["drop"] else "with"] = r
    print("\nRemoving the Shitennou, points per hundred games for its owner")
    for split in ("study", "holdout", "all"):
        for royals in (1, 2):
            games = defaultdict(list)
            both = [
                (key, pair)
                for key, pair in pairs.items()
                if len(pair) == 2
                and pair["with"]["royals"] == royals
                and (split == "all" or INDEX[int(key[0][4:])]["split"] == split)
            ]
            for key, pair in both:
                difference = pair["with"]["score"] - pair["without"]["score"]
                games[INDEX[int(key[0][4:])]["pair"]].append(difference)
            count = Counter((name, r["score"] == 1) for _, p in both for name, r in p.items() if r["reason"] == "royal")
            score = {name: np.mean([p[name]["score"] for _, p in both]) for name in ("with", "without")}
            print(
                f"  {split:8s}enemy royals {royals}: {mean([np.mean(v) for v in games.values()])} "
                f"({len(both)} positions, {len(games)} opening pairs), score {score['with']:.3f} with, "
                f"{score['without']:.3f} without, royals taken/lost with {count['with', True]}/{count['with', False]}, "
                f"without {count['without', True]}/{count['without', False]}"
            )


def matches():
    print("\nMatches against the policy_v5 leader with mates on")
    groups = defaultdict(lambda: defaultdict(list))
    plain = defaultdict(list)
    for r in rows("matches.jsonl.xz"):
        groups[r["match"]][r["slot"], r["turn"]].append(r["score"])
        plain[r["match"]].append(r)
    for name, starts in groups.items():
        games = plain[name]
        royal = Counter(r["score"] for r in games if r["reason"] == "royal")
        capped = [r["lead"] for r in games if r["reason"] == "cap"]
        print(
            f"  {name:42s}{mean([np.mean(v) for v in starts.values() if len(v) == 2])} over "
            f"{sum(len(v) == 2 for v in starts.values())} starts, last royals taken/lost {royal[1]}/{royal[0]}, "
            f"capped {len(capped)} of {len(games)}, median lead there {np.median(capped):.0f}"
        )

    later = {(r["slot"], r["turn"], r["black"]): r for r in rows("continued.jsonl.xz")}
    starts = defaultdict(list)
    ends = Counter()
    for r in plain["+600 / -300"]:
        key = (r["slot"], r["turn"], r["black"])
        final = later[key] if r["reason"] == "cap" else r
        starts[key[:2]].append(final["score"])
        ends[final["reason"], final["score"]] += final["reason"] == "royal"
    print(
        f"  +600 / -300 with its {len(later)} capped games continued by the parent on both sides: "
        f"{mean([np.mean(v) for v in starts.values()])}, last royals taken/lost {ends['royal', 1]}/{ends['royal', 0]}, "
        f"still capped {sum(r['reason'] == 'cap' for r in later.values())}. "
        f"The continued games: {mean([r['score'] for r in later.values()])}, scored on material before: "
        f"{mean([r['score'] for r in plain['+600 / -300'] if r['reason'] == 'cap'])}"
    )


def mates():
    found = rows("mates.jsonl.xz")
    games = {r["slot"]: r for r in found if "asked" in r}
    asked = sum(r["asked"] for r in games.values())
    solved = [r for r in found if r.get("mate")]
    open_ = sum("at" in r and not r["mate"] for r in found)
    print(f"\nChecking lines up to 7 plies, 1,500 nodes: {len(games)} games, {asked} positions, {open_} unresolved")

    def own(r, key):
        return (1 if r["black"] else -1) * (r[key] or 0)

    hidden = [r for r in solved if own(r, "eval") < 500_000]
    print("  mates by length:", sorted(Counter(r["mate"] for r in solved).items()))
    print("  not seen by the mover:", sorted(Counter(r["mate"] for r in hidden).items()))
    sides = defaultdict(list)
    for r in hidden:
        sides[r["slot"], r["black"]].append(r)
    outcome = Counter()
    contested = Counter()
    for group in sides.values():
        r = group[0]
        won = r["result"] == ("BlackWins" if r["black"] else "WhiteWins")
        result = "won" if won else "drew" if "Draw" in r["result"] else "lost"
        outcome[result] += 1
        if min(own(x, "static") for x in group) < 1500:
            contested[result] += 1
    print(f"  sides with an unseen mate: {dict(outcome)}, of which led by under 1,500 at one: {dict(contested)}")
    winners = defaultdict(dict)
    for r in solved:
        if r["result"] == ("BlackWins" if r["black"] else "WhiteWins"):
            winners[r["slot"]][r["turns"] - r["turn"]] = r["mate"]
    first = []
    decisive = [s for s, r in games.items() if INDEX[int(s)]["result"] != "Draw"]
    for slot in decisive:
        # Walk back from the winning move while every winner's turn still had a proven checking line.
        left, best = 3, 0
        while left in winners.get(slot, {}):
            best, left = left, left + 2
        first.append(best)
    print(f"  {len(decisive)} decisive games. Plies before the end at which an unbroken checking line begins:")
    print("   ", sorted(Counter(first).items()))


def after_the_promotion():
    chosen = [r for r in rows("promotions.jsonl.xz") if r["surv"]]
    print("\nHow long a new Shitennou lives, and the owner's score with the static lead within 3,000")
    for royals in (1, 2):
        some = [r for r in chosen if r["royals"] == royals]
        for r in some:
            r["life"] = r["gone"] - r["ply"] if r["gone"] else np.inf
        at_once = sum(r["life"] == 1 for r in some)
        print(f"  enemy royals {royals}: {at_once} of {len(some)} taken by the next move")
        for label, low, high in (("next move", 1, 1), ("2 to 20 plies", 2, 20), ("later or never", 21, np.inf)):
            part = [r for r in some if low <= r["life"] <= high and abs(r["static"]) < 3000]
            print(
                f"    taken {label:15s}{len(part):4d}  owner {mean([r['win'] for r in part])}  "
                f"static {np.mean([r['static'] for r in part]):5.0f}  made the winning move {sum(r['fin'] for r in part)}"
            )
    asked = defaultdict(dict)
    for r in rows("wasted.jsonl.xz"):
        asked[r["slot"], r["turn"]][r["agent"]] = r
    print(f"  {len(asked)} promotions taken at once against one royal, 700 ms a search")
    for agent in ("parent", "price"):
        print(f"    {agent} repeats {sum(a[agent]['move'] == a[agent]['played'] for a in asked.values())}")
    changed = [a for a in asked.values() if a["parent"]["move"] != a["keep"]["move"]]
    cost = np.median([a["parent"]["score"] - a["keep"]["score"] for a in changed])
    print(f"    keeping the Chariot Soldier changes {len(changed)} moves at a median cost of {cost:.0f} points")

    held = defaultdict(lambda: defaultdict(list))
    for r in rows("holds.jsonl.xz"):
        when = "before the promotion" if r["after"] < 0 else "the reply" if r["after"] == 1 else "later"
        for key in (when, "all"):
            held[r["agent"]][key].append(r)
    print("  Last turns that could still be held, 1 s a search")
    for agent, parts in held.items():
        text = ", ".join(f"{k} {sum(r['holds'] for r in v)}/{len(v)}" for k, v in parts.items())
        lost = sum(bool(r["lost"]) for r in parts["all"])
        print(f"    {agent:12s}{text}; called lost {lost}")


def perpetuals():
    drawn = rows("draws.jsonl.xz")
    chased = [r for r in drawn if r["typ"] == "perpetual on royal"]
    print(f"\n{len(drawn)} draws: {Counter(r['typ'] for r in drawn)}")
    print("  who checks:", Counter(tuple(sorted(set(r["checker"]))) for r in chased))
    leads = sorted((r["lead"] for r in chased), reverse=True)
    lost = sum(1 / (1 + np.exp(-lead / 1400)) - 0.5 for lead in leads)
    print(f"  leads thrown away {leads}")
    print(f"  worth {lost:.1f} points in all, {100 * lost / len(INDEX) / 2:.2f} per 100 games of one side")
    for name in ("perpetuals everywhere, from perpetuals", "perpetuals near the root, from perpetuals"):
        games = defaultdict(lambda: defaultdict(list))
        for r in rows("matches.jsonl.xz"):
            if r["match"] == name:
                games["both"][r["slot"]].append(r["score"])
                games[r["role"]][r["slot"]].append(r["score"])
        text = ", ".join(f"{k} {mean([np.mean(x) for x in v.values()])}" for k, v in games.items())
        print(f"  {name}: {text}, over {len(games['both'])} games of origin")


if __name__ == "__main__":
    black, white = panel()
    split = black.slot.map(lambda s: INDEX[s]["split"] if s in INDEX else "")
    regression(black, white, "all games")
    for label, keep in (
        ("1,322 earlier games", black.old == 1),
        ("study and example games", split.isin(["study", "example"])),
        ("holdout games", split == "holdout"),
    ):
        regression(black[keep].reset_index(drop=True), white[keep].reset_index(drop=True), label)
    promotions()
    after_the_promotion()
    removal()
    matches()
    perpetuals()
    mates()
