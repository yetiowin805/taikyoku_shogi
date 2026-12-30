#!/usr/bin/env python3
"""Tables of the search-control study, recomputed from results/. Needs Python 3.10+ and numpy.

python3 control_tables.py TABLE [--cap 300] [--games PATH]
"""

import argparse
import collections
import json
import lzma
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
GAMES = HERE.parent / "search_control_20261229" / "games.jsonl.xz"
OLDER_GAMES = HERE.parent / "eval_handoff_20261229" / "corrected.jsonl.xz"


def rows(name):
    with lzma.open(HERE / "results" / f"{name}.jsonl.xz", "rt") as f:
        yield from map(json.loads, f)


def key(r):
    return r["game"], r["ply"]


def judged(*names):
    """(game, ply) -> candidate -> judge -> depth -> value for the player who chose it (None = it won)."""
    out = collections.defaultdict(dict)
    for name in names:
        for r in rows(name):
            values = None if r.get("won") else {i[0]: -i[1] for i in r["its"]}
            out[key(r)].setdefault(r["cand"], {})[r["v"]] = values
    return out


def compare(candidates, moves, judge):
    """Values of `moves` at the deepest iteration this judge completed for all of them, or None."""
    if any(judge not in candidates.get(m, {}) for m in moves):
        return None
    live = [set(candidates[m][judge]) for m in moves if candidates[m][judge] is not None]
    common = set.intersection(*live) if live else set()
    if live and not common:
        return None
    return {m: 20000 if candidates[m][judge] is None else candidates[m][judge][max(common)] for m in moves}


def clip(x, cap):
    return max(-cap, min(cap, x))


def bootstrap(values, games, seed=1, n=4000):
    """95% interval of the mean when whole games are resampled."""
    groups = collections.defaultdict(list)
    for v, g in zip(values, games, strict=True):
        groups[g].append(v)
    total = np.array([sum(v) for v in groups.values()])
    count = np.array([len(v) for v in groups.values()])
    pick = np.random.RandomState(seed).randint(len(total), size=(n, len(total)))
    means = total[pick].sum(1) / count[pick].sum(1)
    return np.percentile(means, 2.5), np.percentile(means, 97.5)


def contest(title, runs, judges, base, cap):
    """Mean judged gain of every version's move over the move `base` chose in the same position."""
    names = list(next(iter(runs.values())))
    table = {n: collections.defaultdict(list) for n in names}
    games = []
    kinds = sorted({v for c in judges.values() for x in c.values() for v in x})
    for k, d in runs.items():
        moves = {n: d[n]["move"] for n in names}
        value = {j: None for j in kinds}
        if len(set(moves.values())) > 1:
            value = {j: compare(judges.get(k, {}), set(moves.values()), j) for j in kinds}
            if None in value.values():
                continue
        games.append(k[0])
        for n in names:
            gain = [0 if value[j] is None else clip(value[j][moves[n]] - value[j][moves[base]], cap) for j in kinds]
            table[n]["gain"].append(np.mean(gain))
            table[n]["changed"].append(moves[n] != moves[base])
            for j, g in zip(kinds, gain, strict=True):
                table[n][j].append(g)
            for f in ("depth", "nodes", "cpu"):
                table[n][f].append(d[n][f])
    print(f"\n{title}: {len(games)} of {len(runs)} positions, {len(set(games))} games, differences capped at {cap}")
    print(f"{'version':10s} depth  k-nodes  CPU ms  changed  better/worse  gain [95% interval]    " + "  ".join(kinds))
    for n in names:
        t = table[n]
        lo, hi = bootstrap(t["gain"], games)
        g = np.array(t["gain"])
        print(
            f"{n:10s} {np.mean(t['depth']):5.2f}  {np.mean(t['nodes']) / 1e3:7.0f}  {np.mean(t['cpu']):6.0f}  {np.mean(t['changed']):7.0%}"
            f"  {(g > 15).sum():6d}/{(g < -15).sum():<5d}  {g.mean():+5.1f} [{lo:+5.1f}, {hi:+5.1f}]   "
            + "  ".join(f"{np.mean(t[j]):+6.1f}" for j in kinds)
        )


