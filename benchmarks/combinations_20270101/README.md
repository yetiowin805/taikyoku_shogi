# Do the new agent ideas add up?

1 January 2027 · Offline games on four cores · Combines the settings of #372, #375, #377, #378 and #387

**Mostly yes.** Ready captures, ready promotions and a dearer Chariot Soldier each still gain on top of the others.
Together they scored **56.8% ± 3.0** against ready captures alone, at 300 ms a move from holdout starts.

**One pair clashes.** The Shitennou part of the royal price seems to cancel the Chariot Soldier's gain once ready promotions are on. Leave it out.

These are rough. Most games were stopped early and scored on material, and none used the tournament clock.

## Agents to consider

In this order. Each is played against the agent before it, or against Ready.

| | Agent | Opponent | Why |
|---:|---|---|---|
| 1 | Ready + promotions + Chariot Soldier | Ready | The best combination here |
| 2 | Ready + promotions | Ready | Shows which part works. The development study recommends it on its own |
| 3 | Agent 1 + safe promotions | Agent 1 | A new agent, not a fix. 54.5% ± 3.6 here, but 49.8% ± 1.5 at one second in its own study |

Start from the live BED Ready agent. It is the closest to what was tested, but the agents here also had the quiet mates of #366.
Ready promotions alone also held on a phase-table parent like BEDT. The Chariot Soldier price was never tried on one.

```sh
build="python3 deploy/policy_v6_agents.py RUN"
$build OUTPUT1 READY --combine promotions --combine soldier
$build OUTPUT2 READY --combine promotions
$build OUTPUT3 AGENT1 --combine safe-promotions    # once agent 1 is an entrant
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

Depth 3 on 60 recorded positions, against the same parent. No combination blows up more than ready captures do alone.

| Agent | Time | Nodes | Worst position, nodes |
|---|---:|---:|---:|
| Captures | 1.69x | 1.22x | 19.0x |
| Captures + promotions + soldier | 1.91x | 1.14x | 11.7x |
| Captures + promotions + soldier + safe promotions | 1.32x | 0.76x | 4.3x |

At 300 ms the combination reached 3.57 plies on average against 3.73 for ready captures. Its score includes that cost.

## Limits

- **Unfinished games.** 57% to 84% of games in each match stopped at 500 plies or at a settled lead. They score the leader's estimated winning chance, with 500 points for a spare royal.
- **Time.** 300 ms is well short of a tournament move. Several ideas in the other studies faded by one second.
- **Starts.** The 100 ms starts come from study games the ideas were developed on. The 40 holdout starts come from 25 games.
- **Two engines.** Rounds 1 and 2 ran on `4ebc944` with #378. Round 3 ran on `e6ca14a`, where ready captures have the early stops of #385. #388 makes those
  opt-in, so an agent built after it searches as in rounds 1 and 2. I did not replay round 3 that way.

## Reproduce

`tables.py` prints every number from `matches.csv` (one row per game, `slot` and `ply` give the start) and `depth3.csv`.

To replay, apply `lab.patch` at `de392d5` and build `combo`. For round 3, copy only its `src/bin/combo.rs` onto `e6ca14a`. `lab.py` rebuilds the agents, games
and jobs. Then run `combo match round1.jobs games.tsv 4`. Timed searches will not repeat exactly.
