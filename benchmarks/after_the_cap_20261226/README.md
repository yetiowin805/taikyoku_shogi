# After the quiet cap: where time goes and what to try next

**In progress.** The write-up follows once the remaining scratch matches finish.
This folder holds the measurements taken so far.

All searches use the `BROAD1` agent from the
[position lab](../search_review_20261224/lab/README.md) in an instrumented
scratch copy of the engine based on `d082f9e`. The production engine is unchanged.
"30 quiet moves per list" is the rule from the
[trial note](../../research/selective-search.md).

- [node-costs.csv](evidence/node-costs.csv): 60 positions, one second each.
  Nodes, moves listed, moves played, and time spent listing and ordering moves,
  by plies left.
- [one-second-searches.csv](evidence/one-second-searches.csv): the same searches.
  Depth completed, and time spent in the iteration that did not finish.
- [fixed-depth.csv](evidence/fixed-depth.csv): 30 positions searched to depth
  three with the cap alone and with three cheaper ways to handle the last ply.