def equal(a):
    """Decisions at the same clock, compared through longer searches of the resulting positions."""
    for split in ("dev", "hold"):
        runs = collections.defaultdict(dict)
        for r in rows(f"{split}_equal"):
            runs[key(r)][r["v"]] = r
        contest(split, runs, judged(f"{split}_equal_judge"), "base", a.cap)


def pooled(a):
    """The two switches tested on both splits, together and by turn."""
    data = collections.defaultdict(list)
    for split in ("dev", "hold"):
        runs = collections.defaultdict(dict)
        for r in rows(f"{split}_equal"):
            runs[key(r)][r["v"]] = r
        judges = judged(f"{split}_equal_judge")
        for k, d in runs.items():
            for v, old, new in (
                ("nq", "base", "nq"),
                ("nqall", "base", "nqall"),
                ("nqall over fp12r", "fp12r", "nqall"),
            ):
                if old not in d:
                    continue
                gain = gained(judges.get(k, {}), d[old]["move"], d[new]["move"], ("J_full", "J_mat"), a.cap)
                if gain is not None:
                    data[v].append((*k, gain))
    for v, x in data.items():
        for name, low, high in (("all", 0, 9999), ("turns 1-99", 0, 100), ("100-399", 100, 400), ("400+", 400, 9999)):
            y = [i for i in x if low <= i[1] < high]
            g = [i[2] for i in y]
            lo, hi = bootstrap(g, [i[0] for i in y])
            print(f"{v:16s} {name:10s} {len(y):3d} positions  {np.mean(g):+5.1f} [{lo:+5.1f}, {hi:+5.1f}]")


def gained(judges, old, new, kinds, cap):
    """Judged value of choosing `new` over `old`, or None if a judge is missing."""
    if old == new:
        return 0.0
    value = [compare(judges, {old, new}, j) for j in kinds]
    if None in value:
        return None
    return float(np.mean([clip(v[new] - v[old], cap) for v in value]))


def iterations(a):
    """What each further iteration is worth, and where the policy agents spend their clock."""
    steps = collections.defaultdict(list)
    for split, long_run, judge_file in (
        ("dev", "dev_long", "dev_long_judge"),
        ("hold", "hold_long", "hold_equal_judge"),
    ):
        judges = judged(judge_file)
        kinds = sorted({v for c in judges.values() for x in c.values() for v in x})
        for r in rows(long_run):
            for old, new in zip(r["its"], r["its"][1:], strict=False):
                gain = gained(judges.get(key(r), {}), old[2], new[2], kinds, a.cap)
                if old[0] >= 2 and gain is not None:
                    steps[old[0]].append((r["game"], split, gain, (new[4] - old[4]) / 1e6))
    print("iterations that finished within 6 s, both splits together")
    for d, x in sorted(steps.items()):
        if len(x) < 20:
            continue
        gain = np.array([i[2] for i in x])
        time = np.array([i[3] for i in x])
        lo, hi = bootstrap(gain, [i[0] for i in x])
        parts = "  ".join(f"{s} {np.mean([i[2] for i in x if i[1] == s]):+5.1f}" for s in ("dev", "hold"))
        print(
            f"  depth {d} to {d + 1}: {len(x)} positions, gain {gain.mean():+5.1f} [{lo:+5.1f}, {hi:+5.1f}] ({parts}),"
            f" mean {time.mean():.2f} s, {gain.sum() / time.sum():+5.1f} points a second"
        )
    spent = collections.Counter()
    lost = collections.Counter()
    with lzma.open(a.games, "rt") as f:
        for g in map(json.loads, f):
            for m in g["moves"]:
                if not g[m["color"].lower()]["model"].startswith("pol"):
                    continue
                before = 0
                for d, t in enumerate(m.get("iteration_timings") or [], 1):
                    (spent if t["completed"] else lost)[min(d, 7)] += t["elapsed_us"] - before
                    before = t["elapsed_us"]
    total = sum(spent.values()) + sum(lost.values())
    print("share of the policy agents' clock in the timed games, by iteration")
    for d in range(1, 8):
        print(f"  {d}{'+' if d == 7 else ' '} finished {spent[d] / total:5.1%}  abandoned {lost[d] / total:5.1%}")


