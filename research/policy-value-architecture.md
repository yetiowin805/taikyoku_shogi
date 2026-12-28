# Which policy and value models are worth training?

Research brief · 27 December 2026 · Based on main at `a246047`

**Decision to make.** What is the smallest informative experiment we can
run for about US$50? Include an incremental NNUE model and a serious
move-feature MLP. Make the case for any other architecture before we pay
to train it. We are open to spending up to $200 per month if early evidence
justifies it. These are planning limits. This investigation requires no
rental, live tournament changes or self-play.

Read the [MCTS plan](neural-mcts.md) for the longer-term goal. The immediate
question is broader. Can we learn which moves deserve search and which
positions are good? Either result could help our existing alpha–beta engine
even if we never switch search algorithms.

## What the next researcher should return

Spend most of the effort on architecture and features, some on targets and
evaluation, and a short section on hardware and cost. We want a recommendation
we could disagree with and test.

1. Rank the alternatives, including credible ones missing below. For each
   serious candidate, sketch the inputs, information flow, action scorer
   and value output. Describe a position where it should beat the simpler
   approach and a cheap observation that would change that prediction.
2. Give a concrete first feature set for the MLP and an incremental NNUE
   design. Identify the comparison that separates better inputs from a
   better architecture. Recommend what to defer.
3. Identify what our logs cannot teach reliably. Propose the smallest
   validation set or extra labels needed to distinguish imitation, tactical
   reliability and strategic understanding.
4. Estimate preprocessing, training and deployment costs separately. State
   which figures are measured, borrowed or hypothetical. Give a stop rule
   for the $50 pilot and the result that would justify a larger run.

## Evidence and constraints

- Boards are 36×36. At 1+1 our usual completed depths are shallow, often
  around three or four plies. An [earlier benchmark](../benchmarks/non_search_speed_20261102/raw/final-api-final-pass1.jsonl)
  generated 280 opening moves and 517–1,030 legal moves in six later
  positions. The roughly 10–14 µs medians cover move generation on one
  i7-1255U core, excluding learned features and scoring.
- [Search experiments, §§2 and 4](../benchmarks/search_directions_20261225/README.md)
  found that many quiet moves were interchangeable on a shallow horizon.
  At a budget of 30 quiet moves, a small learned ranker retained 78–79%
  of the useful moves on its test, behind a cached threat/rescue rule
  at about 90%. The study used only 47 positions for that learned comparison.
  Better retention did not reliably translate into match wins. Compare
  against that rule, current ordering and shallow lookahead. The job near
  a leaf can be finding one refutation or avoiding missing a critical reply.
