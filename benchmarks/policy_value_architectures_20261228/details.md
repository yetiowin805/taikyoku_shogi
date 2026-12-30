# Implementation details and follow-up answers

28 December 2026. Answers to questions about [the report](README.md). The code is in
[`research/policy_value_lab`](../../research/policy_value_lab/README.md).

**The main change to my advice.** The threat evaluator now looks weaker than I made it sound. Five of
the 26 inputs do nearly all the work, and they come from playing every move and finding the opponent's
exact best reply. That is a two-ply search, about 20 ms a position, not a leaf feature. The parts that are cheap
to compute explain 14% of the material change at 4 plies, against 28% for all 26 and 7% for our capture search.

**Corrections to the report.** The scratch engine was based on `8f769b8`, not `d1f89aa`. The movement,
board and legal-move code is identical in both. I also called all 26 inputs "threat and exchange summaries". Only
17 are. The rest are the static score, royals, mobility, piece ratio and average ranks. One move input also
has the wrong viewpoint, described in section 3.

**New for this note:** one refit of the small value model on data I already had (one seed), component timings,
and the top-piece check in section 2. No new games or labels.

## 1. The 26 value inputs

### Definitions

Everything is from the side to move ("us"). Prices are the agent's material table, using the promoted price for
promoted pieces. `lg(v) = sign(v) · ln(1 + |v|) / 3`. Each input is then standardised on the training games and clipped to ±6.

| # | Input | Definition |
|---|---|---|
| 0 | Static score | Engine's static evaluation / 1000 |
| 1, 2 | Royals | Ours, theirs |
| 3, 9 | Opponent's threat | Their best capture if we passed, capped at 1,500. As `lg`, and / 300 |
| 22 | Last royal hangs | 1 if they could take our last royal after a pass |
| 4, 11 | Our best capture, landing square only | Largest `enemy − own − mover if the landing square is attacked`. As `lg`, and its positive part / 300 |
| 5, 6, 7, 8 | Our moves after the exact reply | For every move, `enemy − own − their best reply`. The best, second, tenth and median, as `lg` |
| 10 | Best of those | Same as 5, / 300, floored at −1,500 |
| 12 | Our mobility | ln(number of legal moves) |
| 13 | Their reach | ln(1 + distinct piece-and-destination pairs, plus their defended pieces) |
| 14, 15 | Attacked pieces | Ours / 20, theirs / 20 |
| 16, 17 | Attacked and undefended | Ours / 10, theirs / 10 |
| 18–21 | Shape | Mean rank of each side / 18, spread of each side / 10 |
| 23 | Safe moves | Share of our moves that land on an unattacked square |
| 24 | Best new threat | Most valuable undefended enemy piece attacked by a mover from its new square, over all moves, / 300 |
| 25 | Piece ratio | Our pieces / theirs − 1 |

**How a capture is priced** (`best_take` in [`labnn.rs`](../../research/policy_value_lab/engine/src/labnn.rs))

- **Several victims:** all pieces taken by one move are added up, including the intermediate square of a
  two-mover, the Free Eagle path and everything a range capture passes through.
- **Friendly casualties:** subtracted at full price.
- **Defended landing square:** the capturer's full price is subtracted. Only one recapture is considered, with no longer exchange.
- **Last royal:** taking it counts as 5,000, which the 1,500 cap then reduces.
- **Promotions:** a promoting mover is lost at its promoted price in 4 and 11. The gain from promoting is **not** credited anywhere. That is an omission.
- **Several captures available:** only the best is kept, except in 6, 7, 8 and the counts. Two separate threats are not added up.

### Cost

I had not measured this separately. Timed now on 365 positions averaging 847 moves, one core:

| Step | Median | Mean |
|---|---:|---:|
| Our legal moves | 69 µs | 76 µs |
| Their legal moves after a pass | 64 µs | 71 µs |
| Count attackers per square from both lists | 3 µs | 3 µs |
| Is each piece defended, one query per piece | 296 µs | 343 µs |
| Their best capture after a pass | 40 µs | 43 µs |
| Our capture search from this position | 22 µs | 92 µs |
| Exact best reply after every move (5–8, 10, 23, 24) | about 20 ms | |

The search averages about 8.5 µs a node. Even both sides' best capture, about 80 µs, is ten times a leaf's present cost.

### Which inputs matter

Share of variance explained on the 48 unseen games ([table](evidence/value_ablation.csv)). One training seed. Removing an unhelpful
group raised the 4-ply score by up to 5 points (the static score and royals did), so the full model overfits a little. Ignore differences of 5 points or less.