def regrets(a):
    """How often does a 6 s search beat today's clock by 50 points, and does stopping shallow predict it?"""
    for split, long_run, judge_file in (
        ("dev", "dev_long", "dev_long_judge"),
        ("hold", "hold_long", "hold_equal_judge"),
    ):
        judges = judged(judge_file)
        kinds = sorted({v for c in judges.values() for x in c.values() for v in x})
        data = []
        for r in rows(long_run):
            its = [(i[0], i[1], i[2], i[4] / 1e6) for i in r["its"]]
            i, _ = floor_rule(its, 0, 1.6, 7.0, 1.6, 1, True)
            gain = gained(judges.get(key(r), {}), its[i][2], its[-1][2], kinds, a.cap)
            if gain is not None:
                data.append((its[i][0] <= 3, gain))
        shallow = np.array([x[0] for x in data])
        gain = np.array([x[1] for x in data])
        lost = np.maximum(gain, 0)
        print(
            f"{split}: {len(gain)} positions; the longer search is 50+ better in {np.mean(gain >= 50):.1%}, 50+ worse in {np.mean(gain <= -50):.1%}"
        )
        for name, on in (("stopped at depth 3 or less", shallow), ("deeper", ~shallow)):
            print(
                f"  {name}: {on.sum()} positions, 50+ better in {np.mean(gain[on] >= 50):.1%}, holding {lost[on].sum() / lost.sum():.0%} of the loss"
            )
        print(f"  the worst tenth holds {np.sort(lost)[-(len(lost) // 10) :].sum() / lost.sum():.0%} of the loss")


def danger(a):
    """The loser's last six moves before each forced win in the timed games: who steps into the loss?"""
    runs = collections.defaultdict(dict)
    for r in rows("danger"):
        runs[key(r)][r["v"]] = r
    lost = collections.defaultdict(dict)
    for r in rows("danger_judge"):
        # The judge moves for the winner, so a score near the mate value is a forced loss.
        seen = bool(r.get("won")) or max(i[1] for i in r["its"]) >= 20000
        lost[key(r)][r["cand"]] = lost[key(r)].get(r["cand"], False) or seen
    runs = {k: d for k, d in runs.items() if all(x["move"] in lost[k] for x in d.values())}
    names = list(next(iter(runs.values())))
    fate = {n: np.array([lost[k][d[n]["move"]] for k, d in runs.items()], float) for n in names}
    games = [k[0] for k in runs]
    every = np.min([fate[n] for n in names], axis=0) > 0
    print(f"{len(games)} positions, {len(set(games))} games; every version steps into a loss in {every.sum()}")
    unaware = decided = 0
    for path in (OLDER_GAMES, a.games):
        with lzma.open(path, "rt") as f:
            for g in map(json.loads, f):
                if g["result"] == "Draw":
                    continue
                m = g["moves"]
                sign = 1 if m[-1]["color"] == "Black" else -1
                first = len(m) - 1
                while first >= 2 and sign * m[first - 2]["eval"] >= 20000:
                    first -= 2
                decided += 1
                unaware += -sign * m[first - 1]["eval"] > -1000
    print(
        f"{unaware} of {decided} losers scored themselves above -1,000 on their last move before the winner saw a forced win"
    )
    for n in names:
        extra = fate[n] - fate["base"]
        lo, hi = bootstrap(extra, games)
        seen = sum(d[n]["score"] <= -20000 for d in runs.values())
        print(
            f"  {n:7s} into a forced loss {fate[n].mean():.1%}, of which it saw {seen}; against base {extra.mean():+.1%} [{lo:+.1%}, {hi:+.1%}],"
            f" {(extra > 0).sum()} new and {(extra < 0).sum()} avoided; depth {np.mean([d[n]['depth'] for d in runs.values()]):.2f}"
        )


