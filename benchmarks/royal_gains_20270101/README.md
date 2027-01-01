# Where is the larger gain in royal play?

1 January 2027 · Offline study at `cfa65c7` · Follows [What is a Shitennou worth?](../royal_attack_20261231/README.md)

**It lies in the fight to get a Shitennou there, before it faces a last royal.** Extra thinking time in that earlier phase is worth a lot.
Once the Shitennou has arrived it is worth little.

**Paying more for Chariot Soldiers then gains about 50 Elo in whole games.** The agent adds 200 points for each of its Chariot Soldiers
once the enemy is on its last royal, on top of the conditional Shitennou price. It scored **58.2% ± 3.4** at 100 ms a move and
**57.0% ± 3.7** at 300 ms from starts it had not played. The Shitennou price without it came out even in whole games, and the Chariot Soldier
price without the Shitennou one did about as well as both.

All errors are standard errors. Each start is played from both sides.

## Recommendations

1. **Test the two prices together at 1+1.** They are an opt-in setting: `deploy/policy_v6_agents.py RUN OUTPUT PARENT --price 600 -300 200`.
   This replaces my earlier advice to test the Shitennou price alone.
2. **Look for more in the same phase.** One side is down to its last royal in about 60% of plies, and for most of those no Shitennou
   faces it yet. Anything that helps a side promote, or stops the other, belongs here.
3. **Stop working on the finish.** That includes extra clock time for it.
4. **Do not raise the price of the spare royal** by 800 points. Raising it by 400 is still open.

## What each direction could be worth

I gave one side three times the thinking time, but only in one phase, and played whole games from positions where both sides still had two royals.
The score shows how much better play in that phase can win.

| Triple time only while | Share of plies in these games | Score | Elo | Last royals taken / lost |
|---|---:|---:|---:|---:|
| Both sides have a spare royal | 38% | 65.5% ± 4.7 | 111 | 21 / 11 |
| **A side is on its last royal, and no Shitennou faces it** | **52%** | **64.7% ± 5.3** | **105** | 23 / 13 |
| A Shitennou faces a last royal | 5 to 11% | 52.6% ± 4.7 | 18 | 16 / 11 |

These are 30 starts each at 100 ms. They explain the earlier failures: a mate solver, a second look at forced losses, a perpetual detector and a rule
against wasted promotions all act in the last row or next to it. That row also covers the fewest moves.

A longer think is not the same as a better rule, so these are guides and not limits. An evaluation change can gain more than extra time does, or nothing.

## The ranking

| Direction | Evidence | My estimate |
|---|---|---|
| **Value a Chariot Soldier by the enemy's royals** | 57.6% ± 2.5 over 100 starts, in two matches | 53 ± 18 Elo at this speed, probably less at 1+1 |
| Other ways to win the promotion fight | Triple time there is worth about 105 Elo | Large, but no second candidate yet |
| Price the spare royal higher | +400: 53.6% ± 5.0. +800: 32.7% ± 7.2 | Somewhere from a small loss to 60 Elo |
| The Shitennou price alone | 49.4% ± 2.9 in whole games | About zero |
| Price Hook Movers lower late | 49.5% ± 3.5, on top of both prices | About zero |
| Rules for the finish | Four matches close to even | Under 10 Elo |
| Avoiding perpetual checks | Every one avoided | 3 to 4 Elo |

## The matches

The parent is the policy_v5 leader (`Both_ExactDeep`) with mates. Starts are plies 80 to 220 of recorded games, within 500 points, one per pair of games.
Games run to the end or for 800 more plies.

| Change | Time per move | Score | Starts | Last royals taken / lost |
|---|---:|---:|---:|---:|
| **Shitennou +600 / −300 and Chariot Soldier +200** | 100 ms | **58.2% ± 3.4** | 50 | 32 / 16 |
| **The same, on the other 50 starts** | 300 ms | **57.0% ± 3.7** | 50 | 32 / 15 |
| Chariot Soldier +200 only | 100 ms | 57.0% ± 3.8 | 50 | 27 / 19 |
| Shitennou +600 / −300 and Chariot Soldier +400 | 100 ms | 58.5% ± 3.4 | 50 | 37 / 20 |
| Shitennou +600 / −300 only | 100 ms | 49.4% ± 2.9 | 50 | 23 / 24 |
| Spare royal +400, in all prices | 100 ms | 53.6% ± 5.0 | 35 | 21 / 13 |
| Spare royal +400, in the evaluation only | 100 ms | 50.7% ± 3.7 | 35 | 15 / 15 |
| Spare royal +800, in the evaluation only | 100 ms | 32.7% ± 7.2 | 18 | 6 / 15 |

