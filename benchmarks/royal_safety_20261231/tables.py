"""Rebuild the tables in README.md from the CSV files beside it. Standard library only."""

import collections
import csv
import json
import lzma
import math
import pathlib
import statistics

HERE = pathlib.Path(__file__).parent
ENDINGS = HERE.parent / "royal_escape_20261230"
MATE = 500_000


def rows(name):
    path = HERE / name
    opened = lzma.open(path, "rt") if path.suffix == ".xz" else open(path)
    with opened as f:
        return list(csv.DictReader(f))


def pct(hits, n):
    return f"{100 * hits / n:.1f}%" if n else "-"


def expected(lead):
    """Score a static lead earns on average in these games."""
    return 1 / (1 + math.exp(-lead / 1400))


def sizing():
    """How much of each result was decided by the final attack on the royal."""
    with open(ENDINGS / "geometry.csv") as f:
        jumper = {r["slot"]: r["sh_at_source"] != "0" for r in csv.DictReader(f) if r["offset"] == "1"}
    groups = collections.defaultdict(list)
    total = 0
    with lzma.open(ENDINGS / "endings.jsonl.xz", "rt") as f:
        for record in map(json.loads, f):
            total += 1
            game = record["game"]
            if game["result"] == "Draw":
                continue
            sign = 1 if game["result"] == "BlackWins" else -1
            score = [sign * (m.get("eval") or 0) for m in game["moves"]]
            lead = [sign * (m.get("static_eval") or 0) for m in game["moves"]]
            end = len(score)
            while end and score[end - 1] >= MATE:
                end -= 1
            row = (len(score) - end, lead[max(0, end - 1)], statistics.median(lead[max(0, end - 20) : end]))
            groups[jumper[str(record["meta"]["slot"])]].append(row)
    print(f"\nWho takes the last royal, {total} games between agents rated 2,200 or more")
    swung = 0
    for flag, part in sorted(groups.items(), reverse=True):
        points = sum(1 - expected(lead) for _, lead, _ in part)
        swung += points
        print(
            f"  {'Shitennou' if flag else 'other':10} {len(part)}  winner's median lead {statistics.median(r[2] for r in part):.0f}"
            f"  at most +1000 in {sum(r[2] <= 1000 for r in part)}  points beyond the lead {points:.1f}"
        )
    runs = statistics.median(r[0] for part in groups.values() for r in part)
    print(f"  median plies with mate in sight {runs:.0f}, points swung per game {swung / total:.3f}")


def exposed_rows():
    """Turns where the last royal faces a Shitennou and its side is at most 1,000 behind."""
    out = []
    for r in rows("exposed.csv.xz"):
        side = int(r["side"])
        lost = r["result"] == ("WhiteWins" if side == 0 else "BlackWins")
        mask = int(r["safe_axes"])
        row = {
            "game": r["src"] + r["slot"],
            "lead": int(r["lead"]),
            "check": int(r["check"]),
            "kind": r["kind"],
            "safe": int(r["safe"]),
            "perpendicular": mask & 3 == 3 or mask & 12 == 12,
            "mates_now": int(r["mates_now"]) > 0,
            "mateable": int(r["mating_squares"]) > 0,
            "to_move": int(r["to_move"]),
            "lost": lost,
            "left": int(r["turns"]) - int(r["turn"]),
        }
        if row["lead"] >= -1000:
            out.append(row)
    return out


def lost_within(sample, plies):
    return sum(r["lost"] and r["left"] <= plies for r in sample)


def geometry(sample):
    sample = [r for r in sample if not r["check"]]
    print("\nSafe squares and perpendicular exits: lost within 20 plies")
    for safe in range(7):
        line = []
        for perpendicular in (False, True):
            part = [r for r in sample if min(r["safe"], 6) == safe and r["perpendicular"] == perpendicular]
            line.append(f"{pct(lost_within(part, 20), len(part)):>6} of {len(part):4d}")
        print(f"  {safe}{'+' if safe == 6 else ' '}  without {line[0]}   with {line[1]}")


