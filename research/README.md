# Open research questions

[**The research program**](PROGRAM.md) holds current priorities, predictions, failed ideas and what the tournament says. Start there.

[How good are safe promotions?](../benchmarks/safe_promotions_20270102/README.md) A small, real gain: 51.9% ± 0.5 over 504 games of 80 plies, at a quarter
second to three seconds a move. It does not grow with time, and the 14–3–4 start in the tournament became 15–5–10. Filtering losing captures in the same way gained nothing.

[Policy v7 research kit](../benchmarks/policy_seven_20270101/README.md) · [Four coordinated investigations](../benchmarks/policy_seven_20270101/BRIEF.md). Start here for the newer games, controls and the safe-promotions comparison.

The [archive](archive/README.md) preserves
earlier proposals, including experiments that have since run.

## Current policy investigations

[Do offline gains hold in full games?](../benchmarks/full_games_20270102/README.md) **Yes.** The v7 terms scored 66.7% ± 4.3 over 96 games played to the end at 60 s + 1 s.
Stopping at 1,000 plies would have said 65.4%, at 500 plies only 57.5%. Confirm with the 1,000-ply rule, and keep the 500-ply rule for screens from middle-game positions.

[Do the new agent ideas add up?](../benchmarks/combinations_20270101/README.md) Yes. Ready captures, ready promotions, a dearer
Chariot Soldier and the front line credit together scored 70.7% ± 3.3 against ready captures alone at one second a move. Safe promotions
added more, 58.9% ± 4.5. **Ready to test:** that last combination, which the policy_v7 roster does not have. The report says what the roster should show.

[Which parts of the combination still pay, and what goes with open lines?](../benchmarks/combinations_20270102/README.md) At one second a move, open lines scored 71.7% ± 4.3 on a second
family, the learned table with its attack and mobility facts added 60.7% ± 4.1 to open lines, and the older v7 parts still scored 70.8% ± 4.3 beside all of that. **Ready to test:** all of them
together. **Negative:** the learned table alone beside open lines, 49.8% ± 4.2, and credit for Great Generals further forward.

[What do our evaluation and search still miss?](../benchmarks/missed_weaknesses_20270101/README.md) Whether pieces can move. **Ready to test:** `weights.open_lines`
credits open squares in front of light and medium pieces and Great Generals further forward. It scored 67.3% ± 3.8 at one second a move on top of
the full v7 combination with safe promotions, and 61.7% ± 2.7 at 300 ms on a second family. **Negative:** most other terms, and four times the thinking time before our worst
surprises. **Still open:** repeating the screen from the new agent as a learning cycle.

[Should we train another neural evaluator?](../benchmarks/neural_evaluator_20270102/README.md) **Yes, as a small correction learned from our own searches, over repeated rounds.** Three rounds
each scored above the one before, by less each time. Round three made 56.7% ± 4.7 against round two at one second a move from holdout games and 52.2% ± 1.4 at equal depth 2. **Ready to test:** `deploy/learned_table_agents.py` with
`--open-lines --facts 3`, for an engine with #402 and #417. The table alone added 59.7% ± 3.3 at one second without open lines and nothing beside them, so pair it with the facts.
Self-play and tournament games taught about equally much from equally many boards. **Negative:** learning from the scores recorded in tournament games, unless one agent scores them again. Also negative: labels from
depth 3, small networks, exact squares, and finer facts about single pieces. Seven times the boards still gave 57.0% ± 1.5 at depth 2. **Next:** live games, then a fourth round with twice the data if they confirm the gain.

[When is a piece worth more?](../benchmarks/piece_context_20270101/README.md) A Great General is worth about twice as much on a full board as
on an empty one, and the score does not know. **Negative:** writing that into the score made 46.0% ± 2.0, and six weaker effects together 48.6% ± 2.0. The follow-up, [learning from
the difference between two moves of one board](../benchmarks/move_differences_20270102/README.md), is **negative for play**: 58.4% ± 1.9 at depth 2 but 52.3% ± 2.1 at one second a move.

[What have we overlooked?](../benchmarks/overlooked_ideas_20270101/README.md) **Answered: nothing worth a new agent.** Eleven forgotten or untried ideas, including scores kept
between moves, corrections learned during the search, better moves from unfinished depths and a refit of the tables on fresh games. Openings prepared with long searches scored
56.5% ± 3.7, but agents do not play from a book, so they are kept as information only.

