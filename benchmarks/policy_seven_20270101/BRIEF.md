# Where could the next strength gain come from?

Read the [preliminary v7 results](update/README.md) alongside this brief. The update identifies the few matchups connecting the new entrants to established opponents and four games already inspected. Keep those examples out of fresh validation.

The live experiment already varies formation-era evaluation, royal prices and search settings. Use the [offline kit](README.md) to look for gains that would matter even if a different v7 variant wins. One coordinator should share controls and expensive measurements across four investigations and reconcile their conclusions. Treat suggestions as hypotheses. A convincing negative result is useful.

## Common comparisons

At 22,683 games the four highest ratings in the main component were FERTM_ReadyS12 (2965), FERTM_Ready (2949), FERTM_ReadyS12L3 (2937) and BEDT_Light (2933). The first three differ in Shitennou valuation. They are a poor substitute for three independent families.

- Start with `pol6_FERTM_ReadyS12` and `pol7_FERTM_Ready_S12`. They keep the same Shitennou price and policy. The latter adds formation, promotion readiness and a conditional Soldier bonus. For a second family try `pol6_BEDT_Light` and `pol7_BEDT_Light_Form`. These use lighter capture credits and a different policy.
- To separate mechanisms, compare `pol6_FERTM_Ready` → `pol7_FERTM_Ready_FormNoP` → `pol7_FERTM_Ready_Form`. The first step adds both formation and the Soldier bonus. The second adds promotion readiness alone. On the S12 branch, `S12NoCS` removes the Soldier bonus and `S12NoP` removes promotion readiness. All v7 models include formation, which itself combines front-line credit and reduced walking credit. Isolate either in a scratch model if needed.
- `pol7_BED_Ready_Lab390` is the [#390 combination](../combinations_20270101/README.md) on the older NNUE family with quiet Shitennou mate detection enabled. `pol6_BED_Ready` lacks that mate flag. For a clean control, remove the three added evaluation terms from Lab390 and leave its mate flag on. FERTM and BEDT use phase tables with tempo. See [phase blending](../../src/eval/phase_table.rs).
- [#397](https://github.com/yetiowin805/taikyoku_shogi/pull/397) reported 58.9% ± 4.5 percentage points in 40 reversed pairs at one second per move for Lab390 plus safe promotions, versus Lab390. Around 60% were unfinished and scored by adjudication. Only 15 versus 9 last-royal captures. On plain Ready the [earlier result](../tree_blowups_20270101/README.md) was 49.8% ± 1.5. The two studies suggest an interaction but differ in other respects. Compare the kit's `--safe` arm with its own parent, or `pol7_FERTM_Ready_S12Q` with `pol7_FERTM_Ready_S12`. E means early stops, a separate search change. Q filters quiescence promotions. P in NoP refers to an evaluation credit.

## 1. What does the search still consistently miss?

[Ready captures](../generals_20261231/README.md) and [ready promotions](../development_denial_20261231/README.md) price concrete options at the end of a line. What has already become hard to prevent one or two moves earlier? Discover recurring errors from the data. Candidates include a trapped major, two threats sharing a defender, safe infiltration, and promotions that can be stopped only at a disproportionate cost.

Start with ordinary decisions. Compare the played choice with plausible alternatives and look at the opponent's best reply. Separate a move never tried from a move examined and misvalued. Check whether an apparent advantage survives a change of searcher or an extra exchange. Quantify frequency and probable impact, including positions where the feature would encourage a bad sacrifice. A few vivid examples alone cannot establish the gain. Keep rare mate-proof failures separate from broad positional effects.

## 2. What would be worth teaching a network?

[Earlier fresh-player experiments](../eval_direction_20261230/README.md) found a repeatable advantage that the evaluator missed. [Eleven counts](../development_denial_20261231/README.md) explained only 2.3% of the shared part on 1,504 boards. [#394](../overlooked_ideas_20270101/README.md) explained 5.6% of total residual variance but scored 50.1% ± 2.2 with refitted prices and placement. Those percentages have different denominators.

First estimate what is still predictable **on the new agents**. Compare the value of predicting a board's later advantage with predicting the difference between two plausible moves on that board. Use common continuation players or swap them to reduce player-strength confounding. Keep all descendants of a source game together. Avoid using later game information as input or judging success entirely by the same evaluator that supplied labels.

Compare a simple baseline, a cheap nonlinear interaction model and, if justified, a small incrementally updated network. Consider what board geometry or relationships the network should see. Can it recover something beyond material, phase tables, tempo and explicit tactical credits? Can it change enough decisions to pay for its inference time? Estimate labels, CPU/GPU time and costs for a pilot and a larger run. Identify a stopping criterion before spending on scale. A less expensive label source or a convincing argument against training is a good outcome.

## 3. Can we afford richer evaluation?

[The search study](../search_limits_20270101/README.md) found that quiet moves one ply from the end accounted for 43% of moves tried in the main search on its depth-five panel. That is a move count, not a time share. Measure the cost again with the current evaluation and Q on and off. Investigate exact reuse across siblings, incremental changes to rays, local invalidation or bounds that avoid unnecessary work. [Ready captures](../../src/search/ready_capture.rs), [promotion readiness](../../src/eval/ready_promotion.rs) and [formation](../../src/eval/formation.rs) are useful starting points.

Separate a speedup that preserves search from a heuristic that changes choices. Include make/unmake, sweeps, multi-leg moves, promotions, checks and royal changes. Compare move, score and nodes at fixed depth, then measure whole-search elapsed time and completed depth at equal time. Identify how much time remains for a learned evaluator. Report regressions by parent and phase, including tied moves.

## 4. Which piece values depend on the position?

The [piece-removal study](../royal_values_20270101/README.md) found large context effects for the Chariot Soldier. Broader late-game repricing failed. [Price stability](../../research/material-outcomes.md) and [earlier interventions](../piece_prices_20261226/README.md) explain why a value fitted to winners may fail in play.

Test whether any large, common **change in marginal value** survives interventions and changes of opponent. Consider range capturers against board density, two-movers against reachable open space, opposing major inventories and interactions between pieces. Check the promoted and original identities of Hook Movers and Great Generals where rules coincide. Preserve genuine differences in promotion rights. Removing a piece can open a line or change tempo. Prefer legal alternative continuations and use matched controls when altering boards. Look for double counting with existing credits and distinguish evaluation from search thresholds that use the same values. Share useful relationships with the learning investigation.

## How to decide

Start small and put most compute behind effects that recur. Use common starts, reversed colors and multiple parents. Hold out whole matchups, report the unit of uncertainty, and separate decisive finishes, draws, unfinished positions and any material-based adjudication. Short searches are useful screens. Confirm promising changes at a representative clock, including opening starts. Report actual positions, costs and failure cases. Keep the holdout for frozen choices. If earlier studies have already seen those openings, use fresh ones for final confirmation.

Return one ranked synthesis. For each promising result give the mechanism, exposure, uncertainty, cost, overlap with other results and the smallest informative follow-up. Say what changes if v7 wins big, stays level or disappoints. If offline gains fail in full games, investigate the validation method before scaling. Keep the work offline. No tournament changes, paid infrastructure, large training runs or publication of new weights are needed.