def warning(sample):
    turns = [r for r in sample if r["to_move"]]
    sample = [r for r in sample if not r["check"]]
    print("\nA Shitennou landing on some undefended square would mate")
    for flag in (True, False):
        part = [r for r in sample if r["mateable"] == flag]
        line = "  ".join(f"{h} plies {pct(lost_within(part, h), len(part))}" for h in (10, 20, 40))
        games = len({r["game"] for r in part})
        print(f"  {'yes' if flag else 'no':3} {len(part):5d} turns {games:4d} games  lost within {line}")
    print("\nHow early (defender to move, in check or not)")
    for low, high in ((1, 6), (7, 12), (13, 20), (21, 40), (41, 80)):
        part = [r for r in turns if r["lost"] and low <= r["left"] <= high]
        print(
            f"  loser, {low}-{high} plies left: {len(part):4d}  mateable "
            f"{pct(sum(r['mateable'] for r in part), len(part))}  at most one safe square "
            f"{pct(sum(r['safe'] <= 1 for r in part), len(part))}"
        )
    part = [r for r in turns if not (r["lost"] and r["left"] <= 80)]
    print(
        f"  everyone else: {len(part)}  mateable {pct(sum(r['mateable'] for r in part), len(part))}"
        f"  at most one safe square {pct(sum(r['safe'] <= 1 for r in part), len(part))}"
    )


def calibration():
    print("\nScore of the side with one royal left against its static lead (|lead| <= 3000)")
    data = rows("calibration.csv.xz")
    groups = {s: [r for r in data if r["state"] == s] for s in ("shitennou", "chariot_ready", "chariot", "neither")}
    for kind in ("King", "CrownPrince"):
        groups["shitennou, " + kind] = [r for r in groups["shitennou"] if r["kind"] == kind]
    for name, part in groups.items():
        want = [expected(int(r["lead"])) for r in part]
        gap = [float(r["score"]) - e for r, e in zip(part, want, strict=True)]
        error = statistics.stdev(gap) / math.sqrt(len(gap))
        print(
            f"  {name:24} n={len(part):4d}  expected {statistics.mean(want):.3f}"
            f"  gap {statistics.mean(gap):+.3f} +- {error:.3f}"
        )


def last_reply():
    print("\nDefender's last move but one, searched to depth 2: how often it sees the mate")
    agents = collections.defaultdict(list)
    for r in rows("last_reply.csv"):
        agents[r["agent"]].append(r)
    for agent, part in agents.items():
        line = "  ".join(
            f"{name} {sum(int(r['sees_mate']) for r in part if r['shitennou_finish'] == flag):3d}"
            f"/{sum(r['shitennou_finish'] == flag for r in part)}"
            for name, flag in (("Shitennou", "1"), ("other", "0"))
        )
        print(f"  {agent:26} {line}  nodes {statistics.mean(int(r['nodes']) for r in part):.0f}")


def saving_move(r):
    if r["deep_mover"] == r["royal"]:
        return "moves the royal"
    if int(r["deep_safe"]) > int(r["safe_before"]):
        return "another piece frees a square"
    if int(r["deep_mates"]) < int(r["mates_before"]):
        return "covers a mating square"
    return "something else"


def critical():
    decisions = {r["slot"]: r for r in rows("critical.csv")}
    lost = {s for s, r in decisions.items() if int(r["played_after"]) <= -MATE}
    holds = {s for s, r in decisions.items() if int(r["deep_after"]) > -MATE}
    saveable = lost & holds
    upsets = {s for s in saveable if decisions[s]["upset"] == "1"}
    print(
        f"\n{len(decisions)} lost games, last turn that still held: played move loses in {len(lost)},"
        f" the deep choice holds in {len(holds)}, both in {len(saveable)} ({len(upsets)} upsets)"
    )
    kinds = collections.Counter(saving_move(decisions[s]) for s in saveable)
    print("  the saving move: " + ", ".join(f"{k} {n}" for k, n in kinds.most_common()))
    before, after = (sum(int(decisions[s][k]) for s in saveable) for k in ("perp_before", "deep_perp"))
    print(f"  perpendicular exits before it {before}, after it {after}")
    agents = collections.defaultdict(dict)
    for r in rows("critical_choices.csv"):
        agents[r["agent"]][r["slot"]] = r
    for agent, choice in sorted(agents.items()):
        good = {s for s in saveable if int(choice[s]["after"]) > -MATE}
        false = sum(int(choice[s]["score"]) <= -MATE for s in holds)
        depth = statistics.mean(int(r["depth"]) for r in choice.values())
        print(
            f"  {agent:32} holds {len(good):2d}/{len(saveable)}  upsets {len(good & upsets):2d}/{len(upsets)}"
            f"  wrongly sees mate {false:2d}/{len(holds)}  depth {depth:.2f}"
        )


