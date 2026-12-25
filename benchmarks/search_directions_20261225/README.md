# Where should the next big search efforts go?

**Ultimate Shogi · 25 December 2026**

This report asks what information our search should exploit, where its computation is worth most, and which assumptions deserve to be dropped. It is independent of the [24 December review](../search_review_20261224/README.md), and adds two things that review did not have: small experiments on an instrumented scratch copy of the engine, and an analysis of the 240 complete recent 1+1 games in the [game corpus](../search_review_20261224/corpus/README.md). No production code, agent or tournament setting was changed.

I separate three kinds of claim throughout. **Measured** means measured here, with the sample given. **Published** means a linked source. **Hypothesis** means my interpretation. For the published work I could read only abstracts and search extracts, because most paper hosts are blocked from this environment. Section 8 lists what that affects.

## 1. The short version

**At our depths, most of the search goes into showing, one move at a time, that hundreds of irrelevant moves do not help. The direction with the most room is to stop doing that.** In 60 positions searched to depth 4, 90% of all moves were made one ply above the leaves, and 93% of those at positions where nothing worked and every move had to be tried.

What follows from that, and the other main findings:

- **About 88% of quiet moves neither meet nor make a visible threat.** Keeping the rest, the captures and one "do nothing" option leaves about 117 moves of 706 at the median. That set covers the best known move in 57 of 60 positions, to within 15 points.
- **Leaving most quiet moves out won matches, the clearest gain of anything I tried.** At 400 ms a move, a version that keeps about 50 quiet moves per position, and another built around passing, each scored 66% against today's search over 64 games (95% ranges 58 to 74 and 60 to 73). The match between the two was level (51%). These are short games on a scratch engine, so the tournament has to confirm it. It also has a known blind spot (section 4.1).
- **Which quiet moves are kept mattered much less than I expected.** Two plies above the leaves, a better rule kept 94% of the gain that quiet moves offer, where the simple cap that won matches keeps about 20%. It still did not win more games. The likely reason is that the opponent's best quiet reply is mostly the same whichever move we play, so missing it rarely changes our choice.
- **Most quiet moves are worth the same as passing.** In the average position 71% of them are within 15 points of a pass (a Gold is 9, a Rook 37).
- **Knowing where to think longer would be worth a lot, and the obvious signs do not tell us.** An oracle could match depth-3 quality in 15% of the time. Simple warning signs, such as a change of preferred move, did no better than spending time evenly.
- **The 1% network could be skipped at most leaves.** It takes nearly half the time per position, yet at about three quarters of leaves it could not change the answer. One static bound near the leaves cut total time by about 40%. In 96 very fast games it made no visible difference to results (51%).
- **Shrinking the network probably worked because search takes a maximum.** With 650 moves to choose from, the top score tends to go to the move with the largest network error. At full strength that error could be hundreds of points. At 1% it is under ten. This is my interpretation, not a measurement.
- **One game in eight is overturned by an attack on the last royal.** In about half of the upsets, that royal had been attacked repeatedly, from dozens of plies out, while the leader's score still read as winning.

### Your four questions, briefly

- **What information should search exploit that it does not?** What the opponent threatens if we pass, and which moves touch that threat. Which valuable pieces are attacked and by whom. Whether the last royal keeps being attacked.
- **Where is computation most valuable?** On captures and on moves that meet or make a threat. Beyond that, in the one position in ten where the choice is unsettled, though we cannot yet tell in advance which one that is.
- **What are the fundamental limits?** Each extra ply costs five to eight times the last, and perfect move ordering would not remove most of that. At the depths we reach, the searched score also predicts the winner no better than the static score does, so depth alone will not fix judgement of quiet positions.
- **Could another paradigm help?** A search that leaves most moves out is the most promising, and it is still alpha–beta. Learned judgement has the highest limit in the long run. Splitting the board into separate fights is the boldest idea with some support from a first test. Neural Monte Carlo search is out of reach on this budget.

### The directions, ranked by how far they could go

