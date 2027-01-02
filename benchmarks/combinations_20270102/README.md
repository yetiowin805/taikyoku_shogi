# Which parts of the combination still pay, and what goes with open lines?

2 January 2027 · Offline games on four cores · Follows [the first combination study](../combinations_20270101/README.md) · Combines #402, #411 and #417 with the policy_v7 settings

**Open lines is the largest gain of any part we have, and it adds to the front line credit.** With safe promotions always on, it is worth
**+14.4 ± 2.7 points** out of 100 at 300 ms a move. The next best, ready captures, is worth +6.8 ± 3.1.

**Leave out the part that credits Great Generals further forward.** It was worth −1.1 ± 2.6 here, and 48.5% ± 4.5 alone on a second family (#410).
`--combine open-lines` now builds the setting without it.

**At one second a move, everything except the plain learned table pays.** The strongest agent has all the older parts, open lines, the learned table and its
attack and mobility facts.

| At 1 s a move, from holdout starts | Score | Last royals |
|---|---:|---:|
| Open lines, added to Lab390Q | **71.7% ± 4.3** | 29–9 |
| Learned table, added to S12Q with open lines | 49.8% ± 4.2 | 19–11 |
| Learned table and facts, added to S12Q with open lines | **60.7% ± 4.1** | 23–9 |
| Ready promotions, soldier price and front line, added to S12Q with all of that | **70.8% ± 4.3** | 25–9 |

S12Q is `pol7_FERTM_Ready_S12Q` and Lab390Q is `pol7_BED_Ready_Lab390Q`. `±` is one standard error everywhere.

**What to do:** nothing in the candidate list of #421 needs to change. Its agent 1 is the one to beat. Put the agents that have the learned table without the facts last, its agents 2 and 7.

## What each part adds

Both sides got a random set of six parts, each present 70% of the time, on `pol7_FERTM_Ready_S12Q` with safe promotions always on. 184 starts from study games, 183 of
them with both colors, at 300 ms. Errors are standard errors that count starts from one recorded game together.

| Part | Adds, with the others mixed in | First study, without open lines |
|---|---:|---:|
| Open lines | **+14.4 ± 2.7** | |
| Ready captures | +6.8 ± 3.1 | +11.9 ± 2.7 |
| Front line | +4.1 ± 3.0 | +13.5 ± 2.3 |
| Ready promotions | +4.1 ± 3.0 | +5.7 ± 2.9 |
| Soldier price | +1.9 ± 2.8 | +3.1 ± 2.6 |
| Great Generals forward | −1.1 ± 2.6 | |

- **Open lines and the front line do not overlap.** Together they came out 10.3 ± 6.9 points above their sum. I expected the opposite.
- **Open lines and ready captures may overlap,** by 14.1 ± 5.9 points. It is the largest of 15 pairs I checked, so chance could explain it.
- **The older parts are all smaller than in the first study.** The parent differs, so this is not a clean comparison. It does fit the tournament, where the v7 terms
  without safe promotions have so far scored about level with v6.

Cost: at a fixed depth 3, 48 boards, open lines took 3% more time with the engine of #402. #405 has since made it cheaper, and plays the same moves: 96 of 96 searches gave the same
move, score and node count.

## The one-second matches

Both colors from 36 holdout starts each, 35 in the third match, up to 1,000 plies. The lengths were fixed before the first game. No two matches share a start, but many starts come from different
plies of the same recorded games.

| Added | To | Games | Score | Pairs won, lost | Ended by last royal | Depth | Mean plies |
|---|---|---:|---:|---:|---:|---:|---:|
| Open lines | Lab390Q | 72 | 71.7% ± 4.3 | 24, 9 | 38 | 5.11 v 5.12 | 600 |
| Learned table | S12Q + open lines | 72 | 49.8% ± 4.2 | 16, 16 | 30 | 5.54 v 5.46 | 610 |
| Learned table + facts | S12Q + open lines | 70 | 60.7% ± 4.1 | 22, 9 | 32 | 5.54 v 5.58 | 529 |
| Ready promotions, soldier price, front line | S12Q + open lines + learned table + facts | 72 | 70.8% ± 4.3 | 24, 8 | 34 | 5.47 v 5.52 | 569 |

- **The learned table alone fades beside open lines.** At 300 ms the same step scored 65.3% ± 4.2 (#411). It still took more last royals, 19 to 11, and lost the games that stopped
  at a lead or the cap. So a small gain is possible.
- **The facts seem to carry the gain,** but that compares two matches from different starts: 10.9 ± 5.9 points apart.
- **The older parts do more here than the random sets suggested,** where they added about 10 points together at 300 ms. Longer games may explain it. #422 found that these terms
  trail on material early and lead later. The table and facts were also fitted with these parts in place, which may favor keeping them.
- I tested the older parts as one block, so which of them matters is open.

## The learned table on a second family

At 300 ms, from 51 study starts, the learned table scored **52.4% ± 3.4** on `pol7_BEDT_Light_S12EQ` with open lines on both sides. It won 29 pairs and lost 17. The table was fitted
to S12Q, not to this family.

**Judging on material may undersell this table.** In both of its matches it won the games that ended by a last royal, 27–11 here and 19–11 at one second, and did worse in games
that stopped earlier: 41% here, 38% there. It may trade material for position. Games that end early are not a fair sample, so this is a guess. The same
51 starts are now being played to their natural end.

## Limits

- The list had 234 starts for the random sets. I stopped after 184 to free the machine for the one-second games, and had looked at the results by then.
- 70% of those games did not finish and were judged on material, as in the first study. 89 of 368 took the last royal.
- About half of the one-second games did not end by a last royal: 24% reached 1,000 plies, 21% stopped at a lasting lead and 9% were drawn.
- All opponents are close relatives. Nothing here is at 60 s + 1 s.
- After seeing half of the second match I changed what would follow it. The third match was added, and the fourth now includes the facts. Neither had started.

## Reproduce

```sh
git apply --include=src/bin/combo.rs benchmarks/combinations_20270101/lab.patch
cargo build --release --bin combo
python3 benchmarks/combinations_20270102/lab.py 6Cm.nnue WORK    # agents, games and match lists
(cd WORK && combo match m11.jobs games.tsv 4)                    # the random sets. m12 to m16 are the matches
python3 benchmarks/combinations_20270102/tables.py               # every number above, from matches.csv
```

`matches.csv` has every game, with slot, ply, settings, result and depth. Boards that PR 401 discusses are left out.
