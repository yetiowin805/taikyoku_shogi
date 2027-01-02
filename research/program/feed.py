"""What do the live policy_v6 and policy_v7 games say about each setting?

    git fetch origin codex/rolling-research:refs/remotes/origin/codex/rolling-research
    python3 research/program/feed.py                 every game so far
    python3 research/program/feed.py --since BATCH   only feed batches after this one (see latest.json)
    python3 research/program/feed.py --kits          only the games published before the feed
    python3 research/program/feed.py --leads         how often a lead at ply 200, 300 or 500 wins

Needs numpy. Reads the two policy_seven_20270101 snapshots and the rolling research branch.
Every number here comes from adaptive pairing, so it ranks questions and does not prove effects.
"""

import argparse
import collections
import io
import json
import lzma
import math
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "benchmarks" / "policy_seven_20270101"))

import kit  # noqa: E402 (found through the path above)

BRANCH = "origin/codex/rolling-research"
FOLDER = "benchmarks/rolling_research"
SCORE = {"BlackWins": 1.0, "Draw": 0.5, "WhiteWins": 0.0}
ELO = 400 / math.log(10)
# Prior standard deviations in Elo. Agents share their settings' effects and differ by a little more.
SETTING_SD = 150
AGENT_SD = 60
LEADS = (0, 300, 1000, 2000)


def show(path):
    command = ["git", "show", f"{BRANCH}:{FOLDER}/{path}"]
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True).stdout


def feed(since, whole=False):
    """All result metadata after `since`, or the available replays only when whole=True."""
    for line in show("history.jsonl").decode().splitlines():
        entry = json.loads(line)
        batch = entry["batch"]
        if since and batch <= since:
            continue
        if not whole and entry.get("results"):
            for row in show(entry["results"]).splitlines():
                yield json.loads(row)
            continue
        with lzma.open(io.BytesIO(show(batch)), "rt") as rows:
            for row in rows:
                record = json.loads(row)
                yield (record["meta"], record["game"]) if whole else record["meta"]


def facts(model):
    """The settings that differ between live policy_v6 and policy_v7 agents."""
    w = model["weights"]
    price = w.get("shitennou_price") or {}
    return {
        "safe promotions (Q)": bool(w["policy_v1"].get("safe_promotions")),
        "early stops (E)": bool(w["ready_capture"].get("early_stops")),
        "ready promotions": bool(w.get("ready_promotion")),
        "front line credit": bool(w.get("formation")),
        "Chariot Soldier +200": price.get("soldier", 0) / 200,
        "Shitennou 600 (S12)": bool(price.get("last")),
        "Shitennou spare -300 (L3)": price.get("spare", 0) / -300,
        "light capture credit": w["ready_capture"]["sweep"] == 0.55,
        "phase tables": bool(w.get("phase_table")),
        "quiet Shitennou mates": bool(w["policy_v1"].get("shitennou_mates")),
    }


def table(names, model_facts):
    return np.array([[float(v) for v in model_facts[n].values()] for n in names])


def fit(games, model_facts):
    """Logistic regression of results on setting differences, with shrunken agent effects."""
    names = sorted({g[side] for g in games for side in ("black", "white")})
    column = {n: i for i, n in enumerate(names)}
    x = table(names, model_facts)
    agents = np.eye(len(names))
    design = np.hstack([x, agents])
    diff = np.array([design[column[g["black"]]] - design[column[g["white"]]] for g in games])
    diff = np.hstack([diff, np.ones((len(games), 1))])
    y = np.array([SCORE[g["result"]] for g in games])
    sd = np.r_[np.full(x.shape[1], SETTING_SD), np.full(len(names), AGENT_SD), SETTING_SD] / ELO
    beta = np.zeros(diff.shape[1])
    for _ in range(50):
        p = 1 / (1 + np.exp(-diff @ beta))
        hessian = diff.T * (p * (1 - p)) @ diff + np.diag(sd**-2)
        beta += np.linalg.solve(hessian, diff.T @ (y - p) - beta * sd**-2)
    return beta * ELO, np.sqrt(np.diag(np.linalg.inv(hessian))) * ELO


def one_setting(games, model_facts):
    """Results between agents that differ in exactly one setting, the cleanest live comparison."""
    record = collections.defaultdict(lambda: collections.defaultdict(list))
    for g in games:
        black, white = model_facts[g["black"]], model_facts[g["white"]]
        changed = [k for k in black if black[k] != white[k]]
        if len(changed) == 1:
            score = SCORE[g["result"]]
            record[changed[0]][g["pair"]].append(score if black[changed[0]] > white[changed[0]] else 1 - score)
    return record


