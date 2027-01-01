# Optional speed calibration

Keep every game at its usual rating weight. The only change to the ledger is the
pair reason `speed_study`. No plan is installed by a build, policy upgrade or
engine update. The rolling policy must be installed as described in
[ROLLING_POLICY.md](ROLLING_POLICY.md). It looks beside its own installed
`policy-<hash>` binary for a data file. An absent file means normal play.

1. Immediately before the engine switch, run
   `python3 deploy/speed_study.py "$RUN" freeze` once to save the ratings,
   Black advantage, roster and engine hash. Use an up-to-date synchronized fit.
2. After the switch, check actual speed and completed depth by setting first.
   Run `python3 deploy/speed_study.py "$RUN" report` to preview the next
   tranche. Confirm that the NQF and control cohorts really differed in speed.
3. Only after approval, run `python3 deploy/speed_study.py "$RUN" plan` to
   authorize up to 12 pairs. Run one operator at a time. Report again after
   the tranche, then repeat plan to refresh or extend if warranted. Replacing
   a plan abandons unused proposals and restarts spacing. Moving
   `$RUN/analysis/speed-study.json` aside disables new study pairs immediately.
   Neither operation changes committed games.

The policy waits for at least seven other pairs (one study pair in eight), after 1+1 connectivity and before
basic coverage. This limits pair count, not CPU seconds. No credit accumulates
during connectivity. All games use the coordinator's ordinary 1+1 openings and
color swap. At selection the two agents must still share a fast SCC, be within
180 Elo and have no pending or running matchup. A normal meeting after plan
creation also discharges that proposal. A new engine hash disables the plan.

The planner compares NQF policies from v3 through v6 against v10 and policy_v2
controls in the main fitted component. It weights close contests by squared
Bernoulli information and discounts repeat opponents, heavily sampled agents and
generation pairs. It favors games below 100 qualifying games per link and
missing endpoint appearances. These are bonuses on direct links, even when an
indirect path already exists. Only the ordinary generation scheduler decides
whether the graph is connected. Eligibility and endpoints can move between
reviews. The original roster and expectations stay frozen.

## Reading the result

The faster-gaining agent is always A. Each complete pair contributes one
bounded observation, the mean score over its two colors. Invert the expected
mean under a common additive Elo change to the frozen gaps. A normal mixture
of Hoeffding bounds gives an anytime 95% confidence sequence conditional on
those expectations being correct at each selection. It permits correlated
legs. A null endpoint is unbounded. The report refuses mixed engine hashes and
incomplete pairs. Ordinary games update the ratings but are excluded from this
prospectively selected sample.

A signal means the sampled agents beat or missed those predictions. Frozen
rating errors, selection on noisy ratings, specific matchups and move-order
changes can all explain it. This does not isolate causal speed Elo or include
baseline estimation uncertainty. Check the largest agent share and repeat the
analysis without dominant agents before attributing a gain to a generation.

Review every 12 pairs. With no signal, stop at 96 pairs unless the estimated
shift is at least 50 Elo in magnitude, then allow up to 192. With a signal,
stop when the live mean gap across sampled matchups has moved to within 25
Elo of the estimate in that direction or beyond, or at 300 pairs. These are
budget choices. A small real shift can remain unresolved and settle through
ordinary scheduling.
