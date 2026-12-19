# V8 follow-up · Which improvements survive a reply?

[Experiment plan](V8.md) · [First game study and cohort](V8_EVIDENCE.md) · 19 December 2026

**The strongest finding is how easily evaluations identify the player.** On the same board, the difference between two frozen evaluators pointed toward the v7 side in 290 of 304 long games. It still pointed that way in 163 of 174 v7 losses. The two families appear to favor different formations. That makes predicting the eventual score and choosing the next move two different tests.

**Keep the material experiment. Change how we test it.** The material signal transferred across generations. Letting a regression freely reprice pieces also produced many moves that two other networks disliked after a single capture reply. Test bounded changes and a moderate adjustment to the neural contribution separately. If storage is the reason to simplify inputs, test lossless packing first.

## 1. A position can reveal who played it

The [quiet-move study](V8_QUIET_MOVES.md) follows up on this result by playing the alternatives on identical boards and comparing outcomes. It also traces the extra Hook Mover activity back to promoted Capricorns.

Take every 15+5 test game still in progress after 450 plies with a v7 NNUE on one side and an older NNUE on the other, including search variants. Of 304 games, 205 were against v6 and 99 against earlier nets. Score the exact same board with **256_v7_S3_E** and **384_v3**. Subtract the second score from the first, with both expressed from the v7 player's viewpoint. Call the difference **D**. The common fixed material cancels.

Positive D means S3_E is more favorable to v7 than v3 is. Both could think v7 is losing. For example, −2,000 versus −7,000 gives D = +5,000.

| Games reaching ply 450 | D positive | Mean D in engine units |
|---|---:|---:|
| 15+5, all | 290 / 304 | +5,366 |
| v7 won | 123 / 126 | +5,544 |
| v7 lost | 163 / 174 | +5,246 |
| Neither exact evaluator played | 234 / 248 | +4,876 |
| Later 1+1, all | 158 / 176 | +4,405 |

V7 scored **42.1%** in this selected 15+5 sample, with 126 wins, 4 draws and 174 losses. Among 146 complete reversed-color pairs reaching ply 450 in both games, v7 lost both games 46 times. D favored its side in both games of 42 of those 46 pairs. Replacing the judges with **256_v7_S3_Ao** and **256_v6Cm** gave the same sign in 287/304 games, including 201/218 where neither judge played. The scheduler, the opponents and survival to ply 450 all influence this sample. It cannot rank generations.

**Which score was more useful for calling the winner?** On these same 304 boards, picking the side favored by the gap alone scored 44.7%. Picking by S3_E's total gave 58.9%, v3's total 75.7% and the earlier 13-count inventory forecast 78.9%. Each draw counts half and scores of exactly zero pick White. In the broader sample of 1,403 slow games those figures were 52.5%, 69.3%, 74.3% and 80.0%. The comparison uses static scores at one fixed ply. It does not tell us which evaluator would choose the best move. An evaluator can spot a forced capture that changes the best move without changing who is likely to win.

### Where the gap appears

Replay the first 450 plies of those 480 fast and slow games one move at a time. On the slow games the average gap started at +2, reached about +2,170 at ply 60 and +3,463 at ply 150, then finished at +5,366. Summing changes over each game's entire path gives the following breakdown.

| Contribution to D through ply 450, mean per 15+5 game | S3_E minus v3 | S3_Ao minus v6Cm |
|---|---:|---:|
| Initial position | +2 | +3 |
| Quiet moves by v7 | +12,084 | −334 |
| Quiet moves by its opponent | −6,195 | +4,776 |
| All captures and promotions | −525 | −168 |
| Final difference | +5,366 | +4,277 |

Quiet means no capture of either color and no promotion. These sums telescope. A quiet move can expose a threat or prepare a trade. The second comparison changes which side accounts for the gap, so the robust observation is that **many quiet decisions accumulate a persistent disagreement**. Simply correcting the prices used at exchanges will leave much of it intact.

### Five clues in the home formation

On earlier games, pick the five home squares with the largest difference in friendly occupancy between the two player groups. Give each one equal weight in the observed direction. Count ties as half. This simple rule identifies the v7 side in **86.3%** of the 304 slow games, **86.8%** of losses and **84.9%** of the later 176 fast games. There were 39 ties among the slow games. Coordinates are zero-based (file, rank) from each owner's side. The labels describe the standard opening.

