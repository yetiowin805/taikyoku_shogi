# V8 evidence · What the games can tell us

[Decisions and proposed training runs](V8.md) · [Follow-up on style, reply search and storage](V8_FOLLOWUP.md) · 19 December 2026

Everything here is retrospective. The unit of prediction is one position per game per reported ply. A played move is an example of a search decision. The winner is evidence about how play unfolded from there. Neither is a proof of optimal play.

For the training decision, start with [the material comparison](#4-new-test--can-a-simpler-material-correction-transfer), [the frozen-network test](#5-what-happens-if-we-remove-the-identity-rows-today) and [the quiet-move test](#6-what-does-the-network-know-about-quiet-moves). For follow-up engineering, see [duplicate moves](#a-separate-move-generation-finding) and [width under the clock](#7-does-the-clock-force-a-smaller-network).

## 1. Two wins that exposed the problem

Use the corrected-rules replays **14383** (384_v3 as White, 1,608 plies) and **14384** (384_v3 as Black, 1,575 plies) against 256_v6Cm_HLF_G3QH at 15+5. Start at ply 450, then look at the two royal attacks. These games were selected because v3 beat a highly rated opponent twice. They are useful for diagnosis and unsuitable for estimating win rates.

We replayed 15 networks on identical boards. Before any interventions the two players' respective static evaluations reproduced **all 3,183** logged pre-move scores. The fixed material term matched across networks on every board. For comparisons below we average Black's score and the negated White score on the same board, then orient the result toward v3. This neutralizes the choice of which perspective is evaluated first. No new search was run.

| After 450 plies, v3 positive | 14383 | 14384 |
|---|---:|---:|
| Fixed material | −1,767 | −1,907 |
| 384_v3 learned term | +5,117 | +4,226 |
| 256_v6Cm learned term | −4,781 | −4,756 |
| 384_v3 total | +3,350 | +2,319 |
| 512_v3 total | +2,048 | +1,466 |
| 384_v4.5 total | −817 | −504 |
| 384_v5a total | +268 | +809 |
| 256_v6Cm total | −6,548 | −6,663 |
| Four other v6 networks, median | −5,999 | −4,176 |
| Five v7 networks, median | −5,906 | −4,970 |

The other v6 models were 256_v6A, 384_v6A, 384_v6Cm and 512_v6Dm. The v7s were 256_S3_Ao, 256_S3_E, 384_S3_C, 384_S2_E and 256_S1_C. The remaining model, 512_v2, favored v3 in both. The newer nets agreed on direction even though their margins varied. For 14383 the 384_v3 learned term spent 99% of the sampled boards from ply 500 onward within 5% of its theoretical magnitude limit. For 14384 the figure was 56%. For the average over perspectives this limit is 500 times the sum of absolute final weights, about 5,131. Each final hidden activation lies in [0,1] and the output bias cancels. Saturation of this term still allows material and search to change the total.

### Restoring the home formations

For surviving pieces starting and ending within their owner's first 12 ranks, put each back on its own starting square if that can be done without displacing anyone outside the restored set. Keep ownership, promotions and inventory unchanged. Remove blocked changes repeatedly until the rest can be applied together. These are artificial boards for attribution. There is no claim they arise through legal play.

| Intervention at ply 450 | 14383 v3 / v6 | 14384 v3 / v6 |
|---|---:|---:|
| Actual | +3,350 / −6,548 | +2,319 / −6,663 |
| Restore only v3 | −2,944 / −6,708 | −2,625 / −6,619 |
| Restore only v6 | +3,360 / +2,561 | +3,026 / +2,583 |
| Restore both | +1,183 / −373 | −206 / −999 |

Restoring 46 and 58 pieces in 14383 and 36 and 37 in 14384 reduced the absolute disagreements by 84% and 91%. Many changes were small. In 14383 at ply 193, the Turtledove move improved its mover's position by 28 according to v3, 304 according to v6Cm and 469 according to 256_v7_S3_E. These are changes in static score averaged over perspectives.

As a check on actual positions, we compared 214 played one-square, quiet, nonpromoting standard moves within the home camp through ply 450 to other such moves at the same turn. Average percentile of v3's 114 choices was 86th by v3 and 67th by v6Cm. For v6Cm's 100 choices it was 93rd by v6Cm and 69th by v3. Both sides tended to accumulate configurations their own evaluators rewarded.

In 14383, v3 took the King on ply 910 and the Crown Prince with a Kirin Master on ply 1608. In 14384, v3 lost a Crown Prince on ply 72, took the enemy King on ply 1173 and finished with a Ceramic Dove. V6Cm's logged search still favored itself immediately before first reporting forced defeat on plies 1601 and 1570 respectively. Look especially at 1593–1608 and 1560–1575. Later tactical mistakes could have changed either result. The data do not establish a forced win at ply 450.

## 2. Which pieces and squares attract weight?

We sampled 200 distinct starting seeds from the remaining slow games and looked near plies 20, 80, 200, 450 and 900 with balanced side offsets. This produced 923 boards, 520,684 piece instances and 128,393 sampled quiet relocations. Different seeds can still give the same starting formation. The six models were 384_v3, 384_v6A, 256_v6Cm, 256_v7_S3_E, 384_v7_S3_C and 256_v7_S3_Ao. Each had a highly rated entrant with at least 40 games.

The presence column is the mean signed change from adding the real piece back to the network input after removing it. The placement column is the mean absolute change for one sampled engine-generated noncapturing, nonpromoting move per eligible piece on turn. Both exclude material, average the two perspectives and then average across the six models. Longer moves, blocked pieces, unusual squares and opening frequency all affect the estimates. Removing a piece can take a position outside the training distribution.

| Piece | Reference price | Presence | Placement | Games with a sampled move |
|---|---:|---:|---:|---:|
| Crown Prince | 8 | +594 | 481 | 162 |
| Free Eagle | 30 | +46 | 332 | 132 |
| Capricorn | 2,970 | +130 | 311 | 47 |
| Old Kite | 8 | +30 | 297 | 199 |
| Peacock | 1,663 | −686 | 283 | 83 |
| Free King, pooled by current type | 1,620 native / 80 promoted | −375 | 246 | 152 |
| Tengu | 2,495 | −605 | 230 | 144 |
| King | 100 | +331 | 223 | 159 |
| Hook Mover | 6,237 | −137 | 178 | 58 |
| Fierce Wolf | 6 | +133 | 175 | 192 |
| Pawn | 1 | ~0 | 97 | 200 |
| Great General | 2,160 | +11 | 81 | 157 |
| Flying General | 1,080 | −13 | 62 | 153 |

A large negative correction can reflect an inherited overprice or the positions in which the piece survives. A low placement score may reflect excellent mobility. The Old Kite can promote to Tengu and the Fierce Wolf to Bear's Eyes. Across these complete games neither actually promoted, despite 800 starting examples of each. Promotion potential alone does not explain the observed sensitivity.

### Fierce Wolves mark different attack lines

The Fierce Wolf moves like a Gold General. In 294 paired comparisons in 116 games with both wolves on their usual squares, the six-net mean favored the same wolf every time. The left and right mean contributions were +249 and −110. In owner-relative zero-based coordinates, left is (15,6), right is (20,6). A separate intervention with both present after the initial position gave 256_v7_S3_E contributions of +381 / −199. Substituting Gold Generals on those squares gave +433 / −155, and pawns +225 / −77. Even changing the identity preserved the direction. V3 and v6 encode a wolf and Gold General identically on a given square.

The opening audit included all 1,456 slow games, including the two examples. Restricting to usual wolf squares left 1,400 games and 2,800 player perspectives. Count each original wolf's **first departure by ply 30 or the end of the game, whichever came first**, including movement and friendly line captures. Both player perspectives can share one attack, so these counts describe routes rather than independent trials.

| First departure | Left | Right |
|---|---:|---:|
| Enemy attack | 312 | 1,355 |
| Friendly sweep | 284 | 468 |
| Moved away | 0 | 5 |
| Still home | 2,204 | 972 |

* Right, on the Hook Mover diagonal. All 1,114 enemy Great General removals took the Hook Mover in the same sweep. The general was recaptured on the next ply 723 times and within five plies 920 times. An enemy Fierce Dragon accounted for another 241 removals. For the 467 friendly Great General sweeps, the original Hook Mover had already been captured in 424 cases and had moved in 43. See 14383 plies 3–5 and 14384 plies 3–4 for two different routes.
* Left, on the Capricorn diagonal. Of 247 enemy Vice General removals, 245 took the Capricorn in the same sweep and 220 attackers were recaptured immediately. The friendly Vice General accounted for 283 removals. See 8608 plies 3–4 for the attack and 8551 ply 23 for friendly clearance.

The wolf owner's game score was 49.5% after the enemy Great General line and 50.4% after the enemy Vice General line. Those are unadjusted outcomes. The strongest inference is that a wolf square can encode an entire exchange. Neither the location test nor the result frequencies identify the true causal value of the wolf. Mine examples where the usual correlation breaks, especially escapes, alternate diagonals and recaptures delayed by a forcing reply.

## 3. Can the evaluation predict who wins?

At most one position per game at each stated ply. Compare the sign of Black's static score with the eventual game result, giving a draw half credit. The four networks saw the same boards, with both sides to move averaged as above. Handcrafted evaluations use their own weights. This is different from testing the strength of an agent playing with search.

| Forecast at ply 450 | Score of predicted winner in 1,403 slow games |
|---|---:|
| Reference material | 76.5% |
| Handcrafted T150_P120_T12_C2R | 75.1% |
| Handcrafted SEEDS2 | 74.8% |
| 384_v3 | 74.3% |
| 384_v5a | 74.6% |
| 256_v6Cm | 71.2% |
| 256_v7_S3_E | 69.3% |
| Equal average of the four neural scores | 75.1% |

The reference table is the SEEDS2 material component, equal to that used by the inspected nets. When the S3_E residual reversed the sign of material, material scored 194/287. Restricting to a check that excluded games played by the four tested base models and their search variants left 969 games. Material scored 75.2% and S3_E 69.3%. This does not exclude shared ancestry, training exposure or selection effects.

With colors reversed and the same pair of agents and seed, did a given agent receive the same positional bonus again? Across 677 complete pairs at ply 450, the correlation was 0.08 for material, 0.62 for v3's residual, 0.41 for v5a, 0.66 for v6Cm and 0.80 for v7 S3_E. For 109 pairs across the pre-v6 versus v6/v7 boundary the last figure was 0.96. In the original sample, controlling linearly for the change in material across the paired games, residual changes correlated between −0.014 and +0.030 with changes in results. This is consistent with a substantial player-style signal. The exact source of that signal remains open.

### How much detail do we spend on the smaller pieces?

At the same 1,403 boards, categorize nonroyals by the inherited prices of their current states and use the moving piece before each move. The board counts concern 664,748 piece instances. Active features count each v7 ability, occupancy, identity and promotion row applied to the accumulator for one perspective. Activity covers 206,279 played plies from 451 through 600 or the end of the game. Enemy removals count all victims, including intervening pieces, and exclude friendly casualties.

| Group | Pieces on board | Active inputs | Moves | Enemy removals by mover |
|---|---:|---:|---:|---:|
| Below 50 | 92.3% | 89.7% | 63.2% | 44.7% |
| 50 to below 500 | 6.0% | 8.5% | 16.1% | 14.9% |
| At least 500 | 1.0% | 0.8% | 18.0% | 40.0% |
| Royals | 0.7% | 1.0% | 2.8% | 0.4% |

The smallest group by price also made 716 of the 1,788 captures of a major piece or royal **on the destination square**. That last statistic does not include such pieces swept en route. Raw feature frequency measures neither importance nor the share of hidden units a group uses.

At the time of inspection all 25 distinct v7 checkpoints represented by 155 entrant descriptors used schema 2. Of 790,560 possible identity × perspective-color × square rows, 36,147 contained any nonzero quantized value in 256_v7_S3_E and 32,390 in 384_v7_S3_C. Those rows spanned 275 and 273 of 305 identities respectively. New rows began at zero. Quantization, rare exposure and lack of a learned effect can all leave a row at zero.

## 4. New test · Can a simpler material correction transfer?

### Cohort and controls

Use completed corrected-rules games through slot 14782. Freeze the state before selecting positions. Remove slots 14383 and 14384 from **all** fitting and scoring here. Use one game as one observation at a given ply, with no tournament rating multipliers or agent rating features. Report the two clocks separately.

| Split | Game rule | Available | At 60 | At 150 | At 450 | At 900 |
|---|---|---:|---:|---:|---:|---:|
| Fit | 1+1 before slot 12000, after exclusions | 10,722 | 10,696 | 10,664 | 10,416 | 8,239 |
| Later fast | 1+1 from slot 12000 | 1,563 | 1,559 | 1,554 | 1,522 | 1,200 |
| Slow | All other 15+5 | 1,454 | 1,445 | 1,440 | 1,403 | 1,014 |

Exclude 973 earlier fast games sharing an unordered entrant pair or a start seed with either evaluation split. At ply 450 this leaves 3,749 fit matchups, 386 later fast and 642 slow. Some players appear on both sides of the split. Distinct seeds can reproduce the same opening. Earlier analysis of the slow cohort influenced these hypotheses, so treat this as a transfer check. Use new games for final decisions.

For each ply require an actual next move, then take the board before that move. Use the same Black-positive material score and counts from current piece states, keeping promoted Free King distinct. Rounded reconstructed material agreed within one evaluation unit at ply 450. The outcome target is 1, ½ or 0 for a Black win, draw or loss. Fit logistic score forecasts separately at each ply. Primary metric is mean squared error against this score, lower is better. A forecast near 0.5 claims little. A confident wrong prediction costs more than a narrow miss.

The control learns an intercept and a slope on material. The small model adds signed counts for 11 majors and the two royals. Other trials use all counts or additional spatial inputs. Ridge regularization applies only to added blocks. Normalize each block to unit root mean square row norm on the fit set, tune on a deterministic fifth of fit matchups, then refit on the full fit set. No test outcomes enter the coefficients. Within-phase comparisons always use the same boards. Later plies condition on survival.

### Results at ply 450

Parentheses give the paired change in error from calibrated material. Uncertainty following ± is **one approximate standard error of the change**, clustered by unordered entrant pair. This allows dependence within repeated matchups. It omits training variation, repeated players across matchups and shared network lineage.

| Additional features | Later 1+1 | 15+5 |
|---|---:|---:|
| None | 0.14564 | 0.15198 |
| Flexible material curve only | 0.14552 (−0.00012 ± 0.00030) | 0.15167 (−0.00031 ± 0.00030) |
| Separate high and other material totals | 0.13812 (−0.00752 ± 0.00219) | 0.13372 (−0.01826 ± 0.00239) |
| 11 major counts | 0.13105 (−0.01459 ± 0.00260) | 0.12725 (−0.02473 ± 0.00279) |
| Two royal counts only | 0.14516 (−0.00048 ± 0.00136) | 0.15067 (−0.00131 ± 0.00137) |
| **11 majors + two royals** | **0.13143 (−0.01421 ± 0.00275)** | **0.12679 (−0.02519 ± 0.00290)** |
| All piece counts | 0.13267 (−0.01297 ± 0.00277) | 0.12781 (−0.02418 ± 0.00294) |
| All counts + activity | 0.13185 (−0.01379 ± 0.00278) | 0.12676 (−0.02522 ± 0.00304) |

Activity counts distinct destinations summed over movers, pieces with a move and enemy pieces directly reachable on their square, by price group and color. These are engine-generated possibilities, without exchange safety. The flexible curve adds tanh terms at scales 2,000 and 6,000. Its small effect argues against an explanation solely in terms of fitting the score scale.

The 13-count model improved the predicted side's score from 77.8% to 78.7% on later fast games and from 76.4% to 80.0% on slow games with fitted intercepts. The sign-only 76.5% above uses no intercept. Most of the gain in probability error need not change the predicted winner. The simpler two-total model even lost a little fast winner accuracy while improving probability error.

### Phase, sparsity and interpretation

| Ply | Fitted relative major slope ± SE | Fast error, baseline → 13 counts | Slow error, baseline → 13 counts | Fit games with unequal Capricorn counts |
|---:|---:|---:|---:|---:|
| 60 | 0.74 ± 0.15 | 0.19238 → 0.19056 | 0.21205 → 0.20764 | 1,916 |
| 150 | 0.39 ± 0.04 | 0.17599 → 0.16924 | 0.18778 → 0.17654 | 572 |
| 450 | 0.23 ± 0.01 | 0.14564 → 0.13143 | 0.15198 → 0.12679 | 14 |
| 900 | 0.21 ± 0.01 | 0.10725 → 0.08234 | 0.11879 → 0.08462 | 0 |

In the two-total regression, divide the coefficient on material from nonroyals priced at least 500 by the coefficient on everything else. Estimate its uncertainty from fit-matchup score sums using the delta method. In the 13-count model at ply 450, expressing coefficients in units of the remaining material slope gives about 1,645 for Hook Mover versus 6,237 inherited, 456 for Tengu versus 2,495 and 1,012 for Great General versus 2,160. The King and Crown Prince move upward to about 486 and 328. These are **conditional predictive coefficients**. Survivorship, player preferences, correlated trades, missing tactical information and the arbitrary price anchor all matter. The data do not justify setting an engine's exchange thresholds to these numbers.

### How much positional detail transfers in a simple predictor?

Add these inputs to material and all counts. A square is measured from its owner's perspective and the two colors enter with opposite signs. A region is a 6×6 square block. Each variant tunes regularization separately.

| Additional spatial inputs at ply 450 | Fast error | Slow error |
|---|---:|---:|
| No spatial information | 0.13267 | 0.12781 |
| Exact occupancy | 0.13292 | 0.12852 |
| Occupancy + exact major and royal identity | 0.13363 | 0.12781 |
| Same + regional identity for everyone else | 0.13353 | 0.12699 |
| Occupancy + exact identity for everyone | 0.13269 | 0.12729 |

Regional minus full was +0.00083 ± 0.00071 on later fast games and −0.00030 ± 0.00071 on slow games. That is too close to select a winner. These additive fits cannot reason about blockers, batteries or threats the way a nonlinear network might. They test whether a simple learned table should be a serious control. They do not establish that the NNUE can discard exact positions safely.

### What if the same networks, openings or players dominate the test?

Two later fast boards at ply 450 had an identical piece-state grid in the fit split. None of the 1,403 slow boards did. Earlier repetition is substantial. Among standard starts after 19 plies, 306 of 682 later fast games and 14 of 976 slow games matched a complete move prefix in the fit set. After 39 plies the figures were 169 of 681 and 0 of 970. These are exact hashes of the recorded move sequence including paths. A different sequence can reach the same position. Keep related starts together and report results outside the common lines.

Group the entrants by NNUE file hash, retaining separate identifiers for handcrafted players. Recompute the ply-450 changes in mean squared error using these broader unordered pairs for clustering.

| Evaluation subset | Later 1+1, games and change | 15+5, games and change |
|---|---:|---:|
| All | 1,522, −0.01421 ± 0.00293 | 1,403, −0.02519 ± 0.00327 |
| Same weights on both sides, different agents | 332, −0.00646 ± 0.00251 | 333, −0.01880 ± 0.00453 |
| Neither side uses 256_v7_S3_E | 828, −0.01420 ± 0.00477 | 1,096, −0.02639 ± 0.00390 |
| Entire pair of weights absent from fit | 47, **+0.01197 ± 0.00947** | 225, −0.02512 ± 0.00760 |

The direction survives some quite different controls, including tests where both players share a net. The last fast subset goes the wrong way and contains only 12 distinct network pairings. Even the larger same-weight groups have just 7 and 14 pairings. A new generation is a real test of transfer.

### Where to look in individual games

* **Opposing material signals.** At ply 450 the side ahead in majors trailed in other material in 482 slow games, counting either color. The raw material sign scored 56.4% by winner selection and the 13-count forecast 67.0%. Their paired error difference was −0.04627 ± 0.00724. In the 446 later fast examples the corresponding scores were 64.1% and 65.5%. This gives a useful challenge set for uneven exchanges.
* **Changes of mind.** Across the entire slow set the two forecasts chose different sides 200 times. The 13-count choice earned 125.5 points. It earned 83.5 from 154 such fast games. In 314 slow pairs where the same entrant won both colors and both games reached 450, asking which of the two boards gave Black the better forecast identified the Black win 257 times with material and 285 times with the correction, ties worth half. This last comparison is selected on the result.
* **Read both a hit and a miss.** Rank slow decisive disagreements by the smaller distance of the two forecasts from 50%. In **9370**, Black was down 4,014 material with a Tengu and Hook Mover deficit but an extra Free King, Crown Prince and Great General. The estimated Black score moved from 20.5% to 75.4% and Black won. In **8918**, Black was down 2,936, including a deficit of three Tengus against two extra Free Kings and a Bishop General. The estimate moved from 27.1% to 68.3% and Black lost. Inspect the activity and survival of the supposedly compensating pieces.
* **Return to 14383 and 14384.** On these withheld boards, the 13-count correction takes v3 from −1,767 to about −595 and from −1,907 to −1,361, excluding the intercept. It still favors v6 on both. The first position includes an extra Bishop General against a missing Tengu. The second lacks a Bishop General and a Crown Prince. Even a successful material correction leaves much of the original puzzle open.

## 5. What happens if we remove the identity rows today?

Use the same 256_v7_S3_E checkpoint throughout. In a private copy, zero all first-layer values for the other 292 identity channels. Leave movement, occupancy, the 13 retained identities, biases, dense layers and material untouched. This changes what the frozen network sees. It gives no adaptation time and the copy still has its original physical size.

Separately, test whether the new material prices transfer to an existing net. Fit an intercept and a score slope on the earlier games for each scalar forecast. The inherited total is reference material plus the two-perspective mean residual. In the third row, add the corrections learned **without** a network to that total and recalibrate. In the fourth, estimate the 13 count coefficients **alongside** the intact total, with the same development split and penalty selection as in section 4. The neural weights stay frozen throughout.

| Ply 450 forecast | Later 1+1 error | 15+5 error |
|---|---:|---:|
| Existing S3_E total | 0.16451 | 0.18200 |
| Same net, 292 identities masked | 0.16109 | 0.17886 |
| Existing total + copied material-only corrections | **0.21246** | **0.21674** |
| Existing total + 13 corrections fitted with it | **0.14448** | **0.15717** |
| Separate slopes for material and residual | 0.14484 | 0.15320 |
| Separate slopes plus 13 corrections | 0.13068 | 0.12833 |
| Material plus 13 corrections, no network | 0.13143 | 0.12679 |

The direct copy worsened slow error by 0.03473 ± 0.00338. Fitting around the intact score improved it by 0.02483 ± 0.00345. Both directions repeated at 150 and 900 plies and on both clocks. **The starting evaluation changes the question the price table has to answer.** For example, the direct material fit discounts a Tengu by about 2,038. Holding the mix of material and neural output fixed instead gives an upward correction of about 3,231 in units of the fitted total. The latter model also greatly reduces the slope on the total. These numbers are sensitive to the anchor and can compensate for one another. Use zero initial deltas, learn with the network present and log both contributions.

Fitting separate slopes gives the inherited residual only 0.19 times the material slope at ply 450. This is a result forecast. A strong net can spend considerable effort on differences between moves in one position that tell us little about which player wins across unrelated games. Treating 0.19 as an engine multiplier would undermine that distinction.

Masking changed the static total by a median 188 points in absolute value across all 13,341 boards. It changed the positive versus nonpositive classification in 31 later fast and 27 slow games. The paired change in forecast error was −0.00342 ± 0.00054 and −0.00314 ± 0.00048. Among slow games with neither side using S3_E it was −0.00219 ± 0.00058, clustered by weight pair. In the slow reversed pairs, the same entrant's residual correlation across colors fell from 0.797 to 0.781. Most of that association survives the mask.

**Is a phase term urgent?** Pool plies 60, 150, 450 and 900 with one row per available checkpoint. This gives longer games more rows. Give each ply its own intercept and score slope. Compare shared count coefficients with additive interactions between those counts and standardized remaining piece count, clustering by matchup. With S3_E in the forecast, error moved from 0.15751 to 0.15671 on later fast games and from 0.17428 to 0.17324 on slow games. Changes were −0.00080 ± 0.00049 and −0.00104 ± 0.00045. A single common correction is worth testing first. These are log-odds coefficients and the model still knows the ply. This is only a proxy for an engine phase table.

## 6. What does the network know about quiet moves?

After 150 and 450 plies, consider Black's next move only if it is a standard, nonpromoting move to an empty square, removes no pieces of either color and has at least one other such choice. Rank the distinct moves in this class by the change in the perspective-averaged static evaluation. Material is identical across these choices. Ties get fractional credit. A top-five hit means the played move ranked in the first five. A passing search could easily prefer a capture or a multi-leg move outside this experiment.

| Position and mover | Positions | Median candidates | Full S3_E top five | Masked top five | Difference, percentage points ± SE |
|---|---:|---:|---:|---:|---:|
| 150, same S3_E weights | 406 | 617 | 52.96% | 44.09% | +8.87 ± 1.65 |
| 150, other networks or handcrafted | 1,490 | 603 | 18.66% | 18.69% | −0.03 ± 0.53 |
| 450, same S3_E weights | 383 | 640 | 45.95% | 41.78% | +4.18 ± 1.75 |
| 450, other networks or handcrafted | 1,483 | 653 | 14.63% | 14.30% | +0.34 ± 0.64 |

Both clocks are pooled in this table and uncertainty is clustered by entrant matchup. Cross-checking the descriptors by SHA-256 confirmed which entrants shared S3_E. Among all 1,896 early examples, a random top five earned 0.85%. Full S3_E earned 26.00%, 256_v6Cm 17.54% and 384_v3 8.39%. For the 466 examples with a non-v7 mover, the ordering changed to 9.87%, 18.13% and 12.02%. Differences can reflect which player supplied the label. Even the first table's two groups face different positions.

When told which piece moved, the full and masked versions picked its actual destination first **57.08% and 56.95%** of the time among 1,526 early examples with multiple destinations. At ply 450 the figures were 51.34% and 51.21% on 1,489 examples. Test mover selection separately from destination choice. A policy can score the piece first, then the route, destination and promotion. Keep unlikely movers available.

### How far can a cheap move prior get?

For each checkpoint, fit simple frequency tables on 6,311 and 6,355 eligible earlier games. For each token use `(played count + 1) / (expected count under uniform legal choice + 1)`. Compare a piece type, a type with direction and distance bucket, and an exact source–destination pair. Take the mean of their log ratios as a combined prior. No search was run.

| Ply and evaluation split | n | Random top five | Exact from–to | Combined prior | Full S3_E | S3_E + prior |
|---|---:|---:|---:|---:|---:|---:|
| 150, later fast | 1,012 | 0.86% | 13.64% | 14.53% | 33.10% | 24.31% |
| 150, slow | 884 | 0.84% | 11.88% | 10.52% | 17.87% | 16.40% |
| 450, later fast | 966 | 0.78% | 7.66% | 7.35% | 27.43% | 20.81% |
| 450, slow | 900 | 0.78% | 5.67% | 6.00% | 14.22% | 12.56% |

The last column adds the prior to the full static change divided by 200. That arbitrary blend hurt in all four cells. The prior could still help **before** paying for candidate evaluation. Try a cheap ordering score and evaluate its actual incremental benefit over history. Judging a move by whether it was played rewards familiar style and overlooks unsearched replies.

### A separate move-generation finding

There were **259,724 repeated entries in 10,100,538** eligible single-leg candidate entries across 16,428 fit and evaluation positions. The ranking analysis collapsed equal moves after checking agreement of their recorded values. Hook Mover accounted for 133,545 repeats, Tengu 117,899, Capricorn 4,368 and Lion Hawk 3,912. Reproduce a Hook Mover example at slot 2 after 450 plies, flat square indices 644 → 428.

We then took every included slot divisible by 25 and examined all available checkpoints at 60, 150, 450 and 900. This check uses actual equality of standard `Move` objects, including promotion choice, independently of whether the recorded next move was quiet. Across 2,037 positions the results were as follows.

| Generator mode | Total entries | Extra copies of identical standard moves | Share |
|---|---:|---:|---:|
| All | 1,789,768 | 34,714 | 1.94% |
| WithoutQuietMultiLeg | 1,405,782 | 34,714 | 2.47% |
| CapturesOnly | 139,835 | 1,556 | 1.11% |

The [Hook Mover configuration](https://github.com/yetiowin805/taikyoku_shogi/blob/46aff1ff5cd4b735b387c623a5473741690908b1/src/movement/config.rs#L829-L851) includes a standalone slide and a two-step capability with that slide as its first leg. The [generator emits first legs and later standalone moves](https://github.com/yetiowin805/taikyoku_shogi/blob/46aff1ff5cd4b735b387c623a5473741690908b1/src/game_state.rs#L1375-L1518). The [root starts from the full list](https://github.com/yetiowin805/taikyoku_shogi/blob/46aff1ff5cd4b735b387c623a5473741690908b1/src/search.rs#L2386). This can skew action sampling. These counts do not measure duplicate searches or imply a particular speed gain. A separate fix should preserve the unique legal actions, first-occurrence ordering, genuinely different paths, promotion choices and progress-clock effects. Rerun both controls under the same generator.

## 7. Does the clock force a smaller network?

Take v7 games with one width 256 and one width 384. From plies 51–450 require each side to have at least 120 moves with valid nodes, completed depth and elapsed time. Compare the two sides' total nodes per elapsed millisecond within a game. Average completed depth within each side, then across games. This measures recorded play under the scheduler. It mixes different positions, colors, hardware contention and model strengths.

| Sample | Games | Median speed ratio, 256 / 384 | Mean completed depth, 256 / 384 | Score for 256 |
|---|---:|---:|---:|---:|
| All 1+1 | 1,653 | 1.077 | 2.95 / 2.93 | 54.8% |
| Matched stage, recipe and search suffix, 1+1 | 38 | 1.004 | 3.13 / 2.90 | 44.7% |
| All 15+5 | 266 | 1.103 | 3.90 / 3.94 | 51.7% |

The fast matched subset is small and there was no equivalent slow subset. Even matched names do not ensure identical training. The broad 8–10% throughput difference is useful for planning a benchmark. It cannot tell us the strength cost of width. Use identical held-out boards and fixed hardware for the next comparison.

## 8. Replay and audit trail

The new tests in sections 4–7 used the private `corrected-rules-20261031` tournament, 14,714 completed slots through 14782 at selection. The sorted manifest excluding the two original examples has 14,712 rows, including the 973 exclusion flags. Its first eight tab-separated fields are slot, starting minutes, start mode, seed, Black entrant, White entrant, Black score and split. SHA-256 including line feeds is `9db45a2a2d921b8ac472ad50b74a9cff726e94878a31e6b1c05b97beb5807563`. The final sample contains 13,739 games and 51,152 evaluated boards. Replay from the original start with the recorded moves, preserving all legs and promotions.

The replay build used [revision 46aff1f](https://github.com/yetiowin805/taikyoku_shogi/tree/46aff1ff5cd4b735b387c623a5473741690908b1), schema 2, Rust 1.97, NumPy 2.5.4 and SciPy 1.18.1 on the Linux tournament host with one low-priority analysis thread. The checkpoint SHA-256 prefixes were `7adf043976fe9689` for S3_E, `1b07b42487b9dc94` for 256_v6Cm and `f8e6bbc3499a2a0e` for 384_v3. The earlier replay and the new one agreed on the three networks' rounded residuals for all 2,843 overlapping slow boards at 150 and 450. The new Black-perspective S3_E totals agreed with the logged static scores on all 1,100 boards where it was the mover at 450.

No NNUE training, new tournament games, model substitutions or search timing benchmarks were performed. The retrospective examples and thresholds are now part of development history. Keep a new evaluation set for promotion decisions.
