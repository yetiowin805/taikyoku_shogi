# What is left to gain in the search?

1 January 2027 · Offline follow-up to [the tree blowup study](../tree_blowups_20270101/README.md). Experiments ran on `e6ca14a`
in a scratch copy, [lab.patch](lab.patch). Nothing here became an engine setting.

## Short answer

**I found no change to the search or its clock that is worth a new agent.** With `safe_promotions` on, move ordering is close to ideal,
and better captures, cuts and windows change few moves or save little time. The most promising idea was to spend the unused clock in the
opening. It scored 57.4% ± 1.7 in short games and then failed on holdout games, 49.4% ± 2.3.

| Idea | Result | Verdict |
|---|---|---|
| Spend the bank early | 57.4% ± 1.7 in 28 study pairs to ply 109, **49.4% ± 2.3** in 40 holdout pairs to ply 259 | Not confirmed |
| A proper exchange count for captures | Same move in 96 of 100 positions at depth 4 | Drop |
| Quiescence of 4 and 3 plies instead of 2 and 1 | Same move in 95 of 100, 1.38× the time | Drop |
| Reduce late root moves by a third and fourth ply | 2% fewer nodes | Drop |
| One-point windows first inside the tree | 8% more nodes, 2% less time | Drop |
| Full-depth one-point window before reopening a root move | 2% fewer nodes | Drop |
| First root window of ±150 instead of ±500 | 4% fewer nodes, 6% less time | Small; changes 4 of 60 moves |
| Remember answers to checks at the leaves | 2% less time, same moves | Small |
| Cap quiet moves one ply from the end at 4 | 33% fewer nodes, 19% less time, changes 16 of 60 moves | Not played, see below |

Errors are one standard error over pairs of games from the same start. Positions are
turns from the study panel of the [policy kit](../policy_four_20261231/README.md), 60 to 100 a row. Percentages compare total nodes and time at equal depth with
Ready plus `safe_promotions`.

## Where the search goes

Ready with `safe_promotions`, 60 positions, depth 5:

- **The first move tried causes 96% of the cutoffs** at captures-and-promotions lists one ply from the end. Better ordering has little left to save.
- **43% of the moves tried in the main search are quiet moves one ply from the end.** These lists run to about 90 moves each.
- Root probes of moves reduced by two plies cost 1% of the last iteration. The first root move costs a third.
- Answering checks at the leaves takes at most 4% of the time in contested positions (score within 1,800, 72 turns, Ready and rank 1).

The quiet moves near the end are the one large cost left. I did not play a cap on them: an [earlier cap](../../research/selective-search.md) won
66% of short games and its agents then rated below their parents in the tournament.

## More time buys little by this measure

I gave the strongest combination (Ready, `ready_promotion`, `safe_promotions`) 190 contested turns on a one-second clock with 35 seconds
in the bank, then nine seconds on the same turns. That reached depth 6.1 instead of 4.6. Where the moves differed, a longer search of both decided.

| Ply | Turns | Move changed | Mean gain, points | Gains of 100 or more |
|---|---:|---:|---:|---:|
| 21–44 | 53 | 27 | +25 ± 15 | 9 |
| 45–99 | 46 | 18 | −4 ± 7 | 0 |
| 100–199 | 37 | 12 | 0 ± 14 | 2 |
| 200 and later | 54 | 22 | −8 ± 17 | 1 |
| All | 190 | 79 | +4 ± 7 | 12 |

The judge is the same agent, looking less than one ply deeper than the nine-second search, so this cannot see small gains. A difference too
small to show on one turn can still add up over a game. The hint that time matters most in the opening is under two standard errors.
It led to the clock test.

## The clock

In the 561 recorded games, the median player finishes with 27.7 of its 60 seconds unused. Half of the turns are already decided (score beyond 1,500) by
about ply 200. Today a new depth may plan for a 100th of the bank and use up to a 10th.

[clock_replay.py](clock_replay.py) replays the recorded depth times under other plans. It reproduces today's 28 seconds left.

| A depth may plan for / use | Depth, first 30 turns | Depth, later contested turns | Seconds left |
|---|---:|---:|---:|
| 1/100 / 1/10 (today) | 4.47 | 5.15 | 28 |
| 1/25 / 1/6 | 4.77 | 5.13 | 9 |
| **1/12 / 1/5 (played)** | 4.86 | 5.09 | 5 |
| 1/5 / 1/3 | 4.90 | 5.03 | 4 |

Both sides in the match were the strongest combination above, on a running clock with one second a move, starting after nine recorded moves with 58 seconds.

| Plies played | Study, 28 pairs | Holdout, 40 pairs |
|---|---:|---:|
| 20 | 53.8% ± 0.9 | 50.8% ± 0.7 |
| 60 | 56.3% ± 1.5 | 52.5% ± 1.1 |
| 94 | 57.6% ± 1.6 | 52.3% ± 1.5 |
| 200 | | 52.0% ± 1.9 |
| End, adjudicated | 57.4% ± 1.7 | **49.4% ± 2.3** |

- **The study score is too high.** I planned 80 pairs and stopped at 28 because it looked good.
- **The early lead may be real but small, and it did not last.** By the end the new plan had 5 seconds in the bank against 40.
- A gain or a loss of about 4 points would still fit the holdout. No game was lost on time.

Most rows in the table come from the agents' own scores, averaged over six plies. The last is a separate 1.5-second search by the rank 1 agent.

## What I would do next

1. **Stop looking for search rules.** The gains this week came from what the leaf score knows, and from plain speed.
2. **If the clock is tried again, use a milder plan**, such as 1/25 and 1/6, with at least 200 pairs of whole games. The replay gives it three quarters of the
   early depth at a third of the later cost. Expect a few Elo.
3. **Make leaf scores of quiet moves cheaper.** That is where the remaining time is, and it needs no change in play.

## Reproduce

`git apply lab.patch` on `e6ca14a`, then `cargo build --profile lab --bin tree_lab`. Its modes are `run`, `judge` and `match`, and the switches are
listed in `src/search/lab.rs`. The clock plan is `ca=12,ch=5`. The patch is not for the tournament.

- [tables.py](tables.py) prints the match table from [matches.jsonl.xz](results/matches.jsonl.xz), which has the slot, moves and scores of every game.
- The other files in [results](results) list slot, ply, move, nodes and time for every search, and [judged.csv](results/judged.csv) has the judged pairs.