[Why do small evaluation changes blow up the search tree?](../benchmarks/tree_blowups_20270101/README.md) At least 90% of
quiescence moves are promotions, and most are simply taken back. **Ready to test:** the opt-in `safe_promotions` halves the
tree and ends the depth-two stalls. Ready scored 53.0% ± 1.2 with it at 250 ms a move and 49.8% ± 1.5 at one second, so it needs the
tournament clock. A [follow-up](../benchmarks/search_limits_20270101/README.md) found little left in the search rules: an exchange
count changes 4 moves in 100, and spending the clock early won short games but not the holdout. **Still open:** cheaper scores for quiet moves.
It answers [why Major stalled at depth two](../benchmarks/policy_v6_qsearch/README.md).

[Can we trust a mate score?](mate-verification.md) Slot 22127 shows a missed escape.
Investigate quiet defenses and require a verifiable proof before reporting forced mate.

[Where is the Elo in development and denial?](../benchmarks/development_denial_20261231/README.md) Mostly in seeing
promotion threats sooner. **Ready to enter:** `weights.ready_promotion`, on top of ready captures, scored 57.2% ± 2.6 at 500 ms a move
from holdout games and 61.5% ± 2.4 at 300 ms on a phase-table agent. Better squares for pieces are worth little, and credit for
attacking a royal at the leaf lost games. **Probably a small gain:** `weights.formation`, which credits an intact front line and
halves the walking credit, scored 53.8% ± 2.0. Learning long-term value from simple counts explained only 2% of it on unseen games.

[31 December offline kit](../benchmarks/policy_four_20261231/README.md) · 561 games, piece histories
and five policy_v5 controls. Start here for range capturers, development and promotion denial,
royal attacks, or quiet threat search.
The [range capturer answer](../benchmarks/generals_20261231/README.md): the search is blind to captures that are ready
where it stops. Counting them scored 62.1% ± 2.9 against the rank 1 agent at one second a move. It is an engine option, off by
default, now in policy_v6 trials. Leave the Great General's price and placement alone.
A cheaper version is built. A learned leaf correction has almost nothing left to find, and a cheaper Vice General showed no clear gain.

[Royal escape routes and Shitennou attacks](../benchmarks/royal_escape_20261230/README.md)
asks whether maintaining perpendicular exits is worth more than simply keeping
safe squares available. Includes 410 endings and a reproducible measurement.
The [answer](../benchmarks/royal_safety_20261231/README.md) is no. Perpendicular exits predict next to
nothing once safe squares are counted. The new search rules target quiet Shitennou mates.
They scored 53.6% ± 0.9 at 800 ms a move from positions where a last royal first meets one, worth about 8 Elo over
whole games. The live cohort is `policy_v5.1`. The earlier report uses the provisional v6 name.

[What are pieces worth once a side is on its last royal?](../benchmarks/royal_values_20270101/README.md) **Closed.** Removing pieces and
replaying puts a Chariot Soldier at about 540 points there, against a price of 95. Two fuller sets of late values did not beat the 200-point
Chariot Soldier price, so there is nothing new to test.

[Where is the larger gain in royal play?](../benchmarks/royal_gains_20270101/README.md) **Ready to test.** In the fight to get a
Shitennou, before one faces a last royal. Adding 200 points for each Chariot Soldier once the enemy is on its last royal, together with the
price below, scored 58.2% ± 3.4 at 100 ms and 57.0% ± 3.7 at 300 ms in whole games.

[How much faster can the policy search be?](../benchmarks/search_speed_20270101/README.md) **Done, pending an engine update.**
The leader searches 36% more positions a second, worth about 17 Elo by conversion. Agents before policy_v3 gain almost nothing.
A second round answers checks on a last royal up to three times faster with identical moves, for every generation. Level games gain little from it.

[Can quiet leaves be evaluated more cheaply?](../benchmarks/leaf_tests_20270101/README.md) **Done, pending an engine update.**
The policy v7 leaders search about 12% more positions a second with identical moves. Storing answers between sibling moves
saved nothing. Attack and mobility flags for a neural evaluator cost about 7 to 12 µs a quiet move.

[Which quiet moves does the search miss?](../benchmarks/quiet_search_20261231/README.md) **One setting ready to test.**
Another ply is worth about 75 Elo, and finding every quiet reply at most 16. Sixteen search rules and a policy retrained with better
inputs gained nothing at equal time. The leaders throw away about 1 game in 30 by believing a false forced loss, and the opt-in
`recheck_losses` is worth about 5 Elo. The defended-capture bug in the policy's inputs is real but worth nothing to fix.

[What is a Shitennou worth?](../benchmarks/royal_attack_20261231/README.md) **Superseded as a test on its own.** About 1,200 points
once the enemy is on its last royal and 300 before that, against a flat price of 600. Agents with the conditional price
scored 57.1% ± 1.9 at 100 ms a move from 100 fresh starts. The price is an opt-in setting and costs no time. Rules for the
finish itself gained nothing: a mate solver, a second look at forced losses, a perpetual detector, and keeping doomed promotions back.