def check_extension(a):
    """Last 13 turns of the leader before four perpetual draws, with and without counting forced escapes as a ply."""
    runs = collections.defaultdict(dict)
    for r in rows("check_extension"):
        runs[key(r)][r["v"]] = r
    for v in ("base", "chk"):
        print(f"{v:5s} mean depth {np.mean([d[v]['depth'] for d in runs.values()]):.2f} over {len(runs)} positions")
    for game in sorted({k[0] for k in runs}):
        seen = {
            v: min([k[1] for k, d in runs.items() if k[0] == game and d[v]["score"] == 0], default=None)
            for v in ("base", "chk")
        }
        print(f"  {game}: first draw score at ply {seen['base']} -> {seen['chk']}")


def early(a):
    """The odd/even switches at the same clock, turns 6-60, for the policy agent and its parent."""
    judges = judged("early_equal_judge")
    for family, base in (("Full60H", "base"), ("parent", "p_base")):
        for split in ("dev", "hold", "dev + hold"):
            runs = collections.defaultdict(dict)
            for r in rows("early_equal"):
                if r["split"] in split and r["v"].startswith("p_") == (family == "parent"):
                    runs[key(r)][r["v"]] = r
            contest(f"{family}, {split}", runs, judges, base, a.cap)


def production(its):
    return floor_rule(its, 0, 1.18, 2.8, 1.18, 1, True)


def floor_rule(its, depth, low, hard, high, scale=1, one_extension=False):
    """Iteration kept and seconds spent. `low` applies while fewer than `depth` iterations are done."""
    i = 0
    extended = False
    while i + 1 < len(its):
        done, now = its[i][0], its[i][3]
        last = now - (its[i - 1][3] if i else 0)
        admit = (low if done < depth else high) * scale
        if extended or now + 3 * last > admit:
            break
        extended = one_extension and now + 3 * last > scale
        stop = (hard if done < depth else 2.8) * scale
        if its[i + 1][3] > stop:
            return i, stop
        i += 1
    return i, its[i][3]


def fixed(its, depth):
    i = max(j for j, x in enumerate(its) if x[0] <= depth)
    return i, its[i][3]


def fixed_depth(a):
    """CPU time to finish depth 3 and depth 4 against the unswitched engine, and how often the move is the same."""
    runs = collections.defaultdict(dict)
    for r in rows("fixed_depth"):
        runs[key(r)][r["v"]] = {i[0]: i for i in r["its"]}
    names = [n for n in next(iter(runs.values())) if n != "base"]
    for depth in (3, 4):
        print(f"depth {depth}")
        for n in names:
            pair = [(d["base"][depth], d[n][depth]) for d in runs.values() if depth in d["base"] and depth in d[n]]
            ratio = np.exp(np.mean([np.log(y[4] / x[4]) for x, y in pair]))
            total = sum(y[4] for _, y in pair) / sum(x[4] for x, _ in pair)
            nodes = np.exp(np.mean([np.log(y[3] / x[3]) for x, y in pair]))
            same = np.mean([x[2] == y[2] for x, y in pair])
            print(
                f"  {n:6s} {len(pair)} positions, total time x{total:.2f}, typical x{ratio:.2f}, typical nodes x{nodes:.2f}, same move {same:.0%}"
            )