| Inputs, added to material | 4 plies | 16 plies | Cost |
|---|---:|---:|---|
| None | 1% | 0% | |
| All 26 | 28% | 16% | 20 ms |
| **Only 5, 6, 7, 8, 10 (after the exact reply)** | **30%** | **16%** | 20 ms |
| All except those five | 12% | 10% | 0.6 ms, plus 23 and 24 |
| Both sides' best capture (3, 4, 9, 11, 22) | 14% | 10% | about 80 µs |
| Same, plus the attacked and undefended counts | 14% | 11% | about 0.5 ms, less with an attack map |
| Only the counts | 5% | 4% | |
| Only the opponent's threat | 2% | 1% | |
| Only mobility | 4% | 2% | |

- **The best cheap subset is both sides' best capture.** It keeps half the 4-ply signal and two thirds of the 16-ply signal.
- **The counts add almost nothing** once both best captures are known.
- **On who wins,** no subset is clearly better than another. The log losses run from 0.394 to 0.439 on 48 games.

### What the capture search already sees

| Inputs, added to material | 4 plies | 16 plies |
|---|---:|---:|
| Capture search's gain over the static score | 7% | 4% |
| Same, plus the counts | 10% | 7% |
| Same, plus both sides' best capture | 15% | 11% |
| Same, plus all 26 | 28% | 16% |

**The capture search sees part of it.** For the next ply it explains 35%, against 60% for all 26. At 4 and 16 plies it explains about a quarter
as much as they do. It is one ply deep off the main line, filters its candidates, and never asks what the opponent threatens. **The main search sees much more.** Two plies above a leaf it plays our move and their reply, which is what
the strong group does. So these numbers overstate what a threat evaluator would add to playing strength.

## 2. Making threats affordable

**What I would do, cheapest first:**

1. **Compute both sides' best capture and nothing else.** The side to move's capture list already exists in the capture search. The
   opponent's is the new cost, about 40 µs.
2. **Do it only where it can matter.** Skip it when the static score is further from the search window than the largest correction allowed.
3. **Reuse the parent's list.** Compute the opponent's captures once at the node above, then for each child drop captures the move
   dodges, blocks or removes. The move network's approximation already does this, at about 1.7 µs a move for all its reply features.
4. **Only then consider an incremental map.**

**A full incremental attack map** gives counts and defenders, which added little here. It is also hard in this game. One range capture can
change several squares and open lines behind each. I would not start there.

**Restricting it to 20–30 valuable targets** is better. For each target, keep the first piece in each of eight directions and update only targets whose
lines touch a changed square. Range capturers, jumpers and two-movers need separate handling.
In 4,433 positions where the opponent threatened more than 20 points, the piece on the landing square was among our most valuable:

| Targets tracked per side | Best threats covered | Weighted by points |
|---:|---:|---:|
| 10 | 44% | 72% |
| 20 | 54% | 75% |
| 30 | 62% | 79% |
| 50 | 70% | 82% |

So 20 to 30 targets miss 21% to 25% of the threatened value. Part of that is range captures whose landing square holds a cheap piece
([`threat_targets.py`](../../research/policy_value_lab/train/threat_targets.py)). Test the simple version in steps 1–3 first.

**As training targets only.** I have not tested this and expect little from it for threats. A piece-on-square network adds up pieces independently, so it cannot tell
whether a line is blocked, and an extra target does not supply that. Two uses look better:

- predict material 4 and 16 plies ahead as extra outputs, which costs nothing at run time;
- train the cheap-feature move network to copy the exact-feature one. Its ceiling is probably limited: with the same labels, cheap features
  lost 68 points and exact ones 36.

## 3. Learned move selection

### The network

| | |
|---|---|
| Best offline | `av_ids`: exact reply features, 36 points lost at ten |
| Used in the matches | `av_approx`: same network with the fast features, 49 points lost at ten |
| Inputs | 49 numbers, three 24-number piece vectors (mover before, mover after, piece on the landing square), two 12-number square vectors: 145 in all |
| Layers | 145 → 128 → 32 → 1 with ReLU. 87,553 weights, of which 64,704 are the piece and square vectors |
| Board view | Squares rotated so the side to move always plays up the board. Piece code = type, promoted flag, side |
| Normalisation | Amounts use `lg`. Cheapest attacker uses `round(20 · ln(1 + price)) / 100`. All 49 are then standardised, with a minimum deviation of 0.05 |

**One input is wrong.** The static score (index 36) is given from Black's view, not the mover's. Training and the engine do the same, so they agree, and it is
the same for every move in a position, but White's positions get the wrong sign. Fix it before retraining. I have not measured the effect.