The [30 December offline kit](../benchmarks/policy_next_20261230/README.md) includes
corrected-rules replays, ratings and all sixteen policy v3 controls. Use it to
[decide what the next evaluator should learn](../benchmarks/policy_next_20261230/value.md).
Its [search question](../benchmarks/policy_next_20261230/search.md) has an
[answer](../benchmarks/tree_search_20261231/README.md): stay with alpha–beta for now.

## Evaluation

- [Where is the next evaluation gain?](../benchmarks/eval_direction_20261230/README.md) **Start here.**
  - **Can a lookup table and a side-to-move bonus replace the network?** **In policy_v5.1 trials.** They scored
    60.6% ± 1.8 against `Reply20H_NQF` in 320 scratch games at equal time. The gain is in material, so watch
    how the games end in the tournament.
  - **Can an evaluator learn from fresh players?** Two unlike agents that continue the same recorded board
    agree on a long-term favourite, by about 300 points. The network sees none of it. Next: a pilot on 2,000
    boards.
- **Should identical pieces share evaluation features after promotion?** [**Answered: yes, and they now can.**](../benchmarks/piece_context_20270101/README.md)
  The policy_v5.1 tables and both move-choosing networks are refitted with one entry for each of the nine kinds that
  move alike whether original or promoted. `deploy/shared_history_agents.py` builds agents with them. Map those kinds to one label in every later fit.
- [Which material values survive a change of playing style?](material-outcomes.md)
  In [4,146 self-play games](../benchmarks/piece_prices_20261226/README.md) from randomly
  altered positions, most current prices held at 100 ms a move. The same test at 15 ms was
  misleading. Still open: opening bias, and whether the prices hold at one second.
