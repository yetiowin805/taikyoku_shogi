# Does a different search spend the next second better?

Use the [shared kit](README.md). The strongest policy agents still do alpha–beta search. They tell us that a learned move ranking can help. They tell us little about the best way to use it.

**Decision to make.** Is it worth building a separate MCTS-like line, can its best idea be used inside alpha–beta, or does ordinary search still use the time better?

## Evidence worth challenging

- [The previous tree experiment, §5.4](../policy_value_architectures_20261228/README.md) reached much further along some lines. Its score against the capped search went from 60% at 100 ms to 34% at 1,600 ms. Backing up the best line helped compared with averaging. A fixed shortlist is one possible explanation for the poor scaling. A misleading leaf value or weak opposing replies could look similar.
- [The later alpha–beta study](../search_control_study_20261230/README.md) attributed about 2 of 32 points of average loss to a move missing at the root on Full60H. The larger opportunity appeared below the root. Test whether that still holds on the stronger controls. The older judge was a deeper search with its own biases.
- [The giveaway report](../eval_next_steps_20261230/README.md) found that a forced recapture can hide an unresolved threat. It also warns that real sacrifices can be lost. A deeper principal variation is a poor measure if the decisive defence was never tried.

## Suggested discriminating experiment

Use the study panel for diagnosis, then lock the comparison before opening the holdout. Start with one matched parent such as Reply20H_NQF and keep the same legal move generator, policy, evaluation, quiescence, clocks and draw rules. Try the cheapest comparison that separates these explanations. Alternatives are welcome.

1. **Candidate starvation.** Follow a fixed list and a list that can widen as a node receives more visits. Protect forcing replies and all legal evasions. Log when a late entrant refutes the best line. Separate missed root moves from missed replies further down. A useful control simply spends the same extra time on a wider conventional search.
2. **Misallocation.** One inexpensive alternative is to use a few shallow searches to discard weak root choices in rounds, then spend the remaining time verifying the finalists. Compare against a best-first tree that revisits uncertain internal nodes. Let the opponent find the strongest reply. Track whether time spent revisiting an earlier conclusion actually changes it.
3. **Leaf error.** Give the strongest apparent lines a common tactical check, with a larger reply set and a fixed additional budget. If this reverses both methods equally, look into value or quiescence. If it selectively fixes the tree, try charging the verification to its clock.

For each disagreement, pool both choices and the move played. Re-search all from the same board under a common budget and allow a fresh opposing reply. Flag unstable verdicts when a second search disagrees. Preserve full paths and promotion choices. Handle last-royal safety, repetition and the no-progress clock. The archive has no live transposition tables.

A useful first result compares a short and a long budget bracketing a one-second move on the same positions. Report wall time including feature generation, effective widths at both players' nodes, disagreement rate, change under verification, and bad misses. Check a promising difference in a small color-reversed match from unseen starts if resources allow. Distinguish material adjudications from natural outcomes. Nothing here requires a GPU or a self-play service.

**What would change the decision?** If a tree improves with time and rescues moves the best conventional baseline still misses, show where and why. If ordinary verification recovers the same gains, give us that smaller change. If neither does, identify the bottleneck with one game and a counterexample.

[Earlier prototype](../../research/policy_value_lab/README.md) · [Search trace formats](../search_control_20261229/README.md) · [Original MCTS questions](../../research/neural-mcts.md)
