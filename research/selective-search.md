# Keep fewer quiet moves below the root

Trial wave v8_experiments_4 · 25 December 2026 · Awaiting full-game results

Below the root, the search tries every quiet move, about 600 of them, wherever
no earlier move causes a cutoff. Leaving most of them out was the clearest gain found in the
[search directions report](../benchmarks/search_directions_20261225/README.md#41-search-only-the-moves-that-matter).
This note is for whoever builds it. It covers the first version, how to test it
and what to watch for.

## What is known

These are short matches on a scratch copy of the engine, with `BROAD1` on both
sides, starting from recent tournament positions. Unfinished games were called
after 100 plies.

| Below the root, side A keeps | Side B | Time a move | Games | A's score (95% range) |
|---|---|---:|---:|---:|
| First 30 of each list (the rule below) | Every move | 400 ms | 64 | 65.6% (57.5–73.8) |
| Value of a pass, plus rescues | Every move | 400 ms | 64 | 66.4% (60.0–72.9) |
| Value of a pass, plus rescues | Every move | 1 s | 48 | 61.5% (54.9–68.0) |
| 30 moves that make threats or rescue a piece | First 30 of each list | 400 ms | 64 | 50.0% (43.4–56.6) |
| 30 random quiet moves | First 30 of each list | 400 ms | 64 | 46.1% (40.2–52.0) |

- Dropping quiet moves won. Better rules for choosing them have not won more.
- No tournament game has been played with any of these rules, and nothing was
  tested at the 1+1 clock.
- Full games, long quiet middlegames and endings are untested.

## Tournament trials

[Generate the roster](../deploy/v8_experiments_3.py) with
`python3 deploy/v8_experiments_3.py RUN_DIR OUTPUT_DIR --wave 4`. The
default remains wave 3. Each of BalAoB1, Sett235B1 and Bal240B1 keeps its
original BROAD1 search configuration and weights, changing only the trial.

| Trial | Quiet moves kept per list below the root |
|---|---|
| QC10 | 10 |
| QC30 | 30, the setting tested above |
| QC100 | 100 |
| QCD | 30 at one ply remaining, 100 at two, unrestricted deeper |
| QCLeaf | 30 at one ply remaining, unrestricted deeper |

[Interior search](../src/search.rs) counts ordinary moves and two-step moves
separately, so QC30 kept 46 quiet moves at the median in the study. Captures
and loud promotions do not consume quota. Root moves and replies to an
attack on the last royal are exempt. All five trials leave context retry off.

Compare against the unchanged parents at equal time. In particular, compare
QCLeaf with QC30 to isolate the cost of pruning away from the frontier.
Inspect repetitions, long quiet stretches and missed threats to the last royal.

## Watch for

- **Missed repetitions.** One quiet step back can repeat a position, and the
  search scores that as a draw. A selective search may never look at it. Of 64
  games between two selective versions, 8 ended in a real draw. I did not check
  whether this was the cause. Always keeping repeating replies would close the gap.
- **Passes and repetition.** Some pieces can step out and back in one move. After
  a pass this looks like a repeated position and scores 0. It matters for any
  rule that searches a pass. The production null move could meet it from depth 5
  on. I found no case at depths 3 and 4.
- **Fixed-depth comparisons mislead.** The capped search reaches a given depth in
  about a third of the time, with different moves. Compare at equal time.

## Then, depending on the result

- **It wins at 1+1.** Bake it into new agents, and retest changes that were
  rejected for costing too much time, such as larger networks.
- **It is level or loses.** Check the games for the blind spots above before
  changing the rule. The scratch matches stop at 100 plies, so a weakness in long
  games would not have shown.
- **Either way, before building a smarter rule,** read
  [how to choose the moves to keep](../benchmarks/search_directions_20261225/README.md#how-to-choose-the-moves-to-keep).
  Rules that find more of the useful moves did not win more games. The next idea
  I would try is to share good quiet replies between sibling positions.

The report ranks eight other directions. The scratch engine and match runner are
not in the repository. Section 8 of the report describes the match rules, and
[`evidence/mini-matches.csv`](../benchmarks/search_directions_20261225/evidence/mini-matches.csv)
lists every game with its starting position.
