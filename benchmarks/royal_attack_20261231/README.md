# What is a Shitennou worth?

31 December 2026 · Offline study at `cfa65c7`. The conditional price is now an opt-in engine setting. No existing agent changes.
Answers the [royal attack brief](../policy_four_20261231/royals.md) and follows [#366](../royal_safety_20261231/README.md).

**It depends on how many royals the enemy has left, and our evaluator ignores that.** We price a Shitennou at 600
everywhere. Raising it by 600 when the enemy is on its last royal, and lowering it by 300 otherwise, scored **57.1% ± 1.9**
against the policy_v5 leader with mate detection on. That was 200 games at 100 ms a move, from 100 starts not used in any other
match here. **It is free:** the engine version costs 0.2% ± 0.3% in search time.

**Nothing I tried on the finish itself won games.** I looked for the moves that decide it, for both sides, and found three things that look like mistakes.
Defenders give up in positions they can hold. Attackers lose a quarter of new Shitennou at once. Leaders walk into perpetual checks.
I mostly fixed the first and reduced the other two, yet every match came out close to even, as did a solver for forced mates.

All errors are standard errors.

**Update, 1 January:** in [whole games](../royal_gains_20270101/README.md) this price alone came out even. Together with a higher price for
Chariot Soldiers it gained about 50 Elo, so test the two together.

## Recommendations

1. **Test the conditional price at 1+1.** `deploy/policy_v6_agents.py` builds it, see [below](#build-the-agents). Try two agents on the best mate-aware parent:
   +600 against a last royal, and the same with −300 otherwise. Only the second has been played. Its gain came entirely from
   positions where the enemy was already on its last royal, so the −300 has yet to earn its place.
2. **Use a targeted match first.** Play the [435 starts of #366](../royal_safety_20261231/README.md#a-targeted-match) from both sides.
   Leave out the 100 used here, and the other 335 give 670 games of clean confirmation. That should give errors of about ±1.1 points,
   enough to see half the gain I measured.
3. **Then watch ordinary games.** The price also changes when agents promote a Chariot Soldier, spend material on the
   second royal, or trade a Shitennou. Only whole games test all of that.
4. **Do not enter the mate solver, the perpetual detector or the rule against wasted promotions.** The second look at forced losses
   is worth keeping in mind. It fixes a plain error at no cost, so use it if a slower match ever shows a gain. All of them are in the lab patch.
5. **For the promotion study:** stopping a Chariot Soldier matters far more once its enemy has one royal left.
6. **Put the next effort into the evaluation**, not into more rules around the finish. See [larger ideas](#larger-ideas).

## The evidence

### Recorded games

I compared results with the material lead in 1,818 recorded games, sampling every 20 plies from ply 100. The regression holds the lead, the
major pieces and the royals fixed. "Extra" is what a piece is worth beyond its present price.

| Piece, enemy on its last royal | Extra, all games | 1,294 earlier games |
|---|---:|---:|
| **Shitennou** | **705 ± 199** | 759 ± 245 |
| Chariot Soldier | 269 ± 76 | 214 ± 85 |
| Free King | 64 ± 76 | 121 ± 83 |
| Tengu | −3 ± 74 | 10 ± 81 |
| Great General | −122 ± 105 | −58 ± 123 |
| Hook Mover | −362 ± 119 | −318 ± 127 |

These are relative to the same piece facing two royals. **Hook Movers get no such bonus.** They finish as many games as Shitennou
(125 against 126), but only 4 of theirs came from a lead of 1,000 or less, against 44.

Safe squares around the royal did not raise the Shitennou's value. If anything it was worth more against a royal with many.
That agrees with #366: count royals, not exits.

### Promotions

These are all 549 Chariot Soldier promotions, on winning and losing sides, where the new Shitennou survived its own move and
the static lead was within 3,000. The price predicts a gain of about 505 points over the score before the move.

| Enemy royals | Promotions | Owner's score | Gain over the score before the move |
|---|---:|---:|---:|
| **One** | 209 | 0.730 | **1,052 ± 176** |
| Two | 340 | 0.434 | 5 ± 112 |

The held-out games agree: 1,108 ± 462 and −214 ± 346. Across all leads, 104 of 351 pieces promoted against one royal later made the
winning move, and 22 of 477 against two.

### Taking the piece away

A piece may look valuable only because winners have it. So I removed the Shitennou from 123 real positions and let the same
agent play both sides, with and without it.

| Enemy royals | Positions | Score with | Without | Worth, points per 100 games |
|---|---:|---:|---:|---:|
| **One** | 62 | 0.692 | 0.495 | **20.1 ± 5.3** |
| Two | 61 | 0.414 | 0.367 | 5.7 ± 3.9 |

On the usual curve that is about 1,200 points against one royal and 300 against two, which is where +600 and −300 come from. The held-out
positions gave 23.8 ± 8.2 and 4.7 ± 6.0. The gap between the rows is 14 ± 7, so the direction is firmer than the sizes.

## Matches

The parent is the policy_v5 leader (`Both_ExactDeep`) with `--mates`. Each start is played from both sides.

| Change | Time per move | Score | Starts | Last royals taken / lost |
|---|---:|---:|---:|---:|
| **+600 / −300, fresh starts** | 100 ms | **57.1% ± 1.9** | 100 | 79 / 54 |
| +600 / −300, first match | 100 ms | 52.7% ± 1.9 | 120 | 87 / 65 |
| +700, and +250 for each Chariot Soldier facing a last royal | 200 ms | 47.3% ± 1.5 | 80 | 9 / 10 |
| Mate solver | 200 ms | 50.3% ± 0.8 | 120 | 26 / 22 |

**The first match mixed two kinds of start.** From 63 starts with a Shitennou facing a last royal it scored 57.4% ± 2.5, which is what the
fresh starts then gave. From 57 where it faced two royals it scored 47.5% ± 2.7. The fresh starts are all of the first kind.

**Short games hide this gain.** The agent spends material on the attack. The first match stopped at 400 plies and scored
unfinished games on material, which gave 51.0% ± 1.6. I then had the parent play both sides of those 125 games for up to 300 more
plies, which gave the 52.7% above. The fresh match ran to 700 plies, and 39 of its 200 games were still unfinished.

**Do not read the third row as a verdict.** It stopped at 160 plies, with 127 of 160 games scored on material. I dropped it
before seeing how much that matters. The Chariot Soldier bonus is untested, not refuted.

**What to expect.** About 22% of the 561 games reach a close position with a Shitennou facing a last royal. Seven points there is
about 1.5 points per hundred games, or 10 Elo, if nothing changes elsewhere and the gain survives a longer clock. Neither is known.

At depth 3 the new price changed the chosen move in 32 of 91 of these positions. Nodes fell 15%.

## After the promotion

### The defender

In 73 of the 561 games a Shitennou made the winning move within 40 plies of promoting, 68 times against a last royal. I searched back from the end
for the loser's last turn that still held, using the agent without its shortlist as the judge.

**The promotion is usually not the end.** In 57 of the 73 games the loser could still hold after it. In 21 of those the
last chance was the very next move.

Then I asked today's agents for a move at each of those 73 turns, at one second each:

| Agent | Before the promotion | The next move | Later | All | Called lost |
|---|---:|---:|---:|---:|---:|
| The recorded move | 1 of 16 | 1 of 21 | 4 of 36 | 6 of 73 | |
| Leader with mates | 7 | 16 | 26 | 49 | 11 |
| **With the second look** | **12** | **18** | **26** | **56** | **2** |

**The leader sometimes gives up too early.** From depth 3 it searches only a shortlist. When everything on that list loses, it reports a forced loss,
although the saving move may simply not be on the list. It did so in 11 of these positions, all of which hold. The second look then
searches the moves that were left out, royal moves first. It never lost a position that the leader held. On 120 other positions it changed no move and took no extra time.

**It did not win games:** 49.4% ± 0.8 from 100 starts just after a promotion against a last royal. Such positions are rare, and the
side that finds the move is usually still much worse. The matched agent also tried more moves near the leaves after a losing pass. That
extra rule changed nothing I could measure.

### The attacker

These are the promotions that survived their own move, with the static lead within 3,000:

| Enemy on its last royal, Shitennou taken | Promotions | Static lead before | Owner's score |
|---|---:|---:|---:|
| By the next move | 58 | −43 | 44.8% ± 6.0 |
| 2 to 20 plies later | 7 | 423 | 57.1% ± 17.0 |
| **Later or never** | 144 | 561 | **85.1% ± 2.7** |

**A quarter of new Shitennou are lost at once**, 90 of 351 over all leads, nearly always for less than 300 points. The leader repeats 31 of those 90
moves. Refusing them changes its move in 45 positions and costs a median of 10 points by its own score, so they look like a cheap thing to stop.

**Stopping them did not help either.** An agent that never promotes into a capture for less than 300 points scored 50.6% ± 1.7
from those 90 positions, over 78 games. So the gap in the table
is probably about who can promote safely, not a mistake at the board.

## Sudden perpetuals

57 of the 561 games were draws. **25 ended in perpetual check on a last royal:** 19 by a Shitennou, three by a Great Hawk, two by a Primordial
Dragon and one by a Great Eagle. Seventeen more repeated for other reasons, mostly early shuffling, and 15 had no short cycle.

The side being checked was usually winning. Its lead was over 1,000 in 16 of the 25, and 6,301 in 21318. The other large ones are 21680, 21364 and 21406.

**I built a detector that proves these.** It looks for checks by those four pieces that repeat for ever whatever the defender
answers, within 20 positions. It finds 20 of the 25. It also shows that the weaker side misses some: of 18 sides that were 1,000 or more
behind and had one, 14 drew and four lost (21765 at turn 304, 21371 at 946, 21366 at 347, 21442 at 344).

**In single positions it works.** At 19 turns just before a perpetual, every recorded move allowed one and the leader's choice still
allowed 18. With the detector at every depth that fell to 8, usually at little cost to the lead. The same detector is
the judge here, so only matches settle it:

| Detector runs | Starts | Score |
|---|---|---:|
| At depth 1 and above | 100, after a promotion | 48.8% ± 1.4 |
| At every depth | 6 and 16 plies before the 25 perpetuals | 51.0% ± 1.6 |
| At depth 1 and above, and near the root | The same | 47.8% ± 2.0 |

**There is little to win.** If one side avoided every one of these draws and scored what its lead was worth, it would gain about 0.5 points per 100 games, or
3 to 4 Elo. At every depth the detector also takes about half as much time again in positions with a Shitennou facing a last royal.

## The mate solver

The solver looks for an unbroken line of checks that ends in mate, up to 7 plies, trying every legal answer. I
ran it before 45,712 moves in 124 of the games. It solved 471 of those positions and ran out of nodes in 9,446.

- **Agents miss many mates.** In 240 of the 471 the mover's search did not report a win. Few of these agents had #369's mate detection. Of those, 28 were mates in 3 and 58 in 5.
- **It rarely matters.** In 61 cases a side had such a mate at least once. It won 57 of those games and drew the other four. Only
  11 of the 61 led by under 1,500 at any of them.
- **The attack starts with quiet moves.** In 74 of 107 decisive games, the last unbroken line of checks began 7 plies or fewer before
  the end. In 21592 and 21679 there was no such line, even at 9 plies, until the mate in one at plies 873 and 298. That fits #366,
  where the last saving move came a median of 6 plies before the end.

In play the solver looked for our own mate before each search, and for the opponent's before accepting a new best move. It could spend
10% of the time on each, and more to find a defense when every shortlisted move lost. It changed 4 of 91 choices.

These games ended at 120 plies, which is a fair test for a tactical rule but still a short one. A solver that allows quiet
threats is a different and costlier idea. It belongs with the [quiet move study](../policy_four_20261231/quiet.md).

## Larger ideas

- **Teach the evaluator the interaction.** This is the one I would do first. The table in [#370](https://github.com/yetiowin805/taikyoku_shogi/pull/370) prices each
  piece by phase and cannot know the enemy's royal count. A second set of values for "enemy on its last royal" would. Fit it on
  game results, not on search scores, because the search shares the blind spot.
- **Use removal tests as labels.** One pair of games cost about a minute of one core. They measure what a piece causes, so a few hundred
  per piece would show which other prices depend on the situation. The Hook Mover and Chariot Soldier come first.
- **Price the spare royal by the threat.** Losing it adds about 900 points to an enemy Shitennou by these numbers. That matches the value found in
  [handicap games](../after_the_cap_20261226/README.md#2-the-spare-royal-is-worth-much-more-than-its-price). The conditional price
  already charges for it when a Shitennou is on the board.

## Limits

- **The clock.** 100 ms a move is about a tenth of tournament time. Deeper search may find some of this unaided.
- **One family.** Only the policy_v5 leader played, always against its own parent. The phase-table agents of policy_v5.1 price
  pieces differently, so the numbers need checking there.
- **The holdout.** I report it separately where I can, but the regression and first match used every split, and I had seen those results before
  choosing the price. The fresh starts come from the older games of #366, which overlap the games in the regression.
- **The new matches share the short clock** and stop at 100 to 300 plies, which left about half their games to be scored on material. They would show a gain of
  three or four points from these starts, but not one of a single point. Every one of them starts where the change should matter most.
- **An early run is not in the tables above.** The second look and the detector together scored 47.7% ± 4.0 over 14 starts at 200 ms. I stopped it to
  test them apart.
- **Removal positions** were chosen because the Shitennou still stood 20 plies later in the real game. That favors useful pieces, in both rows.
- **Unfinished games** are scored from the material lead. In the first match 71 were still unfinished after the extra plies.
- **Shared machine.** During part of the solver match the games shared four cores with another job. Both sides were slowed alike.

## Build the agents

`shitennou_price` is a new optional field of an agent's weights. `last` is added for owning any Shitennou while the enemy is on its last
royal, and `spare` for each one while it has another. It works on v10 agents, with a network or with the phase tables of
policy_v5.1, though I have not played it with those tables. It moves the strategic score only, so exchanges and pruning still use 600.

```sh
python3 deploy/policy_v6_agents.py RUN OUTPUT pol5_6CmW10_Reply20H_NQF_Both_ExactDeep --price 600 -300 200
```

`RUN` is a tournament run whose `state.json` lists the parent. The trial also gets the mates if its parent lacks them, so name a mate-aware
parent to test the prices alone. The third number is the later Chariot Soldier price. Use 0 for the agent studied here. The engine chose the same move, score and node count as the lab version in all 120 positions I tried at depth 3. For the cost I searched 60
positions to depth 4 with the price at zero, six times, against the parent.

## Reproduce

The tables need Python 3.10+, numpy and pandas:

```sh
python3 benchmarks/royal_attack_20261231/tables.py
```

The matches need a disposable checkout with [`lab.patch`](lab.patch). It never belongs in a tournament build.

```sh
study=$PWD/benchmarks/royal_attack_20261231
work=$(mktemp -d)
curl -fL https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/6Cm.nnue -o "$work/6Cm.nnue"
python3 "$study/lab.py" "$work/6Cm.nnue" "$work/lab"
git worktree add --detach "$work/repo" cfa65c7
git -C "$work/repo" apply "$study/lab.patch"
cargo build --manifest-path "$work/repo/Cargo.toml" --profile lab --bin royal_lab
mkdir "$work/out"
"$work/repo/target/lab/royal_lab" match "$work/lab/games.jsonl" "$work/lab/repeat.jobs" "$work/out"
```

Four copies of the last command can share one output directory. `lab.py` lists the other job files. Timed
searches vary, so expect the averages and not the exact games. `royal_lab mates` runs the solver over recorded games and `royal_lab value`
writes the regression panel.

### Files

- `value.csv.xz`: both sides every 20 plies, with `lead` from the side's own view. `old` marks the 1,322 earlier games.
- `promotions.jsonl.xz`: every Chariot Soldier promotion in the 561 games. `gone` is the ply when the piece was taken.
- `removal.jsonl.xz`, `matches.jsonl.xz`, `continued.jsonl.xz`: one row per game. `score` belongs to the candidate, or to the
  Shitennou's owner. `end` lists royals, Shitennou, Chariot Soldiers and pieces for Black, then White.
- `holds.jsonl.xz`: moves at the 73 last turns that held. `after` counts plies from the promotion, and `lost` means the agent reported a forced loss.
- `wasted.jsonl.xz`: moves at the 90 promotions taken at once.
- `draws.jsonl.xz`: every drawn game. `start` is where the cycle begins, `per` its length, and `lead` belongs to the side in check.
- `mates.jsonl.xz`: solved and unresolved positions. `turn` counts moves already played.
