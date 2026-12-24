# Parallel search experiments for Taikyoku Shogi

Keep four families of playing agents in development for the first comparison.
Give each a chance to improve within its own family, then play the strongest
representatives against each other on fresh openings. We may find different
winners at 1+1 and 15+5.

This is a research plan. It does not launch agents, change the live tournament
or select a new default.

**First milestone.** Freeze an alpha-beta reference and a set of replay
positions. Test whether a learned policy finds strong quiet moves earlier
than two simple ordering rules. In parallel, use uniform move probabilities
in a minimal Monte Carlo tree search (MCTS) player
to verify clocks, legal moves and game endings. Wait for the learned policy
before judging MCTS strength.

## The four streams

| Stream | First agent | What would justify further work? |
|---|---|---|
| **A · Alpha-beta** | Current iterative deepening, NNUE evaluation and tactical search. Also freeze this exact build as **A0**. | Better ordering or tactical coverage wins games without paying for a policy model. |
| **B · Alpha-beta with a learned policy** | Use a small model to rank legal moves at the root. Keep the previous iteration's best move first. | Strong alternatives get enough search time to change decisions, even after paying for inference. |
| **C · Neural MCTS** | Use policy probabilities to select branches and NNUE to evaluate new leaves. | Concentrating visits on a few lines finds plans the alpha-beta agents miss. |
| **D · MCTS with tactical verification** | Start from C and spend part of its move budget checking volatile lines with alpha-beta and quiescence search. | Catching refutations wins more games than spending those same milliseconds on additional visits. |

A0 stays fixed while A evolves. Keep one incumbent and a small number of
challengers per stream. A loss by an early prototype should guide the next
experiment in its stream. Give every working stream a first round against the
same opponents before narrowing the field. These labels describe research
lineages and need no change to tournament generations or retirement rules.

## Why try both approaches?

