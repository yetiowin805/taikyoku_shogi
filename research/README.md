# Open research questions

Start here for unfinished work. The [archive](archive/README.md) preserves
earlier proposals, including experiments that have since run.

## Evaluation

- [Which material values survive a change of playing style?](material-outcomes.md)
  Check for opening bias and poorly determined exchange values before v10.
- **Can the evaluator rank alternatives from the same position?** Collect
  continuations where agents disagree on a sacrifice. Check whether a model
  that predicts game outcomes better also chooses the better move. Keep these
  examples separate from the games used for fitting.

## Search

- [Can the search keep fewer quiet moves below the root?](selective-search.md)
  **Ready to build.** Dropping most quiet moves scored about 66% against
  today's search in short scratch matches. The note has the smallest version,
  how to test it and what to watch for in full games.
- **Which direction comes after that?** The
  [search directions report](../benchmarks/search_directions_20261225/README.md#the-directions-ranked-by-how-far-they-could-go)
  ranks nine by potential, with the evidence and the main risk for each.
- **Which recaptures deserve another ply?** RetD and RetX already exist.
  Compare their [destination and route rules](../src/search/v8x3.rs) on fresh
  games. [Slot 7773](archive/FUTURE_NOTES.md#quiescence-can-stop-one-move-before-a-major-recapture)
  is a useful regression case.
- **Can we detect danger to the last royal earlier?** Recheck the
  [older examples of conversion, traps and jumping attacks](archive/FUTURE_NOTES.md#recurring-game-review-conversion-and-tactical-awareness-2026-11-13)
  on current agents. Start with the [game corpus](../benchmarks/search_review_20261224/corpus/README.md)
  and [offline position lab](../benchmarks/search_review_20261224/lab/README.md).
- **How often does the 1% network change a decision?** Compare against a
  material-only control and a tie-breaker of similar magnitude. Check whether
  skipping network work near the leaves translates into strength at equal time.

## Tournament

- **How much screening can short games support?** Replay admissions using only
  information available at pairing time. Measure compute saved and how often
  a later strong player would have been dropped. Check [ranking uncertainty](archive/FUTURE_NOTES.md#check-top-five-probabilities-by-resampling-whole-opening-pairs)
  by keeping both colors together when resampling.
- **Can games survive a coordinator restart?** [Policy updates](../deploy/ROLLING_POLICY.md)
  and [engine updates](../deploy/ROLLING_ENGINES.md) already have separate
  mechanisms. Independent [worker supervision](archive/FUTURE_NOTES.md#let-tournament-games-survive-coordinator-restarts)
  matters when the coordinator itself must change.

## Maintaining this list

Give each open question a short entry and link longer notes here. When a
question is answered or its assumptions expire, move its note into the
archive and record the outcome or reason there. Keep evidence with the
original benchmark or training run.
