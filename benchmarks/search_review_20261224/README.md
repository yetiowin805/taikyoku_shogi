# What should a shallow search spend its depth on?

**Ultimate Shogi · Lessons from chess and shogi engines · 24 December 2026**

[Full games, ratings and the material study](corpus/README.md) · [Explore 79 saved decisions with nine agents](lab/README.md) · [Inspect the tournament evidence](evidence/README.md)

Imagine a range capture that wins material and clears a lane. There are 600 legal replies. Five look natural. One ugly retreat, on the far side of the board, opens a line that makes the whole combination lose.

A search that sees the retreat at depth three can be much stronger here than one that reaches depth six along all five natural replies. A second position could have exactly the same number of moves, but the answer might hinge on whether an apparently innocuous redeployment pays off ten moves later. Enumerating more immediate replies will do very little for that decision.

**I think our largest opportunities lie in distinguishing these two situations.** On a 36×36 board, discovering the relevant moves, finding a decisive objection, and judging the position where calculation stops are three different skills. A single scalar evaluation has been doing a remarkable amount of work for all three.

### Where the most promise lies

- **The best fit for our current resources** is to treat alpha–beta as a way to find cheap refutations, with a separate way of recognizing moves worth investigating in the first place. This connects move ordering, selective depth, reusing knowledge and our unusually broad tactical horizons.
- **The most interesting change in search philosophy** is best-first minimax. It offers some of the flexibility that makes MCTS attractive while keeping the assumption that the opponent will find the one move that hurts us most.
- **The strongest case for machine learning** is a policy that recognizes promising moves and replies, alongside a value function that knows some of its own blind spots. The failure of a large positional correction to earn its keep in our games says surprisingly little about the potential of either idea.
- **The most game-specific opportunity** is a better definition of when a position is quiet. A tactical exchange can remain unresolved after the action has moved to another square, or even another part of the board.

These are overlapping ways of thinking about search. The report distinguishes evidence from our games, mechanisms found in other engines, and judgments about how well they transfer. There are no projected Elo gains.

[Timing by game](evidence/games.json) · [Matchup records](evidence/matchups.json) · [Interruption analysis](evidence/interruptions.json)

## 1. What depth four really buys us

I looked at [96 completed 1+1 games](evidence/games.json) involving 35 agents from v8, v8x, v8x2, v8x3 and v9, all running the same production executable with the latest line-occupancy speedup. In the first 300 plies, **90.7% of decisions finished at exactly depth three or four**, 5.2% below three and 4.1% at five or deeper. Across entire games, 19.5% reached five or deeper. Both intuitions about our depth are reasonable. The late game makes the aggregate look a lot better.

| Recorded ply | Timed decisions | Finished depth 5+ | Decisions with an interrupted iteration | Time inside unfinished iterations |
|---|---:|---:|---:|---:|
| 1–100 | 9,348 | 3.6% | 5.3% | 15.8% |
| 101–300 | 17,906 | 4.4% | 20.1% | 35.4% |
| 301–800 | 38,465 | 11.8% | 29.8% | 42.0% |
| 801 onward | 44,512 | 35.5% | 25.6% | 37.1% |

The median early decision used 188,270 recorded nodes, with the middle half between about 121,000 and 353,000. The [November v7 investigation](evidence/v7-depth-study.txt) found 432–1,325 legal routes, with a median of 691.5, on 48 selected earlier positions. Those are different samples. The comparison illustrates the scale of the problem. Even two full layers of 692 choices each would contain almost 479,000 leaves. Regular and quiescence nodes also have different costs. A uniform four-ply search is nowhere near what an agent with this budget is doing.

### Nominal depth hides an important asymmetry