- [Should the Great General cost more?](../benchmarks/generals_20261231/README.md#what-is-a-general-worth)
  **No.** Pricing it at 1,300 scored 49.5% ± 1.0 on a policy agent, and removing one costs its owner 910 to 990
  points against a price of 855. An [older engine](../benchmarks/piece_prices_20261226/README.md#the-great-general) had
  scored 57.9% ± 4.6 at 1,710.
- [Should slow pieces get credit for walking to promotion?](promotion-walks.md)
  **In the v10 tournament.** Earlier agents left pieces priced at 4 to 6 at home that could
  become Hook Movers and Great Generals. Crediting the walk scored 59%
  over 144 scratch games at 200 and 400 ms a move, and 70% at 50 ms. The note
  has the term, the tests and the risks.
- **What is a spare royal worth?** About 900 points in
  [handicap games](../benchmarks/after_the_cap_20261226/README.md#2-the-spare-royal-is-worth-much-more-than-its-price),
  against a price of 235, at both 50 and 200 ms a move. Raising it by 750 won
  nothing in a small match. Try a smaller increase.
- **Can the evaluator rank alternatives from the same position?** Collect
  continuations where agents disagree on a sacrifice. Check whether a model
  that predicts game outcomes better also chooses the better move. Keep these
  examples separate from the games used for fitting.

## Search

- [What should policy v2 learn from live search?](../benchmarks/policy_v2_20261228/README.md)
  Start with [201 timed replays and the training inputs](../benchmarks/policy_v2_20261228/FULL_RECORDS.md)
  or try the offline lab with the trained policies. Compare which moves survive with what wins on the clock.
  The [follow-up study](../benchmarks/policy_v2_study_20261229/README.md) finds that v1's gain comes
  from choosing its own move better in the opening, and that it gains nothing after ply 400.
  It recommends two changes that need no retraining, then one retraining, with the games each needs.

- [Where does a one-second search lose value?](../benchmarks/search_control_study_20261230/README.md)
  Mostly below the root: about 7% of Full60H's loss comes from moves missing from its shortlist.
  The study recommends faster escapes from check, a check for hanging pieces after the null move,
  and a clock with a minimum depth. It also proposes a loop that learns from positions where a
  longer search changes its mind. All of it is offline; none is built.

- [Which policy and value models are worth training?](policy-value-architecture.md)
  The [architecture report](../benchmarks/policy_value_architectures_20261228/README.md) recommends
  a small network that scores each move, trained on scores from our own search, with an
  incremental evaluator second. The network picks much better shortlists, but at 45,000 nodes or
  400 ms a move it has not clearly beaten the capped search in scratch games. The
  [first round of experiments](../benchmarks/policy_value_architectures_20261228/README.md#9-a-first-round-of-experiments)
  starts by asking why.
  The [implementation details](../benchmarks/policy_value_architectures_20261228/details.md) define the
  features and explain why the evaluator should wait. The [experiment code](policy_value_lab/README.md) is available.
- [Can existing games give neural tree search a head start?](neural-mcts.md)
  Train a move policy and value model on tournament games. Check whether
  they help alpha–beta and whether MCTS can improve on the policy at 1+1
  before committing compute to self-play. The [architecture report](../benchmarks/policy_value_architectures_20261228/README.md#4-where-i-disagree-with-our-existing-reports)
  found that search scores teach a policy better than played moves do. **The tree part is answered for now.**
  The [tree search study](../benchmarks/tree_search_20261231/README.md) explains why the first prototype got
  worse with time and fixes the main causes. The best version still scored 40% [35, 46] against Reply20H_NQF at one
  second a move and 35% [27, 43] at three. Try it again when the evaluator judges quiet positions much better.
- [Can the search keep fewer quiet moves below the root?](selective-search.md)
  **Tried, and it did not help.** Dropping most quiet moves scored about 66% against
  today's search in short scratch matches, but the 15 capped agents in the 1+1 tournament
  average 1,866 against 2,013 for their parents. See the
  [policy v2 study](../benchmarks/policy_v2_study_20261229/README.md#more-depth-did-not-mean-better-moves)
  before trying another cap.
- [Can the search stop giving pieces away to postpone a threat?](../benchmarks/eval_next_steps_20261230/README.md)
  **Ready to build.** Agents lose about 1,070 points per side per game this way, mostly at depths 2 and 3.
  Two small rules remove most of it and save nodes. The report also says which v10 refinements to keep, drop or test.
- [What is left to gain in engine speed?](engine-speed.md)
  What is in the engine, what was tried and dropped, and what is worth trying.
- **Which direction comes after that?** The
  [search directions report](../benchmarks/search_directions_20261225/README.md#the-directions-ranked-by-how-far-they-could-go)
  ranks nine by potential, with the evidence and the main risk for each.
- **Which recaptures deserve another ply?** RetD and RetX already exist.
  Compare their [destination and route rules](../src/search/v8x3.rs) on fresh
  games. [Slot 7773](archive/FUTURE_NOTES.md#quiescence-can-stop-one-move-before-a-major-recapture)
  is a useful regression case.
- **Can we detect danger to the last royal earlier?** Against a Shitennou, [not from the board](../benchmarks/royal_safety_20261231/README.md#is-the-geometry-predictive):
  the warning comes under 20 plies before the end. Other attackers are open. Recheck the
  [older examples of conversion, traps and jumping attacks](archive/FUTURE_NOTES.md#recurring-game-review-conversion-and-tactical-awareness-2026-11-13)
  on current agents. In [replays](../benchmarks/after_the_cap_20261226/README.md#6-repeated-attacks-on-the-last-royal),
  the game was usually not lost yet at the third attack. Start with the [game corpus](../benchmarks/search_review_20261224/corpus/README.md)
  and [offline position lab](../benchmarks/search_review_20261224/lab/README.md).
- **Can the last ply be cheaper once the cap is on?** Listing captures first and
  skipping hopeless ones [scored about 58%](../benchmarks/after_the_cap_20261226/README.md#4-a-cheaper-last-ply)
  over 64 scratch games.

## Tournament

- **How much screening can short games support?** Replay admissions using only
  information available at pairing time. Measure compute saved and how often
  a later strong player would have been dropped. Check [ranking uncertainty](archive/FUTURE_NOTES.md#check-top-five-probabilities-by-resampling-whole-opening-pairs)
  by keeping both colors together when resampling.
- **Can games survive a coordinator restart?** [Policy updates](../deploy/ROLLING_POLICY.md)
  and [engine updates](../deploy/ROLLING_ENGINES.md) already have separate
  mechanisms. Independent [worker supervision](archive/FUTURE_NOTES.md#let-tournament-games-survive-coordinator-restarts)
  matters when the coordinator itself must change.

- **Have the December speedups changed who is stronger?** They [help generations very
  differently](../benchmarks/search_speed_20270101/README.md#what-each-generation-gains), so ratings from before
  them may be off between generations. Once they are live, manually queue games between agents of similar rating whose speed
  changed by different amounts. Keep results from before and after the engine update apart.
  The [plan](../benchmarks/search_speed_20270101/README.md#after-the-update-check-the-gaps-between-generations)
  has pairings, a first batch of 200 games and what it can detect.

## Revisit if progress stalls

- [How can agents discover plans we haven't thought of?](strategic-discovery.md)
  Try to rediscover promotion walks without supplying a walking bonus. Defer
  this while targeted changes and further material or NNUE training still
  offer promising gains.

## Maintaining this list

Give each open question a short entry and link longer notes here. When a
question is answered or its assumptions expire, move its note into the
archive and record the outcome or reason there. Keep evidence with the
original benchmark or training run.
