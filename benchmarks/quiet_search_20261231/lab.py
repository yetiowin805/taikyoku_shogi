"""Choose positions for quiet_lab from the policy_four kit. Future moves select examples, never inputs."""

import argparse
import collections
import json
import math
import random
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "policy_four_20261231"))
import cases  # noqa: E402  (the kit is a sibling folder, not an installed package)
import kit  # noqa: E402

MATE = 500_000


def completed(move):
    return max((t["depth"] for t in move["iteration_timings"] if t["completed"]), default=0)


def leader_turns(split):
    """Every turn of a top-five agent: (metadata, moves, index, +1 for Black or -1 for White)."""
    leaders = set(kit.index()["leaders"])
    for meta, game in kit.games(split):
        moves = game["moves"]
        for i, move in enumerate(moves):
            if meta["black" if move["color"] == "Black" else "white"] in leaders:
                yield meta, moves, i, 1 if move["color"] == "Black" else -1


def games(args):
    """One replayable record per line, as quiet_lab reads them."""
    for _, game in kit.games(args.split):
        print(json.dumps(game))


def find_collapses(split):
    """Turns whose score fell 200+ by our next turn, with 150+ gone from the board seven plies later."""
    for meta, moves, i, sign in leader_turns(split):
        if i + 9 >= len(moves):
            continue
        said = sign * (moves[i].get("eval") or 0)
        then = sign * (moves[i + 2].get("eval") or 0)
        board = [sign * (moves[j].get("static_eval") or 0) for j in (i, i + 6, i + 7, i + 8)]
        now, later = board[0], sorted(board[1:])[1]
        if abs(said) >= MATE or abs(now) > 4000 or then >= MATE:
            continue
        fall = said - max(then, -3000)
        if fall >= 200 and now - later >= 150 and said - later >= 200:
            row = dict(game=f"slot{meta['slot']}", ply=i + 1, pair=meta["pair"], depth=completed(moves[i]))
            yield dict(**row, fall=fall, said=said, static=now, later=later)


def collapses(args):
    """The same turns as tasks for quiet_lab."""
    for row in find_collapses(args.split):
        print(json.dumps(row))


def budget(args):
    """Expected score the top-five agents lose in collapses, per game they played, by depth reached."""

    def expected(score):
        return 1 / (1 + math.exp(-score / 1400))

    meta = kit.index()
    sides = sum(
        (g[c] in meta["leaders"]) for g in meta["games"] if g["split"] == args.split for c in ("black", "white")
    )
    lost = collections.Counter()
    for row in find_collapses(args.split):
        lost[row["depth"]] += expected(row["said"]) - expected(row["said"] - row["fall"])
    for depth, total in sorted(lost.items()):
        print(f"depth {depth}: {100 * total / sides:.2f} points in 100 a game")
    print(f"all: {100 * sum(lost.values()) / sides:.1f} over {sides} games played by one of them")