def generations(games, model_facts):
    """policy_v7 against policy_v6, one score a pairing, split by safe promotions."""
    for safe in (False, True):
        pairings = collections.defaultdict(list)
        for g in games:
            new, old, score = g["black"], g["white"], SCORE[g["result"]]
            if old.startswith("pol7_"):
                new, old, score = old, new, 1 - score
            if (new[:5], old[:5]) == ("pol7_", "pol6_") and model_facts[new]["safe promotions (Q)"] == safe:
                pairings[g["pair"]].append(score)
        if len(pairings) > 1:
            means = np.array([np.mean(s) for s in pairings.values()])
            error = means.std(ddof=1) / math.sqrt(len(means))
            label = "with" if safe else "without"
            print(f"v7 {label} Q against v6: {100 * means.mean():.0f}% ± {100 * error:.0f} over {len(means)} pairings")


def leads(since):
    """How often the side ahead goes on to win, which is what an adjudicated match assumes."""
    records = [] if since else [*kit.games(), *kit.update.games()]
    print("Replay analysis includes selected highlights. Use the complete results index for win rates.")
    records += feed(since, whole=True)
    records = [(m, g["moves"]) for m, g in records if {m["black"][:5], m["white"][:5]} <= {"pol6_", "pol7_"}]
    print(f"{len(records)} v6 and v7 games, median {np.median([len(m) for _, m in records]):.0f} plies")
    print(f"{'Ply':>4}{'Lead, points':>15}{'Games':>7}{'Leader scores':>15}")
    for ply in (200, 300, 500):
        bins = collections.defaultdict(list)
        for meta, moves in records:
            # One score from each side, so neither evaluator decides who is ahead.
            pair = [move.get("eval") for move in moves[ply - 2 : ply]]
            if len(moves) <= ply or None in pair or max(map(abs, pair)) >= 50_000:
                continue
            lead = sum(pair) / 2
            bins[sum(abs(lead) >= edge for edge in LEADS[1:])].append(
                SCORE[meta["result"]] if lead > 0 else 1 - SCORE[meta["result"]]
            )
        for i, scores in sorted(bins.items()):
            edge = f"{LEADS[i]}-{LEADS[i + 1]}" if i + 1 < len(LEADS) else f"{LEADS[i]}+"
            print(f"{ply:4}{edge:>15}{len(scores):7}{100 * np.mean(scores):14.0f}%")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--since", metavar="BATCH")
    parser.add_argument("--kits", action="store_true")
    parser.add_argument("--leads", action="store_true")
    args = parser.parse_args()
    if args.leads:
        leads(args.since)
        return
    if args.since and args.kits:
        parser.error("--since reads only the feed and --kits only the snapshots")
    games = {}
    if not args.since:
        games.update((g["slot"], g) for g in kit.index()["games"] + kit.update.index()["games"])
    if not args.kits:
        games.update((g["slot"], g) for g in feed(args.since))
        latest = json.loads(show("latest.json"))
        print(f"Feed: batch {latest['batch']}, {latest['completed']:,} games, next about {latest['estimated_utc']}")
        engines = collections.Counter(g["black_engine"][:8] for g in feed(args.since))
        print(f"Live engine {latest['engine'][:8]}. Games in the feed by engine: {dict(engines)}")
    model_facts = {
        name: facts(model)
        for name, model in kit.settings(include_update=True).items()
        if name.startswith(("pol6_", "pol7_"))
    }
    players = collections.Counter(g[side] for g in games.values() for side in ("black", "white"))
    unknown = sorted(n for n in players if n.startswith("pol") and n not in model_facts and n[3] >= "6")
    if unknown:
        print("Left out, settings not published:", ", ".join(unknown))
    known = [g for g in games.values() if g["black"] in model_facts and g["white"] in model_facts]
    pairs = len({g["pair"] for g in known})
    print(f"{len(games)} games read, {len(known)} between known v6 and v7 agents in {pairs} pairings\n")
    if not known:
        return
    effect, error = fit(known, model_facts)
    direct = one_setting(known, model_facts)
    print(f"{'Setting':28}{'Elo, all games':>17}   Agents differing only in this setting")
    for i, name in enumerate(next(iter(model_facts.values()))):
        pairings = [sum(s) / len(s) for s in direct[name].values()]
        count = sum(map(len, direct[name].values()))
        only = (
            f"{100 * sum(pairings) / len(pairings):.0f}% over {len(pairings)} pairings, {count} games"
            if pairings
            else "none"
        )
        print(f"{name:28}{effect[i]:+9.0f} ± {error[i]:3.0f}    {only}")
    print(f"{'Playing Black':28}{effect[-1]:+9.0f} ± {error[-1]:3.0f}\n")
    generations(known, model_facts)


if __name__ == "__main__":
    main()