The [November v7 pilot](https://github.com/yetiowin805/taikyoku_shogi/blob/630655101d21f28f138cd0f9d04cfec31f811fae/benchmarks/v7_search_discovery_20261127/pilot.txt)
sampled 48 decisions by two agents at 1+1. The median board had 691.5 legal
routes. Depth three chose a different move from depth two in 26 positions.
Of the 22 moves that first became the favorite at depth three, 17 were quiet
moves by a piece that neither earlier search had chosen. The sample excluded
interrupted third iterations. A change of mind alone says little about which
move was better.

In [the root search](src/search.rs), a quiet move can lose a ply starting
at the fourth candidate. A useful policy might bring a quiet escape or an
unblocking move forward. First measure where those moves actually rank.
If they already receive a full search, better ordering may do little.

The opposite risk is missing one decisive reply among hundreds. In
[slot 7773, ply 44](FUTURE_NOTES.md#quiescence-can-stop-one-move-before-a-major-recapture),
the search valued an eight-piece sweep just before the opponent could take
the promoted attacker. Alpha-beta can stop too early. MCTS can overlook
the reply entirely if the policy gives it little probability. Track whether
each agent sees the recapture and whether seeing it changes the decision.
Include sound sacrifices as controls.

## First experiments

### Build one policy for B, C and D

The value model estimates the position's prospects. The policy scores the
available moves **before** searching them. Score each legal route using shared
board features and a small set of move features. Include the mover, intermediate
squares, destination, promotion and friendly and enemy pieces removed. Two
moves with the same endpoints can have different consequences.

1. Split recorded games by opening family before sampling positions. Keep both
   colors, shared prefixes and related continuations together. Reserve unseen
   families for confirmation. Cap samples per game so long games do not dominate.
2. Start with moves from strong completed searches. Reanalyze a sample of
   disagreements, quiet alternatives and critical defenses with more time.
   Keep search bounds distinct from exact scores. An unsearched move has no
   measured value. Include positions after plausible mistakes to teach replies.
3. On held-out development positions, compare the current order, a cheap rule
   that tries quiet moves from two other pieces early, and the model. Record
   how often a reviewed move appears in the first 3 and 12 candidates, how
   often a crucial defense is missed, and time to score all legal moves.

### Run the streams in parallel

- **A** can start the simple ordering experiment and build tactical regression
  cases while the policy trains. Keep A0 available for every comparison.
- **B** changes root order only in its first trial. Keep all legal alternatives
  eligible under the existing search rules. Check completed depth, interrupted
  iterations and decisions at equal time. Test interior ordering and policy-based
  depth reductions separately once the root costs are understood.
- **C** uses the [PUCT selection rule](https://lczero.org/dev/lc0/search/alphazero/),
  which balances a move's average result against its policy
  probability and visit count. Expand legal moves, evaluate a new leaf with
  a calibrated NNUE score and back up values from each player's perspective.
  Use actual game results at terminal nodes. Pick the most visited root move.
  Track visits per second, time in move generation and how often critical
  replies receive zero visits. Keep low-ranked moves reachable.
- **D** initially differs from C only at a leaf following a large sweep or
  promotion. Run a bounded tactical search from the resulting board, including
  immediate recaptures. Back up the completed result on the same value scale.
  Fall back to C's evaluation if verification runs out of time. Record time
  spent, visits forgone and which verified replies changed the root choice.

Share the legal move generator, terminal rules, history, clock accounting and
game recorder. Replay multi-leg captures, promotions creating a royal, last-royal
defenses, repetition and no-progress draws before playing matches. A timeout
during verification leaves a line unresolved. The existing
[tactical-tree pilot](training/tactical_tree/README.md) is useful for replay
and diagnosis. C and D must choose moves throughout a game under the clock.

## How to decide which streams prevail

**Separate development from confirmation.** For the first comparison, pin the
same NNUE weights for all four streams and the same policy weights for B–D.
Record code revisions, checkpoint hashes, search settings, hardware, thread
counts, memory limits and seeds. Count how often each new rule affects a
decision. Later, compare independently optimized agents as a separate question.

| Stage | Games or positions | Decision |
|---|---|---|
| Replay | Ordinary openings, quiet middlegames, sweep and recapture cases, trapped pieces and final-royal positions | Fix rule errors and inspect tactical failures. Keep these cases out of the final strength estimate. |
| Within each stream | Challenger against its incumbent and a fixed panel of older agents, with colors swapped | Nominate one representative per stream. Record how many variants and how much training compute each family used. |
| Across streams | Fresh paired openings, all representatives head to head and against A0, separately at 1+1 and 15+5 | Compare B with A0 for ordering, C with B for overall playing strength, and D with C for verification. Compare each with the latest A as well. |
| Confirmation | Freeze finalists and repeat on untouched opening families | Prefer a repeatable advantage at the target clock. Keep competing streams when results overlap or different opponents expose different weaknesses. |

For example, four distinct representatives give six head-to-head matchups.
With 20 opening pairs per matchup, that is 240 games per clock before adding
reference games. Use this as a cost estimate. A small pilot may only detect
large differences. B initially calls the policy at the root and C calls it
throughout the tree, so their result alone cannot isolate the effect of PUCT.

Use the same CPU allocation and wall clock per player. Charge policy inference,
tree management and verification to that clock. Report accelerated hardware
separately. Use a fixed match schedule for this comparison so a stream cannot
lose its test budget through early retirement. Avoid counting A twice if its
representative is still A0.

Before each round, fix the opening count, review point and smallest score gain
worth pursuing. Report wins, draws, losses, time forfeits and score
`(wins + 0.5 × draws) / games` by opponent and clock. Show 95% intervals by
resampling whole opening families with both colors together. For comparisons
against a common panel, resample the same families for both agents. A broad
interval is inconclusive. A pooled leaderboard can hide a clock-specific win
or a bad matchup.

If a family repeatedly trails by a meaningful margin at both clocks after its
main failure mode has been tested, pause it and record what would warrant a
retry. Preserve reproducible results and revisions under [benchmarks/](benchmarks/).
Retire losing experiment flags once a decision is made.

## Other work that can benefit several streams

Hold the evaluator fixed during the first search comparison. Then test one
change at a time on more than one search family.

| Experiment | First test |
|---|---|
| Threat features | Encode attacks on valuable pieces and royal exposure. Measure incremental update cost after jumps, sweeps and discovered attacks. |
| Auxiliary training targets | Predict the opponent's reply, near-term piece losses or material change. Remove training-only outputs for play and check whether the value model improved. |
| Temporal-difference learning | Use later search evaluations and outcomes to revisit persistent overconfidence. Compare failed conversions with similar positions that were won. |
| Evaluation correction history | Learn a bounded correction from reliable search results in similar positions. Keep raw NNUE scores available to detect feedback loops. |
| Final-royal solver | Try a bounded proof-number search offline. Check all legal defenses and royal succession before claiming a forced win. Return unknown when the budget expires. |

## Research precedents

- [Neural MoveMap](https://doi.org/10.1007/978-3-540-40031-8_11) and
  [realization probability search in shogi](https://www.nactem.ac.uk/tsuruoka/papers/icga02.pdf)
  motivate separate tests of ordering and depth allocation.
- [AlphaZero in chess, shogi and Go](https://arxiv.org/abs/1712.01815),
  [shallow traps in sampling-based search](https://www.cs.cornell.edu/~raghu/Raghuram_Ramanujan_files/icaps10.pdf)
  and [MCTS–minimax hybrids](https://www.ijcai.org/proceedings/2018/782)
  explain the tradeoff behind C and D.
- [Stockfish threat inputs](https://github.com/official-stockfish/Stockfish/blob/master/src/nnue/features/full_threats.cpp),
  [correction history](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp),
  [KataGo's auxiliary targets](https://arxiv.org/abs/1902.10565),
  [TDLeaf](https://arxiv.org/abs/cs/9901001) and
  [proof-number search in shogi](https://doi.org/10.1016/S0004-3702(01)00084-4)
  offer starting points. Their results do not establish a gain in Taikyoku.