def clockrule(a):
    """Replay clock rules over 6 s searches; every move an iteration preferred was judged."""
    rules = {
        "production with 60 s in the bank": lambda i: floor_rule(i, 0, 1.6, 7.0, 1.6, 1, True),
        "production with 18 s in the bank": production,
        "production, twice the time": lambda i: floor_rule(i, 0, 1.18, 2.8, 1.18, 2, True),
        "production, three times the time": lambda i: floor_rule(i, 0, 1.18, 2.8, 1.18, 3, True),
        "floor 4: up to 2.5 s below, 0.9 s after": lambda i: floor_rule(i, 4, 2.5, 5.9, 0.9),
        "floor 4: up to 4.0 s below, 0.7 s after": lambda i: floor_rule(i, 4, 4.0, 5.9, 0.7),
        "floor 4: up to 5.9 s below, 0.5 s after": lambda i: floor_rule(i, 4, 5.9, 5.9, 0.5),
        "floor 3: up to 5.9 s below, 0.7 s after": lambda i: floor_rule(i, 3, 5.9, 5.9, 0.7),
        "always depth 3": lambda i: fixed(i, 3),
        "always depth 4": lambda i: fixed(i, 4),
    }
    for split, long_run, judge_files in (
        ("dev", "dev_long", ["dev_long_judge"]),
        ("hold", "hold_long", ["hold_equal_judge"]),
    ):
        judges = judged(*judge_files)
        kinds = sorted({v for c in judges.values() for x in c.values() for v in x})
        for chosen in [[j] for j in kinds] + [kinds]:
            data = []
            for r in rows(long_run):
                its = [(i[0], i[1], i[2], i[4] / 1e6) for i in r["its"]]
                moves = {i[2] for i in its if i[0] >= 2} or {its[-1][2]}
                loss = dict.fromkeys(moves, 0.0)
                if len(moves) > 1:
                    value = [compare(judges.get(key(r), {}), moves, j) for j in chosen]
                    if None in value:
                        continue
                    loss = {m: np.mean([clip(v[its[-1][2]] - v[m], a.cap) for v in value]) for m in moves}
                data.append((r["game"], its, loss))
            print(
                f"\n{split}: {len(data)} positions, judge {'+'.join(chosen)}; loss against the 6 s search's final move"
            )
            first = None
            for name, rule in rules.items():
                picks = [(rule(its), its, loss) for _, its, loss in data]
                cost = np.array([loss.get(its[i][2], 0.0) for (i, _), its, loss in picks])
                spent = np.array([t for (_, t), _, _ in picks])
                depth = np.array([its[i][0] for (i, _), its, _ in picks])
                first = cost if first is None else first
                lo, hi = bootstrap(first - cost, [g for g, _, _ in data])
                print(
                    f"{name:42s} {spent.mean():4.2f} s  depth {depth.mean():.2f}  below 3: {np.mean(depth <= 2):4.0%}"
                    f"  loss {cost.mean():5.1f}  saved {(first - cost).mean():+5.1f} [{lo:+5.1f}, {hi:+5.1f}]"
                )


def clock(a):
    """Unspent bank and abandoned iterations in the timed games of PR #358."""
    with lzma.open(a.games, "rt") as f:
        games = [json.loads(line) for line in f]
    sides = []
    moves = []
    for g in games:
        for color in ("Black", "White"):
            model = g[color.lower()]["model"]
            bank, low, spent, lost, count = 60.0, 60.0, 0.0, 0.0, 0
            for m in g["moves"]:
                t = m.get("iteration_timings")
                if m["color"] != color or not t:
                    continue
                used = t[-1]["elapsed_us"] / 1e6
                bank += 1 - used
                low = min(low, bank)
                spent += used
                count += 1
                if not t[-1]["completed"]:
                    lost += used - (t[-2]["elapsed_us"] / 1e6 if len(t) > 1 else 0)
                moves.append(
                    (model.startswith("pol"), g["game_id"], used * 1e6 / max(1, m["nodes"]), m["completed_depth"], used)
                )
            if count:
                sides.append((model.startswith("pol"), spent / count, lost / spent, low, bank))
    for policy in (True, False):
        s = [x[1:] for x in sides if x[0] == policy]
        m = [x[1:] for x in moves if x[0] == policy]
        typical = np.median([x[1] for x in m])
        print(f"{'policy agents' if policy else 'other agents'}: {len(s)} sides, {len(m)} moves")
        print(
            f"  seconds a move {np.mean([x[0] for x in s]):.2f}, in abandoned iterations {np.mean([x[1] for x in s]):.0%}"
        )
        print(
            f"  seconds left: median lowest point {np.median([x[2] for x in s]):.0f}, median at the end {np.median([x[3] for x in s]):.0f}"
        )
        for d in range(2, 8):
            x = [x[3] for x in m if x[2] == d]
            print(
                f"  completed depth {d}: {len(x) / len(m):5.1%} of moves, median {np.median(x):.2f} s, mean {np.mean(x):.2f} s"
            )
        stuck = [x for x in m if x[2] <= 2]
        dear = sum(x[1] > 2 * typical for x in stuck)
        print(f"  {dear} of the {len(stuck)} moves that stopped at depth 1-2 cost over 2x the median time per node")
        for times in (2, 5):
            slow = [x for x in m if x[1] > times * typical]
            print(
                f"  moves above {times}x the median time per node: {len(slow) / len(m):.1%} in {len({x[0] for x in slow})} games,"
                f" depth {np.mean([x[2] for x in slow]):.2f} against {np.mean([x[2] for x in m]):.2f} overall"
            )