| Square | Friendly occupant after 450 plies, v7 / other | What the original piece did, v7 / other |
|---|---:|---|
| Pawn (2, 10) | 84 / 195 | Moved in 197 / 69 games |
| Water Dragon (21, 2) | 68 / 185 | Moved in 169 / 71. Removed by a friendly sweep in 64 / 68 |
| Treacherous Fox (19, 6) | 208 / 105 | Only 9 / 4 original Foxes remained unmoved. A Coiled Serpent occupied the square in 117 / 31 games |
| Pawn (17, 10) | 143 / 71 | Moved in 41 / 93. Friendly sweeps removed 65 / 108 |
| Evil Wolf (28, 6) | 191 / 88 | Moved in 49 / 197. An enemy took it in 74 / 21 |

The last piece is the **Evil Wolf**, distinct from the [Fierce Wolf studied earlier](V8_EVIDENCE.md#fierce-wolves-mark-different-attack-lines). The Fox and Evil Wolf had the usual starting occupant in 298 games on each side. The other three did in all 304. The Fox square is a good example of how an analysis of starting pieces can misidentify the relevant development.

Mask the friendly occupants on just those five squares for both sides when evaluating, leaving material untouched. Mean D only falls from +5,366 to +5,188, and its sign still identifies 284/304 players. Adding the five-square index to the adjusted inventory forecast changes squared error by +0.00024 ± 0.00029 fast and −0.00058 ± 0.00029 slow. **These squares are useful for finding examples. There is little reason to penalize them directly.**

Across *all* 1,403 slow boards at ply 450, a linear model using material and 13 signed counts explains about 4% of the between-board variance in the Black-oriented evaluator gap. Add a bit for friendly occupancy on each of the first 11 ranks, subtracting the White counterpart rotated 180°, and held-out R² reaches **76.3%**. Using every rank reaches **77.3%**. On later 1+1 games the corresponding figures are 67.5% and 69.2%. These fits use normalized input groups with a fixed ridge penalty of 0.2. This measures how well a formation *predicts* the gap. The formation can be correlated with the location of important pieces elsewhere.

**A useful next collection.** Match high- and low-disagreement boards within phase, inventory, clock and tactical stability. For each board, have the same two continuation agents play with assignments swapped, preserving the board and side to move. Repeat with an independent family. Ask whether the original evaluation gap predicts conversion after controlling for who finishes the game. If a feature predicts the originating player but adds no value for conversion or for local choices, test shrinking it. Keep naturally occurring positions and hold entire opening families out of training.

## 2. Material improvements survive a change of opponents

At ply 450, remove **every game with a v7 player** from fitting. This leaves 6,282 earlier 1+1 games. Fit the 13 inventory corrections from the [proposal](V8.md#1-train-a-material-table-from-the-first-update) again. On later games involving v7, all four comparisons improve. Here and below, lower mean squared error against the final Black score is better.

| Starting forecast | 1+1, 1,471 games with v7 | 15+5, 947 games with v7 |
|---|---:|---:|
| Material, then add 13 corrections | 0.14550 → 0.13209 | 0.15914 → 0.13498 |
| Intact S3_E, then add 13 corrections fitted alongside it | 0.16419 → 0.14765 | 0.19649 → 0.17650 |

Approximate standard errors of the paired changes in table order are 0.00290, 0.00413, 0.00462 and 0.00436. Excluding v6 instead gave improvements of 0.02993 ± 0.00465 and 0.02933 ± 0.00548 on 504 slow v6 games. This excludes a family from the statistical fit. We cannot exclude overlap with the frozen networks' own training histories.

A second check uses reversed-color pairs in which each agent won once. Given both boards after 450 plies, predict which color won both games, using the sum of the two Black-oriented feature vectors. Agent strength should largely cancel. Fitting on 2,253 qualifying pairs, the material-only error fell from 0.09688 to 0.08741 on 345 later fast pairs and from 0.08554 to 0.07520 on 314 slow pairs with the extra counts. This conditional question is much easier than predicting an arbitrary game.

## 3. What happens when the evaluator actually picks moves?

Use one shared table across plies 60, 150, 450 and 900. Write the score as fixed material plus **g** times S3_E's positional term plus 13 signed count corrections. Fit by logistic loss on the earlier sample with a separate intercept and positive scale per ply. Only the table and g affect move ranking. The calibration parameters translate scores into forecasts. The pooled error weights surviving observations equally, so longer games contribute more observations. These estimates differ from fitting one table per ply.

| Frozen-network change | 1+1 error | 15+5 error | Static first choice changed at ply 60 |
|---|---:|---:|---:|
| Parent, g = 1 | 0.17291 | 0.19127 | Reference |
| Price changes limited to ±25% of each inherited price | 0.16875 | 0.18734 | 6.3% |
| Unrestricted price changes | 0.15775 | 0.17397 | 44.4% |
| g = 0.50 alone | 0.15966 | 0.17617 | 19.0% |
| g = 0.25 alone | 0.15715 | 0.17192 | 37.1% |
| g = 0.50 and ±25% prices | 0.15640 | 0.17138 | 30.6% |
| g = 0.25 and ±25% prices | 0.15193 | 0.16527 | 50.7% |

For g = 0.50 alone the paired error changes were −0.01325 ± 0.00308 fast and −0.01510 ± 0.00229 slow. For g = 0.25 with bounded prices they were −0.02098 ± 0.00406 and −0.02600 ± 0.00326. The unrestricted fit wanted to add 7,124 units to Hook Mover alone. Surviving with a Hook Mover can identify a favorable position even when taking one immediately would be a bad exchange.

### A cheap reply can reverse the result

Across 8,923 test boards at plies 60, 150 and 450, generate and score **7,564,877 distinct children** after deduplication within each board. Restrict the material test to 7,919 positions where some move can change one of the 13 counts, including 2,990 at ply 60. Among 1,008 of those early positions where a capture was actually played, the parent put it among its top five captures 32.4% of the time. Bounded prices gave 33.0%, unrestricted prices 25.3%, and half gain 31.6%. Imitation can reward the mistakes of the original policy.

On 4,482 positions where at least one of eleven formulations changed the static winner, pool all first choices and the recorded move. For each of the 15,227 shortlisted children, allow the opponent to stand pat or take its favorite immediate capture. This examined 1,198,797 distinct replies across the children. Exclude 24 positions with a last-royal loss anywhere in this probe. Re-rank the same shortlist separately for each formulation. Two other frozen evaluators, **256_v6Cm** and **384_v3**, independently score each chosen child with the same reply allowance.

| Change vs parent | Different choice before → after reply | Both judges favor change / parent by >250 after reply | Mean judge change ± SE |
|---|---:|---:|---:|
| ±25% prices | 322 → 263 | 38 / 50 | +0.9 ± 1.8 |
| Unrestricted prices | 2,986 → 969 | 79 / 264 | −42.9 ± 5.1 |
| g = 0.50 | 1,463 → 657 | 95 / 88 | +4.9 ± 3.7 |
| g = 0.25 | 2,966 → 1,206 | 109 / 188 | −15.9 ± 4.5 |
| g = 0.50 and ±25% prices | 2,181 → 788 | 86 / 156 | −13.4 ± 3.6 |
| g = 0.25 and ±25% prices | 3,825 → 1,371 | 105 / 257 | −36.1 ± 5.2 |

Both sides of each comparison get to change their minds. The parent itself changed its choice in 2,510 of the 4,458 positions. Means average both judges across **all 4,458**, including unchanged choices. On the 657 half-gain switches the judges gave opposite average verdicts, −59 and +125. They share ancestry and biases. This is a stress test on positions selected for disagreement. It omits quiet defenses, forced replies, subsequent recaptures and most of the engine's actual search.

**Replay slot 12076, after ply 150.** The parent statically prefers Flying Eagle 336→373. Quarter gain with bounded prices chooses Hook Mover 681→571, taking a Lion Dog. Both judges initially favor that capture by 116 and 98. White's Great Dragon on 851 takes the Hook Mover on 571. Allowing each side's best capture reply moves the comparison to about −5,660 and −6,035. All eleven formulations now choose the Flying Eagle from the shortlist. Real depth-3 search with the parent, ¾ gain and ½ gain all chose Spear Soldier 877→878. The recorded player chose Copper General 91→55. Indices are zero-based, `36 × rank + file`. This is a counterfactual illustration of how the stages differ.

### A small test inside the real search

Take six hash-selected surviving games per clock at each of plies 60, 150 and 450, without repeating a game or selecting for disagreement. For the 36 boards use the S3_E checkpoint's search defaults, quiescence depth 2, fresh searches and a 2.5 second safety cap per call. Scale only the final 32 floating-point output weights and bias in disposable copies. Keep material and search thresholds fixed. Compare resulting **board hashes**, so equivalent move paths count once.

* Of the 29 boards where all three searches finished depth 3, **¾ gain changed 10 choices** and **½ gain changed 17** relative to the parent. Eleven boards gave an identical choice across all three. Two produced three different boards. Seven boards had at least one incomplete search and were excluded.
* Have v6Cm and v3 each search the 38 distinct children from the 18 disputed positions to depth 2 with the same search settings. Both judges preferred the ¾-gain choice once and the original three times. They split on the remaining six. For ½ gain the counts were 3, 4 and 10. These small numbers give no clear winner.
* **12449 after 150** is worth replaying. The parent chose Mountain Hawk 150→185. At ¾ gain it chose Blind Bear 275→276, which the other searches preferred by 373 and 260. In **14046 after 150**, ¾ and ½ both replaced Center Standard 116→153 with Right General 20→21. The two searches marked that change down by 147 and 505.

The outcome study earns the gain adjustment a trial. The search study shows why it needs games. Multiplying the residual can also change pruning and move ordering. First compare fixed-gain copies against the same parent, then test the best setting after training. A freely trainable output projection can absorb a fixed multiplier, so log the realized residual scale by phase as well.

## 4. Can we save memory without throwing away useful distinctions?

### A lossless storage check

The first layer consists of 2,592 blocks, one per perspective-relative color and square. Give each block 391 signed 16-bit indices. Reserve zero for a zero row. Store nonzero rows as signed bytes when they fit and fall back to 16 bits otherwise. Count four bytes per block for addressing and keep the rest of the checkpoint unchanged. Encode and decode every block, then compare the SHA-256 of the reconstructed file with the original.

| Checkpoint | Current file | Calculated packed size | Nonzero rows | Largest absolute weight | Reconstruction |
|---|---:|---:|---:|---:|---|
| 256_v7_S3_E | 494.88 MiB | 57.97 MiB | 229,419 | 83 | Exact |
| 256_v7_S3_Ao | 494.88 MiB | 58.60 MiB | 231,995 | 83 | Exact |
| 384_v7_S3_C | 742.32 MiB | 84.17 MiB | 224,461 | 84 | Exact |

None needed a wide exception. This is a measured round trip with a calculated layout size. The [v7 loader](https://github.com/yetiowin805/taikyoku_shogi/blob/46aff1ff5cd4b735b387c623a5473741690908b1/src/nnue/mod.rs) still expands dense 16-bit weights and the [feature caches](https://github.com/yetiowin805/taikyoku_shogi/blob/46aff1ff5cd4b735b387c623a5473741690908b1/src/nnue/storage.rs) have separate costs. A disk-only change saves transfer and storage. Keeping it packed during play requires a new lookup path and timing at equal search settings. S3_E had only 36,147 nonzero identity rows, while the earlier fitting boards touched 119,250 across both perspectives. Future training could increase the footprint.

### If the aim is generalization, try selective sharing

A small number of types can share the same movement description. Given square, color, the 86 shared features and 13 fixed identities, a lookup using the most common matching identity on fitting boards got **0.74%** of previously seen piece instances wrong in later fast games and **0.58%** in slow ones. Unseen signatures accounted for 3,623 of 3,142,625 and 4,116 of 2,825,195 instances respectively. This average is dominated by pieces sitting at home. At the *destinations* of 900 actual quiet moves at ply 450 in slow games, 90.3% were recovered, 5.6% unseen and 4.1% wrong.

To compare migration choices without training, emulate the following changes to S3_E's weights. Score 5,919 later fast and slow boards after 150 or 450 plies and all their distinct next positions. Errors below are absolute differences from the parent in engine units. Top-five agreement with play uses the 3,762 recorded quiet moves and gives fractional credit to ties.

| Treatment | Mean / 95th percentile error | Same best static move | Same best quiet move | Played quiet move in top five |
|---|---:|---:|---:|---:|
| Full 391 channels | 0 / 0 | 100% | 100% | 23.74% |
| 86 plus the same 13 identities everywhere | 248.4 / 729.1 | 74.0% | 65.3% | 22.16% |
| 86 plus up to 13 identities chosen per block | 7.4 / 28.0 | 93.6% | 92.0% | 23.74% |
| 86 with identity contributions folded into shared rows | 42.3 / 119.5 | 83.5% | 79.1% | 23.23% |

The local rule ranks rows by `(1 + fitting appearances) × squared row norm`, retaining 20,047 nonzero identity rows. It needs a mapping for each block. It can discard a rare royal or a previously unseen promoted piece, so keep exact global counts and audit rare actions separately. Folding approximates each identity vector by a sum of existing shared rows using weighted ridge regression per block, penalty 1 and integer rounding. All three experiments used full-size temporary files. They measure **how much the old evaluator changes at initialization**. They say little about which trained version will be strongest.

The fixed mask's drop in quiet imitation was concentrated in games where S3_E itself played the move, 49.56% → 42.97% on 789 boards. For the other 2,973 boards it went from 16.89% to 16.63%. Preserving a teacher's favorite moves is a useful compatibility check with a clear bias.

## 5. What evidence is still missing?

**Naturally repeated openings are weak labels for individual moves.** Pair consecutive standard-start games with the same clock and ordered entrants. Require a first divergence in the first 70 plies and ten further plies available. There were just 84 pairs, all fast, and only 40 had opposite decisive results. Matching by ordered network hashes instead allowed differing search settings and yielded 3,865 pairs, of which 1,601 had opposite decisive results. Handcrafted identities remained separate.

Given two such games, which one did Black win? On the board immediately after divergence, fixed material, corrected inventory, S3_E and v3 identified it **48.7%, 48.8%, 48.7% and 50.6%** of the time. By ten plies from the split these rose to **57.5%, 58.4%, 56.7% and 54.4%**. Ties count half. The correction used five folds grouped by unordered network pair. These are different continuations as well as different opening moves. The large number of repeated starts does not provide a clean policy target.

**Keep a short-term tactical test alongside conversion.** At ply 60, predict the next ten plies' change in adjusted inventory from current material and the 13 counts. Adding the recorded player's search minus static evaluation reduced squared error by **9.3 ± 2.1%** on 1,558 later fast and **7.9 ± 2.1%** on 1,445 slow boards. Adding just S3_E's positional term reduced it by **0.17 ± 0.31%** and **0.38 ± 0.24%**. Both the target change and search gap were capped at ±6,000. The search chose the actual continuation's first move and had extra computation. Its advantage suggests using search disagreement to *find* tactical probes. It cannot establish that imitating every favorable search score will improve the static evaluator.

**Suggested order of work**

1. Keep a full-input matched control. Test a bounded table with regularization and a separate ¾-gain copy of the untouched parent. Include ½ gain as a stress test. Hold all search settings constant and use color-reversed games. Keep a fresh evaluation sample.
2. For the input experiment, use the same local identity map in both reduced arms. Track rare destinations, promotions, royal safety, quiet ordering and head-to-head score. Keep the fixed 13-type mask as a diagnostic. Measure a lossless packed implementation independently if storage or resident memory is limiting.
3. Spend a small collection budget on matched continuations where evaluations disagree persistently and the immediate reply is stable. Keep a matched low-disagreement control. This is the clearest way to test whether there is strategic signal left after inventory, and whether both families are defending their own habits.
4. A move-ordering pilot can reuse the disputed boards. Log which quiet moves survive deeper search and how many nodes a better first choice saves. The evidence here gives no estimate of the return on replacing alpha-beta with MCTS or making the whole network larger.

## Audit trail

The [original split](V8_EVIDENCE.md#cohort-and-controls) covers 13,739 corrected-rules games through slot 14782, excluding the two motivating examples, with 10,722 earlier fast games for fitting and 1,563 later fast and 1,454 slow games for evaluation. The sorted manifest also records 973 excluded earlier games. The manifest digest over the first eight tab-separated fields, including newlines, is `9db45a2a2d921b8ac472ad50b74a9cff726e94878a31e6b1c05b97beb5807563`. The repeated-opening analysis uses the combined eligible sample with group folds. Reusing these games for exploration makes them development data.

The [pinned v7 engine](https://github.com/yetiowin805/taikyoku_shogi/tree/46aff1ff5cd4b735b387c623a5473741690908b1) supplied replay, move generation, accumulators and search. Incremental S3_E residuals matched independent reconstruction on 51,152 boards. The replay also checked v3 on 1,388 boards. Static studies average the two perspectives as `(Black residual − White residual) / 2`. The offline search probes use the engine's ordinary side-to-move score. For game forecasts Black wins, draws and losses score 1, ½ and 0. Quoted uncertainties are approximate one-standard-error estimates clustered by unordered network pair, with handcrafted entrants keyed individually. They do not capture all shared ancestry, adaptive scheduling or choice of hypotheses.

The private replay bundle `v8-followup-20261219.zip` contains the probes and small summaries. See `style`, `markers`, `trace_report` and `drift_report` for formation, `transfer` and `pilotgrid` for forecasts, `action`, `answer_report` and `mini_report` for replies, `sensitivity_report` and `critique_report` for searched choices, `compact`, `scorecmp` and `packing` for inputs, and `branches` and `trajectory` for continuation tests. Full game records and weights stay outside the repository. The comparisons involved no training, live assignments or changes to tournament agents.