**The Chariot Soldier does the work, and its exact price matters little.** The three versions at 100 ms used the same 50 starts, so they are
not independent evidence, and they are too close to rank.

**The gain is in finished games too.** With both prices the agent took 64 last royals and lost 31 over the two matches. It also kept its own spare more often:
it finished with 1.33 royals on average, against 0.82 for the parent.

**Why it should work.** A Shitennou facing a last royal is worth about 1,200 points, and a Chariot Soldier is the only way to get one. We price the soldier at
95 whatever the enemy has left. The [recorded games](../royal_attack_20261231/README.md#recorded-games) put its extra value there at 269 ± 76. The agent
now has a reason to take the enemy's spare royal while it still has Chariot Soldiers, and to keep those soldiers afterwards.

**The Shitennou price alone did better before**, at 57.1% ± 1.9. Those games started just after a promotion against a last royal, which is the one place it
matters. Few whole games get there early enough.

## Hook Movers: a good fit that failed

I fitted the recorded results again with a separate value for each major piece once either side is on its last royal. Hook Movers
stood out, worth about 650 points less than before (± 170), whichever side was down to one. I took 500 off each in that phase and matched it against the
agent with both prices. It scored **49.5% ± 3.5** over 50 starts at 100 ms, with 24 last royals taken and 24 lost.

The same kind of fit was right about the Chariot Soldier, so it can suggest a price but not settle one.

## How the spare royal goes

In 356 of the 365 recorded games from the opening, one side lost its spare royal first, at a median of ply 246. In 331 of those the attacker gave up the capturing
piece for it, usually a Rain Demon or a Great Eagle, at a median price of 176 points. The loser's material fell by a median of 210 points.

**That looks far too cheap.** Within 1,500 points, the losers scored 0.380 where their lead predicts 0.500. Yet pricing the spare higher did not clearly
win games, as [an earlier match](../after_the_cap_20261226/README.md#2-the-spare-royal-is-worth-much-more-than-its-price) also found. These jumpers
reach over everything, so the trade may be hard to refuse at any price.

## Limits

- **The clock.** 300 ms is still a third of tournament time. Another study saw a promotion term fall from 60% at 200 ms to about level at 500 ms.
- **The Hook Mover match** looked good early, at 60% after 21 starts. Read any match here of under 50 starts with that in mind.
- **Few starts.** A true gain of 20 Elo would fit both matches. The 300 ms match was planned after seeing the 100 ms one, on starts the agent had not played.
- **Early stops.** I ended the spare royal matches early, +800 because it was losing badly. The time matches were cut from 50 starts to 30 to save time.
- **Unfinished games**, about 40% of all, go to the side ahead, with 500 points for having a spare royal. Without that bonus the two matches
  give 56.9% and 56.3%.
- **One family.** Only the policy_v5 leader played. The phase tables of policy_v5.1 and the ready captures of #372 may overlap with these prices.

## Reproduce

`python3 benchmarks/royal_gains_20270101/tables.py` rebuilds the numbers. It needs numpy and pandas.

- `matches.jsonl.xz`: one row per game. `slot` and `turn` give the start. `own` and `other` list royals, Shitennou, Chariot Soldiers and pieces at the end.
- `spares.jsonl.xz`: how each first spare royal was lost. `i` is the index of the move.

To play the games, build [the lab patch](../royal_attack_20261231/README.md#reproduce). The agents differ only in `weights.lab`: `hunter` 600, `sh_spare` −300
and `chariot_last` 200 for the prices, `hook_last` −500 for the Hook Mover, and `spare` for the spare royal. "In all prices" raises King and CrownPrince in `weights.piece` instead. A job's
`boost`, such as `["last", 3.0]`, multiplies the candidate's time in one phase.