def evasions(a):
    """The same clock with and without the in-check filter, on slow and ordinary moves of the timed games."""
    kinds = {
        "slow": "over 5x the median time per node in the game",
        "ordinary": "all other moves",
        "slot20429": "the leader under repeated checks, 60 s in the bank",
    }
    for name, what in kinds.items():
        runs = collections.defaultdict(dict)
        for r in rows(f"evasions_{name}"):
            runs[key(r)][r["v"]] = r
        runs = [d for d in runs.values() if len(d) == 2]
        print(f"{name} ({what}): {len(runs)} positions")
        for v in ("base", "ev"):
            share = np.array([d[v]["ev"][1] / d[v]["cpu"] for d in runs])
            depth = np.array([d[v]["depth"] for d in runs])
            nodes = np.mean([d[v]["nodes"] / d[v]["cpu"] for d in runs])
            print(
                f"  {v:5s} time finding escapes: mean {share.mean():.0%}, median {np.median(share):.0%};"
                f" depth {depth.mean():.2f}, at depth 1-2 {np.mean(depth <= 2):.0%}; {nodes:.0f} nodes/ms;"
                f" median {np.median([d[v]['ms'] for d in runs]) / 1e3:.2f} s"
            )


def replies(a):
    """Every reply valued, no cutoffs. How soon would each order reach a reply that refutes the move?"""

    def squares(move):
        return {tuple(int(x) for x in p.rstrip("+").split(",")) for p in move.split("-")}

    tried = collections.defaultdict(list)
    count = collections.defaultdict(list)
    positions = 0
    for r in rows("replies"):
        kids = [k for k in r["kids"] if len(k["v"]) > 50]
        positions += len(kids) > 2
        alpha = None
        before = []
        for k in kids:
            value = dict(zip(k["replies"], k["v"], strict=True))
            worst = -max(k["v"])
            if alpha is not None and worst < alpha:
                refutes = {m for m, v in value.items() if v > -alpha}
                logit = dict(zip(k["replies"], k["rlogit"], strict=True))
                policy = sorted(k["replies"], key=lambda m: -logit[m])
                touching = [m for m in policy if squares(m) & squares(k["move"])][:2]
                earlier = [m for m in dict.fromkeys(b["reply"] for b in reversed(before)) if m in value]
                first = before[0]
                borrowed = dict(zip(first["replies"], first["rlogit"], strict=True))
                borrowed = sorted((m for m in value if m in borrowed), key=lambda m: -borrowed[m])
                last = [m for m in earlier[:1] if m == before[-1]["reply"]]
                orders = {
                    "generator order": k["replies"],
                    "policy": policy,
                    "policy of the first sibling": borrowed + k["replies"],
                    "last refutation, then generator order": last + k["replies"],
                    "last refutation, then policy": last + policy,
                    "last refutation, 2 touching, other refutations, policy": last + touching + earlier + policy,
                }
                for name, order in orders.items():
                    order = list(dict.fromkeys(order))
                    tried[name].append(next(i for i, m in enumerate(order) if m in refutes))
                count["refuting replies"].append(len(refutes))
                count["replies"].append(len(value))
            k["reply"] = max(value, key=value.get)
            before.append(k)
            alpha = worst if alpha is None else max(alpha, worst)
    n = len(count["replies"])
    print(
        f"{positions} positions, {n} refutable siblings; medians: {np.median(count['replies']):.0f} replies, {np.median(count['refuting replies']):.0f} of them refute"
    )
    for name, x in tried.items():
        x = np.array(x)
        print(
            f"{name:56s} first {np.mean(x < 1):4.0%}  within 3 {np.mean(x < 3):4.0%}  10 {np.mean(x < 10):4.0%}  20 {np.mean(x < 20):4.0%}"
        )


