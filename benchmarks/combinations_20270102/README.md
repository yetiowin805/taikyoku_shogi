# Which parts of the combination still pay, and what goes with open lines?

2 January 2027 · Offline games on four cores · Follows [the first combination study](../combinations_20270101/README.md) · Combines #402 and #411 with the policy_v7 settings

**Open lines is the largest gain of any part we have, and it adds to the front line credit.** With safe promotions always on, it is worth
**+14.4 ± 2.7 points** out of 100 at 300 ms a move. The next best, ready captures, is worth +6.8 ± 3.1.

**Leave out the part that credits Great Generals further forward.** It was worth −1.1 ± 2.6 here, and 48.5% ± 4.5 alone on a second family (#410).
`--combine open-lines` now builds the setting without it.

**Three one-second matches are still running.** See [below](#still-running).

## Agents to enter

| | Agent | Build with | Engine | Compare with |
|---:|---|---|---|---|
| 1 | `pol7_FERTM_Ready_S12Q` + open lines + learned table | `learned_table_agents.py RUN OUTPUT PARENT --open-lines` | #402 or later | 2 and 3 |
| 2 | `pol7_FERTM_Ready_S12Q` + open lines | `policy_v6_agents.py RUN OUTPUT PARENT --combine open-lines` | #402 or later | Parent |
| 3 | `pol7_FERTM_Ready_S12Q` + learned table | `learned_table_agents.py RUN OUTPUT PARENT` | Today's | Parent |
| 4 | `pol7_BED_Ready_Lab390Q` + open lines | As 2 | #402 or later | Parent |
| 5 | `pol7_BEDT_Light_S12EQ` + open lines | As 2 | #402 or later | Parent |
| 6 | `pol7_BEDT_Light_S12EQ` + open lines + learned table | As 1 | #402 or later | 5 |
| 7–9 | `pol6_FERTM_ReadyS12`, `pol6_BEDT_Light` and `pol7_BEDT_Light_Form`, each + safe promotions | `policy_v6_agents.py … --combine safe-promotions` | Today's | Parent |

This list replaces the one in #406. It keeps that list's square of v6 and v7 terms with and without safe promotions (7–9), and drops two agents:

- The separate copy with `general_rank` 0. Every open lines agent now has that.
- `pol7_FERTM_Light_S12` with safe promotions. A longer test in "Explain search tree blowups" now finds safe promotions about level at one second.

An engine older than #402 **silently ignores** `open_lines`, and the agent then plays as its parent. Update the engine first, and check that it refuses a
model with `"open_lines": {"bogus": 1}`.

Lab390Q cannot take the learned table, because it scores with the neural network.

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

## Still running

One second a move, both colors from 36 holdout starts each, up to 1,000 plies. The lengths were fixed before the first game.

| Match | Question |
|---|---|
| Lab390Q + open lines v Lab390Q | Do open lines also pay on the neural network family? |
| S12Q + open lines + learned table v S12Q + open lines | Does the learned table still add, at a longer time? |
| S12Q + open lines + learned table v the same without ready promotions, soldier price and front line | Do the older parts still pay, or can they go? |

A fourth, at 300 ms from 51 study starts, tries the learned table on `BEDT_Light_S12EQ`, a family it was not fitted to.

## Limits

- I planned 300 starts for the random sets and stopped after 184 to free the machine for the one-second games. I had looked at the results by then.
- 70% of those games did not finish and were judged on material, as in the first study. The mate itself was seen in 89 of 368.
- All parents are our own recent agents. Nothing here is at 60 s + 1 s.

## Reproduce

```sh
git apply --include=src/bin/combo.rs benchmarks/combinations_20270101/lab.patch
cargo build --release --bin combo
python3 benchmarks/combinations_20270102/lab.py 6Cm.nnue WORK    # agents, games and match lists
(cd WORK && combo match m11.jobs games.tsv 4)                    # the random sets
python3 benchmarks/combinations_20270102/tables.py               # every number above, from matches.csv
```

`matches.csv` has every game, with slot, ply, settings, result and depth. Boards that PR 401 discusses are left out.
