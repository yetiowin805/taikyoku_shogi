"""Replay the clocks of the recorded games under other time plans.

Every move records how long each depth took. A plan decides from those times and the bank whether
to start the next depth. Depths nobody searched get a growth factor drawn from the recorded ones.
"""

import collections
import random
import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "policy_four_20261231"))
import kit

BANK, INCREMENT, RESERVE = 60_000, 1_000, 1_000
DEEPEST = 9


def load():
    return [(game["stats"]["clock"]["moves"], game["moves"]) for _, game in kit.games()]


def growth(games):
    """Next depth's time over the last one's. Interrupted depths count at 1.5 times what they had used."""
    factors = collections.defaultdict(list)
    for _, moves in games:
        for move in moves:
            times = move.get("iteration_timings") or []
            for last, step in zip(times, times[1:], strict=False):
                if last["completed"] and last["elapsed_us"] > 20_000:
                    ratio = step["elapsed_us"] / last["elapsed_us"]
                    factors[min(step["depth"], DEEPEST)].append(ratio if step["completed"] else 1.5 * ratio)
    return factors


def sides(games, factors):
    rng = random.Random(1)
    for clock, moves in games:
        for first in (0, 1):
            turns = []
            for spent, move in zip(clock[first::2], moves[first::2], strict=True):
                times = move.get("iteration_timings") or []
                if not times:
                    turns.append(None)
                    continue
                known = [t["elapsed_us"] / 1000 for t in times if t["completed"]]
                bound = 0 if times[-1]["completed"] else times[-1]["elapsed_us"] / 1000
                wanted = min(DEEPEST, times[-1]["depth"] + 3)
                while len(known) < wanted:
                    guess = (known[-1] if known else 5) * rng.choice(factors[max(2, min(len(known) + 1, DEEPEST))])
                    known.append(max(guess, bound * (1 + rng.random())))
                    bound = 0
                setup = max(0, spent["elapsed_ms"] - sum(t["elapsed_us"] for t in times) / 1000)
                turns.append((known, setup, abs(move.get("eval") or 0)))
            yield turns


def replay(games, plan, most, predicted=3.0):
    """plan and most are the parts of the bank a new depth may plan for and may use."""
    early, late, left = [], [], []
    for turns in games:
        bank = BANK
        for turn, known in enumerate(turns):
            if known is None:
                bank += 900
                continue
            times, setup, score = known
            increment, usable = INCREMENT - setup, max(0, bank - RESERVE)
            admission = min(increment + bank / plan, usable)
            deadline = min(increment + bank / most, usable)
            elapsed, depth, extended, last = 0, 0, False, None
            for time in times:
                if last is not None:
                    if extended or predicted * last > admission - elapsed:
                        break
                    extended = predicted * last > min(increment, usable) - elapsed
                if elapsed + time > deadline:
                    elapsed = deadline
                    break
                elapsed, last, depth = elapsed + time, time, depth + 1
            bank = max(RESERVE + 1, bank - elapsed - setup + INCREMENT)
            if score < 1500:
                (early if turn < 30 else late).append(depth)
        left.append(bank)
    return statistics.mean(early), statistics.mean(late), statistics.median(left) / 1000


def main():
    games = load()
    recorded = [clock[i]["remaining_ms"] for clock, _ in games for i in (-1, -2)]
    print(f"recorded: {statistics.median(recorded) / 1000:.1f} s left at the end, median")
    turns = list(sides(games, growth(games)))
    print("plan  most  depth in the first 30 turns  later  seconds left")
    for plan, most in ((100, 10), (50, 10), (25, 6), (12, 5), (8, 4), (5, 3)):
        early, late, left = replay(turns, plan, most)
        print(f"1/{plan:<4}1/{most:<4}{early:.2f}  {late:.2f}  {left:.0f}")


if __name__ == "__main__":
    main()
