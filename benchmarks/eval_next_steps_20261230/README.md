# What should follow v10?

30 December 2026 · Offline study at `de8f0d3`. No production code, agents or tournament settings changed.

**Test a search rule before another evaluation term.** When a big capture threatens us, our agents
often throw away an unrelated piece. The forced recapture uses up the two plies in which the search would have
seen the threat land, so the giveaway looks like a defence. The threat is still there afterwards.

- It happens 11 times per side per game and costs about 1,070 points, more than a Great General.
- Two small rules remove most of it and make the search 25–33% *cheaper* at equal depth on ordinary positions.
- `v10_6CmB_W40_P10` with both rules beat itself without them: 69% ± 4 at fixed depth 2, and 68% ± 3 at 1 second
  a move ([results](#two-rules)). The tournament searches about one ply deeper, so this still needs a real test.

Among the refinements in the [handoff](../eval_handoff_20261229/README.md), one is worth a slot: fade the network
as pieces leave the board. The rest should be dropped or are too small to measure (see [the table](#the-refinements)).

## What to run

| Priority | Entrant | Question it settles |
|---|---|---|
| 1 | `v10_6CmB_W40_P10` with both rules | Does the gain survive at tournament depth? |
| 2 | The best policy v2 or v3 agent with both rules | Does it transfer? Policy v2 agents make the same mistake at the same depths. |
| 3 | `v10_6CmB_W40_P10`, network 10% early and 2% late | Is the network's late contribution noise? |

Pair each with its own parent, colours swapped, for about 100 games. That gives ±32 Elo. The usual 20 games give
±75, which cannot separate any of the variants discussed here. Run entrant 1 first, and add entrant 2 only if it is
ahead.

## The giveaway

Slot 20385, turn 2, corrected rules. White's `v10_6CmB_W40_P10` is facing a capture worth 2,299 points. It
promotes a Flying General deep in Black's camp and loses it to the very next move, for a net loss of 401.
The 2,299-point threat has not changed. Two turns later it does the same with its other Flying General.
Fresh searches of both positions choose a giveaway at depths 1 to 3 and stop at depth 4.

I count a giveaway when a safe piece is taken by the very next move, at a net cost of at least 20 points, while a threat
of at least 100 elsewhere stays on the board. The threat nearly always does: a giveaway got rid of it 1% of the time.

| | 1,156 games, old rules | 26 games, corrected rules |
|---|---:|---:|
| Giveaways per side per game | 11.2 | 8.4 |
| Points lost per side per game | 1,070 | 923 |
| Threat still there after the recapture, at 80% of its size or more | 96% | 94% |

**Shallow searches do it most.** In the original sample, 43% of moves were searched to depth 3 or less.

| Giveaways per 1,000 moves, by completed depth | 2 | 3 | 4 | 5 |
|---|---:|---:|---:|---:|
| Original sample | 56 | 34 | 11 | 4 |
| Corrected rules, v10 and v10x | 57 | 35 | 7 | 4 |
| Corrected rules, policy v2 | 51 | 22 | 17 | 5 |

The drop from depth 3 to 4 holds in every phase, but busy positions also get searched less deeply. On the same 60
positions, the base gave a piece away in 48%, 43% and 28% of searches at depths 2, 3 and 4, so part of the
drop in the table is selection.

**The points are really lost.** I replayed 579 of these positions from the played move and from the
alternative chosen by the first version of the rule. The same agent continued both lines at 100 ms a move.

| Mover's material, played minus alternative | After 4 plies | 10 | 20 | 40 |
|---|---:|---:|---:|---:|
| Giveaways (579) | −150 ± 18 | −170 ± 20 | −162 ± 23 | −171 ± 29 |
| Ordinary moves (284) | −37 ± 15 | −29 ± 19 | −50 ± 23 | −64 ± 37 |

The ordinary moves are the control: any fresh depth-3 choice beats the recorded move a little. The
difference is 110 to 140 points per giveaway. Some giveaways are right: 34% did better than the alternative
by more than 50 points after 40 plies, against 56% that did worse.

An [earlier study](../v7_search_discovery_20261127/README.md) described one case of this
and proposed spending more search on it. New here are the frequency, the cost and a fix that saves time.

## Two rules

Both concern a move that puts a safe piece where it can be taken, for a net loss of at least 20.

1. **At the root, compare equal horizons.** Such a move spends two plies, so at depth *d* it must beat the best score
   from depth *d* − 2. At depth 1 it is never chosen, because the recapture is not visible.
2. **At the last full ply, skip it** if the piece is worth 240 or more. The leaf search cannot see a recapture by a
   dearer piece. These pieces make up 15% of giveaways and 55% of the points.

The second rule came from a failure of the first. At slot 20385, turn 2, the root rule still allowed the promotion at
depth 3, because the line ended in a second unseen giveaway. With both rules it is gone.

| Fixed depth, same positions | Depth | Gives a piece away: base → both rules | Nodes |
|---|---:|---:|---:|
| 60 positions where a giveaway was played | 2 | 48% → 13% | −35% |
| | 3 | 43% → 7% | −30% |
| Random positions (55 and 54) | 2 | 26% → 9% | −25% |
| | 3 | 13% → 4% | −33% |

The drop in giveaways is partly true by construction. The matches are the real test:

| Against `v10_6CmB_W40_P10` | Limit | Mean depth | Games | Score |
|---|---|---:|---:|---:|
| Both rules | 1,000 ms a move | 2.7 | 88 | **68.2% ± 3.4** |
| Both rules | Depth 2 | 2.0 | 100 | **69.4% ± 3.8** |
| Root rule | 200 ms a move | 1.5 | 100 | **66.0% ± 3.7** |

The 1-second match ran until its time was up: 88 of 228 planned games.
At 200 ms about half the moves only finish depth 1, against fewer than 1% in the tournament, so that row could have
come from depth-1 blunders. The depth-2 row rules that out, and it gives the rules no credit for the time they save. With both
rules, the gain does not visibly shrink between depth 2 and a mean depth of 2.7.
The harness can detect losses too: the same base without its walking credit scored 38% ± 5 in 46 games, matching the tournament.

**The queued policy v3 fix does not cover this.** [#359](../search_control_study_20261230/README.md) found that the null move
trusts scores that ignore hanging pieces, and [#360](https://github.com/yetiowin805/taikyoku_shogi/pull/360) is testing a check for it (`NQ`).
I added that check to this base and repeated the 60 giveaway positions. At depth 3 it still gave a piece away in 43% of
them. With both rules on top that fell to 7%, the same as without the check. I did not test depth 4 and beyond, where the null move matters more.
The root rule also avoids the odd-even score swing from that study, because it compares depths two apart.

**What could still sink it**

- **Depth.** The tournament averages depth 3.4 to 3.7. The leak shrinks with depth, and so should the gain.
- **Scratch matches have misled us before.** The quiet cap scored about 66% in short games, and its tournament agents
  then [averaged below their parents](../../research/README.md#search). A dearer Great General won 58% and has gained nothing clear since.
- **`AoShiL` already has part of this.** Its hanging-piece check covers captures by pieces worth 240 or more. It loses
  about 30% fewer points this way than 6CmB does, yet rates about 100 Elo lower. Other differences may explain that.
- **`Retry2` is not evidence for or against.** It gave rejected captures a second chance, the opposite change.
  Its three agents rate 150 to 525 below their siblings.
- **Real sacrifices.** The rules refuse some that work. Watch games against the strongest opponents for this.

## The refinements

Ratings come from [a joint fit](tables.py) to the 1,156 games with one effect per ingredient. Agents with the same
recipe still differ by about 75 Elo, so few contrasts are resolved.

| Proposal | Evidence | Verdict |
|---|---|---|
| Walking credit at 40% | +74 ± 35 Elo. Without it a scratch agent lost 85 ± 36 | **Keep** |
| 80% | −140 ± 58 | **Drop** |
| 20% | +27 ± 58 against 40% | Not measurable |
| Exponents 0.75, 1.5, 3 | [Promotion odds](#a-straight-line-at-40-is-about-right) follow a straight line for most of the walk. Quadratic: +25 ± 37 | **Drop.** 3 fits badly, and 0.75 and 1.5 are too close to linear to measure |
| Chariot Soldier credit (C, CQ) | +53 ± 36, but 46% are taken the moment they promote | Keep the current agents, add none |
| Network at 10% | +107 ± 47, but close to nothing on AoShiL (−95 ± 48 there) | **Keep** on 6CmB |
| Network at 5% or 20% | See below: 20% is above what any phase supports | **Drop 20%.** Prefer the fade to a flat 5% |
| Great General at 1,300, 1,700, 2,200 | +80 ± 57, +25 ± 44, −39 ± 57. With walking, 1,700 adds −96 ± 59 | **Drop 2,200.** 1,300 and 1,700 cannot be separated |
| Capture floor near 240 | Only 0.7% of captures take a single piece worth 200 to 274, nearly all of three types: 210, 235 and 274 | **Drop.** Between 235 and 274 only about 0.2% of captures change |
| Prince | −60 ± 57 | **Drop** |

### A straight line at 40% is about right

How much a Fire General's chance of eventually promoting has risen since it left home, against the share of the gain
credited. Sides with walking credit only. The other walkers look similar, and the Serpent rises a little faster.

| Share of the walk covered | 15–30% | 45–60% | 75–90% | 90–99% |
|---|---:|---:|---:|---:|
| Observed rise | 0.10 | 0.19 | 0.24 | 0.33 |
| Linear, 40% | 0.09 | 0.21 | 0.33 | 0.38 |
| Cubic, 40% | 0.00 | 0.06 | 0.22 | 0.34 |

### The network knows more early than late

This is the scale at which its raw output best predicts later
material, given the current material, ratings and walking credit (19,804 positions, 6Cm network):

| Turns | Pieces left | Over 20 plies | 60 | 150 | 300 |
|---|---:|---:|---:|---:|---:|
| 1–50 | 727 | 5.4% ± 0.9 | 6.3% ± 1.4 | 8.1% ± 2.1 | 8.3% ± 2.9 |
| 51–150 | 648 | 1.0% ± 0.4 | 2.3% ± 0.7 | 5.8% ± 1.2 | 8.5% ± 1.8 |
| 151–400 | 517 | 0.7% ± 0.2 | 1.6% ± 0.4 | 3.4% ± 0.9 | 4.8% ± 1.4 |
| 401–800 | 366 | 0.4% ± 0.2 | 1.0% ± 0.3 | 1.6% ± 0.6 | 1.5% ± 1.1 |
| 801+ | 207 | 0.2% ± 0.1 | 0.7% ± 0.2 | 1.3% ± 0.5 | 1.5% ± 0.7 |

At 10% the late network speaks five times louder than its record supports. It hardly overlaps with the walking credit
(correlation −0.09). Predicting material is not the same as choosing moves, though: a scratch agent that faded from 10%
to 2% scored 51% ± 7.5 in 34 games. This is a cheap question, not a likely big win.

### Prices look settled

Of 275 prices, counting promoted pieces separately, nine worth 90 or more drift consistently. The largest
are the Hook Mover (about 225 too dear) and the Great General (about 85 to 185 too cheap in the middlegame). Moving five of these prices at
once scored 45% ± 6 in 45 games. Recorded games are a poor guide to prices, and [direct tests](../piece_prices_20261226/README.md)
put the Great General nearer 1,700. Changing any price across 240 also changes what the leaf search looks at.

## Ideas that did not hold up

| Idea | Why not |
|---|---|
| Walking credit for the 58 slower pieces | On paper 3,977 points a side. Real games collect 2 between both sides. With the credit, 48% ± 6 in 40 scratch games |
| Count captures the leaf cannot see | 45% of positions have a net capture worth 100+, and the leaf misses most of its value in 65% of those. But under 20% of the missed value is realized 20 plies later |
| Extra credit for a second threat | A real effect at 20 plies, gone by 150, and present in 1–3% of positions |
| Avoiding draws when ahead | 97 draws in 1,156 games, and leaders gave up only 17 points in all |
| Placement of Hook Movers | They do better once advanced, but this is one of about 165 coefficients I looked at. Untested |

One number stands out for later. Hook Movers cost 1,624 points. 92% are captured, at a median of turn 44, and
72% never take anything. That is the giveaway problem's neighbour: the engine does not keep its best
pieces out of reach. Re-measure it once the rules are in, because the two may share a cause.

## Limits

- Scratch games start from 12 to 60 plies into recorded openings and stop once the material lead predicts the winner with
  92% confidence, or after 900 plies. They run several games at once on a 4-core machine.
- I looked at the 200 ms results while they ran, and tried three earlier versions of the root rule. All are in `matches.csv`.
- Most positions predate the [corrected movement rules](https://github.com/yetiowin805/taikyoku_shogi/pull/349). Giveaway
  rates and promotion rates look the same in the 26 corrected games.
- Everything here uses the 6CmB base. **The AoB1 and AoShiL networks do not load on `main`**, so the handoff's optional
  Ao step fails with "NNUE descriptor feature names differ". They need input version 2, which exists only in
  [#225](https://github.com/yetiowin805/taikyoku_shogi/pull/225).
- `±` is one standard error, clustered by game for positions and by colour-swapped pair for matches. For ratings it is one
  posterior standard deviation.

## Reproduce

`python3 tables.py` prints every table from the files here, or name one section, such as `python3 tables.py sacrifices`.
It needs numpy and pandas.

[`lab.patch`](lab.patch) adds the two rules, the network fade and an offline probe to a disposable checkout. It
applies to `de8f0d3`, where everything here ran, and to `8968290`, where I ran the `NQ` check by also setting
`ctx.control` to `Control::Nq`. It never belongs in a tournament build.

```sh
work=$(mktemp -d)
git worktree add --detach "$work/repo" de8f0d3
git -C "$work/repo" apply "$PWD/benchmarks/eval_next_steps_20261230/lab.patch"
(cd "$work/repo" && cargo build --locked --release --bin eval_lab)
curl -fL https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/6Cm.nnue -o "$work/6Cm.nnue"
lab=$PWD/benchmarks/eval_next_steps_20261230/lab.py
cd "$work"
python3 "$lab" models 6Cm.nnue models
python3 "$lab" games corrected.jsonl --corrected
printf '20385 2\n' > positions.txt
repo/target/release/eval_lab choose models/base.json corrected.jsonl positions.txt 1,2,3,4
repo/target/release/eval_lab choose models/both_rules.json corrected.jsonl positions.txt 1,2,3,4
python3 "$lab" jobs models/both_rules.json models/base.json 1000 jobs.jsonl
repo/target/release/eval_lab match models/base.json jobs.jsonl > match.csv
```

| File | One row per |
|---|---|
| `losing_moves.csv.xz` | move whose piece was taken next, for a net loss of 20+ |
| `playouts.csv` | position played out from two different moves |
| `fixed_depth.csv` | fixed-depth search |
| `matches.csv` | scratch game |
| `positions.csv.xz` | sampled position: raw network output, leaf value, best captures, later material |
| `walk_progress.csv` | walker type and stretch of the walk: how many arrive, how many later promote |
| `piece_lives.csv` | starting piece type: promotions, captures, loot |
| `price_drift.csv` | piece type: how far later material drifts from its price |
