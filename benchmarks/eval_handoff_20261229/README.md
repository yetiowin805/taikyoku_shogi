# Conventional evaluation while policy_v2 plays

29 December 2026, 11:35 Pacific · 20,164 completed tournament games · 759 agents

**Research only.** Leave the roster, scheduler, training and live games alone. We're testing policy_v2 and want to decide what deserves tournament time later. No VPS access is needed.

## Two independent questions

1. Which cheap evaluation features are we missing? Look for mechanisms our current scores miss even when the search avoids immediate tactical blunders. Think independently. The most useful finding might be something nobody suggested.
2. Is a small round of coefficient tuning worthwhile yet? Critique the [proposed contrasts](#tuning-review) before endorsing any. Cut, replace or defer the whole set if appropriate. Keep the research and tuning recommendations separate so one can proceed without the other.

Give a ranked assessment with concrete slots and plies, counterexamples, plausible confounders, the cheapest discriminating offline check and estimated cost per search. Separate observed associations from interventions and untested ideas. A strong negative result is useful. No quota for proposals.

## Evidence and caveats

The two waves tested different collections of recipes. At this cutoff the first had a 1,946 mean and 2,018 median across 51 agents. The follow-up had a 1,851 mean and 1,841 median across 24. Top-five means were 2,258 and 2,271 respectively. The two leaders were W40_P10 (2,307) and CQ40_P10 (2,330), both 6CmB. Neither the top-five gap nor the best single score establishes an improvement.

Average ratings by parent, rounded to the nearest point:

- 6CmB went from 2,028 across 17 recipes to 2,172 across nine.
- AoB1 went from 1,893 across 17 to 1,776 across seven.
- AoShiL went from 1,915 across 17 to 1,555 across eight.

**No direct v10 vs v10x games.** Of 318 v10x games, 178 were internal, 116 were against policy_v1 (41 wins, 9 draws, 66 losses), and 24 were wins against earlier generations. Original v10 only played 26 against policy_v1, facing a different mix. Selection is adaptive. Ratings come from the full competition and can move with outside results. Don't infer that the apparent base interaction is causal. Compare the seven common follow-up recipes across all bases, inspect actual opposition and report where the evidence doesn't overlap. A parent changes search settings as well as the residual network. AoB1 and AoShiL even share identical network bytes.

The [original promotion study](../../research/promotion-walks.md) predates these tournament games. See also [material experiments](../piece_prices_20261226/README.md), [uncertainties in outcome fitting](../../research/material-outcomes.md), [policy research](../policy_v2_study_20261229/README.md) and [the policy_v2 roster](../../deploy/policy_v2_agents.py). Policy_v2 is a parallel search experiment. Don't extrapolate transfer from policy_v1 alone.

## Offline data

- `index.json` gives the cutoff, tournament total, every agent's [generation, fitted rating] and all 1,156 completed games involving v10 or v10_experiments. A null generation preserves a missing legacy label. All these games used 60 seconds plus one second per move. Score is Black's (1, 0.5 or 0). Ratings are retrospective. The rest of the tournament's games are outside this sample.
- `moves.jsonl.xz` has one JSON object per slot in index order, including the actual start and column arrays of equal length. Both eval fields are Black-positive, supplied by the moving agent. A static score and a search score can reflect different horizons. Compare the same positions with common evaluators when possible. The columns include move coordinates, special move data, promotion, depth and milliseconds. Missing annotations are null. Node counts and iteration traces are omitted.
- Use one-based **turn index** for analysis. A two-leg turn counts once even though the record counter advances twice. Use exact starts, preserve color, and hold out whole games and their reverse legs when fitting. Check whether a signal survives excluding the first 50 plies and conditioning on material, phase and opponent. Don't assume the two legs have highly correlated outcomes.
- `parents/` contains sanitized original checkpoints. `eval_handoff.py` uses the actual [roster generator](../../deploy/v10_agents.py) to reconstruct all 75 cases. It writes only to a temporary directory and stdout. Replay output is an analysis input with synthetic IDs, model names in place of server paths and no clock history. Read elapsed times from the column file.

Run from this directory with Python 3.10+. Reading games needs no networks. Download only the network for the requested base. The helper verifies the file hash. The analyzer must come from a checkout with v10 support.

```sh
python3 eval_handoff.py replay 19921 > /tmp/slot19921.json
assets=https://github.com/yetiowin805/taikyoku_shogi/releases/download
curl -fL "$assets/policy-v1-lab-20261228/6Cm.nnue" -o /tmp/6Cm.nnue
python3 eval_handoff.py model v10x_6CmB_CQ40_P10 /tmp/6Cm.nnue > /tmp/cq.json
# From this directory, with a release build of analyze_position:
../../target/release/analyze_position /tmp/slot19921.json 40 /tmp/cq.json 2 1000
# Optional for either Ao base:
curl -fL "$assets/search-lab-20261224/s3ao-p01.nnue" -o /tmp/s3ao.nnue
python3 eval_handoff.py model v10_AoShiL_W40 /tmp/s3ao.nnue > /tmp/ao.json
```

Slot 19921 is a useful counterexample to simply picking the highest rating. C40_P10 beat CQ40_P10 with Black in 339 plies. Both use 6CmB. Inspect the reverse leg and look for other comparable decisions before attributing anything to the curve.

## Tuning review

Review these as hypotheses. **No new agents are approved or scheduled.** Start from 6CmB W40_P10, hold the search fixed, and keep the unmodified baseline for each comparison. The [implementation](../../src/eval/v10.rs) awards a fraction of promotion material gain times progress from home to rank 25, with progress capped at one and already promoted pieces excluded. P10 multiplies the inherited 1% residual by ten. W40Q without P10 still has the inherited residual. C20_P10 halves only the Chariot Soldier term. Q in the walk names denotes curvature.

1. **Residual and advancement.** The original W20/W40/W80 sweep used 1%. At 10% try W20 and W80 against W40, then hold W40 fixed and consider 5% and 20% against the existing 1%, 3% and 10%. Test whether a stronger residual duplicates advancement credit or improves tactical ordering. Defer 7%, 15% and 30% unless justified.
2. **Shape and eligibility.** The C40/Q40/CQ40/W40 comparisons at P10 already separate Chariot Soldier inclusion and linear versus quadratic progress. Analyze these first. Would exponent 1.5 teach anything? Is there evidence for front-loaded credit (0.75) or strongly delayed credit (3)? Check actual safe development and conversion, including failed walks.
3. **Great General.** Prices 1,300, 1,700 and 2,200 have already been tried on the 855 baseline. The combined GG1700_W40_P10 control exists. A price change also changes Fire General promotion gain and tactical search. Consider separating those channels before proposing a finer sweep around 1,700.
4. **Quiescence.** Only 6CmB among these bases explicitly sets the capture floor to 240. The AoShiL hanging-piece floor of 240 is a different setting. Before suggesting nearby thresholds, identify the actual capture values and multi-piece gains that change eligibility in [search](../../src/search.rs). Reject effectively identical settings. Account for depth lost at equal time.

These are candidate contrasts, not a grid. Identify which to drop, which could be checked using existing games, and which need matched offline searches. Recommend a small transfer check on a second base only where it would change the decision. For novel ideas, consider mobility, coordination, changing material utility, or promotion feasibility, but avoid anchoring on those examples. Search is shallow on a 36×36 board. Favor cheap updates, and check opportunity cost at fixed time as well as effect at fixed depth.