def match(a):
    """Paired continuations from level positions, colours swapped, scored by the final position."""
    data = collections.defaultdict(dict)
    for r in rows("match"):
        data[r["game"], r["ply"]][r["black"]] = r
    games = [k[0] for k in data]
    ends = [(d[True]["end"], -d[False]["end"]) for d in data.values()]
    print(f"{len(data)} pairs from {len(set(games))} games, 100 plies each, clock running from 18 s")
    for bar in (300, 700, 1500):
        score = [np.mean([(x > bar) + (abs(x) <= bar) / 2 for x in e]) for e in ends]
        flat = [x for e in ends for x in e]
        lo, hi = bootstrap(score, games)
        tally = f"{sum(x > bar for x in flat)}/{sum(abs(x) <= bar for x in flat)}/{sum(x < -bar for x in flat)}"
        print(f"  ahead/level/behind by {bar}: {tally}, score {np.mean(score):.1%} [{lo:.1%}, {hi:.1%}]")
    margin = [np.mean([clip(x, 3000) for x in e]) for e in ends]
    lo, hi = bootstrap(margin, games)
    print(f"  mean margin, capped at 3,000 points: {np.mean(margin):+.0f} [{lo:+.0f}, {hi:+.0f}]")
    both = [x for d in data.values() for x in d.values()]
    depth = [np.mean([x["depth"][i] for x in both]) for i in (0, 1)]
    left = [np.median([x["left"][i] for x in both]) / 1e3 for i in (0, 1)]
    print(f"  mean depth {depth[0]:.2f} -> {depth[1]:.2f}; median seconds left {left[0]:.0f} -> {left[1]:.0f}")
    for name in ("match", "match_repeats"):
        won = [(r["end"] > 0) == r["black"] for r in rows(name) if r["why"] != "cap"]
        print(
            f"  {name}: the switches won {sum(won)} and lost {len(won) - sum(won)} of the games that ended by capture"
        )


