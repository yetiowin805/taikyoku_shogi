# Can our existing games give neural tree search a head start?

Proposed research plan · 27 December 2026 · No training or tournament changes yet

**Update, 28 December 2026.** The [architecture report](../benchmarks/policy_value_architectures_20261228/README.md)
tested parts of this plan on the 240 recent games. Scores from our own search taught a policy much better than
played moves did, so step 1 should label positions by search. A first tree-search prototype lost ground as
thinking time rose.

**Update, 31 December 2026.** [A second study](../benchmarks/tree_search_20261231/README.md) covers step 3. The
prototype never considered some refutations and paid for exact scores that alpha–beta avoids. With both fixed,
the tree still loses to alpha–beta at one and three seconds a move, so do not start self-play from it.

Keep improving alpha–beta while testing whether a small network can narrow
the search enough to make Monte Carlo tree search (MCTS) competitive at 1+1.
The first useful result could be a better move ordering model for alpha–beta.
We can get that far before paying for any new self-play.

## Why try this, and why might it fail?

On a 36×36 board, several hundred legal moves can hide a decision between
two plausible plans. A learned **policy** ranks moves. A **value** model
estimates the expected score from a position. Guided tree search can spend
most of its visits following those plans and the opponent's best replies.
The danger is that it spends the entire clock confirming a sacrifice because
the policy gave almost no weight to the one reply that refutes it.

[dlshogi's WCSC35 report, §§4.8–4.11](https://www.apply.computer-shogi.org/wcsc35/appeal/dlshogi_with_HEROZ/dlshogi_with_HEROZ_appeal_wcsc35_v2.pdf)
describes pretraining on existing shogi engines' games to save compute,
then improving through self-play and mixing in other engines as opponents.
That gives us a precedent for bootstrapping. Our [search directions report](../benchmarks/search_directions_20261225/README.md)
flagged inference cost and the lack of a strong policy as reasons to defer
full MCTS. Both objections still stand. Test them separately.

## 1. Build a small, reusable training set

Start with the [240 recent games and reader](../benchmarks/search_review_20261224/corpus/README.md)
to check replay, labels and timing. For training, sample the larger corrected-rules
archive on the server. Include strong v8 through v10 games, retain varied
opponents, and record which side produced each move. The small repo sample
predates v10. Keep a later block of games and some unseen agent families
for evaluation. Put both games of an opening pair in the same split.

- **Policy.** Reconstruct the position immediately before each move. Train
  on the move chosen by the stronger teachers, including moves in games
  they lost. Compare against using all players. A played move is one
  demonstration. The logs do not say which alternatives nearly tied.
- **Value.** Predict win, draw and loss for the side to move. Use wins plus
  half the draw probability for expected score. Compare with a calibrated
  material baseline and with learning a correction to that baseline. A win
  from a position also reflects who played the rest of the game. Check
  calibration separately in closely matched games and across generations.
- **Sampling.** Cap samples per game and spread them across phases. Include
  quiet development, exchanges and sparse endings. Keep a separate challenge
  set for rare tactical replies. Otherwise a few long checking sequences
  could dominate the sample.

[Move records](../src/game_history.rs) store Black-relative evaluations.
Flip them on White's turn if using them as auxiliary labels. Keep the chosen
move, search score, depth, time spent and eventual result out of the input.
Replay the full [move](../src/game_state.rs), including promotion, intermediate
square and Free Eagle path. Verify each target resolves to a legal action.

## 2. Find out what the network buys us

Start with a compact shared board representation and score the legal moves
using their origin, destination, route and captures. This avoids a dense
output over every possible route. Measure the cost of generating and scoring
the whole list on one tournament worker, including feature construction.

Compare the policy with existing ordering, a shallow search and the
[threat and rescue rule](../benchmarks/search_directions_20261225/README.md#41-search-only-the-moves-that-matter).
Check how often the first few candidates include a strong move and the
opponent's best defense. On a small sample, take the union of candidates
from several engines and give each the same deeper reply search. Record
unresolved disagreements. Matching the teacher alone rewards its mistakes.

Try the policy for ordering at the root and near it, keeping the evaluator
and pruning fixed. Compare at equal time. If predicting moves helps but
leaf evaluation is too expensive, keep the policy for alpha–beta.

## 3. Test search before funding self-play

Use the same frozen network to compare its top move directly, policy-guided
MCTS with PUCT, and alpha–beta with learned ordering. Include an unchanged
strong alpha–beta agent as the practical baseline. Use the same openings,
swap colors, and give each player the same clock and hardware allowance.
Measure completed simulations per move, memory, clock losses, game score
and how often search fixes or spoils the network's first choice.

Handle terminal results, repetition and no-progress draws with the engine's
rules. A move that captures one of several royals need not end the game.
For a missed defense, distinguish a low prior, a reply never visited, and
a bad value after the reply. If visits are scarce, try
[Gumbel root selection](https://openreview.net/forum?id=bERaNdoegnO).
If short forced lines are the problem, compare a bounded tactical search
at the leaves. Charge both alternatives for their actual time.

## 4. Decide whether to continue

- **Weak but improving.** If more search reliably improves the frozen
  policy, try re-searching selected archive positions first. Save root
  visit counts, candidate values and search budgets. Then run a small
  self-play cycle with some fixed alpha–beta opponents. Include starts
  reached by the new player so it learns to handle its own mistakes.
- **No gain from search.** Check whether a larger time budget helps on
  the same positions. If it only works at 15+5, evaluate that separately.
  If it fails even there, revisit policy and value errors before generating
  more games.
- **Competitive.** Enter a few frozen checkpoints. The current
  [entrant builder](../src/training/tournament.rs) selects alpha–beta.
  Add explicit search selection and preserve [engine versioning](../deploy/ROLLING_ENGINES.md),
  clocks and replay compatibility. Keep training separate from rated play.
  Shift compute gradually if the new line beats several established families
  on fresh openings at the intended time control. Keep fixed opponents
  available to detect regressions.

**First session.** Check replay on the small corpus, establish the policy
and material baselines, and measure one model's end-to-end inference cost.
Use those measurements to decide whether the next investment should be a
larger training set, a faster model or the first tree-search prototype.