def clock(args):
    """Time the top-five agents used, and what was left of their 60 seconds at the end."""
    leaders = set(kit.index()["leaders"])
    used, left = collections.defaultdict(list), []
    for meta, game in kit.games(args.split):
        for color in ("Black", "White"):
            if meta[color.lower()] in leaders:
                turns = [
                    t
                    for m, t in zip(game["moves"], game["stats"]["clock"]["moves"], strict=True)
                    if m["color"] == color
                ]
                left.append(turns[-1]["remaining_ms"] / 1000)
                for i, turn in enumerate(turns):
                    used[min(i // 100, 4)].append(turn["elapsed_ms"] / 1000)
    low, middle, high = statistics.quantiles(left, n=4)
    print(f"{len(left)} sides finished with {middle:.0f} s left, half of them between {low:.0f} and {high:.0f}")
    for start, found in sorted(used.items()):
        print(
            f"own moves {100 * start + 1}+: mean {statistics.mean(found):.2f} s, median {statistics.median(found):.2f} s"
        )


def claims(args):
    """New forced-win and forced-loss scores, and whether the same side still said so next turn."""
    for meta, moves, i, sign in leader_turns(args.split):
        score = sign * (moves[i].get("eval") or 0)
        before = sign * (moves[i - 2].get("eval") or 0) if i >= 2 else 0
        if abs(score) < MATE or (abs(before) >= MATE and (before > 0) == (score > 0)):
            continue
        after = "game ended"
        if i + 2 < len(moves):
            then = sign * (moves[i + 2].get("eval") or 0)
            after = "kept" if abs(then) >= MATE and (then > 0) == (score > 0) else "withdrawn"
        row = dict(game=f"slot{meta['slot']}", ply=i + 1, pair=meta["pair"])
        print(json.dumps(dict(**row, claim="win" if score > 0 else "loss", then=after)))


def starts(args):
    """Level positions from different pairings, for matches."""
    rng = random.Random(23)
    pairs = collections.defaultdict(list)
    for meta, game in kit.games(args.split):
        pairs[meta["pair"]].append((meta["slot"], [m.get("static_eval") for m in game["moves"]]))
    keys = sorted(pairs)
    rng.shuffle(keys)
    for n, key in enumerate(keys):
        slot, static = rng.choice(pairs[key])
        low, high = [(12, 60), (60, 140), (140, 260), (30, 100)][n % 4]
        level = [
            p
            for p in range(low, min(high, len(static) - 5))
            if all(s is not None and abs(s) < 450 for s in static[p - 1 : p + 2])
        ]
        if level:
            print(json.dumps(dict(game=f"slot{slot}", ply=rng.choice(level), pair=key, clock=35_000)))


def swing(args):
    """Search score against the board now and seven plies later, by phase and completed depth."""
    table = collections.defaultdict(list)
    for _, moves, i, sign in leader_turns(args.split):
        if i + 9 >= len(moves):
            continue
        said = sign * (moves[i].get("eval") or 0)
        board = [sign * (moves[j].get("static_eval") or 0) for j in (i, i + 6, i + 7, i + 8)]
        if abs(said) >= MATE or abs(board[0]) > 4000:
            continue
        phase = "1-100" if i < 100 else "101-300" if i < 300 else "301+"
        gaps = [max(-1000, min(1000, said - b)) for b in (board[0], sorted(board[1:])[1])]
        table[phase, min(max(completed(moves[i]), 3), 7)].append(gaps)
    for (phase, depth), found in sorted(table.items()):
        now, later = (statistics.mean(g[i] for g in found) for i in (0, 1))
        print(f"{phase:8s} depth {depth}  {len(found):6d} turns  over the board now {now:+5.0f}, later {later:+5.0f}")


def setups(args):
    """When the players' scores first show a sweep that a quiet move prepared, if it won 150 or more."""
    table = collections.defaultdict(list)
    for (meta, game), (_, history) in zip(kit.games(args.split), kit.events(args.split), strict=True):
        moves = game["moves"]
        for row in cases.cases(meta, game, history):
            if row["kind"] != "setup":
                continue
            ply, sign = row["ply"], 1 if row["color"] == "Black" else -1
            sweep = next(p for p, enemy, _ in row["following"] if enemy >= 5)
            if ply < 3 or sweep + 4 > len(moves):
                continue
            if any(abs(moves[p - 1].get("eval") or 0) >= MATE for p in range(ply - 2, sweep + 3)):
                continue
            before = sign * (moves[ply - 2].get("static_eval") or 0)
            won = sign * (moves[sweep + 1].get("static_eval") or 0) - before
            if won >= 150:
                seen = [sign * (moves[p - 1].get("eval") or 0) - before >= won / 2 for p in (ply - 1, ply, ply + 1)]
                table[min(sweep - ply, 8)].append(seen)
    print("Share of turns whose score already held half of the gain")
    for wait, found in sorted(table.items()):
        shares = [statistics.mean(s[i] for s in found) for i in range(3)]
        print(
            f"sweep {wait}{'+' if wait == 8 else ''} plies later, {len(found)} setups: defender before {shares[0]:.0%},"
            f" attacker {shares[1]:.0%}, defender after {shares[2]:.0%}"
        )


def main():
    commands = dict(
        games=games,
        collapses=collapses,
        budget=budget,
        clock=clock,
        claims=claims,
        starts=starts,
        swing=swing,
        setups=setups,
    )
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=commands)
    parser.add_argument("split", choices=kit.SPLITS)
    args = parser.parse_args()
    commands[args.command](args)


if __name__ == "__main__":
    main()