Take an ordinary quiet move placed 13th at the root, with no special protection. At depth four, three plies remain after that move. Our usual two-ply late-move reduction leaves **one normal reply** in its first search. At depth three it leaves **zero**. Selective tactical search can still follow, and a promising result earns a full retry. The catch is that a move whose point appears only after the reply and follow-up can fail to earn the retry. [Our root reductions](../../src/search.rs#L2240-L2289) · [Verification](../../src/search.rs#L2342-L2429) · [Interior reductions](../../src/search.rs#L3190-L3255)

So a substantial part of our practical search power comes from *which moves the engine believes before it has searched them*. A stronger initial guess buys depth for the right move. A poor guess can make one type of maneuver almost invisible, even as average depth improves.

This also explains why a chess strength estimate for “Stockfish at depth four” would tell us very little. The effective depth of forcing lines, the quality of the first few moves, the information at the leaves and the number of plausible alternatives all differ. Even inside the same engine, two depth-four decisions can involve quite different reasoning.

### Why years of trial and error matter

Stockfish played [roughly a billion testing games in one reported year](https://stockfishchess.org/blog/2022/stockfish-15/). Its [testing framework](https://official-stockfish.github.io/docs/fishtest-wiki/Creating-my-first-test.html) lets developers retain incremental gains that our tournament could scarcely resolve individually. Across years, the interactions matter. Better ordering makes more aggressive reductions viable. That buys more depth, which improves information available to the next iteration. A better evaluator also changes which shortcuts are safe.

The encouraging part is that much of this reasoning is visible in the code. The dangerous part is that the constants encode the behavior of the rest of Stockfish. A powerful pruning rule on a system with reliable warning signals can look like an almost arbitrary willingness to miss moves on ours.

## 2. Search as the discovery of refutations

Suppose we already have a continuation worth +300. To choose a different first move, we need good reason to think it survives the opponent’s best response. To discard it, **one credible reply leaving us at +100 is enough**. Finding the opponent’s absolute best move might take a great deal longer and change nothing.

That creates two distinct prediction problems.

- **At the root**, which moves might prove strongest if given enough attention?
- **Inside a rival line**, which response will most cheaply demonstrate that this line fails?

A middling but obvious refutation can be more useful for the second question than a brilliant difficult one. If one response succeeds half the time and another succeeds slightly more often but costs ten times as much to establish, their ideal ordering can differ from their ranking by playing strength. Pure move imitation misses this distinction.

[Stockfish](https://github.com/official-stockfish/Stockfish/blob/master/src/movepick.cpp#L517-L577) and [YaneuraOu](https://github.com/yaneurao/YaneuraOu/blob/master/source/movepick.cpp#L34-L47) stage the work. A remembered move can be tried before the engine constructs and scores the remaining alternatives. Good captures, promising quiets and less attractive moves occupy different places. [Ethereal](https://github.com/AndyGrant/Ethereal/blob/master/src/movepicker.c#L100-L210) and [Arasan](https://www.arasanchess.org/programr.shtml) also make room for particular replies that have already refuted related lines.

**Why this could be disproportionately valuable here.** On some nodes the engine can know exactly which move it wants to try first and still pay most of the cost of preparing hundreds of alternatives. [Our ordinary interior search](../../src/search.rs#L3094-L3138) generates captures and most quiets, orders them, and then promotes a remembered move within its batch. A remembered quiet two-leg route can wait until the second batch, where its position in the list can also count against its depth.

There are two potential gains here. One is avoiding work on irrelevant moves. The other is avoiding accidental skepticism toward moves that happen to be expensive to generate. The second matters even if generating the whole list were nearly free.

This idea has limits. At low depth the engine may have seen few useful transpositions, and many positions genuinely require a broad search. Our [stored move hint](../../src/search.rs#L576-L638) also omits the intermediate route. On this board, checking that a move is the intended legal move can itself be significant work. The case for **lazy generation** is stronger than the case for blindly enlarging the transposition table.

## 3. Search as a form of online learning

Stockfish’s move picker uses [threats, checks, capture history, quiet history and recent move sequences](https://github.com/official-stockfish/Stockfish/blob/master/src/movepick.cpp#L417-L490). It also lets that evidence affect [how far a move is searched and when it is reconsidered](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp#L1300-L1389). A useful way to think about this is as a small prediction system updated continuously by the search itself.

There are three different levels of memory.

**The same position.** A transposition table can remember a strong move or a bound established by a previous search. Exact matches are precise and increasingly sparse as positions diverge.

**A related sequence.** A particular retreat may repeatedly refute attempts to exploit an exposed piece even when something else has changed. Countermove and continuation history generalize across positions. A board with distant, partly independent fights is a particularly interesting setting for this.

**A persistent relationship.** A defender may be overloaded or a route unsafe over many actual turns. Two positions need not share the same board hash, or even the same preceding move, for that fact to remain useful. [Stockfish ages its main history](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp#L420-L428). Our [search context starts with fresh history](../../src/search.rs#L471-L516), and [table storage reuse](../../src/search/table.rs#L162-L188) does not preserve its previous search scores.

The strongest argument for longer-lived memory in Ultimate Shogi is the coexistence of many distant local problems. The strongest argument against it is that a single clearance can change several of those problems at once. The right notion of similarity may depend on which lanes and defenders remain intact.

There is also an important distinction between remembering **where to look** and remembering **what the answer was**. A previously strong reply can be useful to investigate even when an earlier score has become unsafe. Repetition and no-progress state matter here. [Pikafish’s explicit guard near its own draw limit](https://github.com/official-pikafish/Pikafish/blob/master/src/search.cpp#L788-L807) illustrates why board identity alone can be insufficient. Memory that guides attention carries less risk than memory allowed to end a search.

## 4. How a move earns more depth

### Likelihood of play

An older shogi idea may be more suggestive for us than some recent Stockfish refinements. [Tsuruoka, Yokoyama and Chikayama’s realization-probability search](https://www.nactem.ac.uk/tsuruoka/papers/icga02.pdf#page=3) estimated how likely a sequence was to occur. Moves such as checks, recaptures, escapes and promotions belonged to categories whose frequency could be learned from professional games. A line of nearly forced moves could continue a long way while a chain of unlikely choices quickly exhausted its budget.

For our game the appealing part is **variable depth based on the nature of the decision**. A position with 700 legal moves but nearly compulsory recapture has much more in common with a narrow tactical puzzle than with a position containing 700 equally plausible plans. Counting both as one ply hides that distinction.

We lack a corpus of expert human games. Our own moves are shaped by earlier search policies, material prices and opening habits. A model trained to predict those moves could learn that the agent usually snipes a turning slider in the opening, without learning whether declining the exchange is good. There is a circularity problem whenever a move must already be popular in order to receive enough search to become popular.

### Consequence of being wrong

The most likely move and the most important move to investigate can be opposites. An implausible sacrifice might be the only defense to an apparently winning attack. The cost of missing it is the entire value of the line. In a quiet position with ten interchangeable improving moves, confusing the first and seventh may cost almost nothing.

This is where I think a second concept belongs alongside likelihood. **How much could learning the truth about this move change our decision?** A promising line with one poorly examined weakness, a challenger whose reduced result is inconclusive, and a move that changes the safety of several major pieces can all have high information value. None has to be the current favorite.

The [November analysis](evidence/v7-depth-study.txt) illustrates the distinction. Depth three changed the depth-two choice on 26 of 48 selected positions. Of the 22 new winners that had won neither earlier iteration, **19 were quiet moves**. Seventeen were quiet moves by a different piece from both earlier winners. A separate reviewer preferred the deeper choice in only six of ten sampled disagreements. More thought often changed the answer. How often it improved the answer remains much less certain.

### The special problem of a shallow search

Stockfish can reduce a move by several plies and still give it a substantial search. Here, the difference between seeing zero, one or two replies is often the difference between static judgment, detecting a threat and understanding its answer. The [history-based protection we already have](../../src/search/experiments.rs#L246-L255) helps moves that have previously earned support. A previously unseen maneuver often has little evidence in either direction.

That makes **ignorance versus negative evidence** one of the most important distinctions in our search. A move that has repeatedly failed in similar positions and one that has never been seriously examined can currently receive much the same treatment. This matters for quiet defenses and redeployments as much as spectacular tactics.

## 5. Quiescence as the boundary between calculation and judgment

Quiescence (q) asks whether the evaluator can sensibly judge the current position. In a mostly material-based engine, it is easy to see why stopping immediately after the first half of an exchange is dangerous. The subtler question is what qualifies as the *same exchange*.

### Square, piece, or threat?

In chess, repeatedly examining captures onto a contested square is often informative. [Stockfish qsearch](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp#L1640-L1702) treats the previous landing square and checks specially when deciding whether a capture can be ignored. Its move picker also uses static exchange evaluation to distinguish attractive captures from dubious ones.

In Ultimate Shogi a range capture can take the piece in question while landing elsewhere. It can remove friendly pieces, eliminate the very defender that seemed to cover the landing, or create a new attack beyond the current scene. Two captures of the same victim may leave quite different boards. Conversely, five superficially different moves can all be attempts to exploit essentially the same weakness.

This suggests a hierarchy of increasingly general notions of tactical continuity.

- **Same square** captures a straightforward exchange cheaply.
- **Same victim** includes a sweep that passes through that square and lands somewhere else. Our [RetD and RetX trials](../../src/search/v8x3.rs#L28-L100) already distinguish these ideas.
- **Same unresolved threat** survives a forcing interruption. The last move can be a distraction while a completely different piece is still trapped.
- **Same tactical consequence** groups alternatives by what they actually settle, such as whether a defender remains available, a line stays open or a royal can escape.

The wider concepts explain more tactics but are harder to recognize cheaply. A search that treats every attacked piece as unfinished business on a board with hundreds of pieces may never consider a position quiet.

[Slot 7773 at ply 44](../../research/archive/FUTURE_NOTES.md#quiescence-can-stop-one-move-before-a-major-recapture) remains a particularly good illustration. The ordinary search saw the Lion Dog recapture. The continuation then included a Vice General sweep and promotion, and ended before the new Great General could be taken. The apparent mistake at the beginning of the line arose from where calculation stopped later. In slot 10358 around plies 1135–1139, the suspected Great General diversion and threatened Tengu illustrate the harder two-target version. That interpretation is still a hypothesis.

### Tactical breadth and tactical depth are different kinds of insurance

One protects against looking at the wrong answer. The other protects against stopping in the middle of the right answer. Their relative value depends on the shape of the remaining uncertainty.

Our [default path-aware budget](../../src/search.rs#L86-L93) ordinarily makes room for two non-exempt captures on the first q ply. [Candidate ordering](../../src/search/candidates.rs#L28-L121) puts gross tactical gain, with optional history, ahead of a later key that accounts for friendly losses. There are separate filters, exceptions and additional [eligibility and quota rules](../../src/search.rs#L3794-L3894). Thus a small change in ranking can determine which tactical realities the engine gets to see.

Imagine a 600-point sweep costing 450 points of friendly material and a clean 400-point capture, both otherwise eligible. Gross gain prefers the sweep. Immediate net gain prefers the clean capture. Either preference can be wrong if the sweep also removes a crucial obstruction. A third possibility is that the most useful pair of continuations comprises **two independent ways our evaluation might be wrong**. That idea gives tactical diversity value even at constant search width.

The [BROAD1 configuration](../../deploy/v8_experiments.py#L29-L61) is interesting in exactly this light. It removes a restrictive large-destination filter while shortening configured q depth to one. It also removes an associated entry trigger, and ordinary non-principal leaves already had a [one-ply cap](../../src/search.rs#L3403-L3411). So the results do not mean “all captures are good” or “a second tactical ply is useless.” They are consistent with a position where seeing a greater variety of immediate replies often matters more than extending the same exchange. They are also consistent with savings elsewhere in the search.

### An important limit of local exchange arithmetic

The [quiescence futility test](../../src/search/candidates.rs#L69-L90) compares the score we need with the static evaluation plus estimated tactical gain. That reasoning is particularly attractive when the evaluator is additive. With a [v9 strategic model](../../training/v9/README.md#L13-L24), the same capture can change several other pieces’ marginal values through phase, density or composition, while the tactical prices stay fixed.

This creates a subtle connection between evaluation progress and search. An evaluator may better understand why a trade is good, yet the search may become less likely to show it that trade if the shortcut that decides eligibility still assumes the old arithmetic. Conversely, loosening every bound for fear of this mismatch can consume the depth gained elsewhere. The meaningful quantity is how reliable the shortcut is *in the positions where it decides to stop*.

## 6. The assumptions that let an engine stop

Many impressive Stockfish optimizations are ways to reach a useful bound without answering the entire position. Their value depends on the reliability of the evidence.

**Passing as a lower bound.** If a side could give away a turn and still be doing well, it probably has a satisfactory real move. On a huge board with many waiting moves this assumption can be unusually plausible. Yet our [ordinary null search](../../src/search.rs#L2991-L3051) at remaining depths two and three reaches a static evaluation after the pass. It can cut off the branch before a legal reply or even quiescence is examined. The shortcut therefore assumes that the static score after passing is trustworthy. The sheer abundance of waiting moves supports the first assumption much more than the second.

**A threatened landing as evidence against a sacrifice.** [Our hanging-capture logic](../../src/search.rs#L795-L844) already treats ordinary takes and clearing moves differently. A geometric attack on a square, a legal capture on that square and a profitable capture are three different facts. A pinned or overloaded defender illustrates the gap. The cost of establishing all three for every move would be severe. Getting the distinction right matters most where the search is about to discard the move entirely.

**A bad early score as evidence against the tail.** [Stockfish can skip remaining quiet moves](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp#L1164-L1219), and its [null-move eligibility](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp#L1016-L1060) depends on several contextual signals. Our concern about categorical skips is legitimate. Competitive engines make them too. The transferable idea is how much evidence is available before abandoning a branch, and how often the engine can recover when that evidence is wrong.

The appealing long-term relationship is that **better ordering supports more selectivity**. With a reliable ranking, the low-priority tail really is a less promising population. With arbitrary ties or a move generator that places a whole class of moves late, aggressive pruning can turn a representational convenience into a strategic blind spot.

## 7. A middle ground between alpha–beta and MCTS

Search algorithms differ along several dimensions that are easy to conflate. **Where does the next unit of computation go? How are conflicting continuations combined? What information survives when computation stops?** Changing one of these choices does not require changing all three.

### Best-first minimax

[Korf and Chickering’s Othello work](https://cdn.aaai.org/AAAI/1994/AAAI94-210.pdf#page=1) is a particularly relevant precedent. In best-first minimax, the leaf currently determining the root’s value receives further attention. Its updated value can make a different line critical, redirecting the search. Their hybrid with alpha–beta was especially interesting in Othello. That result establishes a precedent in another game, not a prediction about ours.

Consider two rival plans. The favorite rests on a brittle material win and the alternative on a stable position. Looking deeper at the favorite uncovers a defense. Suddenly the alternative is the one whose weaknesses matter. There is no conceptual need to finish another full layer over every legal move before the search can switch focus.

This is my favorite more radical idea for Ultimate Shogi. It retains **adversarial backup**, meaning one bad reply can sink a line, while allowing unequal attention across the tree. Its weaknesses are real. An initially underestimated move can languish forever. An optimistic evaluator can keep drawing attention to one mirage after another. Retaining a broad tree costs memory, and recomputing discarded branches costs time. Even a method that looks natural at the root may become unaffordable at every internal node.

### Policy-guided Monte Carlo tree search

[Leela Chess Zero’s account of PUCT](https://lczero.org/dev/lc0/search/alphazero/) describes search driven by a policy prior, estimates of the results of explored continuations and visit counts. This gives an attractive form of adaptive investment. A promising plan can receive sustained attention without every unrelated alternative receiving equal depth. [Gumbel AlphaZero](https://openreview.net/pdf?id=bERaNdoegnO) addresses the difficulty of covering root alternatives when the simulation budget is small.

The question for us is how the engine knows which moves deserve those visits. With a strong prior, 700 legal choices might represent a small number of plausible plans. With a weak prior, a search can spend heavily before reaching the one quiet defense. A move’s low probability under ordinary play says little about whether it is the sole refutation of this specific attack.

[Ramanujan, Sabharwal and Selman](https://www.cs.cornell.edu/~raghu/Raghuram_Ramanujan_files/icaps10.pdf) documented shallow tactical traps for older UCT search in chess. Their result concerns that algorithm and setting. Modern neural PUCT can learn strong priors and values. It still has to allocate enough visits for rare defenses to matter. A range-capture invasion with one lifesaving reply is precisely the kind of situation that makes this distinction consequential.

The computing constraint is also qualitative. One conventional alpha–beta node, one neural evaluation, and one tree-search simulation do different amounts of work. A board with hundreds of moves makes retaining all children expensive. Training a policy and value together introduces an additional self-play demand on CPUs already occupied by the tournament. I see more immediate promise in **adaptive investment among alternatives** than in a wholesale commitment to the AlphaZero training system.

### Proof-number search

A forced win has a different logical structure from an uncertain positional advantage. At an attacking choice, one winning continuation suffices. After that choice, every legal defense must fail. [Proof-number methods used in tsume-shogi](https://cdn.aaai.org/ojs/7534/7534-13-11064-1-2-20201228.pdf#page=1) organize search around the estimated work to prove or disprove such a proposition.

This offers another answer to “which branch should be deeper?” The most interesting defense can be the one that makes the entire proof collapse. In our game, last-royal confinement, remote jumping attacks and the exhaustion of mobile defenders sometimes create this structure. A nominally similar check against one of several surviving royals often does not.

[YaneuraOu’s specialized mate detection](https://github.com/yaneurao/YaneuraOu/blob/master/source/engine/yaneuraou-engine/yaneuraou-search.cpp#L4338-L4358), our [existing evasion logic](../../src/search.rs#L733-L792) and [optional root probe](../../src/search.rs#L2123-L2146) already reflect this distinction to different degrees. An incomplete proof means unknown. That makes proof-oriented reasoning most valuable where a decisive finish is genuinely in doubt. Proving a win sooner in a game already dominated for 500 plies says little about playing strength.

## 8. What a neural network could know besides the value of a position

The success of material-centric v7.5 and v8 agents is evidence against a particular balance of positional correction, material and compute. It leaves several very different jobs open to learning.

**A prior over plausible moves.** A model can recognize that a move improves the safety or reach of a major piece without knowing how many points the entire resulting position is worth. It can also identify candidate defenses. The targets for these tasks are local and comparative. Predicting the eventual winner of a 1,500-ply game is a very different burden.

There is a useful cautionary precedent in [Matthew Lai’s Giraffe, section 6](https://arxiv.org/pdf/1509.01549#page=31). The move-probability model learned from internal nodes as well as the search process. Its predictive benefits were appreciably larger when inference cost was excluded. Near the leaves, deciding how to divide the work could take longer than doing it. This matters acutely on our board, where even a cheap calculation multiplied by several hundred candidates becomes large.

**Relationships among pieces.** [Stockfish 18 added explicit threat inputs](https://stockfishchess.org/blog/2026/stockfish-18/). A piece’s identity and square may be an expensive way to infer that it is the last mobile defender of an entry point. Two quite different arrangements can contain the same overloaded defender, blocked clearance, loose attacker or bottleneck. Representing some of those relationships explicitly can make less training data go further.

Ultimate Shogi makes the representation problem harder. A nominal attack may require sacrificing several allies. A turning slider can move a long way and still find a safe landing, yet have little influence through dense blockers. A jumper can make a visibly solid wall porous. A useful representation distinguishes *reach*, *legal access*, *safe access* and *the ability to sustain an attack*. Computing all four exactly at every leaf would itself amount to a valuable part of the search.

**Knowledge of when the evaluator is unreliable.** [Stockfish’s correction history](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp#L1535-L1559) uses patterns in the gap between static and searched scores. For our game there are two distinct possibilities. A recurring error with a direction suggests a correction. Errors of either sign that become large in a particular type of position suggest extra uncertainty. Knowing that the material score is unsafe to prune on can be valuable even if one cannot predict the direction of the error.

This distinction is especially important for the persistent strategic mistakes we have discussed. A shallow search and its evaluator can share the same blind spot for hundreds of plies. Agreement between them then creates false confidence. [Stockfish 19’s use of positions rescored by a strong Leela network](https://stockfishchess.org/blog/2026/stockfish-19/) is an interesting example of separating the source of expensive judgment from the engine that needs to play cheaply. Our limitation is the lack of an independently established teacher, not simply the size of a network.

### Does deeper search necessarily rescue a noisy evaluator?

A useful mental model is that selecting the maximum of hundreds of imperfect estimates can favor the move whose error happens to be most flattering. The opponent’s reply can expose that mistake, but can also introduce a new error. Correlation matters. An entire family of superficially different lines may inherit the same mistaken belief about the safety of a royal or the permanence of a material advantage.

[Classical work on game-tree pathology](https://www.cs.umd.edu/~nau/papers/nau1980pathology.pdf) establishes that deeper minimax can even hurt in constructed settings. We have no evidence of that general pathology here. The practical lesson is narrower. A search can become very efficient at finding positions its own evaluator likes. Whether it has found positions we should like is a separate question. Independent tactical evidence, alternative evaluators and eventual game outcomes each resolve different parts of that uncertainty.

## 9. What an unfinished search knows

This is the main place where the clock changes my view of search architecture. A program may have established that one alternative is better than its old favorite long before it finishes evaluating every other move. That comparison has value even while the identity of the absolute best move remains unsettled.

In the first 300 plies of the recent games, **27.9% of recorded iteration time** went into iterations that did not finish. Interrupted depth-four attempts alone accounted for **19.3%** of all early iteration time. Even in the subset where the mover reported an absolute score of at most 1,000, the unfinished share was 25.6%. That score band is a rough internal filter, not a calibrated definition of equality.

The [October HLF/HLFS study](../../benchmarks/search_generation3_20261030/README.md#L27-L33) found 35.9% unfinished across its nonmate sample. The current whole-game figure is 36.0%. The populations and rules differ. The resemblance suggests a persistent feature of iterative deepening under these conditions.

**The distinction is between an unfinished iteration and an unfinished comparison.** [Stockfish guards against relying on interrupted root results](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp#L510-L541). Our [PartialRoot policy](../../src/search.rs#L2416-L2479) already allows a challenger to displace the old favorite when both have completed, in-window scores from the same depth and attempt. A bound obtained from a reduced probe is weaker evidence. Even a completed comparison is only as reliable as the underlying selective search.

None of the 96 games recorded a move selected from a deeper partial iteration. No v8x ATKHIPR entrant was in that sample. In [those entrants’ own fast games](evidence/interruptions.json), a deeper partial result determined the choice on **908 of 2,265 interrupted early decisions**, or 40.1%. This shows that many unfinished iterations can contain consequential information. It does not show how often acting on that information helped. It also exposes another effect of ordering. A candidate near the front gets more chances to earn a complete comparison before time expires.

There is a genuine clock signal too. When the same player’s immediately preceding turn stopped during depth four, its current depth-four attempt failed to finish 61.1% of the time, versus 11.2% otherwise. Comparing more similar circumstances reduced that difference to 59.1% versus 37.8%. Complexity and clock balance persist from one move to the next. [Ethereal](https://github.com/AndyGrant/Ethereal/blob/master/src/timeman.c#L78-L103) and [Stockfish](https://github.com/official-stockfish/Stockfish/blob/master/src/search.cpp#L547-L577) both consider evidence about the evolving choice when managing time.

For us, the more interesting observation is that **some searches can deliver useful information gradually while others pay off only at the end**. The more often a search is interrupted, the more that distinction matters, even with exactly the same time allocation.

## 10. Which earlier conclusions still hold?

**The October survey’s main diagnosis has aged well.** [The search already had most of the textbook machinery](../../benchmarks/search_survey_20261025/README.md#L5-L21). The remaining uncertainty is about which moves get enough search, which shortcuts conflict with one another and how much valuable evidence is discarded. There are several places where the emphasis has changed.

**The case for more nodes is real, but average depth understates some gains and overstates others.** The [December 19 benchmark](../../benchmarks/search_nps_20261219/README.md#L40-L45) gained 17.6% throughput under a one-second budget. Only two of 40 matched runs finished an extra ply, both repeats of the same case. The [newer line-occupancy work](../../benchmarks/line_occupancy_20261224/README.md) reduced fixed-work CPU time by roughly 26% on a test set that included random network weights. These are useful performance results. Neither implies a particular Elo change. A small saving can allow a single decisive verification to finish, while a big saving can disappear into the next unfinished depth.

**Some promising-looking optimizations have a narrow ceiling.** The [older W512 measurements](../../benchmarks/search_survey_20261025/README.md#L343-L354) attributed only 0.24% of time to q sorting in six instrumented runs, and combined q preparation was approximately flat. The [later small comparison of interior principal variation search (PVS)](../../benchmarks/search_generation3_20261030/README.md#L97-L115) found a median common-depth node ratio of 0.998 over 18 comparisons. The old results are weak evidence against a large, general speed benefit. They say little about the value of changing which two captures survive a quota.

**Several ideas have quietly become partial implementations.** We have selective retry context, history-sensitive reductions, optional partial root, targeted deep recaptures and bounded root probes. Their existence changes the question. For example, after RetX, the interesting distinction is whether tactical continuity follows the last victim or an earlier unresolved threat. After PartialRoot, the interesting distinction is which alternatives get a fair opportunity to supply a completed comparison.

### What the tournament can and cannot tell us

The following are [raw 1+1 results](evidence/matchups.json) in wins–draws–losses, pooled across bases. The last column counts bases with more wins than losses. A game within a family contributes one observation to each entrant. Schedules and opponent strengths differ.

| Search family | W–D–L | Bases above 50% |
|---|---:|---:|
| v8x BROAD1 · broader eligible set, one q ply | 57–10–29 | 4/6, other two level |
| v8x BROAD · same change, two configured q plies | 41–11–32 | 3/6 |
| v8x HANG · change the threshold for rejecting exposed captures | 55–10–28 | 4/6 |
| v8x QH · capture history in quiescence ordering | 42–17–29 | 5/6 |
| v8x RFQH · also inspect replacements for skipped moves | 27–11–34 | 1/6 |
| v8x ATKHI / ATKHIPR · threat protection without / with partial root | 35–8–33 / 39–8–25 | 2/6 / 4/6 |
| v8x2 B1CF / B1HANG / B1NOHR | 35–7–19 / 33–6–19 / 32–8–22 | 4/4 each |
| v8x3 RetX / RetD · recapture anywhere along route / at destination | 25–7–12 / 17–5–14 | 2/3 each |
| v8x3 ShiL / Shi / ShiQ · promotion protection in reductions / both / q only | 20–5–11 / 20–6–10 / 16–6–14 | 3/3, 3/3, 2/3 |
| v8x3 Retry2 / Sweep · restore up to two rejected root captures | 13–5–18 / 15–9–12 | 0/3 / 1/3 |

[Original v8x recipes](../../deploy/v8_experiments.py#L13-L61) · [v8x2 and v9 controls](../../training/v9/entrants.py#L45-L72) · [v8x3 parents](../../deploy/v8_experiments_3.py#L10-L30) · [Trial definitions](../../src/search/v8x3.rs#L1-L139)

BROAD1 scored 7–2–3 against BROAD on the same underlying parents, one color-reversed pair per base. Against QD1, which retains the more restrictive destination rule while also using one q ply, it scored 1–0–1 on just one base. Shorter tactical search has some direct supporting evidence. The independent value of broader admission remains much less clear. RetX versus RetD is 3–1–2. The same-parent ATKHIPR versus ATKHI count is zero despite the difference in their totals.

Across 18 v9 fits, B1 scored 127–20–101, P01 86–23–115 and Mat 75–31–110. In direct games on the same fit, B1 beat Mat 14–3–3, but that changes both the neural residual and search. The cleaner B1 versus P01 comparison is only 2–1–1. Similarly, [some historical trial families share retry-context restoration while others do not](../../src/search/experiments.rs#L62-L89). Reading a family’s label as the isolated cause of its score is especially risky.

## Overall judgment

I put the most weight on **better predictions about moves, more meaningful tactical stopping points, and search that preserves useful comparisons as it goes**. They address frequent decisions at our actual depths and can all coexist with a simple material evaluator. Their shared attraction is that they can improve the *quality* of attention without requiring an order of magnitude more compute.

Best-first minimax and learned policies have the most interesting upside if the current style of search reaches a plateau. One changes which uncertainty gets resolved next. The other changes which possibilities occur to the engine in the first place. Full neural MCTS is a larger commitment because its attraction depends so heavily on the quality and cost of those predictions. Specialized proof search has a narrower but clearer domain wherever one forced continuation dominates everything else.

The most important question to carry forward from Stockfish is why its engine can afford to ignore so much. Much of its strength comes from the information it has accumulated before it decides a branch is uninteresting. **A stronger Ultimate Shogi engine could become more selective overall while becoming considerably harder to fool in the lines that matter.**

## Evidence notes and reproducibility

- **Version.** Repository review pinned to [d082f9e](https://github.com/yetiowin805/taikyoku_shogi/commit/d082f9e218b22802677631d986b967e5c4ba1e1a). The sampled production executable reports the backports of #314 and [#315](../../benchmarks/line_occupancy_20261224/README.md). Its identifier is `b2559432caba72a9fbc5e26763778cf8c6e35fcf81bcda906b8147a77d0e9fcb` for both players in all sampled games. The production build has its own patch history. A matching feature name does not guarantee identical source. External engine links refer to upstream source as reviewed on 24 December 2026. Line numbers on moving branches may drift.
- **Game selection.** On the corrected-rules tournament, take finished slots 17320 through 17416, skipping 17415, which was absent from the sample. All 96 used 60,000 ms plus 1,000 ms. There were 48 unordered opponent matchups and 49 distinct matchup/seed combinations. No game was selected by outcome. This is a narrow scheduler slice. In particular, 60,543 of 110,231 decisions came from v8x. No extrapolation to the whole field or 15+5 is intended.
- **Timing.** For both sides use move number and the recorded completed depth. Sum elapsed microseconds from all [iteration records](../../src/training/README.md#L190-L214). An interruption is a final uncompleted iteration. Divide the unfinished time by all timed iteration time, not by game duration. All 110,231 moves included timings. The early sample has 27,254 decisions, 4,107 interruptions, 10,015.97 of 35,851.15 iteration seconds unfinished, of which 6,914.44 seconds were depth four. The middle 50% of games had early unfinished shares of 21.8–33.6%. The whole sample used 119,480.40 iteration seconds and 119,536.0 recorded move-clock seconds. The small difference between the totals is consistent with setup and work outside the timed iterations. These figures do not measure recoverable speed.
- **[Previous-turn check](evidence/interruptions.json).** Among the first 300 plies, 1,392 of 2,280 depth-four attempts after an interrupted depth-four attempt on that player’s previous turn failed to finish, versus 1,558 of 13,855 otherwise. The first decision for each color belongs to the no-warning group. The adjusted comparison groups observations by unordered opponent pair, recorded move number divided by 100 and rounded down, pre-move bank in five-second bins, and current depth-three iteration time in 50 ms bins. It retains cells containing both groups and weights them by the number of warning decisions. This covers 1,823 of 2,280 warning cases in 873 cells. Interruption rates become **59.1% versus 37.8%**. Splitting unordered matchup names into two groups by the parity of the SHA-256 of the sorted IDs joined by a vertical bar yields unadjusted rates of 60.2% versus 10.8% and 62.0% versus 11.8%. These are exploratory checks on the same data. Sequential positions are correlated.
- **Family results.** I used finished slots up through 17416 excluding 17415 and required an explicit 60,000 ms initial clock in the current 1+1 pool. I scored both perspectives using the tournament result with no rating weights, grouped by entrant family and suffix. Direct comparisons require matching the entire parent portion of the identifier. ATKHIPR telemetry covers 41,409 decisions, 10,153 interruptions and 4,140 deeper selections. Its early subset has 9,961 decisions. Selection means [selected depth exceeded completed depth](../../src/training/game_process.rs#L110-L123). No counterfactual estimate of the win rate follows from that event.
- **Limits.** The workload was a read-only review of source, prior reports and game telemetry. No new game, engine replay, training run or controlled strength test was run. A decisive evaluation swing alone cannot identify which player judged the position correctly.