def anatomy(a):
    """Where a one-second decision loses value against the best move any of five searches chose."""
    runs = collections.defaultdict(dict)
    for r in rows("anatomy"):
        runs[key(r)][r["v"]] = r
    judges = judged("dev_long_judge")
    for agent in ("Full60H", "Reply20H", "Full60H 6 s", "parent"):
        total = collections.Counter()
        count = collections.Counter()
        losses = []
        flags = collections.defaultdict(list)
        for k, d in runs.items():
            r = d[agent]
            moves = {x["move"] for x in d.values()}
            its = r["its"]
            flag = {
                "completed depth 3 or less": r["depth"] <= 3,
                "last iteration changed the move": len(its) < 2 or its[-1][2] != its[-2][2],
                "last iteration moved the score by over 60": len(its) < 2 or abs(its[-1][1] - its[-2][1]) > 60,
            }
            if len(moves) == 1:
                losses.append(0)
                for name, on in flag.items():
                    flags[name].append((on, 0))
                continue
            value = [compare(judges.get(k, {}), moves, j) for j in ("J_full", "J_pol")]
            if None in value:
                continue
            mine = r["move"]
            gain = {m: np.mean([clip(v[m] - v[mine], a.cap) for v in value]) for m in moves}
            best = max(gain, key=gain.get)
            losses.append(gain[best])
            for name, on in flag.items():
                flags[name].append((on, gain[best]))
            if gain[best] <= 0:
                continue
            # Compare at the agent's own depth with the full-width judge.
            wide = {m: judges[k][m]["J_full"] for m in (best, mine)}
            level = max(1, r["depth"] - 1)
            own = {m: None if v is None else v.get(level) for m, v in wide.items()}
            if None in own.values():
                kind = "not classified: the judge has no value at this depth"
            elif own[best] <= own[mine]:
                kind = "horizon: a full-width search of the same depth agrees with the choice"
            elif r["root"] is None and agent == "parent":
                kind = "tree or width: the parent does not record its root list"
            elif r["root"] is None:
                kind = "too shallow: stopped at depth 1-2, before the policy is used"
            elif best not in r["root"]["all"]:
                kind = "width: the better move was never on the root list"
            elif best not in r["root"]["last"]:
                kind = "width: the better move was narrowed away"
            else:
                kind = "tree: on the list, misjudged below the root"
            total[kind] += gain[best]
            count[kind] += 1
        n = len(losses)
        print(
            f"\n{agent}: {n} positions, mean loss {np.mean(losses):.1f}, worst tenth holds {np.sort(losses)[-(n // 10) :].sum() / np.sum(losses):.0%}"
        )
        for kind, v in total.most_common():
            print(f"  {v / n:5.1f} a move  {v / np.sum(losses):4.0%}  {count[kind]:3d} positions  {kind}")
        for name, x in flags.items():
            on = np.array([i[0] for i in x])
            loss = np.array([i[1] for i in x])
            print(f"  flag: {name}: {on.mean():.0%} of positions, {loss[on].sum() / loss.sum():.0%} of the loss")


def cost(a):
    """Exclusive time by node kind, and how often late quiet moves raised alpha."""
    data = json.loads((HERE / "results" / "cost.json").read_text())
    for title, lines in data.items():
        print(title)
        for line in lines:
            print("  " + "  ".join(f"{k} {v}" for k, v in line.items()))


def parity(a):
    """Odd/even swing of the root score in fixed positions, and which ranks supplied each new best move."""
    swing = collections.defaultdict(list)
    for r in rows("dev_equal"):
        if r["v"] != "base2x":
            continue
        score = {i[0]: i[1] for i in r["its"]}
        steps = [(1 if d % 2 == 0 else -1) * clip(score[d] - score[d - 1], 300) for d in score if d - 1 in score]
        if steps and max(map(abs, score.values())) < 20000:
            swing[min(r["ply"] // 50, 8) * 50].append(np.mean(steps))
    print("even-depth score minus odd-depth score, by turn")
    for ply, x in sorted(swing.items()):
        print(
            f"  from {ply:3d}: {np.mean(x):+5.0f} (standard error {np.std(x) / len(x) ** 0.5:.0f}, {len(x)} positions)"
        )
    ranks = collections.defaultdict(collections.Counter)
    for r in rows("parity_ranks"):
        for d, rank in r["ranks"]:
            band = "1" if rank == 0 else "2-3" if rank < 3 else "4-12" if rank < 12 else "13+"
            ranks[r["split"], r["v"], d][band] += 1
    print("rank, in the previous iteration, of each iteration's best move (turns 6-60)")
    for (split, v, d), c in sorted(ranks.items()):
        n = c.total()
        print(
            f"  {split} {v:6s} iteration {d}: {n:3d}  "
            + "  ".join(f"{b} {c[b] / n:4.0%}" for b in ("1", "2-3", "4-12", "13+"))
        )


TABLES = (anatomy, check_extension, clock, clockrule, cost, danger, early, equal, evasions, fixed_depth)
TABLES += (iterations, match, parity, pooled, regrets, replies)
COMMANDS = {f.__name__: f for f in TABLES}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("table", choices=sorted(COMMANDS))
    parser.add_argument("--cap", type=int, default=300, help="cap on one position's difference, in points")
    parser.add_argument("--games", type=Path, default=GAMES, help="games.jsonl.xz of PR #358, for `clock`")
    a = parser.parse_args()
    COMMANDS[a.table](a)


if __name__ == "__main__":
    main()
