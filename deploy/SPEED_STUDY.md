# Optional speed calibration

All results keep their ordinary rating weights. Calibration changes opponent
selection only. The [rolling policy](ROLLING_POLICY.md) reads the opt-in
configuration beside its installed executable. It never writes the ledger.

1. Immediately before the engine switch, run
   `python3 deploy/speed_study.py "$RUN" freeze` once on a synchronized
   checkpoint to save the engine hash, roster, ratings and Black advantage.
2. After the switch, check actual speed and completed depth by search setting.
   Use `python3 deploy/speed_study.py "$RUN" report` to review existing games.
3. After approval, install a compatible policy and run
   `python3 deploy/speed_study.py "$RUN" plan` once. This command now enables
   **continuous** scheduling until disabled. It stores only the two eligible
   rosters, seed, engine and ledger boundaries. Old candidate lists are
   inactive with this policy. Keep the baseline and back up any old plan.
4. To stop, move `$RUN/analysis/speed-study.json` aside. A changed engine
   digest or seed also disables selection. Existing commitments finish.
   No cron job, repeated planning, pair limit or significance stop is needed.

## Selection

After 1+1 connectivity, at least seven ordinary pairs must have been assigned
since activation or the last study pair, whichever is later. No unused credit
accumulates. The cap is on pair count, not worker time. Each decision considers
all available, unpinned NQF agents from policy_v3 through policy_v6 and
controls from v10 and policy_v2 in the frozen main component. Opponents must
currently share a fast SCC, be within 180 Elo, and have no outstanding matchup.

For each pair, estimate information as the sum of 4p(1−p) over both colors
using today's Elo gaps and the scheduler's color fit. A close game is worth
about one unit. Recompute exposure from both ordinary and study 1+1 games
at the current ratings, split at the frozen pair boundary. Include pending
and running games as commitments only. For each agent and their generation
pair, score the log increase in new information plus the decrease in old
information's share, regularized with two units. Sum the three gains and
divide by 1 + new head-to-head games / 2 + old head-to-head games / 6.
Select the maximum. This is a diversity and precision heuristic. It allows
rematches with diminishing priority. If nothing qualifies, normal play continues.

## Reading a report

The first side is always the policy_v3–v6 side. Generation totals include all
completed cross-group 1+1 games, even single legs and agents outside the
frozen settings. The report verifies actual engine hashes per game. A split
pair, missing hash or incomplete pair cannot supply a two-color estimate.
Keep game files accessible on the server. Unknown builds block activation.

For the eligible cohort, compare all new results with the historical cohort
and break out ordinary, designated and post-activation games. The latter is
a fresh sample after the initial discovery. These slices overlap. For each
slice and generation pairing, the frozen fit estimates an additive shift
relative to pre-update predictions. The live fit measures the residual gap
after the same games have entered the official ratings. Compare expected
points with actual points and track the new share of even-game equivalents.
This share measures direct matchup information, not the fraction of the full
rating fit attributable to new results.

The approximate 95% intervals use a fixed-sample logistic profile likelihood
with draws as half points. They condition on ratings and ignore dependence,
adaptive selection and repeated looks. An unbounded endpoint is null.
The scheduled-only sequence separately inverts an anytime Hoeffding mixture
over pair averages, assuming the frozen predictions with a common offset
are correct conditionally at each selection. Neither approach isolates the
causal speed effect from baseline errors, matchups or move-order changes.
