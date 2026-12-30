# V7 quiet moves · Which differences matter?

[How we found the formation effect](V8_FOLLOWUP.md#1-a-position-can-reveal-who-played-it) · [V8 training plan](V8.md) · 19 December 2026

**V7 makes different decisions about which lanes to open.** The clearest ones are a wing pawn that releases a Flying Ox, a Treacherous Fox that vacates a square for a Coiled Serpent, and two ways of developing a Woodland Demon. There is little aggregate evidence that copying these preferences improves play. The strongest lead for further investigation is what happens to the Capricorn in the opening.

## Which moves does v7 choose?

Look at the first 450 plies. Quiet means no capture of either color and no promotion. V7 and its opponents made similar proportions of forward moves (58.1% and 56.8%), moves from the first 11 ranks (73.8% and 73.6%) and first moves with a particular piece (57.1% and 56.6%). These percentages cover 46,691 v7 and 44,630 quiet moves by older agents in 304 long games reaching ply 450.

For the finer comparison, nominate recurring routes from earlier games. Use separate later 1+1 and 15+5 games, including shorter games. Take the first time each side plays either listed route for a given piece and keep the position only if **both** were available as quiet moves. This asks which one a player chose when it chose between them. There can be hundreds of other legal moves.

Coordinates are zero-based (file, rank) from the mover's side, with increasing rank forward. Counts give the number choosing the first route out of those choosing either. Older includes v6 and earlier NNUEs. The rightmost column restricts the comparison to v7 vs v6, with v7 listed first.

| Choice | First route | Alternative | V7 | Older | V7 vs v6 only |
|---|---|---|---:|---:|---:|
| Woodland Demon from (19,3) | Forward to (19,4) | Sideways to (18,3) | 180/189 | 9/110 | 130/135 vs 5/76 |
| Which pawn to advance | Wing, file 2 | Center, file 17 | 216/256 | 36/197 | 162/197 vs 32/156 |
| Water Dragon from (21,2) | Sideways to (22,2) | Forward to (21,3) | 57/71 | 0/50 | 46/59 vs 0/26 |
| Lion Hawk from (17,7) | Back to (18,5) | Forward to (15,8) | 68/81 | 10/69 | 46/55 vs 9/49 |
| Treacherous Fox from (19,6) | Diagonal to (17,8) | Straight to (19,7) | 56/76 | 13/81 | 36/51 vs 12/56 |
| Silver Rabbit from (10,3) | Back to (9,2) | Back to (11,2) | 76/76 | 25/26 | 59/59 vs 24/24 |

The Rabbit is a warning about counting raw destinations. In the long games the two moves occurred 75 vs 20 times for v7 and 18 vs 106 for older agents. Once both options are open the two groups overwhelmingly agree. Their earlier development makes different moves available.

**The network itself often has a preference.** On all 299 Woodland Demon boards, compare the static scores of the two candidate child positions. The forward move's median advantage was +256 for 256_v7_S3_E and +184 for 256_v7_S3_Ao. It was −76 for 256_v6Cm and −162 for 384_v3. All four saw the same boards and the same material. The two v7 nets also prefer the wing pawn on 97% and 96% of the paired boards. The older nets favor that pawn on 2% and 4%. This pattern persists when the older agent supplied the position.

## What are those moves doing?

**Wing pawn.** Pushing the pawn on file 2 gives the Flying Ox on (3,9) about 2.45 additional distinct destinations on average relative to pushing the center pawn. On 286/453 boards it takes that Ox from zero destinations to at least one. It also frees the Vertical Mover at (2,9) from zero on 338 boards. The central push often makes room for the Roaring Dog and Crossbow Soldier instead.

This trade shows up in actual play. In a broader v6 and v7 sample with 60 subsequent plies available, the Flying Ox moved from (3,9) within those plies **20.1%** of the time after the wing push versus **8.8%** after the central push. The Roaring Dog from (18,9) showed the reverse, **10.0% vs 20.8%**. The Flying Ox difference held within each generation separately.

**Fox and Serpent.** The Fox's diagonal exit offers fewer immediate destinations for the Fox itself on average (15.9 vs 19.4), but more enemy-occupied destinations (0.39 vs 0.17). In the broader sample, a Coiled Serpent moved from (20,7) to the Fox's vacated square within 60 plies after 46.6% of diagonal exits and 28.6% of straight exits. V7 did this frequently after *either* exit (51.4% and 43.9%). V6 rarely did (5.4% and 11.3%). A preference for the entire formation could account for some of the pooled difference.

**Woodland Demon.** Going forward gives the Demon itself 21.6 distinct destinations on average instead of 13.8. It leaves the Phoenix Master and Copper General more room. The sideways choice helps the nearby Fox and Water Dragon. These are hypothetical destinations if the same side could immediately move again. Mobility can go unused.

**Lion Hawk and Water Dragon.** The retreating Lion Hawk releases a previously blocked Square Mover at (14,7) on 100/150 boards. The sideways Water Dragon frees the Wooden Dove at (24,0) on 64/121 boards but can box in the Old Kite. This explains how apparently passive moves can change development.

## Did the preferences help?

### Test the other move on the identical board

For each of the first five choices above plus a Capricorn comparison, sample ten boards contributed by v7 and ten by older agents, with one board per game. Force each candidate in turn. Have 256_v6A, 384_v4.5 and 384_v7_S3_C play out the opponent's reply and our response using depth-2 alpha-beta with quiescence. All judges saw the same search settings. They finished both branches on 113 of 120 boards.

Separate cases where the two moves leave similar immediate tactics. Require each side to have the same set of targets worth at least 800 available through a material-positive capture and less than 100 units of change in its best immediate net capture. Count all friendly losses in a sweep. This inexpensive screen can still miss a fork, a quiet threat or a recapture.

* On 1,035 screened positions for the five ordinary development choices, v7 chose its characteristic route **535/604** times. Earlier agents chose it **47/431** times.
* On the 86 screened boards with all six searches complete, the v7 judge favored the v7 route in **66**, the v6 judge in **23** and the v4.5 judge in **31**. Only **one** had a median verdict more than 250 units from zero. Shallow searches often preserve the judges' original tastes.
* In the larger five-choice sample, the two alternatives differed by at least 800 units in the opponent's best immediate material take on 18 of 1,180 boards. The actual player chose the safer route **17 times**, including all seven decisions by v7.

### Three positions worth replaying

Move numbers are one-based. Stop immediately before the named ply. Flat square numbers here are mover-relative, `36 × rank + file`. Each alternative was actually generated on the recorded board.

* **14440, White ply 128.** The v7 agent played the central pawn 377→413. Its usual wing push 362→398 permits Phoenix Master 820→265, taking White's Great General. The central pawn blocks that diagonal. All three judges preferred the central push by 2,086, 1,446 and 625 respectively. White still lost the game.
* **14705, Black ply 31.** The v6 agent played Fox 235→271. V7's characteristic 235→305 opens Wooden Dove 641→123 against Black's Hook Mover. S3_E and S3_Ao statically preferred the diagonal exit by about 187 and 322, but all three searches preferred blocking by 2,798–4,204 units.
* **13860, White ply 12.** V7 played Capricorn 196→408. Going to 513 instead puts it on the Great General's file, where 837→477 takes it in passing. The three judges initially favored 513. After search all favored 408 by 3,444–4,590. The move is quiet in the game record and tactical in effect.

These are selected illustrations of a mechanism. Their outcomes do not measure the average value of a route.


### Compare sides that chose different routes

Search scores inherit the evaluators' biases. For a second check, use actual results from **within-generation games**. Both players used v6 networks, or both used v7 networks. For a given choice, both sides must have had both alternatives available and must have picked different ones. Include a sixth comparison, Capricorn 196→408 vs 196→513, because it shows up often and is unusually tactical.

| V7-associated route | Contrasts | W–D–L for side playing it | Score | Score minus forecast |
|---|---:|---:|---:|---:|
| Woodland Demon forward | 131 | 57–4–70 | 45.0% | −0.9 pp |
| Fox diagonal | 50 | 17–0–33 | 34.0% | −8.2 pp |
| Water Dragon sideways | 10 | 6–1–3 | 65.0% | +7.0 pp |
| Lion Hawk retreat | 52 | 25–2–25 | 50.0% | +7.2 pp |
| Wing pawn | 342 | 159–17–166 | 49.0% | −0.9 pp |
| Capricorn to 408 | 601 | 292–31–278 | 51.2% | +0.1 pp |
| Six combined | 1,186 | 556–55–575 | 49.2% | −0.3 pp |

The six comparisons come from **1,115 distinct games**. Some games contribute more than one comparison. The aggregate difference is −0.27 ± 1.68 percentage points, with approximate uncertainty clustered by unordered network pair. Excluding Capricorn gives −0.67 ± 1.80 points. In 307 comparisons between agents sharing the same underlying checkpoint the raw score was exactly 50%.

The forecast accounts for color, entrant strength, clock, opening type, generation, route family, ply and material before the first of the two choices. It is fitted on other matchups. Removing the entrant effects or adding which color moved first in this sequence changed the pooled residual to +0.34 or −0.37 points. The opposing side's later choice can depend on what the first side did. Even a perfectly fitted forecast would leave selection bias here.

**The Fox deserves closer inspection.** Its 17–33 record is a lead, with substantial confounding. The side taking the diagonal was White in 72% of comparisons and trailed by a median 542 adjusted inventory units before the first choice. Requiring the choices to occur within 100 plies and the earlier inventory difference to be within 1,000 leaves just 7–8. The Lion Hawk is a weaker positive lead. Neither justifies a fixed move bonus or penalty.

## The Hook Mover counts hide a promotion story

In the 304 long v7 vs older NNUE games, v7 made 2,481 quiet moves as a Hook Mover through ply 450. Its opponents made 996. Following the original pieces through promotion changes the interpretation.

| Source of the quiet moves | V7 | Older |
|---|---:|---:|
| Original Hook Mover | 122 | 320 |
| Promoted Capricorn | 2,359 | 676 |
| Games where the Capricorn promoted by ply 450 | 115 | 51 |

V7 got its original Hook Mover moving in just 11 games through ply 450, versus 58 for the older side. By ply 10 the original Hook Mover was still on the board in 17 vs 63 games, while the original Capricorn survived in 222 vs 129. This is a joint consequence of what each side attacks and how the opponent responds. Against **v6 alone** the promoted Capricorn accounted for 1,545 of v7's 1,605 quiet Hook Mover moves, compared with 612 of 814 for v6.

### How much is that associated with winning?

In same-generation games, take those where **exactly one original Capricorn promoted** by ply 150. The promoting side scored 65.5% over 2,263 games. To reduce the influence of a lopsided opening, require both original Capricorns to be alive and unpromoted after ply 10 and the absolute adjusted inventory imbalance then to be at most 1,000 units. That leaves 691 games. Black was the eventual promoting side in 50.1% of them.

| State after ply 150 in this subset | Promoting side W–D–L | Score |
|---|---:|---:|
| Promoted piece still on the board | 273–16–98 | 72.6% |
| Promoted piece already lost | 148–17–139 | 51.5% |

Survival is a result of good play and favorable circumstances as well as a possible cause of strength. Across all 2,263 cases, the promoting side beat a ply-10 forecast by 8.0 ± 1.2 percentage points. By ply 150, once the forecast can see the resulting inventory, the excess is only 0.8 ± 1.1 points. This is strong motivation to test for safe promotion opportunities. It gives little support for a blanket extra reward after promotion.


### A promotion route that looks better than the evidence warrants

A particularly interesting quiet first Capricorn move is **(16,5)→(6,17)**, flat index 618, instead of **(16,5)→(9,14)**, index 513. Across v6 and v7 games reaching ply 150, restrict to a first quiet Capricorn move in the opening 20 plies where both routes were available and one was played. V7 chose 618 on 535/1,408 occasions, versus 239/2,325 for v6.

* On those 3,733 boards, 618 offered an average of **26.6** distinct destinations with a promotion option on a hypothetical next move versus **15.5** from 513. The opponent gets a turn in between. The engines can promote through an intermediate square, so counting only final squares in the zone would miss routes.
* In the games that actually followed, 76.7% of the 774 pieces sent to 618 promoted by ply 150, versus 51.0% of the 2,959 sent to 513. Their sides scored **62.0% vs 53.1%**. But they already led by an average 1,424 raw material units vs 229 before the decision. Black also chose 618 disproportionately.
* Group by the same pre-move position hash. Only 38 groups with 380 decisions included both choices. Weight each group's contrast by `n618 × n513 / (n618 + n513)` so a large, one-sided group cannot dominate. The estimated score difference for 618 flips to −10.5 percentage points.
* Also match **both** players' network hashes in order. Only 20 groups and 125 decisions survive. The difference is now **−1.7 ± 10.5 points**. The earlier apparent advantage is too fragile to use for move ordering. Search settings, clocks and prior histories can still differ.

## What to test next

1. **Value the option to promote safely.** Sample Capricorn positions with similar material and different numbers of *safe* promotion routes. Check whether a legal enemy reply cuts off the route or trades off the new Hook Mover. Compare a cheap feature based on safe routes to the current network at the same node budget. Include positions in which promotion is a trap.
2. **Test the wing-pawn and Fox choices by intervention.** Use the same original position, side to move, history and budget. Force each branch, then play paired continuations with the continuation agents swapped across colors. Use networks from several families. Keep decisions from the same starting board together and compare score, actual deployment of the released piece and survival of high-value pieces. Separate the immediate tactical cases before estimating a strategic effect.
3. **Use disagreement to choose examples.** In particular, keep 14440/128, 14705/31 and 13860/12 as tests for blocking a ray, protecting a major piece with a quiet move and avoiding a sweep. Also keep positions where changing the quiet move leaves both attacks and outcomes nearly unchanged. Training on only the spectacular exceptions risks teaching a new bias.

## Follow-up · Which opening are we trying to understand?

Review Japanese strategy writing and annotated games for Chu and Tenjiku Shogi. Start with [Okazaki’s Chu guide](https://www.chushogi-renmei.com/kouza/Okazaki.htm) and [the 2000 final with diagrams](https://www.chushogi-renmei.com/kouza/KIFU/kifu-a.htm). Look for how players build a protected front, advance minor pieces and keep powerful pieces in reserve. Check the rules and level of play behind each example.

The key uncertainty is whether the first roughly 20 plies of range captures targeting range two-movers would survive better evaluation. We priced those targets when they could continue after capturing and double back. Under the corrected rules a second leg requires a quiet first leg and a perpendicular turn. The inherited prices may exaggerate the payoff. Yet a sweep can also remove other enemies, clear friendly congestion and prevent early development, particularly of a Capricorn.

From identical starts, vary the four two-mover prices in evaluation and search ordering separately. Compare the early sweep with a quieter development move and, where possible, a sweep that opens the same lane without taking the target. Swap continuation agents across sides. Track friendly and enemy losses, safe development routes and open lines around each camp at ply 20, then eventual score. A change in opening preference alone cannot tell us which line is stronger.

If sniping holds up, our effective starting positions may already be more open than either analogue. Compare those boards with later positions of similar density and mobility. If quieter openings hold up, study the original opening formations directly. Keep both possibilities in the training sample while the question remains open.

## Reproduction notes

The [frozen split and model provenance](V8_EVIDENCE.md#8-replay-and-audit-trail) apply. The route study used the [v7 engine](https://github.com/yetiowin805/taikyoku_shogi/tree/46aff1ff5cd4b735b387c623a5473741690908b1) to replay 2,459 v7 vs older NNUE games through at most 600 plies. A 450-ply survivor filter applies only where stated. The route discovery group had 1,962 games and the later groups had 181 fast and 316 slow games. Fourteen contrasts yielded 2,283 later decisions with both moves available. Some later games were already used for earlier formation studies, so treat the findings as exploratory.

Only one observation per side, game and contrast is counted. Static comparisons use the average of the two perspective scores, oriented toward the mover, with half credit for ties. Mobility uses distinct destinations with the board fixed after each candidate. The alpha-beta probe uses one hashed sample per game, S3_E search defaults, depth 2 after the candidate, quiescence depth 2 and a 1.8 second cap per search. Seven boards lacked at least one completed result. The three judges share parts of their training history. Their votes are correlated.

For follow-through, outcomes and opening studies the broader sample includes 8,229 v6 or v7 games in which **both** players are from those two families, including search variants. The 60-ply counts check for a move from the specified square by that type. The Hook Mover and Capricorn analyses follow the original pieces through captures and promotions. For adjusted inventory, add the 13 corrections estimated at ply 450 to the inherited material total. It is a diagnostic, with some training overlap. The 1,000-unit screen is a sensitivity check.

The route forecast is a regularized logistic fit to Black's final score (1, ½ or 0). Fit on other unordered entrant pairs in five folds, with the game weight divided across its qualifying contrasts. Inputs include the route family, clock, opening type, generation, first decision ply, raw and adjusted inventory before that decision, interactions with inventory and a rating offset for each entrant. The promotion forecasts use inventory, generation, clock, opening and entrant effects at the named ply. No tournament rating or 30× weighting enters these fits. Percentage-point errors are approximate single standard errors clustered by unordered network pair for outcomes or by comparison group for the exact-position contrasts. They omit model-selection uncertainty. An independent replay reproduced all 1,675 qualifying v7 vs v6 route decisions in the later sample. The private replay bundle is `v8-quiet-moves-20261219.zip`.
