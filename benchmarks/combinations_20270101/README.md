# Do the new agent ideas add up?

1 January 2027 · Offline games on four cores · Combines the settings of #372, #375, #377, #378, #387 and #393

**Mostly yes.** Ready captures, ready promotions and a dearer Chariot Soldier each still gain on top of the others.
Together they scored **56.8% ± 3.0** against ready captures alone, at 300 ms a move from holdout starts.

**The front line credit of #393 adds to that.** On top of all three it scored **56.7% ± 2.5** over 200 holdout games.

**One pair clashes.** The Shitennou part of the royal price seems to cancel the Chariot Soldier's gain once ready promotions are on. Leave it out.

These are rough. Most games were stopped early and scored on material, and none used the tournament clock.

## Agents to consider

In this order, each with the opponent it should be paired with.

| | Agent | Opponent | Why |
|---:|---|---|---|
| 1 | Ready + promotions + Chariot Soldier | Ready | The best combination here |
| 2 | Agent 1 + front line | Agent 1 | The strongest stack I have tested. Needs #393 |
| 3 | Ready + promotions | Ready | Shows which part works. The development study recommends it on its own |
| 4 | Agent 1 + safe promotions | Agent 1 | A new agent, not a fix. 54.5% ± 3.6 here, but 49.8% ± 1.5 at one second in its own study |

Start from the live BED Ready agent. It is the closest to what was tested, but the agents here also had the quiet mates of #366.
Ready promotions alone also held on a phase-table parent like BEDT. The Chariot Soldier price was never tried on one.

```sh
build="python3 deploy/policy_v6_agents.py RUN"
$build OUTPUT1 READY --combine promotions --combine soldier
$build OUTPUT3 READY --combine promotions
# Once agent 1 is an entrant:
$build OUTPUT2 AGENT1 --formation                  # from #393
$build OUTPUT4 AGENT1 --combine safe-promotions
```

`READY` is the live agent's ID. Settings it already has are skipped, and each `pair.json` pairs the new agent with its parent.

**Not for the list:** the full price of #378 together with ready promotions. `recheck_losses` can be combined, but its estimated
9 Elo is too small to see here. I only checked that it changes nothing in ordinary positions.

## The matches

Both colors from each start. The parent is the policy_v5 leader with the quiet mates. "Price" is +600 / −300 for Shitennou and +200 for
Chariot Soldiers. "Soldier" is the +200 alone. Errors are standard errors, and count starts from one recorded game together.

| Added | On top of | Time | Starts | Score | Last royals taken / lost |
|---|---|---:|---:|---:|---:|
| Promotions | Captures | 100 ms | 60 | 56.2% ± 2.9 | 16 / 7 |
| Price | Nothing | 100 ms | 60 | 54.4% ± 2.9 | 16 / 6 |
| Price | Captures | 100 ms | 60 | 56.3% ± 3.1 | 21 / 4 |
| **Price** | **Captures + promotions** | 100 ms | 60 | **50.6% ± 2.5** | 7 / 7 |
| **Soldier** | **Captures + promotions** | 100 ms | 60 | **57.4% ± 2.2** | 19 / 6 |
| Promotions | Captures + price | 100 ms | 25 | 60.5% ± 4.8 | 9 / 1 |
| **Promotions + soldier** | **Captures** | 300 ms, holdout | 40 | **56.8% ± 3.0** | 21 / 7 |
| Safe promotions | Captures + promotions + soldier | 300 ms, holdout | 40 | 54.5% ± 3.6 | 13 / 6 |
| **Front line** | **Captures + promotions + soldier** | 300 ms, holdout | 100 | **56.7% ± 2.5** | 22 / 19 |

**The front line credit won on material more than on royals.** In the 58 finished games it scored 52.6%. The unfinished ones, scored on
material, gave 58.4%. The credit pays for light pieces at home, so check in full games that the lead turns into wins.
Its own study found 53.8% ± 2.0 on a phase-table parent without the soldier price.

Front line and safe promotions have not been tried together.

## The clash

On the same 60 starts, the soldier price alone did 6.8 ± 3.6 points better than the full price. That is suggestive, not settled: I compared several
combinations, and a gap this size could still be chance.

**A likely cause.** Playing a promotion to Shitennou gains about 505 points by the piece table. Ready promotions pay 253 of that to the side to move before
it plays. The full price takes 300 back while the enemy has a spare royal, so playing the promotion is then worth 205, less than having it ready.
I have not traced this in games.

**Two repairs failed.** Both are only in the lab patch.

| Repair | Against | Starts | Score |
|---|---|---:|---:|
| Ready promotions use the conditional price | Captures + promotions + price | 24 | 41.1% ± 4.7 |
| Credit the better of a ready capture and a ready promotion, since a side has one move | Captures + promotions | 25 | 47.5% ± 3.4 |

The first should have helped if the explanation above were the whole story, so treat that explanation with care. I stopped both early to spend the time on other pairs.

## Cost

Depth 3 on 60 recorded positions, against the same parent. The front line row is from round 4, the others from round 3. No combination blows up more than ready captures do alone.

| Agent | Time | Nodes | Worst position, nodes |
|---|---:|---:|---:|
| Captures | 1.69x | 1.22x | 19.0x |
| Captures + promotions + soldier | 1.91x | 1.14x | 11.7x |
| Captures + promotions + soldier + front line | 1.71x | 1.10x | 6.6x |
| Captures + promotions + soldier + safe promotions | 1.32x | 0.76x | 4.3x |

At 300 ms the combination reached 3.57 plies on average against 3.73 for ready captures. Its score includes that cost.

## Limits

- **Unfinished games.** 57% to 84% of games in each match stopped at 500 plies or at a settled lead. They score the leader's estimated winning chance, with 500 points for a spare royal.
- **Time.** 300 ms is well short of a tournament move. Several ideas in the other studies faded by one second.
- **Starts.** The 100 ms starts come from study games the ideas were developed on. The 40 holdout starts of round 3 come from 25 games, and the 100 of round 4, which are different turns, from 51. The two rounds share some games.
- **Three engines.** Rounds 1 and 2 ran on `4ebc944` with #378. Round 3 ran on `e6ca14a`, where ready captures have the early stops of #385. #388 makes those
  opt-in, so an agent built after it searches as in rounds 1 and 2. Round 4 ran on `33cff7d` (#393) with #388 merged, so with the early stops off.

## Reproduce

`tables.py` prints every number from `matches.csv` (one row per game, `slot` and `ply` give the start) and `depth3.csv`.

To replay, apply `lab.patch` at `de392d5` and build `combo`. For round 3, copy only its `src/bin/combo.rs` onto `e6ca14a`, and for round 4 onto `33cff7d` with #388. `lab.py` rebuilds the agents, games
and jobs. Then run `combo match round1.jobs games.tsv 4`. Timed searches will not repeat exactly.
