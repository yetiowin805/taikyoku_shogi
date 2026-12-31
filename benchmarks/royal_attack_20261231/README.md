# What is a Shitennou worth?

31 December 2026 · Offline study at `cfa65c7`. No engine, agent or tournament setting changed.
Answers the [royal attack brief](../policy_four_20261231/royals.md) and follows [#366](../royal_safety_20261231/README.md).

**It depends on how many royals the enemy has left, and our evaluator ignores that.** We price a Shitennou at 600
everywhere. Raising it by 600 when the enemy is on its last royal, and lowering it by 300 otherwise, scored **57.1% ± 1.9**
against the policy_v5 leader with mate detection on. That was 200 games at 100 ms a move, from 100 starts not used in any other
match here. The change is a few lines of evaluation and costs next to nothing to compute.

**A solver for forced mates did not help.** It finds mates the agents miss, but almost always for a side that wins anyway.

All errors are standard errors.

## Recommendations

1. **Build the conditional price as an opt-in setting and test it at 1+1.** Try two agents on the best mate-aware parent:
   +600 against a last royal, and the same with −300 otherwise. Only the second has been played. Its gain came entirely from
   positions where the enemy was already on its last royal, so the −300 has yet to earn its place.
2. **Use a targeted match first.** Play the [435 starts of #366](../royal_safety_20261231/README.md#a-targeted-match) from both sides.
   Leave out the 100 used here, and the other 335 give 670 games of clean confirmation. That should give errors of about ±1.1 points,
   enough to see half the gain I measured.
3. **Then watch ordinary games.** The price also changes when agents promote a Chariot Soldier, spend material on the
   second royal, or trade a Shitennou. Only whole games test all of that.
4. **Do not enter the mate solver**, or spend more on longer lines of checks.
5. **For the promotion study:** stopping a Chariot Soldier matters far more once its enemy has one royal left.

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

- **Teach the evaluator the interaction.** The table in [#370](https://github.com/yetiowin805/taikyoku_shogi/pull/370) prices each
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
- **Removal positions** were chosen because the Shitennou still stood 20 plies later in the real game. That favors useful pieces, in both rows.
- **Unfinished games** are scored from the material lead. In the first match 71 were still unfinished after the extra plies.
- **Shared machine.** During part of the solver match the games shared four cores with another job. Both sides were slowed alike.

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

Four copies of the last command can share one output directory. `price`, `flat`, `solver` and `removal` are the other job files. Timed
searches vary, so expect the averages and not the exact games. `royal_lab mates` runs the solver over recorded games and `royal_lab value`
writes the regression panel.

### Files

- `value.csv.xz`: both sides every 20 plies, with `lead` from the side's own view. `old` marks the 1,322 earlier games.
- `promotions.jsonl.xz`: every Chariot Soldier promotion in the 561 games. `gone` is the ply when the piece was taken.
- `removal.jsonl.xz`, `matches.jsonl.xz`, `continued.jsonl.xz`: one row per game. `score` belongs to the candidate, or to the
  Shitennou's owner. `end` lists royals, Shitennou, Chariot Soldiers and pieces for Black, then White.
- `mates.jsonl.xz`: solved and unresolved positions. `turn` counts moves already played.
