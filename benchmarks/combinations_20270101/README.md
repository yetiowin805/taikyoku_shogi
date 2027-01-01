# Do the new agent ideas add up?

1 January 2027 · Offline games on four cores · Combines the settings of #372, #375, #377, #378, #387 and #393

**Yes, and the gain is larger at one second a move.** Ready captures, ready promotions, a dearer Chariot Soldier and the front line credit
scored **70.7% ± 3.3** against ready captures alone, over 100 games at one second from holdout starts. It took 38 last royals and lost 10.

**Safe promotions add to that.** On top of all four they scored **58.9% ± 4.5** over 80 more games at one second.

**It does not depend on one parent.** On a parent with phase tables the same combination scored **63.2% ± 3.5** at 300 ms.

**The front line credit matters most of the new parts, and the Chariot Soldier price least.** Part of the soldier's gain seems to repeat what
ready captures already give.

## Agents to consider

[`policy_v7_agents.py`](../../deploy/policy_v7_agents.py) (#396) already builds most of these. "Stack" is Ready + promotions + soldier + front line.

| | Agent | Opponent | Score here | How sure | In the v7 roster |
|---:|---|---|---:|---|---|
| 1 | **Stack + safe promotions** | Stack | 58.9% ± 4.5 at 1 s | **Medium to high.** Also +5.9 ± 2.5 points at 300 ms. On plain Ready its own study found 49.8% ± 1.5 at 1 s | **No.** `FERTM_Ready_S12Q` is closest |
| 2 | **Stack** | Ready | 70.7% ± 3.3 at 1 s | **High.** Two parents, holdout starts | `BED_Ready_Lab390` |
| 3 | Stack on phase tables | That Ready agent | 63.2% ± 3.5 at 300 ms | **High** that it gains, less sure how much. Tables rebuilt here | `FERTM_Ready_Form` |
| 4 | Stack without the soldier price | Stack | −3.1 ± 2.6 points at 300 ms | **Open question** | **No.** `S12NoCS` against `S12` is closest |
| 5 | Ready + promotions | Ready | 56.2% ± 2.9 at 100 ms | **Medium to high.** 57.3% ± 2.6 at 500 ms in its own study. The stack makes it less useful | No |

**The one worth adding is agent 1.** With `BED_Ready_Lab390` as an entrant:

```sh
python3 deploy/policy_v6_agents.py RUN OUTPUT pol7_BED_Ready_Lab390 --combine safe-promotions
```

On phase tables, give it `pol7_FERTM_Ready_Form` instead.

**What the v7 roster should show, if these results hold:**

- `S12L3` scores below `Form`. It has the full price that clashed with ready promotions here. `S12` keeps the bonus against a last royal but drops the
  penalty against a spare, a version I have not played.
- `FormNoP` and `S12NoP` score below `Form` and `S12`.
- `S12Q` scores above `S12`. If it does not, drop agent 1.
- `FormE` and `S12E` score about the same as `Form` and `S12`.
- `S12NoCS` scores level with `S12` or slightly below. If it is level or better, remove the soldier price.

**Leave out:**

| Idea | Why |
|---|---|
| The Shitennou price of +600 / −300, with ready promotions | 50.6% ± 2.5, see [the clash](#the-clash) |
| `early_stops` of #388, as a gain | 48.8% ± 2.8 over 120 games at 300 ms. Depth 3 took 2% less time and chose the same move on 59 of 60 boards. Harmless, but no reason to add it |
| `recheck_losses` | Worth perhaps 1 Elo on top of the stack, see [below](#a-second-look-at-forced-losses) |
| An opening book (#394) | Ken does not want a book to affect play |
| Spending more clock in the opening | 49.4% ± 2.3 over 80 holdout games in its own study |
| Dropping the capture search at quiet leaves | 49.5% ± 1.4 at 1 s in its own study |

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
| **Safe promotions** | **Captures + promotions + soldier + front line** | **1 s, holdout** | 40 | **58.9% ± 4.5** | 15 / 9 |
| Early stops | Captures + promotions + soldier + front line | 300 ms, holdout | 60 | 48.8% ± 2.8 | 13 / 10 |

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

## A second look at forced losses

I gave the stack each of the loser's last eight turns in the 404 decisive study and holdout games, at one second. It believed 1,007 of those boards lost. With
`recheck_losses` it found a way out on 35 of them, in 32 games. I played on from the earliest one in each of the 32, with and without the setting.

**It saved one game**, slot 21445 at ply 306, and lost the other 31. In most of them the side was already thousands of points behind. One saved game in 404
losses is about 1 Elo, with a wide margin. The setting's own study now estimates 5. It costs nothing in ordinary positions, so it can ride along but does not need its own entry.

These are losses by other agents, searched only near the end, so a mistake the stack would make itself earlier is not counted.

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
  with 500 points for a spare royal. At one second I played up to 1,000 plies and asked for a clearer lead, and 43% and 60% were still unfinished.
- **The clock.** One second for every move is close to the tournament's 60 s + 1 s, but it is not that clock. The early stops and the phase-table match were played only at 300 ms.
- **Ready, not the field.** Every match is between close relatives. A gain against a sibling can shrink against other agents.
- **Starts.** All come from plies 60 to 240 of recorded games. The random sets and the 100 ms matches use study games, where the ideas were developed. The holdout matches
  use different turns each time, but rounds share games, and the other studies used holdout games too.
- **Stopping.** The random sets were planned for 500 games and cut to 300 for time, after I had seen part of the results.
- **Engines.** Rounds 1 and 2 ran on `4ebc944` with #378, round 3 on `e6ca14a`, round 4 on `33cff7d` with #388, and rounds 5 to 9 on that plus #389. Only round 3 and the
  early stops match had those of #385.

## Reproduce

`tables.py` prints every number from `matches.csv` (one row per game, `slot` and `ply` give the start), `recheck.csv` and `depth3.csv`.

To replay, apply `lab.patch` at `de392d5` and build `combo`. For later rounds, copy only its `src/bin/combo.rs` onto the engine named above. `lab.py` rebuilds the agents, games
and jobs. Then run `combo match round1.jobs games.tsv 4`. Timed searches will not repeat exactly.