| | Direction | If it worked fully | What it would open up | A practical version, and what I know about it |
|---|---|---|---|---|
| 1 | [**Search only the moves that matter**](#41-search-only-the-moves-that-matter) | Up to a ply now. More at longer time, if the choice of moves is right | Real depth. Time for a better evaluator. A place for learned pruning | Scored 60% to 66% in four short matches. Which moves it kept made no measurable difference |
| 2 | [**Learned judgement that holds up under search**](#42-learned-judgement-that-holds-up-under-search) | Highest limit of all, and the furthest away | Better pruning as data accumulates, better play in quiet positions | Learn which quiet moves to keep. That is how it paid off in Arimaa, and it can start now. Our labels are weak |
| 3 | [**A live map of threats**](#43-a-live-map-of-threats) | Little by itself | Precision for 1, inputs for 2, and the basis of 5 and 6 | Track only the 20 to 30 most valuable pieces a side. Cost of upkeep is the open question |
| 4 | [**Uneven effort**](#44-uneven-effort) | Up to 6 times the speed with an oracle | Long forcing lines, best-first search | Simple warning signs gained nothing. Needs a better signal |
| 5 | [**Split the board into fights**](#45-split-the-board-into-fights) | The only idea that attacks the exponential itself | Settling several exchanges at once, deep reading of one fight | Only at the leaves. Gains of two captures add up in 78% of pairs. Small sample |
| 6 | [**Memory between moves**](#46-memory-between-moves) | A few percent for positions, perhaps much more for reasons | Long-term features, thinking on the opponent's time | Keep the search tables. Scored 54% [47, 61] over 64 games, so little or nothing shown |
| 7 | [**Danger to the last royal**](#47-danger-to-the-last-royal) | About 35 Elo | Little beyond itself | An alarm from repeated attacks. A contained project with no dependencies |
| 8 | [**Plans as moves**](#48-plans-as-moves) | Unknown | The long middle part of the game | Scripts that propose moves. No evidence here yet |
| 9 | [**Comparable scores**](#49-comparable-scores-parked) | Modest | Matters more if 4 succeeds | Parked. A flat side-to-move bonus is a cheap parameter to try |

The first is where I would put most of the effort, because it is the only one that has already shown a gain and because it changes the conditions for the others. The second then has a concrete first task: to rank quiet moves three or more plies above the leaves better than a simple threat rule does.

## 2. What the engine is spending its time on

### 2.1 The bottleneck is proving that nothing works

Alpha–beta alternates between two jobs. At a *refutation* node one good reply ends the work. At an *exhaustion* node nothing is good enough, and every move must be shown to fail. Better ordering, killers, history and a learned policy help the first job. They do little for the second.

| One ply above the leaves, depth-3 searches, 60 positions | Moves made | Share |
|---|---:|---:|
| Nodes where a move produced a cutoff | 104,079 | 3.3% |
| Nodes where no move did | 3,082,199 | 96.7% |
| Saving if every cutoff had come from the first move | 70,145 | 2.2% |
| Quiet moves made when the static score plus 10 was already too low to matter | 1,505,112 | 47.2% |

**Measured.** 75% of cutoffs already come from the first move tried. The saving from perfect ordering is 1.8% at the median position and 24% at the 90th percentile, so there are positions where ordering matters, but they are not the usual case. Five of the 60 positions account for 62% of the moves.

Depth 4 looks the same. That ply holds 90% of all moves made inside the tree, 93% of them at exhaustion nodes, and perfect ordering there would save 5%. The share of quiet moves that were already hopeless rises to 58%.

**Ordering still matters higher up.** One wrongly tried move three plies above the leaves costs a whole subtree. So I also counted all the work, quiescence included, that went into moves tried *before* the one that produced a cutoff.

| Work spent before the cutting move, as a share of all positions visited | Depth 3 | Depth 4 |
|---|---:|---:|
| All 60 positions together | 19% | 39% |
| Median position | 8% | 20% |
| 90th percentile | 38% | 60% |
| Share of cutoffs from the first move, one / two / three plies above the leaves | 75% / 77% / – | 73% / 87% / 68% |

That is a rough ceiling for perfect ordering. It is substantial at depth 4, and it is concentrated in a minority of positions. It also says where a costly ordering aid could be afforded. Across all 60 depth-4 searches there were only about a thousand cutoffs three plies above the leaves, against 260,000 one ply above.

This matches what is known about mature engines. [Plaat and colleagues](https://arxiv.org/abs/1404.1518v1) report that chess, checkers and Othello programs already build trees close to the theoretical minimum for alpha–beta. That minimum is still large here. With perfect ordering a uniform tree needs [about b^(d/2) leaves](https://arxiv.org/pdf/2403.13705), and our b is around 650.

**What follows.** Better ordering high in the tree is worth having, but it leaves most of the work untouched. A further ply has to come from one of three places: dismissing many moves with one argument, deciding not to look at them, or making each dismissal nearly free.

### 2.2 Most quiet moves are the same move

If hundreds of moves fail for the same reason, a search that examines them separately is repeating itself. I tested this directly. In 28 positions I searched every quiet move two plies beyond the move itself, then did the same for a *pass*.

| Measured over 28 positions, median 631 quiet moves each | Mean of positions | Median |
|---|---:|---:|
| Quiet moves whose value is within 15 points of passing | 71% | 71% |
| Quiet moves answered by the same best reply as a pass | 73% | 75% |
| Quiet moves answered by one of the three commonest replies | 83% | 84% |
| Quiet moves more than 30 points better than passing | 43 moves | 8.5 moves |
| Quiet moves more than 30 points worse than passing | 22% | 21% |

A Gold is worth 9 points here, a Rook 37 and a Great General 855, so 15 points is small.

When the best reply is the same as after a pass, the value is within 15 points of the pass 89% of the time. When the reply differs, that falls to 25%. So an unchanged best reply is a good sign that a move is equivalent to passing.

The exceptions have structure. Moving the piece that the pass-reply would capture beats passing by more than 30 points 57% of the time. For quiet moves with no obvious connection to that reply the figure is 2.4%. The moves that are *worse* than a pass (about a fifth) mostly uncover something. They matter less than they seem to, because a search only needs to know that they are not better.

**Hypothesis.** Only a median of 8.5 quiet moves (mean 43) beat a pass by more than 30 points. Adding the captures, I would guess that most positions offer tens of distinct options, not 650.

### 2.3 Why shrinking the network helped

The tournament evidence is clear that a 1% residual beats a full one: in the v7.5 sweep the median rating is 1,502 against 1,175. Its edge over no residual at all is smaller and less certain. The median there is 1,471, and matched pairs stand at 7 wins, 2 draws and 3 losses for the 1% agents. The usual explanations are cost and training quality. Neither explains why the *same network with the same cost* improves when its output is divided by 100. I think the more basic reason is what search does with noise.

| Residual, 60 positions, all quiet siblings of one position | At 100% | At 1% |
|---|---:|---:|
| Median standard deviation across sibling moves | 271 | 2.7 |
| Median gap between best and worst sibling | 2,059 | 20 |
| For scale | larger than a Hook Mover (1,624) | below a Lion (22.5) |

A search does not use the network's average accuracy. It takes a **maximum over about 650 siblings**, repeatedly. The expected maximum of 655 independent standard-normal errors is 3.1 standard deviations. If the sibling variation were pure noise, the full residual would add roughly 840 points of unearned optimism to the chosen move, about one Great General, at every maximizing node. At 1% it adds about 8.

That variation is not pure noise, so 840 is an upper illustration and not a measurement. The mechanism is well established elsewhere. Decision analysts call it the [optimizer's curse](https://statmodeling.stat.columbia.edu/2026/07/01/the-optimizers-curse/). In reinforcement learning, [van Hasselt and colleagues](https://arxiv.org/abs/1509.06461v1) show that taking a maximum over noisy estimates gives upward bias whatever the source of the error, and that the bias grows with the number of actions. The December review mentioned the same possibility in passing. I think it deserves to be the leading explanation.

It explains an awkward fact: the full residual was *better* at predicting winners across positions (fresh-game error 0.163 against 0.178 for one family) while making the agent much weaker. Cross-position accuracy and sibling accuracy are different properties, and we have trained and selected for the first.

It also has a second consequence that I have not seen discussed. **Shrinking the residual changed which search shortcuts are safe.** With quiet moves worth up to ±2,000, no static bound on them was possible. At 1% a quiet move rarely gains more than about 10 points, so such bounds become nearly exact.

Turning the same network up and down inside one engine shows the effect directly.

| Depth-3 search, 58 positions, same material and search | Residual off | 1% | 10% | 100% | Off, plus random ±7 |
|---|---:|---:|---:|---:|---:|
| Nodes, total relative to 1% | 0.86 | 1.00 | 1.06 | **2.31** | 0.68 |
| Nodes, median position relative to 1% | 0.96 | 1.00 | 1.10 | **1.83** | 1.04 |
| Median searched score minus static score | −33 | −35 | −54 | **−410** | −19 |
| Chosen move is a capture | 48% | 43% | 24% | 21% | 41% |
| Same move as the 1% version | 43% | – | 38% | 12% | 43% |

**Measured.** At full scale, the opponent's best of several hundred replies drags the score down by a median 410 points where the 1% version moves 35. The search costs about twice as much, and captures are chosen half as often. Switching the 1% network off changes the chosen move in 57% of positions. So does replacing it with random noise of similar size. Many moves are that close in value.

### 2.4 The score depends on who moves last

**Measured, same 60 positions at every depth.** The score swings around the static score in step with the depth.

| Completed depth | 1 | 2 | 3 | 4 |
|---|---:|---:|---:|---:|
| Mean searched score minus static | −22 | +38 | −44 | +56 |
| Median | −25 | +27 | −44 | +36 |

At even depths the line ends with the mover about to play, so the mover's best capture is counted and the reply to it is not. At odd depths it is the other way round. The direction is not the same everywhere. Depth 2 scored above both of its neighbours in 60% of the positions and below both in 25%.

**Measured in tournament games**, first 300 plies, each agent judged by its own evaluator, with 95% intervals from resampling games:

| Completed depth | Decisions | Searched score minus static | Own static two plies later, minus searched score |
|---|---:|---:|---:|
| 3 | 30,743 | −54 [−60, −49] | +18 [+11, +24] |
| 4 | 32,063 | +123 [+116, +130] | −94 [−99, −88] |

On average, three quarters of the gain a depth-4 search reports has not appeared in the player's own static score two plies later. Depth 4 is reached in easier positions, so the two rows are not like for like, but the fixed-position table shows the same alternation.

Two consequences. Tools that read score changes from game records will be misled: **45% of apparent 300-point collapses are simply a depth-4 score followed by a depth-3 score**, after which the player's own static score falls no further than usual. They occur after 7.0% of such pairs, against about 1.2% when both searches have the same depth. And inside the tree, moves searched one ply shallower are compared with moves whose lines end on the other side's turn. Section 4.9 covers the cause and a possible cure, and explains why it now ranks last.

### 2.5 Both players think they are winning

Each player's record contains its own static score, so two different evaluators comment on the same game. In the first 300 plies, **79% of players rate their own side higher than their opponent does**, by 217 points on average. Two unbiased evaluators would split evenly.

**Hypothesis.** This is the optimizer's curse at the scale of a game. An agent steers toward positions its evaluator overprices, trade after trade, and the error accumulates.

The size of this *self-flattery* appears to track strength. Across 98 agents with at least two games, its rank correlation with rating is −0.46. Treat that as a lead, not a finding. Losing players fall behind on both evaluators, agents share relatives, and ratings use the same games. Section 6 suggests a cleaner test.

### 2.6 Where games are decided

**Much of the material goes early.** 18% of all material is gone after 10 plies and 30% after 50. The first move is the same in 221 of 240 games, and 183 games still share their first five plies with another game. The engine's own median score goes +1,168, +1,077, +428, +231, +636, +6 over the first six plies (positive favours Black). It is re-calculating the same unresolved sequence every game on a one-second clock and getting a different answer each ply. I searched the first ten positions of the most common line for up to 45 seconds each. The swing is real and not only a shortage of time. From the first position, the score at depths 2 to 6 reads +1,543, +11, +1,402, +258, +431. The first three of those reappear one ply later in the line, each one depth earlier. At the deepest search completed, the first eight positions still range from −421 to +847. Only from the ninth position do successive depths roughly agree, at about +200 to +300 for Black.

**Medium swings decide games.** Up to ply 100, changes of 100 to 800 points supply about 69% of the eventual winner's net gain and changes above 800 about 21%. Between plies 101 and 300 the medium share is about 79%. Slow accumulation (changes of 50 or less) is under 10% until after ply 300.

**Value is concentrated.** The ten most valuable pieces on each side hold 41% of its material, and that share barely moves during the game. Hauls of 800 or more are under 5% of captures but 45% of captured value.

**An early lead is weak evidence.** A searched advantage of 1,000 to 2,000, up to a Hook Mover, wins 63% before ply 50, 75% at plies 101–200, 85% at 301–500 and 98% after 1,200. The winner's last losing score comes at ply 190 in the median game.

**Searching does not make the score a better predictor.** At every stage the static score predicts the winner as well as the searched score does (area under the curve 0.67 for both at ply 50, 0.80 at ply 200, 0.93 at ply 1,000).

### 2.7 One game in eight is overturned by an attack on the last royal

In 19 of the 216 decisive games, the eventual winner was *behind* in material ten plies before the end. The loser's own search showed no alarm. One loser's final scores ran +1,840, +1,846, +1,838, +1,379, +1,472, +1,513, −1,000,000. Across all decisive games, the median distance from the loser's last ordinary score to the end is seven plies.

Draws have the same cause. Of 24 draws, ten ended with one side at least 700 points ahead. I searched all ten near the end. In nine, the leader had only one or two moves that did not lose at once, each stepping its last royal out of a perpetual attack. The tenth still had better options three turns before the end.

Together that is 29 of 240 games, or 12%, where the side ahead in material failed to win because of its last royal.

**The danger is visible long before the search sees it.** I went back through each of these games and asked, at every turn of the player about to be overturned, whether its last royal was under attack.

| Turns 21 to 61 plies before the end, player on its last royal | Turns | Royal under attack | Games with three or more such turns |
|---|---:|---:|---:|
| The 19 upsets | 395 | 31% | 10 of 19 |
| The 10 draws | 167 | 27% | 3 of 10 |
| Leaders who went on to win, windows of the same length ending at random late points, 30 games | 630 | 0.8% | 0 of 30 |

In about half of the upsets the leader had to answer attacks on its last royal repeatedly, from dozens of plies out, while its score read as winning. In nine of those ten games its median score over the window was between +370 and +1,740. The other nine upsets came with little or no such warning. A leader in ordinary play is almost never attacked like this. The evaluator does not price it: the last-royal and royal-attack terms it has are set to zero in `BROAD1`.

I also wrote a small solver that follows only attacks on the last royal.

- **Attackers usually convert.** I scanned every turn after ply 150 in 20 random games of 300 to 1,100 plies. The winner missed a forced win of up to seven plies in five of them, and won anyway each time.
- **Proving safety is cheap.** I took 101 random late positions where the leader was to move on its last royal. In 91, the solver showed that even *passing* allows no forced loss by direct attacks within eleven plies. The median cost across all positions tested was 10 ms.
- **Proving danger is harder.** With four seconds per position it proved only 5 of the 19 upsets ten or more plies out.

An upper estimate of the prize: if an average agent is the victim in half of these games, avoiding all of them would be worth about 5 percentage points of score, or roughly 35 Elo.

### 2.8 What more thinking buys

**Measured**, 60 positions with up to 30 seconds each. I used the static bound from section 4.1 to reach further.

| From one depth to the next | 1 to 2 | 2 to 3 | 3 to 4 | 4 to 5 |
|---|---:|---:|---:|---:|
| Positions | 60 | 60 | 60 | 45 |
| Best move changes | 50% | 57% | 37% | 51% |
| Median change in score | 105 | 87 | 90 | 68 |
| Median time to finish the deeper one | 0.08 s | 0.35 s | 1.8 s | 14.7 s |
| Finished within 1.6 seconds | 100% | 88% | 47% | 4% |

Each ply costs five to eight times the last, so doubling the speed buys a third to two fifths of a ply. The preferred move is nowhere near settled at the depths we reach. Section 4.4 shows that most of these changes are between moves of similar worth, and that the ones that matter are concentrated in few positions.

More thinking does win games. In a small match between identical agents, the side with 400 ms a move scored 76% against the side with 100 ms (34 wins, 17 draws, 5 losses, from 28 mirrored starting positions). That is about 100 Elo per doubling, with a 95% range of roughly 65 to 145. I stopped games at 160 plies and judged them on the engine's own score, so treat it as a rough scale, and expect less at longer time controls. Small gains per move add up over hundreds of moves.

## 3. Where I disagree with earlier conclusions

| Earlier view | What I found | What changes |
|---|---|---|
| Better ordering and refutation prediction are the best fit for our resources ([review](../search_review_20261224/README.md), headline and §2) | Half right. Near the leaves, perfect ordering saves 2% to 5% of the moves. Higher up it could save much more, but in the median depth-4 position about four fifths of the work is beyond its reach. Two plies above the leaves the existing order is worse than random at finding useful quiet moves (4.1) | Aim first at leaving moves out (4.1). Spend ordering effort only two or more plies above the leaves |
| Lazy move generation has a strong case (§2) | Generating and sorting at the ply above the leaves took 12% to 15% of time | A useful cleanup with a low ceiling. Generating *only captures* where quiets cannot matter is the valuable version |
| A learned policy is the strongest case for machine learning (§8) | One cheap search ply is already a strong policy. Trying only its top 30 moves costs nothing at the median position and 20 points on average (27 positions) | A policy must beat a 70 ms search at the root. Its better use is inside the tree, to choose which quiet moves to keep (4.2) |
| The large residual failed through a particular balance of correction, material and compute (summary) | Its variation among siblings exceeded the value of any piece | The failure was probably about *selection*. If so, more data for the same target will not fix it |
| Proving wins sooner in dominated games says little about strength (§7) | True for the side that is ahead. But 12% of games are overturned by the side that is behind | Point the same tools at defence |
| Big score drops mark tactical errors worth studying (several earlier tools) | 45% of 300-point collapses are flips from a depth-4 score to a depth-3 score. Material afterwards falls no more than usual | Mine errors with a parity-neutral score or by material actually lost |

I agree with the review's two other main themes: quiescence as the boundary of calculation, and best-first allocation. Both appear below with different reasons. On best-first allocation I am less optimistic than I was, because the obvious signals did not work (4.4).

## 4. The directions, ranked by how far they could go

For each direction I asked the same four questions. If it worked perfectly, how much would it give? What would become possible that is out of reach today? What did others get from it? And what would a practical version get, given our resources?

Where I could, I measured the first with a "suppose we already had it" test. To put gains on one scale I use the rough figures from section 2.8: a doubling of speed is worth about 100 Elo (65 to 145) at fast time controls, and one more ply costs between two and three doublings.

**How they depend on each other.** The first direction changes the conditions for the rest. If a node holds 100 moves in place of 700, another ply costs less, a slower evaluator becomes affordable, and following one line much deeper than another starts to pay. The second gets a concrete job from it, since a better choice of which moves to keep now turns directly into strength. The third would supply that choice with better information, and it is also needed by 4.5 and 4.6. The last royal (4.7) stands alone and can be worked on at any time.

### 4.1 Search only the moves that matter

**The idea.** Ask first what the opponent threatens if we do nothing. Moves that do not affect that threat can be judged together, using the pass. Only moves that capture, meet the threat or make a new one deserve individual search.

**How far it could go.** I sorted moves by what they visibly do, using one-ply searches: does the move capture, does it reduce what the opponent can gain next by 15 points or more, does it raise what we can gain next by as much?

| 60 positions, median 706 legal moves | Share of quiet moves | Best known move is of this kind |
|---|---:|---:|
| Capture | – | 17 |
| Meets a threat | 1.4% | 6 |
| Makes a threat | 7.8% | 11 |
| Does both | 2.2% | 11 |
| **Does neither** | **88.5%** | **15** |

Keeping only captures and moves that meet or make a threat leaves a median of 116 moves of 706.

The 15 positions in the last row looked like a problem, so I valued a pass in each to the same depth. In 10 of them the pass was within 15 points of the best move, and in 2 more it scored higher. The captures and threats on offer were bad, and any calm move would have done. In only 3 of 60 positions was the best known move both unrecognised and clearly better than a pass, by 26, 268 and 407 points. **So about 116 moves plus one "do nothing" option cover 57 of the 60 positions, to within 15 points.** The best known move is the best of the few that some search had proposed, 2.6 a position on average, so better moves may exist that no search looked at.

**What I tried.** Three versions of a selective search. All still consider every move at the root, and all captures and valuable promotions everywhere. When the last royal is attacked, every answer is searched. They differ in which quiet moves they keep below the root:

- *Pass and rescues*: value a pass first, then try only moves of the pieces that the opponent's answer to the pass would capture, at most three of them. When both sides pass in turn, the static score stands. If passing loses the last royal, every move is searched as before.
- *Pass only*: the same without the rescues.
- *First 30*: no pass. The engine generates ordinary quiet moves and two-step quiet moves as separate lists. Keep the first 30 of each, in the engine's existing order, and drop the rest. That leaves about 50 quiet moves in all where nothing causes a cutoff.

| Time relative to the current search, runs made back to back | Depth 2 | Depth 3 | Depth 4 |
|---|---:|---:|---:|
| Pass and rescues | 0.58 | 0.30 | 0.40 |
| Pass only | 0.50 | 0.24 | 0.31 |
| First 30 | 0.63 | 0.32 | 0.34 |
| Positions | 60 | 60 | 51 |

These are geometric means. The depth-4 column leaves out the 9 positions that the current search did not finish in 12 seconds. The selective versions finished all 60.

Fixed-depth savings mean nothing if the moves are worse, so I played matches at equal time.

| Below the root, side A searches | Side B | Time a move | Games | A won / drawn / lost | A's score (95% range) | Mean depth |
|---|---|---:|---:|---:|---:|---:|
| Pass and rescues | Current search | 400 ms | 64 | 26 / 33 / 5 | 66.4% (60.0–72.9) | 2.9 v 2.2 |
| Pass and rescues | Current search | 1 s | 48 | 13 / 33 / 2 | 61.5% (54.9–68.0) | 3.5 v 3.0 |
| Pass only | Current search | 400 ms | 64 | 19 / 39 / 6 | 60.2% (53.2–67.1) | 2.9 v 2.3 |
| First 30 | Current search | 400 ms | 64 | 27 / 30 / 7 | 65.6% (57.5–73.8) | 3.1 v 2.4 |
| Pass and rescues | First 30 | 400 ms | 64 | 12 / 41 / 11 | 50.8% (44.4–57.2) | 3.1 v 3.1 |

Both sides used `BROAD1`. The rules are those of the other mini-matches (section 8), with at most 100 further plies, so most "draws" are games in which neither side was 700 ahead by then.

Three readings:

- **Leaving most quiet moves out wins, whichever of these rules picks them.** 66% is about 120 Elo at this speed. It is the first search change in this study that shows clearly in results.
- **Which ones are kept has not mattered so far.** The pass rule and the existing move order came out level, and so did everything else I tried. The part on choosing moves below explains why.
- **The gain does not visibly grow with time.** It was no larger at one second a move than at 400 ms.

**What it opens up.**

- **Depth.** Between half a ply and a full ply at the speeds tested. The time saved is about the same at depths 3 and 4, so I expect a steady advantage and not one that widens.
- **A more expensive evaluator.** At equal depth the search takes about a third of the time. That time could pay for an evaluator several times slower, which has not been affordable so far.
- **A series of clean experiments.** Each kind of move can be added or removed by itself: rescues, blocks, threats, moves that uncover a line. Each answers whether that kind earns its cost. Both pass versions ignore quiet moves that *make* threats at every position below the root, although such moves were the best known choice in 22 of the 60 positions. I added them afterwards, with no gain in matches (below).
- **Learning.** The rule for what to keep is something a model can learn (4.2). It has a strong simple rule to beat, described below.

**How others did it.** Whether to search everything or only plausible moves is one of the oldest questions in the field. [Shannon described both in 1949](https://www.chessprogramming.org/Type_B_Strategy). Early chess programs picked a handful of plausible moves, seven in [Bernstein's of 1957](https://www.computerhistory.org/chess/early-theorists/), and overlooked good ones. In the 1970s full-width programs replaced them. Today's chess engines search every move, but reduce most of them heavily.

Games with more moves went the other way:

- **Arimaa**, about 17,000 moves a turn: discarding 95% of moves with a learned ranking [raised one program's wins from 80 to 111 or 112 of 160](http://arimaa.com/arimaa/papers/DavidWu/djwuthesis.pdf) against its full-width version.
- **Amazons**, 2,176 moves at the start: the authors of one program write that [full-width search is not feasible for at least the first two thirds of a game](https://bvbvf1.bib-bvb.de/vufind/PrimoRecord/cdi_pascalfrancis_primary_15692268).
- **Connect6 and Go life-and-death**: [relevance-zone search](https://ir.lib.nycu.edu.tw/bitstream/11536/32262/1/000295471600004.pdf) passes first, then derives where the defender must play. With it, a Go solver [solved 68 of 106 problems where the earlier one solved 11](https://ojs.aaai.org/index.php/AAAI/article/view/21278).

The early chess failures are a warning for the first-30 rule, which drops a move because it looks unpromising. The pass rule drops a move because nothing visible distinguishes it from doing nothing, and the value of doing nothing has been searched. That should make it safer. My tests are too small to show whether it is.

Two older ideas are close relatives. Kaissa's authors proposed a [method of analogy](https://link.springer.com/chapter/10.1007/978-1-4612-3796-9_3) in the 1970s to reuse one refutation across similar positions. Berliner's CAPS-II carried a [refutation description](https://chessprogrammingwiki.netlify.app/caps) up the tree so that only relevant replies were tried. [Thomsen's lambda search](https://content.iospress.com/articles/icga-journal/icg23402) builds on passes and orders of threats.

#### How to choose the moves to keep

**What others do.**

| Program or game | How it chooses quiet moves inside the tree | Reported result | Does it carry over? |
|---|---|---|---|
| **Arimaa**, Wu's Challenge-winning program ([2015 paper](https://icosahedral.net/downloads/djwu2015arimaa.pdf)) | Hand-written *tactical move generators*: defend a weak trap, push a piece next to a trap, freeze a piece, threaten a goal. The rest is searched at reduced depth. His learned ranking took about 0.1 s a position, so he used it only at the root | The generators produce about 3% of legal moves and capture about 97% of the gain of expert moves over passing. Adding them was worth 80 Elo in self-play | Yes, the closest match. So is the yardstick, with a warning below |
| **Chess**, Stockfish ([an older version](https://cdn.jsdelivr.net/npm/react-native-stockfish-android@0.3.0/cpp/stockfish/src/search.cpp)) | Orders quiet moves by how often they worked before, alone and after the previous moves. Adds a large bonus for moving a valuable piece away from a cheaper attacker. Keeps about 3 + depth² of them, or half that unless the position is improving | Comments in the code put skipping late quiet moves at about 7 Elo, and all pruning at shallow depth at about 98 | The escape bonus and the growing number do. The history tables mostly do not |
| **Chess**, [threat history in Lunar](https://talkchess.com/viewtopic.php?p=980580) | Asks what the opponent would do after a pass, then prefers quiet moves that answered that same threat before | About 7 Elo in its author's own test | Yes, once a pass is searched anyway |
| **Shogi**, [realization probability](https://www.nactem.ac.uk/tsuruoka/papers/icga02.pdf) | Sorts moves into categories and takes from expert games how often each is played. Unlikely moves use up the depth budget faster | A Lines of Action program needed a [repaired version](https://dke.maastrichtuniversity.nl/m.winands/documents/ERPS.pdf): it solved 215 test positions, against 186 for normal search and 130 for the original method | Partly. It never drops a move for good. It needs good games to learn from |
| **Large shogi variants**, HaChu ([package source](http://archive.ubuntu.com/ubuntu/pool/universe/h/hachu/)) | Does not choose. Searches every quiet move, killers first and the rest as generated, with late ones one ply shallower | – | Nothing to take over |

Two more results bear on this. An [Amazons thesis](https://project.dke.maastrichtuniversity.nl/games/files/msc/Hensgens_thesis.pdf) found that history tables and killer moves did not help, and blamed the narrow search that so many moves force. In Go, a version of MuZero that looks at [only 50 of 362 moves](https://arxiv.org/pdf/2104.06303), drawn from its learned policy, came close to the one that looks at all.

**Which signals find the useful quiet moves here.** I applied Wu's yardstick. I took tournament positions and stepped one move forward in three ways: the engine's best move, one of its top 20, and a random one. In each resulting position I valued a pass, every capture and every quiet move. Then I asked how much of the gain from quiet moves, beyond passing and the best capture, each rule keeps. Gains are capped at 160 points.

| Share of the gain kept | One ply above the leaves, first 30 | Two plies above, first 5 | Two plies above, first 30 (95% range) |
|---|---:|---:|---:|
| Random quiet moves | 20% | 10% | 28% (21–36) |
| The engine's existing order | 87% | 10% | 13% (4–23) |
| *First 30* as matched: 30 from each list, 46 moves at the median | 87% | – | 20% (10–32) |
| Rescues: move the piece the opponent takes after a pass, or block the line to it | 83% | 14% | 34% (23–47) |
| Threat: the most valuable piece the moved piece would attack from its new square, less its own value if that piece is protected | 51% | 54% | 90% (80–97) |
| Threat plus rescues | 38% | 56% | 94% (88–98) |
| Replies that worked in the two sibling positions | 97% | 84% | 91% (84–97) |
| **Those replies first, then threat plus rescues** | 79% | **95%** | **99% (97–100)** |
| *Positions sampled, and where a quiet move gains 10 or more* | *120, 18%* | *141, 69%* | *141, 69%* |

The first column rests on only 22 positions with a useful quiet move, so its ranges are wide (56% to 99% for the existing order). The rows with sibling replies are a ceiling, because they assume that the good replies in the siblings have already been found.

- **What to keep depends on how much search is left.** One ply above the leaves the search stops before a new threat can pay off, so rescues are what counts. Two plies up, threats are nearly everything.
- **The existing move order works only at the last level.** Two plies up it does no better than picking at random: the *First 30* rule kept 20% there, against 38% (30–46) for 54 random moves. Its history table knows only 13% of quiet moves at the last level and 7% one level up, and the rest come in the order they were generated. My earlier reading, that the first-30 result shows this order to be good enough to prune with, was wrong.
- **Threats barely change between neighbouring positions.** They can be computed once per search, by piece type and square, and looked up afterwards. Scored that way the threat-plus-rescues rule still keeps 90% at 30 moves. Without the table, choosing made the search almost four times slower per position. With it, the time to depth 3 was level with the first-30 rule.
- **A learned ranking did not beat this yet.** Trained on the same 47 positions and tested on held-out ones, it kept 78% to 79% at 30 moves without lookahead. That is very little data. It says only that a model has a strong, simple rule to beat.

**Keeping the useful moves did not win games.** I played the rules against each other at equal time.

| Side A keeps below the root | Side B keeps | Time a move | Games | A won / drawn / lost | A's score (95% range) |
|---|---|---:|---:|---:|---:|
| 30 quiet moves by threat table | First 30 in existing order | 400 ms | 64 | 16 / 32 / 16 | 50.0% (43.4–56.6) |
| 30 **random** quiet moves | First 30 in existing order | 400 ms | 64 | 12 / 35 / 17 | 46.1% (40.2–52.0) |
| Two-level rule | Pass and rescues | 400 ms | 64 | 7 / 48 / 9 | 48.4% (44.0–52.8) |
| Two-level rule | Pass and rescues | 1 s | 40 | 8 / 26 / 6 | 52.5% (43.9–61.1) |

The two-level rule uses pass and rescues one ply above the leaves, and adds 30 moves by threats and rescues higher up. None of these results can be told apart from level. The threat and random sides kept 30 quiet moves in total, so they kept fewer than the *First 30* side. Even random choice loses little, if anything. **At this speed the gain comes from dropping moves, not from choosing well.**

The likely reason is that the yardstick measures the wrong thing for us. The opponent's good quiet reply is usually the same move whichever move we play. Where two sibling positions both had a quiet reply worth 40 or more, the best one of the first kept 83% of the gain in the second, on average. If the search misses it, all our moves look too good by a similar amount and the choice between them stays the same. I compared three moves in each position, valued with and without quiet replies. Between the two serious candidates the choice changed in 0 of 47 positions. Against a random third move it changed in 3 of 94 pairs. Three moves are few, and a search over 700 may be more sensitive.

**So a better yardstick is whether leaving a move out changes the choice above it.** Most threats fail that test, because they were there before. What passes it is a reply that *our last move* made possible, or a threat that our last move failed to meet.

**How I would port this**, simplest first:

1. **Take the plain version to the tournament.** Dropping most quiet moves is where the 66% came from. Which ones are kept has made no measurable difference so far, so nothing is gained by waiting for a better rule.
2. **Share replies between sibling positions.** The engine remembers two killer moves per ply, and only those that caused a cutoff. Remember about eight, including the best quiet reply where nothing caused a cutoff. Search the first move's replies widely and the siblings' narrowly. This is the killer idea taken further. In the table, five moves chosen this way do the work of 30.
3. **Make the rule depend on the remaining depth.** Pass, captures and rescues one ply above the leaves. Shared replies and the threat table higher up, with a number that grows with depth as in chess.
4. **Judge new rules by changed choices**, not by gain kept.
5. **Learn the ranking last**, for positions three or more plies above the leaves, where there is time for a model and where a missed move costs most.

Steps 2 to 5 should matter more with longer thinking time, where more of the tree lies above the last two plies. I have not shown that.

**What could defeat it.** First, what it already gets wrong. Judged by the deeper reference of 4.4, at equal time the pass rule chose a better move than the current search in 10 of 60 positions and a worse one in 4 at 0.4 seconds, and 7 and 7 at 2.5 seconds. For the first-30 rule the counts were 10 and 4, then 6 and 14. So the matches look better than this yardstick does, and I cannot fully explain the difference. The yardstick is itself a full search by the same engine, which may favour its own choices.

Both also share a blind spot. In one position they chose a move that lets the opponent, who is 1,150 behind, step back into an earlier position. The search counts that as a draw, but the step is a quiet move, so a selective search never looks at it. By the rules of the game a draw needs five repetitions, so one step back costs less than the search thinks. It may still matter: 8 of the 64 games between the two selective versions ended in an actual draw, against 4 of 48 in the one-second match and 0 to 3 of 64 in the others in this table. I did not check whether this blind spot caused them. Always keeping replies that repeat a position would close the gap.

Range captures and clearances make "touches the threat" hard to define, because a move far away can open a line. Two threats at once break the picture of a single reply to meet. In 3 of 28 positions in section 2.2 the pass was so bad that between 131 and 387 quiet moves beat it. Quiet positional moves are invisible to the rule by construction, so the search may drift in the long middle part of the game where few captures are on offer. My matches stop after 100 plies and cannot show that.

**A smaller step in the same direction.** If no quiet move can gain more than a few points, none of them can rescue a position that is 500 short. This is ordinary [futility pruning](https://www.chessprogramming.org/Futility_Pruning) one ply above the leaves. Chess needs a wide safety margin because a quiet move can change the evaluation a lot. Here a quiet move changes it only through the 1% residual.

| Dropping quiet moves one ply above the leaves when static + 16 cannot reach alpha, 60 positions | Depth 3 | Depth 4 |
|---|---:|---:|
| Total time, relative to unchanged search | 0.57 | 0.60 |
| Median time ratio | 0.58 | 0.71 |
| Nodes | 0.66 | 0.49 |
| Same final move | 57 of 60 | 54 of 60 |
| Score within 5 points | 58 of 60 | 52 of 60 |

That is one condition at one level of the tree, and it removes about 40% of the time.

It is also an example of an old conclusion that the breakthrough quietly reversed. An audit of a full-strength network found that material alone could settle only [17 of 166,395 evaluations](../nnue_followup/experiments/comprehensive/COVERAGE_AUDIT.md), and rightly dropped the idea. In my depth-4 searches the static score was more than 128 points from the bound at 74% of 14 million leaves, while the largest 1% residual at any of the 60 starting positions was 64. At about three quarters of leaves the network almost certainly could not have changed the answer.

That matters because the network is expensive. The same search with and without it, on 60 positions at depth 3, took 9.3 and 5.0 microseconds per position visited. **The 1% network uses about 46% of the time.** In the tournament the 1% agents still hold a small lead over the same agents without a network (section 2.3), while playing at about half the speed. If a doubling is worth anything like the 100 Elo of section 2.8, the guidance itself is worth much more than that small lead, and most of its cost may be avoidable. Stockfish went through the same step in August 2020: [using its network only when material was near balance](https://m.nextchessmove.com/dev-builds/sf14/3dca13a958cd0dfea1cdea91da230c5aac9e322f) was proposed as worth up to 10% in speed and about 20 Elo.

**It did not show up as strength.** In 96 short games at 200 ms a move, the version with the bound scored 51% against the one without (19 wins, 60 draws, 17 losses, 95% range about −18 to +32 Elo). It completed depth 2.08 on average against 1.98. At that speed most searches end around depth 2, where the bound saves little. Most games were also called drawn at 120 plies because neither side led by 700. So this experiment shows where time goes. It does not show that this bound wins games, and only the tournament at 1+1 can settle that.

### 4.2 Learned judgement that holds up under search

**The idea.** Ask a network which of these moves is better, not what this position is worth, and train it on comparisons between moves from the same position. The answer can be used in two ways: to discard moves before searching them, and to score quiet positions where no capture settles the matter.

**How far it could go.** In principle, further than anything else here. Search has to pay for every ply, and an evaluator does not. A network that saw for free what one more ply of search sees would be worth that ply, which is two to three doublings of speed at our depths. Nothing bounds it at one ply. Stockfish shows what a better evaluator can buy even when it is slow: its first network [gained more than 80 Elo](https://stockfishchess.org/blog/2020/introducing-nnue-evaluation/) while the engine searched [roughly half as many positions per second](https://lichess.org/blog/X9uXyxUAANCqN1OF/stockfish-12-on-lichess).

We are far from that here. Our networks learned from our own agents, and at full strength they made play worse (section 2.3). The nearer and better documented prize is pruning:

- [David Wu's Arimaa thesis](http://arimaa.com/arimaa/papers/DavidWu/djwuthesis.pdf) faced about 17,000 moves a turn. A small model learned from expert games placed the expert's move in its top 5% almost 90% of the time. **Used only to order moves it gained nothing: 80 wins in 160 games. Used to discard 95% of them it won 111 or 112 of 160.**
- [Coulom's pattern model for Go](https://www.remi-coulom.fr/Amsterdam2007/icgaj.pdf) reached 34.9% move prediction from only 652 games, and brought Crazy Stone level with the strongest classical programs.
- Training on comparisons drove Bonanza and then [most top shogi programs](https://arxiv.org/pdf/1801.07411).

Wu's result matches what I measured here. Better ordering near the leaves would save 2% to 5% of the moves (section 2.1). Discarding moves saves most of the time (4.1).

**What it opens up.** It could replace the hand-made rule in 4.1 with a learned one, which can improve as games accumulate. It gives the $50 GPU budget something to do, since the network can be small and is needed only at positions two or more plies above the leaves. If a strong policy ever exists, it is also what Monte Carlo tree search would need first.

**Why the comparison matters.** Section 2.3 suggests that the full residual failed because its errors varied between sibling moves and the search picked the largest. If so, four things should follow, and each can be tested:

1. A residual *centred within each sibling group* should tolerate a larger scale.
2. The harm from a large residual should grow with the number of alternatives, so it should be milder in recapture sequences.
3. Training on sibling comparisons should beat training on outcomes at equal size, even if its outcome error is worse.
4. A second, independent evaluator that only *checks* the first one's choice should help more than averaging the two. That is the [double-estimator remedy](https://arxiv.org/abs/1509.06461v1) used in reinforcement learning.

There is a link to 4.1 here too. If a node compares 100 moves instead of 700, the largest error among them shrinks a little, and every node saved can pay for a slower evaluator.

**The practical version.** Learn which quiet moves are worth keeping, using the 4.1 search itself to produce labels: a quiet move is a positive example if searching it changed the result. Start with inputs that are nearly free (piece type, whether it is attacked, distance to the last capture) before any network.

**What could defeat it.** Labels. Wu and Coulom learned from strong humans. Our games were played by our own agents, and a model trained on them learns their habits. Our depth-4 choices are unsettled (section 2.8), so imitating them has a low ceiling. Labels from searches 10 to 50 times longer are affordable on the existing CPUs in modest quantity.

### 4.3 A live map of threats

**The idea.** Maintain, move by move, which valuable pieces are attacked, defended, trapped or about to be uncovered. Let search, quiescence, reductions and time allocation all read from it. Today each part of the engine rediscovers threats separately, with different approximations: the leaf gate, the hanging test, the capture filter, the top-two quota.

**How far it could go.** By itself, not very far. Its value is in what it makes affordable, and I tested its direct use as a score.

| How well does each quick score match the deep score? 60 positions, deep score = mean of depths 3 and 4 | Median error | Mean error | Correlation with the error of the static score |
|---|---:|---:|---:|
| Static score | 48 | 72 | – |
| Engine leaf: static plus one capture | 88 | 110 | 0.52 |
| Quiescence two plies deep | 44 | 68 | 0.36 |
| Both sides' threats, played in turn | 72 | 140 | 0.54 |

This answers the question I had left open here. A list of threats does carry information about where the static score is wrong, roughly 30% of the variance. Taken at face value it makes the score worse on average, because most threats can be answered and the rule assumes they cannot. The deep scores come from the same engine, so the table favours leaves like its own.

As a way to decide *which moves matter*, the same information is much stronger. In section 4.1 it reduces a median of 706 legal moves to about 116 and still contains the best known move in 45 of 60 positions.

**What it opens up.** It is the shared requirement of four other directions:

- 4.1 needs to know which moves meet or make a threat. My test found out by searching every move one ply, which is far too slow inside the tree.
- 4.2 needs inputs that describe why a move matters. Stockfish 18 [added threat inputs to its network](https://stockfishchess.org/blog/2026/stockfish-18/), in a release reported as up to 46 Elo stronger overall.
- 4.5 needs to know which exchanges touch each other.
- 4.6 needs to know which conclusions the last move disturbed.

It would also let the engine ask things it cannot ask now: how many exchanges are unresolved and what they are worth together, whether one defender guards two valuable pieces, and what a clearance uncovers 20 squares away.

**How others did it.** H. G. Muller, whose engines play the closest relatives of this game, uses the same idea. The Tenjiku engine Inferno [keeps an incremental attack map as its core](https://talkchess.com/viewtopic.php?p=708477), choosing tactical moves from it. Muller described the alternative, rebuilding the map in each node, as [very slow for a game as large as Taikyoku](https://talkchess.com/viewtopic.php?p=833059).

**The practical version.** A full map of every attack may cost more to maintain than it saves, since one range capture disturbs dozens of lines. Two facts suggest a smaller one could work. Ten pieces a side hold 41% of the material, so tracking the 20 or 30 most valuable pieces covers most of what can be lost. And a quiet move changes a median of 3 of the 48 open threats, and none at all 35% of the time.

**What could defeat it.** Knowing more about threats may not help enough. In 4.1 the rules that use this knowledge only drew level with the plain move order. Then there is the upkeep. Captures change most of the list. If it cannot be updated in a few microseconds, 4.1 is better served by the much cheaper trick it uses now, asking what the opponent would do after a pass.

### 4.4 Uneven effort

**The idea.** Fixed-depth iterations spend almost everything giving equal treatment to moves that were never in contention. Direct effort by how much an answer could change the choice.

**How far it could go.** I took the move preferred at each depth in 59 positions and scored every candidate with a deeper reference: the position after it searched three and four further plies, averaged to cancel the odd–even swing.

| Completed depth | 1 | 2 | 3 | 4 |
|---|---:|---:|---:|---:|
| Mean loss against the best candidate, points | 110 | 53 | 29 | 25 |
| 95% interval | 69–159 | 34–75 | 16–45 | 12–39 |
| Total time to finish that depth in all 59 positions, seconds | 1.7 | 6.2 | 49 | 185 |

The worst tenth of positions held 64% of the loss at depth 3. So suppose an oracle told us in advance how much each extra ply would gain in each position, and we spent the time only where it paid:

- **The oracle reaches the quality of depth 3 everywhere in 7.4 seconds in place of 49**, and that of depth 4 in 12 in place of 185. That is a saving of 2.7 and 4 doublings.
- With the full 49 seconds it brings the mean loss down from 29 to 18.

No real rule can reach this. The oracle knows the answers, and it also profits from luck in 59 positions.

**The practical version does much worse than I expected.** I tried the obvious warning signs on the same data: go one ply deeper when the last ply changed the preferred move, or moved the score by 100 points or more, or either, or both. I compared each with giving all positions equal depth for the same total time.

| Search deeper when… | Total time | Mean loss | Equal depth for that time |
|---|---:|---:|---:|
| Choice just changed, starting at depth 2 | 71 s | 42 | 28 |
| Score just moved by 100+, starting at depth 2 | 72 s | 36 | 28 |
| Choice just changed, starting at depth 3 | 133 s | 22 | 26 |
| Score just moved by 100+, starting at depth 3 | 108 s | 27 | 26 |
| Both at once, starting at depth 3 | 88 s | 25 | 27 |

None is clearly better than spending time evenly, and starting early is worse. In the earlier version of this report I pointed out that loss was higher where these signs appear. That is true, but the positions that show them also take longer to search, so there is little left to gain. The samples are small.

**What it opens up.** Depth becomes something each line earns, so the engine could follow one forcing sequence for ten plies and drop another after two. Best-first search, proof searches for the last royal and selective extensions are all forms of this. It becomes easier once 4.1 has made nodes small, because the opportunity cost of one more ply falls.

**How others did it.** This has the richest literature and a mixed record. [Russell and Wefald](https://ijcai.org/proceedings/1989/53) chose computations by expected value and beat alpha–beta at Othello with far fewer nodes. [Korf and Chickering's](https://www.microsoft.com/en-us/research/?p=342491) best-first minimax beat alpha–beta at shallow depths with equal computation, then lost at deeper ones, with a hybrid better than both. [McAllester's conspiracy numbers](https://portal.mardi4nfdi.de/wiki/Item:Q1102218) and [Berliner's B*](https://content.iospress.com/articles/icga-journal/icg25103) [did not displace alpha–beta in chess](https://www.scitepress.org/Papers/2016/57530/57530.pdf). [Cohen-Solal and Cazenave](https://arxiv.org/abs/2012.10700v2) report unbounded best-first minimax beating a strong AlphaZero-style system on several games with much less hardware.

The version that worked in shogi is the closest to our situation. [Tsuruoka and colleagues](https://content.iospress.com/articles/icga-journal/icg25304) replaced depth with the probability that a line would be played, estimated from professional games by move category. They reported a gain equal to more than doubling the speed, and their program Gekisashi won the 2002 world championship.

**What could defeat it.** Best-first search keeps exploring whatever currently scores highest, so it is exposed to the inflated scores of sections 2.3 to 2.5. It also compares lines of different length, which is where uneven scores hurt (4.9). And as the table shows, knowing where the effort pays is most of the problem.

### 4.5 Split the board into fights

**The idea.** On a 36 by 36 board several exchanges are usually open at once. A normal search examines every interleaving of them. If they are independent, each could be searched alone and the results added.

**How far it could go.** This is the only idea here that attacks the exponential itself. Three fights with ten sensible moves each, searched four plies deep together, mean on the order of 30⁴ lines. Searched separately they mean 3 × 10⁴. In Go endgames, where the split is exact, [Müller's decomposition search](https://ijcai.org/proceedings/1999/83) solved positions more than 60 moves long, while alpha–beta became impractical at about 15 remaining moves.

**A first test.** Independence is doubtful here, because sliders cross the whole board. So I took pairs of moves that each gain at least 20 points and measured what the same side gains by making both, with the opponent passing in between.

| Two moves by the same side, each worth 20+ | Pairs (positions) | Joint gain within 15 points of the sum | Within 20% of the sum | Median difference |
|---|---:|---:|---:|---:|
| Both captures | 32 (11) | 78% | 88% | 2 |
| One capture, one quiet move | 64 (10) | 50% | 67% | 16 |
| Two quiet moves | 53 (14) | 15% | 42% | 84 |

Capture gains mostly add up, and quiet gains mostly do not. A likely reason is that two quiet threats often aim at the same target, or one reply answers both, but I did not check. Distance alone was a weaker guide than the kind of move. This is a small sample. It covers 37 of the 60 positions, because I stopped it after 75 seconds, so slow positions are missing. It also leaves out the hard part, which is alternating play: the opponent chooses which fight to answer.

**What it opens up.** Quiescence that settles several exchanges at once, in place of following one square. Deep reading of a single forcing fight at small cost. A stronger notion of tempo, since the value of moving first in each fight is what decides the order of play.

**The practical version.** Not a full decomposition. Use it only at the leaves: list the open captures, group those that share a piece or a line, settle each group on its own, and add the groups up while taking turns. The threats-in-turn rule in 4.9 is the crudest form of this, with every capture as its own group. It fails because it assumes that no threat can be answered (4.3). Groups that include the defender's replies are the natural next step.

**What could defeat it.** One move that takes part in two fights breaks the sum, and forks and discovered attacks are how strong moves are usually made. It also needs the map in 4.3.

### 4.6 Memory between moves

**The idea.** The engine forgets everything between moves. It clears its tables, history and killers and rebuilds its picture of a board on which two of several hundred pieces have moved.

**Measured** on 58 positions, comparing a player's turn with the same player's next turn two plies later:

| From one turn to the next | |
|---|---:|
| Legal moves that were already legal | 92% |
| Of those, moves whose value *relative to passing* changed by 15 points or less | 94% (median position 98%) |
| Median rank of the new best move (or one within 5 points) in the previous turn's ranking | 1 |
| Same, when ranked by static score instead | 200 |
| New best move found in the previous turn's top 30 | 78% |

These are two-ply values, so this is a statement about shallow conclusions.

**How far it could go.** There are two very different ceilings.

- *Remembering positions*, as chess engines do, can give little here. After two more moves, last turn's search holds a search two plies shallower of the new position. At five to eight times the work per ply, that is roughly 2% to 4% of the next search. In chess, one [discussion among engine authors](https://talkchess.com/viewtopic.php?p=897245) put the loss from clearing the table between moves anywhere from an estimated 8 to 11 Elo to almost 100 in one developer's own test. I also tried it here: keeping the transposition tables scored 53.9% over 64 games at 400 ms (18 wins, 33 draws, 13 losses, 95% range 47 to 61), which is compatible with a small gain or none.
- *Remembering reasons* could in principle give much more. If more than nine in ten conclusions are untouched by the last two moves, and only the rest had to be recomputed, that would be about three doublings. I do not think this is reachable. Deep conclusions rest on many squares, so far fewer of them survive a move than the two-ply figure suggests, and checking which ones survive costs time as well.

The things worth remembering are smaller than positions: this reply punishes doing nothing, this major is trapped, this line opens if that pawn moves.

**What it opens up.** Thinking on the opponent's time would become worth more, and knowledge about long-term features ("this piece has been trapped for ten moves") would have somewhere to live. It depends on 4.3, because working out what a move disturbed is the same job as updating the threat map.

**The practical version.** Carry over the tables and last turn's move ranking. It is a small job with a small ceiling. Wait with anything more until 4.3 exists.

**How others did it.** Strong chess engines keep their transposition table and age their histories between moves, and tree-search programs keep the subtree under the move played. The incremental version proposed here, which works out what a move invalidated, is closer to [Kaissa's analogy method](https://link.springer.com/chapter/10.1007/978-1-4612-3796-9_3) than to anything in current engines.

**What could defeat it.** A stored score can be wrong once the position has changed, and the repetition rule makes that more likely. A stored move is safer, because it only decides what to try first.

### 4.7 Danger to the last royal

**The idea.** Material answers "who is ahead". It cannot answer "is the leader's royal safe", and 12% of games turn on the second question. Two tools are missing: a measure of danger that acts dozens of plies early, and a narrow solver for the last ten.

**How far it could go.** At my estimate, 35 Elo for perfect defence (section 2.7). It is the best understood and most limited of the ceilings here.

**Why it may be curable.** The early signal separates the two groups well. In the upsets the last royal was under attack at 31% of the earlier turns, against 0.8% in ordinary won games. Counting recent attacks is cheap, so it could serve as a trigger. When it fires, the engine could spend more time, prefer trades that remove attackers, and give up some material for safety.

The solver has a natural defensive use too, borrowed from 4.1. Ask whether *passing* would lose by force. If it would not, the whole class of quiet moves is safe from that threat at once. If it would, only the moves that meet the threat need attention. Ask before playing the chosen move, not at every leaf.

**What it opens up.** Little beyond itself, though the solver would also shorten won games, and a proven "passing is safe" is a stronger form of the pass test in 4.1. It does not depend on any other direction, so it can be done whenever someone wants a contained project.

**How others did it.** Shogi treats the endgame as a separate discipline. Its [proof-number solvers](https://content.iospress.com/articles/icga-journal/icg24405) find mates hundreds of plies long. It also distinguishes a *threatmate*, where the opponent will mate if you pass, from a *brinkmate*, a threatmate with no defence. [Dual lambda search](https://www.springerprofessional.de/dual-lambda-search-and-shogi-endgames/1276038) was designed for shogi endgames.

**What could defeat it.** Being attacked often may be a symptom of a position already beyond saving. Earlier work in this repository found that a two-millisecond mate probe [returned no answer on real positions](../royal_eval_smoke/README.md), and that penalties for a cramped royal cost 5% to 10% of speed. In the ratings snapshot, the agents carrying different royal terms average 607 to 677, three to five agents per term, which shows no clear winner. My data suggests a different signal from either: a history of repeated attack.

**The question to answer first.** In the ten upsets with early warning, take the position when the third attack arrives. Can a much longer search still hold it? If yes, an alarm at that point is worth building. If no, it comes too late, and the evaluator needs to charge for an exposed last royal before the attacks begin.

### 4.8 Plans as moves

**The idea.** Search over goals ("bring this piece to that sector", "trade these two off") with cheap rules that carry each goal out, in place of single moves.

**How far it could go.** I cannot put a number on it. The need is real: after ply 600, about 60% of the winner's gain comes from changes of 100 points or less, and no search we can afford sees a 20-move redeployment. A goal that takes ten moves lets a four-ply search look forty plies ahead.

**How others did it.** This has worked where moves are even more numerous than here. In StarCraft combat, [Churchill and Buro's portfolio search](https://www.cs.mun.ca/~dchurchill/publications/pdf/combat13.pdf) considers only what a handful of scripts propose, and beat alpha–beta and UCT with up to 50 units a side at 40 ms a decision. Prismata, a commercial turn-based game, [used a hierarchical version](https://experts.mcmaster.ca/scholarly-works/1941876). In chess the same ambition failed: Botvinnik's [Pioneer](https://www.chessprogramming.org/Trajectory) built its search from attack paths and zones for years, and never played a complete public game.

**The practical version.** Let scripts *propose* moves to the normal search, and do not replace it. Two or three simple ones would do to start: advance towards the enemy's last royal, move an idle valuable piece to where it attacks more, trade when ahead. Their moves join the list that 4.1 keeps. In 4.1 a quiet move survives only if it does something at once. A plan's first step usually does not, so this could fill the gap that 4.1 leaves.

**What could defeat it.** Nobody has written down what good long-term play looks like in this game, and our own agents' games may not show it.

### 4.9 Comparable scores (parked)

**Why this is now last.** An earlier version of this report put it first. That was too high. A consistent score matters only where the search compares lines that end on different players' turns: moves searched one ply shallower, some null-move and quiescence choices, and scores read from game records. It cannot change the ranking of moves searched to the same depth, and that is most of them. So even a perfect fix would change few choices at our depths. It becomes more useful if search depth becomes much more uneven (4.4), and the tests below are kept for that day. In the meantime a flat side-to-move bonus is a cheap parameter to try.

**Summary.** Our scores swing because a leaf counts one capture by the side to move and nothing after it. I tested a leaf that counts the open threats of both sides, played out in turn, with no tuned number in it. It cut the median swing between depths 2 and 3 from 81 points to 17, and between depths 3 and 4 from 83 to 17. At equal depth it scored 55.7% over 96 fast games, which is not yet distinguishable from even. At equal time it lost badly, because my version rebuilds the whole threat list at every leaf and searches a ply less. Whether it can help depends on making that list cheap.

#### What goes wrong

**The cause.** The static score hardly depends on whose turn it is: flipping the turn changed it by a median of 15 points over 60 positions. Quiescence at depth one then lets the side to move make its best capture, and stops. The answer to that capture is not counted, and neither are the captures the opponent already had waiting. With this many pieces in contact, both sides usually have something to take, so a position scores well for whoever is to move. One more ply changes who that is.

**A direct test.** If a leaf score were right, a position's score would equal the best score one move later. The gap between the two can be measured without a deeper search and without a reference engine.

| Leaf score, 60 positions, every legal move | Median gap, signed | Median gap, size (95% interval) | Within 25 points |
|---|---:|---:|---:|
| Static score only | +179 | 179 [116, 215] | 5% |
| **Engine today**: one capture, no answer | −105 | 147 [90, 188] | 13% |
| Quiescence two plies deep | +31 | 40 [26, 55] | 37% |
| **Both sides' threats, played in turn** | +6 | **26 [16, 41]** | **50%** |

Quiescence four plies deep gave 36 on the 48 positions it finished in time, against 27 for the threat rule on the same ones. Counting no capture and counting one capture err in opposite directions, and following exchanges further shrinks the error. That is what one would expect if unanswered captures are the cause.

**Most of the swing cancels between moves.** In 28 positions I compared every legal move at child depths one and two, 21,131 moves in all. In the average position, 73% of moves shifted by the same amount as a pass, to within 15 points, and 81% to within 50. So moves searched to the *same* depth are mostly compared fairly.

**It does not cancel for moves searched one ply shallower.** At the root these are the quiet moves in places 4 to 12, plus some later ones that history protects. For the rest, from place 13 on, the reduction is two plies and both scores are on the same side of the swing. Counts are from the third iteration, 60 positions:

| Score compared with the previous iteration | Positions | Reduced one ply: given a full search | Reduced two plies: given a full search |
|---|---:|---:|---:|
| Fell by 50 or more | 32 | 83% of 783 | 0.5% of 19,091 |
| Within 50 | 21 | 4% of 272 | 3% of 15,218 |
| Rose by 50 or more | 7 | 0% of 82 | 0% of 5,412 |

When the score falls, almost every one of these moves gets a second look. When it rises, none does. A fall can also be real, and then a second look is right, so not all of the 83% is waste. The rule does affect the choice of move. Reducing every late quiet move by two plies instead changed the engine's move in 10% of positions at depth 3 and 20% at depth 4. It visited 14% fewer positions at depth 3, in the typical case, and as many at depth 4. The swing itself stayed the same size, since the leaves are still scored the old way.

#### How others have handled it

| Approach | Who | What they report | What our data says |
|---|---|---|---|
| Search only odd or only even depths | [BeBe](https://www.chessprogramming.org/Bebe) deepened two plies at a time, on odd depths only | Meant to stop the best move flip-flopping. [Heinz](https://people.csail.mit.edu/heinz/dt/node54.html) put such flips at 24.4% on average for DarkThought and 26.5% for Crafty | Too coarse at depth 3 or 4, where each ply costs five to eight times the last |
| Compare with the score two plies earlier | [Plaat](https://people.csail.mit.edu/plaat/mtdf.html), as the first guess for MTD(f) | Advice for programs with a strong odd–even oscillation | The score two plies back predicts depth 3 to within a median of 20 points, against 87 for the previous one. At depth 4 it is 16 against 90. Useful for aspiration windows, but it leaves the tree as it is |
| Fixed bonus for having the move | [Common in chess](https://www.chessprogramming.org/Tempo). Stockfish had one for about ten years | [Removed in 2021](https://nextchessmove.com/dev-builds/754fc8a8b5ca7466926d54465eeb1df4d4a481ac), since the network already knows whose turn it is | The swing changes direction between positions: depth 2 scored above both its neighbours in 60% and below both in 25%. A constant fitted to the same data only brought 87 down to 78. An offset measured in each position brought it to 22, but that hides the error after the fact and leaves every leaf as wrong as before |
| Average neighbouring depths | [Suggested for GNU Backgammon](https://lists.gnu.org/archive/html/bug-gnubg/2003-06/msg00163.html), whose odd plies read about 0.05 lower | A critic on the same list called it treating the symptom | Averaging the leaf over both turns gave the *worst* gap of all, 571 points (48 positions), because it counts a threat at half its value even when it can simply be parried |
| Compare only depths of equal parity | [Multi-ProbCut in chess](https://www.cs.ubc.ca/~jiang/papers/mpc_main.pdf) uses depth pairs such as (2,6), (3,7) and (4,8) | Every published pair I found differs by an even number. I found no stated reason | Consistent with the table above |
| Damp the effect | [Mongoose, a Hex program, 2003](https://icga.org/icga/games/hex/report-2003.pdf) | Its weak early play was blamed on the effect. Once it was muted, Mongoose "played a convincing game". The extract does not say how | |
| **Resolve all exchanges at the leaf** | [SUPER-SOMA](https://aifactory.co.uk/downloads/SUPER-SOMA.doc), in the shogi program Shotest | The side to play takes the highest-priority exchange, the table of exchanges is updated, and this repeats until both sides pass. The motive was that shogi has too many threats for a capture search | The closest precedent for what I tested |
| **Train the evaluator to agree with search** | [TreeStrap](https://papers.nips.cc/paper/3722-bootstrapping-from-game-tree-search) moves the static score of every node toward its searched value | Good weights from self-play alone, in chess | Not tested. Our network is 1% of the score, too small to absorb a 100-point swing |

The last two rows change the leaf score itself. The others work around it. That can be enough in chess, where the last ply is a small part of the line, although [Guid and Bratko](https://doi.org/10.1007/978-3-319-71649-7_10) find that even there scores from different depths are not directly comparable.

#### A score that means the same thing whoever moves

A leaf score should say what the position is worth *given whose turn it is*. The rule I tested:

1. List every capture and major promotion open to either side, with its net gain after one recapture.
2. The side to move deals with the largest one. If it is its own, it takes it. If it is the opponent's, it parries it.
3. The other side does the same with what is left, and so on until the list is empty.
4. The leaf score is the static score plus everything taken.

*Example.* I threaten to win 37 points and my opponent threatens to win 22. If I am to move, I take 37 and they take 22, so the leaf is worth +15 to me. If they are to move, they parry the 37 and I parry the 22, so it is worth 0. Our engine would say +37 and −22 for the same position. The two answers differ by 59 points today and by 15 with the rule. If those are the only two threats, 15 is what having the move is worth.

This is the standard treatment of a sum of [switches](https://arxiv.org/pdf/1908.08471) in combinatorial game theory, where playing the largest one first is optimal. I checked the rule against exhaustive play on 3,000 random sets of up to four threats a side, and it was exact every time. It is exact only while threats are independent and one move parries one threat. On a real board they interact. The prototype handles three interactions: a captured attacker loses its threat, a piece that moves away is no longer a target, and one attacker makes one capture. It ignores pins, forks, second attackers and threats that cannot be parried.

#### What happened in search

Same 60 positions, `BROAD1`, counting only positions that finished the depth with every method.

| | Engine today | Threats in turn | Quiescence two plies deep at every leaf |
|---|---:|---:|---:|
| Median swing, depth 2 to 3 (59 positions) | 81 [53, 116] | **17 [12, 32]** | 42 [27, 56] |
| Median swing, depth 3 to 4 (51 positions) | 83 [44, 113] | **17 [13, 36]** | 31 [21, 55] |
| Positions visited to depth 3, typical ratio | 1 | **0.36** | 2.5 |
| Time to depth 3, typical ratio | 1 | 3.7 | 2.5 |
| Root moves reduced by one ply that got a full search at iteration 3 | 58% | 2% | 1% |
| Same move as the engine at depth 3 | – | 19% | 51% |

Ratios are geometric means over positions. Two things follow. The re-search problem disappears without touching the reduction rule, because a reduced score now means the same as a full one. And the rule changes most of the engine's choices, so it has to be judged by games.

| Match, `BROAD1` on both sides, only the leaf differs | Games | Won / drawn / lost | Score (95% interval over opening pairs) | Mean depth |
|---|---:|---:|---:|---:|
| Both at depth 2 | 96 | 36 / 35 / 25 | 55.7% [48.0, 63.5] | 2.0 v 2.0 |
| Both at 400 ms a move | 64 | 3 / 14 / 47 | 15.6% [8.8, 22.5] | 1.5 v 2.6 |

Each pair of games started from a tournament position at plies 20 to 60, with colours swapped, and stopped after 100 further plies. The side ahead by 700 on the shared static score, averaged over the last eight plies, got the win. Most games ended that way, so "drawn" mostly means unfinished and close.

An earlier version of the rule left out promotions. It stood at 7 won, 16 drawn and 12 lost at depth 2 when I stopped it to add them. I made no other change to the rule after seeing results.

#### What I would do with this

1. **Keep the one-move-later gap as a standing check** for any change to the leaf, quiescence or evaluator. It needs no games and takes about a minute on 60 positions. A small gap does not prove a leaf is good, since a leaf that always returned zero would have none. It can rule candidates out before the tournament sees them.
2. **Make the threat list cheap.** The median position has 48 open threats. A quiet move changes a median of 3 entries, and 35% of quiet moves change none, yet the prototype rebuilds the whole list. Captures change most of it. At depth 3 it needs to run about four times faster just to match today's time. The same list is what 4.1 and 4.3 ask for, so it could be built once for all three.
3. **Only then test it for strength**, at equal time, as one agent against `BROAD1`.
4. **Leave the reduction rule alone for now.** Forcing even reductions did not shrink the swing, and the leaf rule removes the reason for it.
5. **Later, let the network learn the remainder.** Pins, forks and threats that cannot be parried are what the rule misses. A network that is told whose turn it is, and trained toward searched scores, could supply them.

#### Parked for now, and a simpler option

The owner's decision on 25 December is to keep these ideas in mind and not build them yet. A simpler option is **a flat bonus for the side to move, stored as an evaluator parameter and adjusted over time**. The evaluator has no such parameter today. I estimated its best value from the one-move-later gaps above, without new searches:

| Leaf score | Best flat bonus (95% interval) | Median gap without it | With it | With it, fitted on half the positions and measured on the other half |
|---|---:|---:|---:|---:|
| **Engine today** | −32 [−104, −7] | 147 | 104 | 121 |
| Quiescence two plies deep | +11 [−6, +22] | 40 | 34 | 39 |
| Threats in turn | −6 [−10, +7] | 26 | 25 | 30 |

- **It should start out negative, at about −30.** Chess programs give a bonus, but our leaf already hands the side to move a free capture. Half the median swing between depths points the same way, at −24 to −36.
- **It helps some, not most.** It removes a fifth to a third of the typical gap, because the swing differs in size and direction between positions.
- **It belongs to the leaf method.** Any change to quiescence should trigger a new fit. A fitted value near zero is a sign that the leaf no longer favours either side on average.
- **Apply it to the finished leaf score**, which is what these numbers assume. Inside the static score it would also change how quiescence weighs a capture against standing pat.
- **It has not been tried in games.** The gap can suggest a starting value. The tournament has to decide whether it helps.

**What could defeat it.** Threats on this board may interact too much for the simple rule. The list may not get cheap enough, especially after captures. And a more consistent score may turn out no stronger, which the depth-2 match does not yet rule out.

## 5. Smaller ideas, and where I would not go

- **Is the 1% network better than noise?** [Beal and Smith](https://people.csail.mit.edu/heinz/iccaj_db/node7.html) found that purely random leaf values make chess search stronger with depth, because having more options raises the maximum. So part of what the 1% network adds could be the same effect. To test it, play the 1% network against random noise of the same size. If they score alike, the network is only breaking ties. This is cheap, and it decides how much 4.2 has to build on.
- **An opening reference set.** Section 2.6 shows the same few positions met in most games, at the hardest moment. A few hours of offline search on the first dozen plies would give better reference answers than the tournament searches do, and those could be used to test other changes.
- **Clock use.** The median bank falls from 57 seconds to about 12 by plies 200–300, so spending is already front-loaded. Allocating it by position instead needs a better signal than the ones tested in 4.4.

**Where I would not go next**

- **Neural Monte Carlo search.** One network evaluation per simulation, hundreds of children to rank, and no strong prior to start from. It needs hardware well beyond the stated budget and a policy that does not exist. Revisit it if 4.2 produces one.
- **Larger value networks trained on the same outcomes.** If section 2.3 is right, they will fail for the same reason.
- **Further refinement of ordering near the leaves.** Perfect ordering there would save 2% to 5% of the moves (section 2.1).

## 6. Questions you may not have asked

1. **How much is already decided at ply 50?** The static score at ply 50 predicts the winner with an area under the curve of 0.67. We do not know how high that number could go. To find out, take about 50 positions from ply 50 and play each one 20 times between two copies of the same agent. If most positions give lopsided results, a better evaluator has a lot to gain there. If most split evenly, 0.67 may be near the limit, and evaluation work should target later positions.
2. **Do evaluators fail mostly on positions their own search chooses?** Ordinary validation error has already misled us once: the full-strength network predicted results better than the 1% version and played much worse. A more relevant test is to measure each evaluator's error twice, on positions from its own games and on positions from games between other agents. If the gap between the two tracks rating better than ordinary error does, it could be used to choose networks before spending tournament games on them.
3. **Do our reductions and pruning cost more than the ply they buy?** Compare the normal depth-3 search with a depth-2 search that has no reductions or pruning, and score both sets of moves with the longer reference from section 4.4. If the plain depth-2 choices are as good, the shortcuts are too aggressive.
4. **Do piece prices depend on search depth?** Prices were fitted on games between agents that see three or four plies. A Hook Mover may be worth 1,624 partly because opponents cannot see far enough to trap it. Refit the prices on longer-time games only and check whether the range capturers move relative to the rest. If they do, prices need refitting after each large search improvement.
5. **Could tournament games end sooner?** In these 240 games I tested stopping once both players had agreed on the same leader for 20 consecutive plies. With a 2,000-point threshold, 128 games end early and 29% of thinking time is saved, but 6 games get the wrong winner and 3 draws are lost. With 3,000 points, 68 games end early, 12% is saved and 3 get the wrong winner.
6. **When two agents disagree about a position, which one is right?** Every game record holds both players' static scores. Take the positions where they differ most, see which side the result favoured, and group them by the pieces on the board. That would show which piece prices are most likely wrong, using games we already have.

## 7. If the target becomes 15+5

Moving from 1+1 to 15+5 gives roughly five times the increment and fifteen times the bank. Each extra ply currently costs a factor of five to eight, so that buys about one ply, perhaps a little more. I measured nothing at 15+5. These are expectations from the results above.

- **Selective search (4.1) should keep its advantage.** Its time saving was about the same at depths 3 and 4, and it still won at one second a move. Nothing here shows the advantage growing. Moves it wrongly leaves out may cost more against a deeper opponent.
- **Memory (4.6) gains little.** A longer search makes what is left over from the last turn a smaller share.
- **Comparable scores (4.9) matter about as much as now.** One more ply flips the odd–even swing instead of removing it, and depths 3 and 4 still differ by a median of 83 points today.
- **Uneven effort (4.4) probably gains.** There is more time to move from easy positions to hard ones, if we find a signal that tells them apart.
- **Royal danger (4.7) keeps its value.** The main search sees one ply further. The warning signs come dozens of plies before that.
- **Learned judgement (4.2) can use a larger network**, at the root and near it.

## 8. Method and limits

**Engine and games.** Experiments used a scratch copy of the engine at `d082f9e` with counters and switches added, built in release mode and run on a 4-core cloud machine. That code is not in the repository. The [handoff note](../../research/selective-search.md) gives the simplest rule as a short patch. The games are the 240 recent 1+1 games (slots 17204–17445) among the 247 in the [game corpus](../search_review_20261224/corpus/README.md). The search agent was `BROAD1` with the Wide Balanced 1% network unless a table says otherwise. Per-position results are in [`evidence/`](evidence/).

| File in `evidence/` | Supports |
|---|---|
| `tree-depth3.csv`, `tree-depth4.csv`, `ordering-waste-depth3.csv`, `ordering-waste-depth4.csv` | 2.1 |
| `quiet-equivalence.csv` | 2.2 |
| `residual-scale.csv` | 2.3 |
| `opening.csv` | 2.6 |
| `royal-danger.csv` | 2.7 |
| `leaf-consistency.csv`, `score-swing.csv`, `offset-between-moves.csv`, `threat-list-changes.csv` | 4.9. `score-swing.csv` also holds the all-minus-two reduction and the per-position offset |
| `convergence.csv` | 2.8 and 4.4. The oracle in 4.4 picks a depth from 1 to 4 for each position to minimise total loss for a given total time. The file also shows the swing in 2.4, with means of −22, +38, −40 and +55, because this run had the static bound from 4.1 switched on |
| `mini-matches.csv` | 2.8, 4.1 (`sel_*`, `pick_*`), 4.6 (`keep_*`) and 4.9 (`turn_*`) |
| `frontier-bound.csv`, `network-cost.csv` | The static bound in 4.1 |
| `selective-search.csv`, `move-kinds.csv` | 4.1 |
| `quiet-choice.csv`, `first-30-rule.csv`, `shared-replies.csv` | 4.1, choosing the moves to keep |
| `leaf-versus-deep.csv` | 4.3 |
| `pair-additivity.csv` | 4.5 |

The remaining game statistics can be recomputed from the game corpus. The scores after every quiet move, the turn-to-turn comparison in 4.6, and in 4.1 the learned ranking, the cached threat scores and the history-table counts are summarised here but not stored.

**Positions.** The tree, bound, residual and convergence experiments share 60 positions drawn from different games and stages. The slower "every quiet move" experiment used 30 of them. I stopped one that ran far too long and dropped one with a mate score, which leaves 28. Two of the 60 are missing from the residual-scale table. In 3 to 6 of the 60, the depth-4 search did not finish within its 30 to 40 seconds, and the partial work is counted. For those experiments the position is the unit, and a few large positions dominate the totals, so I give medians as well.

**Main limits**

- **The engine is its own judge.** "Best move" means best according to a deeper search by the same engine. Where the evaluator is blind, so are these tests. Nothing here measures playing strength in a way that could replace the tournament.
- **Fixed-depth time savings are not Elo.** The static bound in section 4.1 saved 40% of the time and did not measurably change results in 96 fast games.
- **The mini-matches are rough.** They used 100 ms to 1 second a move, started from tournament positions at plies 20 to 60, and were cut off at 120 or 160 plies. A side leading by 700 on the average of both engines' scores was given the win. The later ones used one shared evaluator for this, averaged over the last eight plies, and stopped after 100 plies. No match says anything about long games.
- **The selective search was measured by its own family.** It uses the same evaluator, prices and leaf as the engine it beat, on one agent (`BROAD1`). A gain in self-play against a close relative usually shrinks against varied opponents.
- **"Meets" and "makes" a threat are one-ply notions.** They come from depth-one searches and a cut at 15 points, and the quiet shares come from about 25 sampled quiet moves per position.
- **The signals for useful quiet moves were judged at one or two plies.** Each quiet move was valued by a search one or two plies deep from its position, on 40 and 47 tournament positions with three neighbours each. Useful moves that need longer to show are not counted. These searches do not count a repetition across a pass, because some pieces can step out and back in one move, and the engine otherwise scores that as a draw.
- **The threat rule was tested at shallow depth.** Its equal-depth match was at depth 2 only. The leaf-consistency test uses the engine's own values and prices, so it measures agreement with itself, not truth.
- **Royal danger was found by looking.** I chose the 21-to-61-ply window and the "three or more" cut after seeing the sequences. The contrast with the control games is large, but it should be confirmed on games not used here.
- **The solver follows direct attacks only.** It cannot see wins that begin with a quiet move. "No forced loss" means none of that kind.
- **Self-flattery and rating share the same games**, and many agents are close relatives. The correlation is a lead.
- **Game-record comparisons mix evaluators.** Different agents carry different material tables. The odd–even table judges each agent by its own evaluator to avoid this. The upset and opening counts use one neutral table (v9 prices).
- **Papers were read as abstracts and search extracts.** I could not open most full texts. Quoted results are as those extracts state them, and details of method may matter more than I can tell.

## 9. Sources

Links are given where each source is used. The ones that shaped the argument most:

- **Size of the minimal tree:** [Plaat and colleagues on chess, checkers and Othello](https://arxiv.org/abs/1404.1518v1).
- **Searching only some moves:** [Shannon's two types](https://www.chessprogramming.org/Type_B_Strategy), [Wu's Arimaa thesis](http://arimaa.com/arimaa/papers/DavidWu/djwuthesis.pdf), [tactical move generators in Arimaa](https://icosahedral.net/downloads/djwu2015arimaa.pdf), [threat history](https://talkchess.com/viewtopic.php?p=980580), [sampled MuZero](https://arxiv.org/pdf/2104.06303), [selective search in Amazons](https://bvbvf1.bib-bvb.de/vufind/PrimoRecord/cdi_pascalfrancis_primary_15692268), [realization probability in shogi](https://content.iospress.com/articles/icga-journal/icg25304).
- **One argument for many moves:** [Kaissa's method of analogy](https://link.springer.com/chapter/10.1007/978-1-4612-3796-9_3), [CAPS-II refutation descriptions](https://chessprogrammingwiki.netlify.app/caps), [lambda search](https://content.iospress.com/articles/icga-journal/icg23402), [Connect6 relevance zones](https://ir.lib.nycu.edu.tw/bitstream/11536/32262/1/000295471600004.pdf), [relevance zones for Go](https://ojs.aaai.org/index.php/AAAI/article/view/21278).
- **Maximum over noisy estimates:** [Double Q-learning](https://arxiv.org/abs/1509.06461v1), [the optimizer's curse](https://statmodeling.stat.columbia.edu/2026/07/01/the-optimizers-curse/).
- **Uneven effort:** [Russell and Wefald](https://ijcai.org/proceedings/1989/53), [Korf and Chickering](https://www.microsoft.com/en-us/research/?p=342491), [Cohen-Solal and Cazenave](https://arxiv.org/abs/2012.10700v2).
- **Comparable scores:** [SUPER-SOMA](https://aifactory.co.uk/downloads/SUPER-SOMA.doc), [Plaat on MTD(f)](https://people.csail.mit.edu/plaat/mtdf.html), [Heinz on odd–even instability](https://people.csail.mit.edu/heinz/dt/node54.html), [sums of switches](https://arxiv.org/pdf/1908.08471), [TreeStrap](https://papers.nips.cc/paper/3722-bootstrapping-from-game-tree-search).
- **Large shogi variants:** [H. G. Muller on Inferno](https://talkchess.com/viewtopic.php?p=708477) and [on attack maps at Taikyoku size](https://talkchess.com/viewtopic.php?p=833059).
- **Learning from comparisons and small data:** [comparison training](https://arxiv.org/pdf/1801.07411), [Coulom's Go patterns](https://www.remi-coulom.fr/Amsterdam2007/icgaj.pdf).
- **Endgame danger:** [proof-number search for tsume shogi](https://content.iospress.com/articles/icga-journal/icg24405), [dual lambda search](https://www.springerprofessional.de/dual-lambda-search-and-shogi-endgames/1276038).
- **Splitting and planning:** [decomposition search](https://ijcai.org/proceedings/1999/83), [portfolio search in StarCraft](https://www.cs.mun.ca/~dchurchill/publications/pdf/combat13.pdf).
