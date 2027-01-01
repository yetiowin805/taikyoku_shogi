# Do the new agent ideas add up?

1 January 2027 · Offline games on four cores · Combines the settings of #372, #375, #377, #378, #387 and #393

**Yes, and the gain is larger at one second a move.** Ready captures, ready promotions, a dearer Chariot Soldier and the front line credit
scored **70.7% ± 3.3** against ready captures alone, over 100 games at one second from holdout starts. It took 38 last royals and lost 10.

**It does not depend on one parent.** On a parent with phase tables the same combination scored **63.2% ± 3.5** at 300 ms.

**The front line credit matters most of the new parts, and the Chariot Soldier price least.** Part of the soldier's gain seems to repeat what
ready captures already give.

## Agents to consider

| | Agent | Opponent | Score here | How sure |
|---:|---|---|---:|---|
| 1 | **Ready + promotions + soldier + front line** | Ready | 70.7% ± 3.3 at 1 s | **High.** Two parents, holdout starts, mostly finished games |
| 2 | The same four on a phase-table Ready agent | That agent | 63.2% ± 3.5 at 300 ms | **High** that it gains, less sure how much. Tables rebuilt here |
| 3 | Agent 1 + safe promotions | Agent 1 | +5.9 ± 2.5 points at 300 ms | **Medium.** Its own study found 49.8% ± 1.5 at 1 s. A one-second match is running |
| 4 | Agent 1 without the soldier price | Agent 1 | −3.1 ± 2.6 points at 300 ms | **Open question.** Tests the weakest part |
| 5 | Ready + promotions | Ready | 56.2% ± 2.9 at 100 ms | **Medium to high.** 57.3% ± 2.6 at 500 ms in its own study. Agent 1 makes it less useful |
| 6 | Agent 1 with an opening book (#394) | Agent 1 | Not tried here | **Low to medium.** 56.5% ± 3.7 in its own study, from 26 openings |

If there is room for only two, enter 1 and 3. Start from the live BED Ready agent for 1, and from the FERTM one for 2.
They are the closest to what was tested, except that BED lacks the quiet mates of #366.

**What would change the order:**

- Agent 3 moves to the top if safe promotions hold at one second. If they come out level, drop it.
- If agent 4 wins or draws level, remove the soldier price from every combination.
- If agent 2 beats agent 1 head to head, build the next ones on phase tables.

```sh
build="python3 deploy/policy_v6_agents.py RUN"
new="--combine promotions --combine soldier --combine formation"
$build OUTPUT1 READY $new                                  # 1, and 2 from a phase-table READY
$build OUTPUT5 READY --combine promotions                  # 5
$build OUTPUT3 AGENT1 --combine safe-promotions            # 3, once agent 1 is an entrant
$build OUTPUT4 READY --combine promotions --combine formation  # 4, paired with READY
```

`READY` is the live agent's ID. Settings it already has are skipped. Each `pair.json` pairs the new agent with its parent, so for 4 change the opponent
to agent 1. The engine must include #393, or it silently ignores the front line credit.

**Leave out:**

| Idea | Why |
|---|---|
| The Shitennou part of the price, with ready promotions | 50.6% ± 2.5, see [the clash](#the-clash) |
| Spending more clock in the opening | 49.4% ± 2.3 over 80 holdout games in its own study |
| Dropping the capture search at quiet leaves | 49.5% ± 1.4 at 1 s in its own study |
| `recheck_losses`, as a separate entry | Worth an estimated 9 Elo, too little to see. It changed nothing in 60 ordinary positions and can be added later |
| `early_stops` of #388 | Made to keep old agents unchanged. Only a speed choice, not tested on its own here |

## Which parts earn their place

Both sides got a random set of the five parts, each present 70% of the time. 149 starts from study games, both colors, at 300 ms. Points are out of 100.

| Part | Adds, with the others mixed in |
|---|---:|
| Front line | **+13.5 ± 2.3** |
| Ready captures | **+11.9 ± 2.7** |
| Safe promotions | +5.9 ± 2.5 |
| Ready promotions | +5.7 ± 2.9 |
| Soldier price | +3.1 ± 2.6 |

**One pair overlaps.** Ready captures and the soldier price together are worth 13.1 ± 5.7 points less than their sum. That is the largest of ten pairs I
checked, so one this size is not surprising by chance. No other pair stands out.

The soldier price did better in the direct match below, 57.4% ± 2.2 at 100 ms. So it may be a gain that fades with time, or noise in either test.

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
| **Promotions + soldier + front line** | **Captures, on phase tables** | 300 ms, holdout | 50 | **63.2% ± 3.5** | 16 / 3 |
| **Promotions + soldier + front line** | **Captures** | **1 s, holdout** | 50 | **70.7% ± 3.3** | 38 / 10 |

**In its own 300 ms match, the front line credit won on material more than on royals.** In its 58 finished games it scored 52.6%. The unfinished ones, scored on
material, gave 58.4%. The credit pays for light pieces at home, and the one-second games suggest the lead does turn into wins. I have not isolated it there.
Its own study found 53.8% ± 2.0 on a phase-table parent without the soldier price.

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

- **Unfinished games.** At 300 ms or less, 57% to 84% of games stopped at 500 plies or at a settled lead. They score the leader's estimated winning chance,
  with 500 points for a spare royal. At one second I played up to 1,000 plies and asked for a clearer lead, and 43% were still unfinished.
- **The clock.** One second for every move is close to the tournament's 60 s + 1 s, but it is not that clock.
- **Ready, not the field.** Every match is between close relatives. A gain against a sibling can shrink against other agents.
- **Starts.** All come from plies 60 to 240 of recorded games. The random sets and the 100 ms matches use study games, where the ideas were developed. The holdout matches
  use different turns each time, but rounds share games, and the other studies used holdout games too.
- **Stopping.** The random sets were planned for 500 games and cut to 300 for time, after I had seen part of the results.
- **Engines.** Rounds 1 and 2 ran on `4ebc944` with #378, round 3 on `e6ca14a`, round 4 on `33cff7d` with #388, and rounds 5 to 8 on that plus #389. Only round 3 had the
  early stops of #385.

## Reproduce

`tables.py` prints every number from `matches.csv` (one row per game, `slot` and `ply` give the start) and `depth3.csv`.

To replay, apply `lab.patch` at `de392d5` and build `combo`. For later rounds, copy only its `src/bin/combo.rs` onto the engine named above. `lab.py` rebuilds the agents, games
and jobs. Then run `combo match round1.jobs games.tsv 4`. Timed searches will not repeat exactly.