- [The material breakthrough](../benchmarks/search_review_20261224/corpus/README.md#how-the-breakthrough-happened)
  came in two steps. Reducing the old additive positional network to
  0–1% worked remarkably well, then fitting material to outcomes helped.
  This leaves open whether the old network mainly improved move selection,
  whether its targets were poor, and whether a new value model can improve
  on material. A 1% residual coefficient has no direct meaning for a policy.
- The newest v10 and v8x5 agents are promising but lightly tested outside
  their group. At 19,174 finished games there were 486 games within this
  group and 66 against older generations. Of the latter, 28 were wins
  against one very weak opponent. Avoid treating a fitted leaderboard as
  ground truth for choosing teachers.

### What is available without the VPS?

The [corpus and reader](../benchmarks/search_review_20261224/corpus/README.md)
include 240 recent complete games at the December 24 cutoff. Those games
predate v10. The [position lab](../benchmarks/search_review_20261224/lab/README.md)
has 79 selected decisions from 16 source games and nine frozen profiles.
Use it to examine candidate sets and failure cases. Its selection makes
it unsuitable for estimating their prevalence. Material-only profiles can
run without the optional 495 MiB network. The [search evidence](../benchmarks/search_directions_20261225/evidence/)
also includes small tables for offline work.

For planning, 3,550 of the first 19,174 completed games through slot 19258
involved at least one v8, v8x, v9 or v10 agent, including later v8x waves.
552 involved v8x5 or v10. Budget around **three million played moves by
v8 and newer agents**, about half a million by the newest two groups.
These are rough extrapolations. Game lengths vary widely, and adjacent
positions share a great deal of information.

<details>
<summary>How to reproduce the scale estimate on the tournament archive</summary>

Use completed slots through 19258. Assign agent names beginning with
`v10_` or `v8x5_` to band 2, other names starting with `v8` or `v9` to
band 1, and the rest to band 0. Group by sorted pair of bands. In sorted
group order, sample up to 40 games without replacement from each group
sorted by slot ID using one Python `random.Random(1227)` instance.
Count plies by moving side, accounting for which agent was Black. Multiply
each sample total by games in group divided by sampled games.

| Bands | Games | Sample | Band 1 moves in sample | Band 2 moves in sample |
|---|---:|---:|---:|---:|
| 0,0 | 15,624 | 40 | 0 | 0 |
| 0,1 | 496 | 40 | 24,421 | 0 |
| 0,2 | 30 | 30 | 0 | 11,002 |
| 1,1 | 2,502 | 40 | 32,171 | 0 |
| 1,2 | 36 | 36 | 19,261 | 19,260 |
| 2,2 | 486 | 40 | 0 | 39,227 |

This sample gives 2.84 million band 1+2 moves, including 0.51 million
band 2 moves. Another sample of 220 games near the same cutoff gave
3.6 million and 0.63 million. Use an exact count before provisioning.

</details>

## Use current rules for every new model

Use the current [movement configuration](../src/movement/config.rs) and
[move generator](../src/movement/generator.rs) as the authority for both
training and inference. Give new features their own version and mapping
fingerprint. Reject a mismatched dataset or checkpoint. Keep the
[version 1 encoder](../src/nnue/features.rs) solely for compatibility with
existing nets, including any frozen teacher used to generate labels.

Three known traps in that encoder are the Flying Crocodile's historical
lateral masks, the Buddhist Spirit's obsolete extra step after sliding,
and the old reflection of White jumps on just one axis. Use the correct
forward/backward diagonals, slide without the extra step, and rotate
White jumps on both axes. Check both colors against legal examples before
exporting a dataset. For range two-movers, check that a second leg turns
perpendicularly and that a first-leg capture ends the turn. Preserve
friendly casualties on range captures. A board embedding may simplify
movement, but the legal list must always come from the current engine.

## Two serious baselines

**Move-centric MLP.** Score each legal action with shared weights and
normalize over that position's legal list. Separate three costs.

- Cheap per move. Mover identity and abilities, origin and destination,
  promotion, route, immediate own and enemy material removed separately,
  royal consequences and whether this answers the previous move. See
  [capture accounting](../src/search/captures.rs), [quiescence candidates](../src/search/candidates.rs)
  and `move_order_score` in [search](../src/search.rs). These helpers
  have different scopes. A quiescence flag is not a general move label.
- Once per board. Material and royal counts, phase, occupancy along rays,
  threatened pieces and attacker/defender summaries. Which can be reused
  for all candidates? A pre-move defense map can be wrong after a clearance.
- Expensive per move. Newly exposed lines, mobility changes, safe landing
  after the move, best reply. Decide which belong in offline teaching
  targets or a second pass over a shortlist. Charge for computing them.

Test whether the model recognizes a quiet rescue, an unprotected landing
after a sweep, and a good threat far from the last capture. Include ordinary
quiet decisions. Ablate absolute squares and piece IDs to detect opening
memorization. A strong comparison is a linear scorer on the same features.

**Incremental NNUE.** Reuse the [accumulator design](../src/nnue/mod.rs)
with a fresh feature mapping. Compare a board embedding shared by all moves
with a cheap projection of the features added and removed by each candidate. Can that
recover long-range interactions without copying an entire accumulator
hundreds of times? Compare the same move head with and without board context.
Measure cold roots and incremental child updates separately.

## What would justify a more expensive model?

| Candidate | Specific advantage to demonstrate | Cheaper explanation to rule out |
|---|---|---|
| Small residual or multiscale CNN | Local coordination transfers to unfamiliar board regions | Local patch features and shared weights already suffice |
| Piece attention or regional attention | Distant interactions change which quiet move is safe | A few directional ray features recover the gain |
| Graph network | Explicit attacks, defenses and blockers generalize to rare pieces | Supplying those same relations to the MLP works equally well |
| Small deployed model trained by a larger teacher | Retain the teacher's ranking at much lower inference cost | The teacher merely imitates the same noisy moves |

For a hybrid, ask what gets lost by pooling squares before two distant
pieces interact. For a graph, include the cost of updating edges after a
sweep. For attention, give costs at actual occupied-piece counts by phase.
Compare what each approach buys at the same time budget. A large offline
teacher can still be useful if it is too slow for a live worker.

Useful precedents include [dlshogi §§4.8–4.11](https://www.apply.computer-shogi.org/wcsc35/appeal/dlshogi_with_HEROZ/dlshogi_with_HEROZ_appeal_wcsc35_v2.pdf)
on bootstrapping, [Lc0](https://lczero.org/dev/lc0/search/alphazero/) on
policy and value, [KataGo](https://arxiv.org/abs/1902.10565) on auxiliary
targets and global context, and [Arimaa](https://econcs.seas.harvard.edu/sites/g/files/omnuum6346/files/econcs/files/dwu_thesis.pdf)
on large action sets. Look beyond these examples. Identify the differences
in search budget, branching, board geometry and available labels that
could invalidate each analogy.

## Questions that could change the answer

- **What should the policy predict?** [Records](../src/game_history.rs)
  contain the played move and optional Black-relative static and search
  scores, depth, timings and nodes. They lack a distribution over alternative
  moves. Can we improve on imitation with a small amount of deeper analysis
  of disagreements? What will transfer from played roots to defensive replies
  inside search? Keep route, intermediate square and promotion in the action
  key. Distinguish equivalent outcomes from genuinely different captures.
- **What is a good value target?** Compare calibrated material, outcome
  prediction and a learned correction. Check whether joint training helps
  both heads. Can we predict long-lived advantages beyond material in
  roughly even games? Test on unseen teachers and openings. Separate
  prediction of who played the position from prediction of its merits.
- **Which data help?** Compare recent-only training with older pretraining
  followed by fine-tuning at comparable compute. Split by entire opening
  pair before sampling positions. Hold out a later time block. Cap the
  influence of long games. Keep search statistics out of inputs unless
  they are genuinely available at inference. Audit any board symmetry
  against the rules, especially handed pieces.
- **What would count as progress?** Report recall at several shortlist
  sizes, the cost of missing the best defense on independently checked
  positions, and value calibration by phase. Compare at equal wall time
  including candidate generation. Separate root-only use, inner alpha–beta
  nodes and MCTS expansion. Treat final playing strength as an empirical
  question for later games.

## Compute questions and spending limits

The tournament VPS has eight virtual CPUs, roughly 16 GB RAM and no GPU.
Assume one CPU worker per game and leave live tournament capacity alone.
Consider a separate rented GPU for training. Check [the old GPU plan](../training/nnue/GPU_PLAN.md)
for operational lessons and reprice it. [Runpod's 24 GB RTX 4090 listing](https://www.runpod.io/gpu-models/rtx-4090)
showed $0.89/hour when checked. Compare delivered cost per million positions
with a cheaper card after loading, transfer, disk and idle time.

For scale, 250,000 positions over four epochs means one million examples
per model. At 200 versus 1,000 examples/s that is 83 versus 17 minutes.
Those are hypothetical rates. At 600 moves per position even 16 bytes per
move takes 2.4 GB for 250,000 positions before boards, labels and batching.
Compare packed actions to regenerating moves. Check peak memory and
single-position CPU latency as well as batched GPU throughput.

A useful proposal should say what can be learned before renting anything,
what to measure during the first paid hour, and what would end a run early.
Start around $50 **total** for uncertain work. A path toward $200/month
needs repeatable evidence of useful gains at a cost we can deploy, or a
convincing way to transfer a more expensive teacher's gains to a cheap model.