The 49 inputs are listed in [§6 of the report](README.md#6-a-first-feature-set-for-the-move-network). Exact formulas are in `dense` in
[`data.py`](../../research/policy_value_lab/train/data.py). The version without piece and square vectors has 10,561 weights and lost 34 points, no worse. **I would start with that one.**

### Labels

4,032 positions from the 168 training games, 4,029 after dropping searches that ran too long.

1. Play every legal move, then search one ply with captures and 30 quiet moves per list. A move more than 400 points below the best gets only an upper bound.
2. Search two plies after the best 40 of those, the hand rule's first 30, the played move and 8 random moves, about 68 in all.
3. Every other move keeps its first value, held at least 150 below the best second value.

### Training

- **Target:** `softmax(value / 40 points)` over the candidates. **Loss:** cross-entropy against the network's softmax.
- **Sampling:** 96 moves a position. The 32 best by label are always present, and the rest are random with a log correction for the sampling rate.
- **Optimiser:** AdamW, learning rate 0.0015 with a one-cycle schedule, weight decay 0.02, 48 positions a batch, gradient norm clipped at 1, 20 epochs, 95 seconds on one core.
- **Not tuned:** the temperature of 40, the sizes and the epochs. One seed each.

### In the engine

- The first layer is a sum of table rows: five precomputed 128-number rows for the pieces and squares, plus 49 scaled columns. 32-bit floats, compiled for AVX2, no quantisation.
- It replaces move selection when at least two (or three) plies remain, after the transposition, null-move and last-royal-evasion steps. The transposition move goes first and royal captures second.
- At the root it keeps 30 moves. Below its depth, the ordinary capped search takes over.

### The once-per-board reply estimate

`approx` in `labnn.rs`. It lists the opponent's moves once, as if we passed, and keeps their 64 best captures. For each of our moves it takes the best capture that survives:

| Case | Handling | What it gets wrong |
|---|---|---|
| Mover was the target | Capture dropped | Only the final landing square is checked, not a two-mover's first victim |
| We take the attacker | Dropped, including pieces taken on an intermediate square or swept by a range capture | |
| We block the line | Dropped if we land between attacker and target, or on a two-mover's intermediate square | Range captures, two-movers and Free Eagle paths are never treated as blocked |
| Discovered attack | If they can take our piece along a line, whatever of ours stands behind it becomes a target when it moves | Does not check that the attacker reaches that far, or that we moved along the same line. Misses lines opened by a sweep |
| New recapture | If any of their moves reaches the landing square, we lose the mover, less their cheapest attacker when another of our moves also reaches it | Counts moves, not pieces. If we captured there, their cheapest attacker is unknown and set to zero. Misses attackers we uncovered ourselves |

It is within one point for 90% of moves, and catches 57% of moves that change the reply by more than 20 points.

### Speed

About 3 ms for 830 moves: 1.7 µs a move for the reply estimate, 1.1 µs for the network, 0.9 µs for the cheap features. Of that, about 0.4 ms is the fixed cost of
move lists and defence checks. I would try these in order, as guesses, not measurements:

1. Score all moves with cheap features, then compute reply features for the best 100 or so. This should give the largest gain.
2. Compute inputs that depend only on the board or the mover once. That covers about 18 of the 49 columns.
3. Use the small network, and replace the hash map in the threat cache with an array.
4. Derive "defended" from the move lists. The per-piece queries cost 0.3 ms.

I would expect 3 to 5 times from ordinary work. Ten times needs step 1 to keep its accuracy.

### Failure modes in the matches

**I did not study individual games, and the match runner did not save moves,** so I have no reliable qualitative account. Saving them should come first next time. The totals and the code suggest four things to check:

- **It takes fewer, larger pieces.** In every policy match it made fewer captures than our search (42 against 52 a game in the best equal-node version), worth more each (159 against 125). It may be conceding small pieces.
- **Reductions still apply.** Quiet moves from fourth place on in the network's list are searched one ply shallower, two from thirteenth. Those rules were made for lists of 100. The quoted depths include these reductions.
- **Slots are wasted.** The search skips captures that hang a valuable piece even when the network chose them, so ten moves can mean fewer searched.
- **Null moves use short lists too.** If the opponent's best threat is not in the ten, a null move can cut off wrongly. This could grow with depth, like the lost advantage did.

The tree search also has two rough edges. It plays the most visited move even when passing up the best line, and it lost one game at 400 ms and one at 1,600 ms by returning no move.

## 4. In hindsight

1. **Do the move network first and alone.** I had the evaluator starting alongside. Hold it until a from-scratch test with both sides' best capture gains at equal nodes.
2. **Best idea to borrow:** the useful information is "what is my best move worth after their best reply". The search computes that one or two plies up and discards it. Passing it down or storing it may beat learning it.
3. **Fix the search around the list before improving the list.** Reductions, null move and the hanging-capture rule all assume a long list. Turn each off once in experiment A.
4. **The recapture feature is strong.** In boosted trees trained on played moves, landing where the opponent just moved had the largest importance, 20%.
5. **Reservations:** every label and judge uses our own evaluator, so these results cannot show whether the network learns good play or only our evaluator's opinion. Match samples are small, and each network was trained once.