def cost():
    """Depth-3 searches of 280 ordinary positions, each candidate against its parent in the same run."""
    print("\nCost at depth 3 on ordinary positions with the lead within 3,000")
    runs = collections.defaultdict(dict)
    for r in rows("cost.csv"):
        runs[r["run"], r["agent"], r["kind"]][r["position"]] = r
    for (run, agent, kind), part in runs.items():
        if "+" not in agent:
            continue
        parent = runs[run, agent.split("+")[0], kind]
        same = sum(part[k]["nodes"] == parent[k]["nodes"] for k in part)
        moved = sum(part[k]["move"] != parent[k]["move"] for k in part)
        time, nodes = (
            sum(int(r[c]) for r in part.values()) / sum(int(r[c]) for r in parent.values()) for c in ("ms", "nodes")
        )
        print(
            f"  {agent:26} {kind:28} same tree {same:3d}/{len(part):3d}  other move {moved:2d}"
            f"  time {100 * time - 100:+3.0f}%  nodes {100 * nodes - 100:+3.0f}%"
        )


def paired(games, colors):
    """Mean score, its error over starts, and the number of starts. Drops unfinished pairs."""
    starts = collections.defaultdict(list)
    for r in games:
        starts[r["start"], r["turn"]].append(float(r["score"]))
    means = [statistics.mean(v) for v in starts.values() if len(v) == colors]
    if len(means) < 2:
        return None
    return statistics.mean(means), statistics.stdev(means) / math.sqrt(len(means)), len(means)


def finishes(part):
    """Royals taken by the agent, how many of those from +500 or worse, and royals lost."""
    taken = [r for r in part if r["reason"] == "royal"]
    won = [r for r in taken if float(r["score"]) == 1]
    return len(won), sum(int(r["lead_before"]) <= 500 for r in won), len(taken) - len(won)


def matches():
    print("\nMatches from recorded positions (score of the first agent, error over starts)")
    groups = collections.defaultdict(list)
    for r in rows("matches.csv"):
        if not r["batch"].startswith("replay"):
            groups[r["agent"], r["opponent"], r["batch"].split(",")[0], r["ms"]].append(r)
    for (agent, opponent, family, ms), group in sorted(groups.items()):
        print(f"  {agent} v {opponent}, {family}, {ms} ms")
        fresh = [r for r in group if "development" not in r["batch"]]
        for name, part in (("all starts", group), ("without development games", fresh)):
            result = paired(part, 2)
            if result is None or (part is fresh and len(fresh) == len(group)):
                continue
            won, level, lost = finishes(part)
            print(
                f"    {name:26} {100 * result[0]:5.1f}% +- {100 * result[1]:.1f}  {result[2]:3d} starts"
                f"  takes the last royal {won} ({level} from +500 or worse), loses it {lost}"
            )


def replays():
    print("\nLost games replayed against Reply20H_NQF+jump+check, from so many plies before the last turn that held")
    games = collections.defaultdict(dict)
    for r in rows("matches.csv"):
        if r["batch"].startswith("replay"):
            games[r["batch"], r["start"]][r["agent"]] = r
    for batch in ("replay -0", "replay -10", "replay -20"):
        both = [g for (b, _), g in games.items() if b == batch and len(g) == 2]
        parent, candidate = ([g[a] for g in both] for a in ("Reply20H_NQF", "Reply20H_NQF+jump+check"))
        gain = [float(c["score"]) - float(p["score"]) for c, p in zip(candidate, parent, strict=True)]
        print(
            f"  {batch[8:]:>3} plies  {len(both)} games  parent {100 * statistics.mean(float(r['score']) for r in parent):.1f}%"
            f"  gain {100 * statistics.mean(gain):+.1f} +- {100 * statistics.stdev(gain) / math.sqrt(len(gain)):.1f}"
            f"  royals lost {finishes(parent)[2]} -> {finishes(candidate)[2]}"
        )


if __name__ == "__main__":
    sizing()
    turns = exposed_rows()
    geometry(turns)
    warning(turns)
    calibration()
    last_reply()
    critical()
    cost()
    matches()
    replays()
