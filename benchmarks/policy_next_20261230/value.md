# What should the next evaluator learn?

Use the [shared kit](README.md). The leading policies share the 6CmW10 evaluation with the conventional v10 parent. This gives us a way to vary the search while holding the evaluator fixed. Their agreement is weak evidence that a value is correct.

**Decision to make.** Is the best next investment correcting a few piece prices, changing the residual network, a small tactical feature, or improving the search? What evidence would justify a larger training run?

## What we know

- [The material work](../../research/material-outcomes.md) describes the main confound. Losing a piece during a good attack can make its absence predict a win. Lowering its price might then encourage a useless sacrifice. [Perturbation games](../piece_prices_20261226/README.md) gave different answers at 15 and 100 ms. A fit to game outcomes needs a second test in positions where the price can change a decision.
- The 6CmW10 parent has explicit material and advancement terms plus a 10% NNUE residual. [The latest report](../eval_next_steps_20261230/README.md) suggests fading that residual toward 2% as material leaves. The empirical test there used a different search and many adjudicated games. A phase-dependent rescaling is a cheap baseline for a new network.
- [The earlier feature study](../policy_value_architectures_20261228/details.md) found that five expensive exchange inputs drove much of the apparent benefit. At four plies the cheap inputs explained 14% of material change and all 26 explained 28%. Exact two-ply work at every leaf might cost more strength than it adds. Those percentages measure a short-term proxy.
- The ongoing 50k training estimates move preferences. The labels do not supply independently verified values for whole positions. Do not use all siblings as independent observations of the eventual result.

## Questions that could change what we build

1. **Does a bias persist when the tactics settle?** Split transient mistakes from differences that survive several exchanges of moves and a stronger reply search. Compare the same positions under v10, a policy parent and a v3 control. Distinguish who searched each turn. An apparent disagreement between adjacent turns can just be the move played. Look for errors in both directions, including positions where the weaker material side has genuine compensation.
2. **Can a small correction survive different styles?** Compare the original prices, a regularized change to a few well-supported pieces and a cheap phase-dependent residual. Start by changing only the evaluation, keeping move ordering, capture thresholds and pruning prices fixed. Then measure the effect of coupling them again. Separate openings, developed positions and sparse boards using pieces remaining as well as turns. A frequently sacrificed opening piece and an earned promotion deserve different controls.
3. **Is there signal left for a new network?** Compare against the strongest cheap baseline on unseen matchups. A shallow residual model is enough to test the idea first. Ask whether it can distinguish safe advancement, access to promotion squares, piece mobility or exposed royals without learning the player's identity. A useful model should change close choices for good reasons at a cost the search can afford.

Use the 108 study games for exploration. The [93 holdout positions](README.md#data-and-split) come from only 36 games. Keep a matchup together, estimate uncertainty at least by game, and disclose when one opponent drives an effect. Repeated positions and easy conversions should not dominate. Do not train on final ratings, future evaluations or clock fields that reveal the result. If using outcomes, account for side and opponent strength with training-only estimates. If using a deeper teacher, also show where that teacher was wrong or unstable.

Show a trade, quiet move or sacrifice on which two methods disagree. Test the alternatives against the same set of replies. Report held-out outcome calibration or choice quality separately from runtime and match score. If evidence is too thin, specify the smallest new data collection that distinguishes the competing explanations. Do not launch a full retrain.

[Promotion study](../../research/promotion-walks.md) · [Strategic discovery](../../research/strategic-discovery.md) · [Value lab](../../research/policy_value_lab/README.md)
