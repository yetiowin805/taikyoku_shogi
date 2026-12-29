# Policy v2 research handoff

**What should a learned policy do with the next millisecond of search?** In Ultimate Shogi, the 36×36 board can offer hundreds of legal moves while a tournament search often completes only a few plies. A good shortlist might buy an extra reply. A bad one can remove the only defense. We want to understand which tradeoffs actually improve play and whether stronger search can in turn teach a better policy.

Please bring an independent view. Use the evidence here to rank a few promising directions, including any the current experiments missed. For each, explain the mechanism, the cheapest observation that could disprove it, and the likely cost at tournament speed. Separate what the games establish from what would need a controlled match. Analogies to other engines are welcome where the branching factor, tactical risks and computing budget make them relevant.

## Start here, offline

Run from this directory with Python 3.10 or newer. Only the last command needs NumPy. The files are a frozen sample from 28 December 2026. No server, training run or evaluator download is needed.

```sh
python3 explore.py matches
python3 explore.py measure
python3 explore.py replay 19774 > /tmp/slot19774.json
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 python3 explore.py rescore
```

- **matches** groups results by search recipe on a shared parent and separately counts games against other generations. Records below are wins–draws–losses for the named side.
- **measure** asks how much score the teacher gives up if restricted to the best candidate in a shortlist of size 1, 10, 20 or 30. Each position contributes equally, with loss capped at 400 engine points. Lower is better.
- **replay** expands one of the 12 complete games below into JSON. Inspect the played moves, scores, clocks and search statistics.
- **rescore** recomputes the three networks and two cascades. The saved and recomputed top-ten sets agreed on all 48 positions for all five methods here. Ties or float rounding may affect comparisons. This checks candidate scores before the engine adds its search safeguards.

## What we know from live play

[Matches and snapshot ratings](matches.json) cover all 187 completed policy_v1 games when the tournament had 19,783 results (20:14:35 Pacific). All were 1+1. There are 93 complete pairs and one first leg. Of the games, 70 came from connectivity and 117 from coverage. Only two used a light opening shuffle. Selection depended on earlier results and coverage needs. Ratings are fitted at the cutoff, including the games being studied. They are useful context for opponent strength, especially limited for new agents.

**The strongest internal signal is selective search.** Group Top10H, Top10R and Top10X together. Against the five other recipes on the same parent they scored **30–4–12 (69.6%)**. The split was 16–3–5 on 6CmW10, 8–0–4 on AoW10 and 6–1–3 on 6CmP03. Removing Exchange and ThreatLMR leaves 17–4–9. Those remaining games were 7–2–3 against Tiny10H, 7–1–4 against Order and 3–1–2 against Quiet30. These are small samples of different matchups. There is little basis for picking H, R or X over the others yet.

In the 46 direct games, Top10 averaged 4.10 completed plies versus 3.58 for the other side. Against Tiny10H alone it averaged **3.82 versus 3.95** and still scored 7–2–3. Depth alone leaves something unexplained. Each side's depth in the file averages actions 21 through the earlier of 320 and ten plies before the end, inclusive. The summary then averages games equally. Different positions, move times and selective trees make this an observational comparison.

**External evidence favors investigating more than one mechanism.** The cohort went **32–2–5** against earlier generations and **6–0–3** against opponents rated at least 2100. Against v10_6CmB_W40_P10, its own 6CmW10 descendants Tiny10H and Order scored 2–0–0 and 3–0–1 respectively, while AoW10 Quiet30 lost twice. The other win was 6CmW10 Quiet30 against v8x5_6CmB_P03. None of the three Top10 recipes faced a 2100+ external opponent in this sample. The nine games cover just two external opponents.

Use the game as the unit for outcomes and keep reverse colors together for holdouts. The ratings include only the 24 entrants and their 14 external opponents. The game field `pair` identifies the first slot. An agent can appear in both sides of a grouped internal report. Cross-parent internal games are in the file and excluded from the same-parent comparison.

## What actually changed in v1

The [cohort builder](../../deploy/policy_v1_agents.py) crosses eight recipes with three unchanged parent evaluations. The short names map to 6CmW10 = v10_6CmB_W40_P10, AoW10 = v10_AoShiL_W40_P10 and 6CmP03 = v8x5_6CmB_P03. All parents share the same trained policy weights where applicable. See the [parent builder](../../deploy/v10_agents.py), [policy selection](../../src/search/policy_v1.rs), [features](../../src/search/policy_v1/features.rs), [network](../../src/search/policy_v1/net.rs) and [search integration](../../src/search.rs).

- **Order** ranks all candidates with fast, reranks its best 30 with full and leaves the rest available.
- **Top10H** keeps ten from that cascade plus up to ten quiet backups chosen with killers and history. **Top10R** changes late move reductions too, protecting the first five and limiting later reductions to one ply. **Top10X** instead supplements the ten with exchange choices and quiet killers.
- **Tiny10H** uses a single tiny scorer across the moves with H-style backups. **Quiet30** gives 30 places to tiny-ranked quiet moves in addition to captures, loud promotions and killers.
- **Exchange** orders by an exchange heuristic. **ThreatLMR** reduces predicted defenses one ply less. Neither uses a network.

Learned selection starts at depth three, the two heuristic variants at depth two. The root can keep its initial selection across deeper iterations. The engine also has exceptions for checks, the incumbent, transposition moves and royal captures, plus filters for risky captures. Read the code before treating a recipe name as an exact move count. A log of the played move does not reveal every reply considered or discarded.

## What taught the networks

The teacher was the earlier **v8x_wide_balanced_S3Ao_P01_BROAD1**. A shared teacher makes comparisons across parents easier, but its preferences can persist in all three networks. The labels are selective search scores. A winning game alone cannot establish that its quiet moves were good.

1. [Training prefixes](training-split.json) lists 4,030 positions from 168 slots in the [earlier game corpus](../search_review_20261224/corpus/README.md). A prefix counts actions already applied. Score 3,308,457 legal moves with one remaining ply after the candidate, then refine 273,987 with two remaining plies. These nominal horizons allow quiescence and search extensions. Refinement used the union of the best 40, a heuristic 30, the played move and eight random draws (seed 3).
2. Cap unrefined scores at the best refined score minus 150. Clip values to ±20,000. For each training position take the top 32 and sample up to 64 others. Add the log of the tail population divided by its sample size to sampled tail logits on both sides. Fit cross-entropy to a softmax of score divided by 40. This deliberately shifts training mass toward the chosen shortlist. Inspect the effect of that censoring before recycling the labels.
3. Train each model separately with seed 0 for 20 epochs, 24 positions per batch, AdamW, OneCycle peak learning rate 0.0015, weight decay 0.02 and gradient norm cap 1.

`networks.json.xz` contains the three trained exports. Each move supplies 49 dense values, three piece IDs (mover before and after, target) and two square IDs. Standardize the dense values, concatenate 24 coordinates per piece and 12 per square, then apply a 145 → 32 → 32 → 1 MLP with ReLU hidden layers. Full widens the first hidden layer to 128. Fast zeros dense columns 42 and 48 before standardization. Embedding tables are 2048 × 24 and 1296 × 12. The [reader](explore.py) shows array layout. The large private position evaluators are omitted, so exact tournament searches need additional assets.

## A small lab for testing ideas

`positions.jsonl.xz` holds **41,432 legal moves across 48 positions**, each from a separate earlier game. No slot overlaps the training prefixes. The reverse game may have been used, and this set was consulted during development. Reserve fresh pairs for any final claim. In particular, these examples predate policy_v1. They cannot measure how well the policy handles positions it creates itself.

Each record gives `slot`, `prefix`, and parallel arrays `moves`, `features` and `values`. The last gives the mover's search score with two plies remaining after each candidate. Selective search and bounded windows can leave inferior alternatives with inexact scores. Treat the ranking as evidence about that teacher. The `rank` arrays hold up to 30 zero-based move indices. Lowercase `order` is the old ordering baseline. The tournament agent Order uses the learned cascade.

The mean capped top-ten loss was 189.6 for order, 124.2 for hand, 79.0 for fast, 50.4 for tiny and 49.9 for full. Reranking the best 30 fast moves with full (learn30) gave 62.2. Widening that first pass to 100 (learn100) gave 44.0. This measures which moves survive, without charging time for scoring them. Three positions explain a large part of the difference. Find them with this snippet in the package directory.

```python
from explore import positions, loss

for p in positions():
    a, b = (loss(p, p["rank"][k][:10]) for k in ("learn30", "learn100"))
    if a - b > 100:
        print(p["slot"], p["prefix"], a, b)
```

Expected results are 17237 after 81 actions (193 → 61), 17343 after 288 (343 → 0) and 17373 after 786 (209 → 21). Check the opposite tail, too. The apparent edge over scoring everything with full could reflect noise or a useful difference in what the two models favor.

## Recent games to inspect

`games.columns.jsonl.xz` contains six deliberately selected pairs. Use `replays()` in [explore.py](explore.py) to iterate over them. Move and clock columns expand to rows. The records retain the starting position, seed, moves, results, model names, raw and searched evaluations, completed depths, node counts and clocks. Scores here are Black-relative. Treat extreme mate scores as search claims. Game IDs are normalized, and private paths, build metadata, timestamps and per-iteration timings are omitted. There are no full search trees.

- **19711–12** compare Top10X and Top10H on 6CmW10. **19739–40** compare Tiny10H and Order on the same parent. Look for differences in the moves that force a response.
- **19727–28** pair AoW10 Quiet30 with v10_6CmB_W40_P10. The parent differs, so a failure here cannot be attributed to the quiet cap alone. Inspect the Longbow Soldier fork around plies 85–89 in 19727 before focusing on the final attack.
- **19741–42** and **19759–60** show Tiny10H and Order respectively sweeping their own 6CmW10 parent. Compare the shared opening of 19741 and 19759, then the much later decisions by White in the reverse games. Does a supposed opening explanation cover both colors?
- **19773–74** are Order's split against the same parent with a light shuffle. In 19774, inspect White's Vice General sweep at ply 88 and Black's Lion Hawk reply capturing the Hook Mover. White's assessment moved from +280 for Black to +1,846 two plies later. The replay alone cannot distinguish overlooking the reply from misjudging what follows it.

## Questions worth challenging

1. **Can search teach a better policy than the one guiding it?** V1 learns from a single older player. Try to identify moves the teacher rarely examines deeply but a newer search or a competing policy would nominate. How would you distinguish a genuine discovery from a move that looks good because its refutation was pruned? Consider independent challengers, deliberately wider searches on disagreements, and recording discarded replies. Define a held-out comparison that could detect self-reinforcing blind spots.
2. **Where does selection earn its keep?** Separate ordering, pruning and reduction effects. Which positions reward spending extra time on the first pass, keeping a cheap second opinion, or expanding a shortlist when the best line looks unstable? Account for scoring cost, incomplete iterations and tactical misses at equal wall time. Consider whether the opponent's reply deserves different treatment from the root.
3. **What generalizes?** Separate the teacher, evaluation parent, recipe and opponent pool. Can one compact policy transfer across parents and phases? What evidence would justify a value head, different move representation, or a different search algorithm? An idea that helps alpha-beta first and could later guide tree search is particularly useful.

Use the existing CPU budget as the baseline. Flag ideas needing new collection, GPU training or extra inference time separately. This is a research brief. No purchases, training jobs or tournament changes are requested.

## Earlier work and its limits

The [architecture study](../policy_value_architectures_20261228/README.md) compared several approaches, including fixed-node and timed matches. Its 4,029 training positions and 240-position evaluation belong to that earlier run. Keep them separate from the v1 figures here. See also the [original experimental details](https://github.com/yetiowin805/taikyoku_shogi/blob/ed0e8ed3598ea28b930b6b418b7f71d44295f1ca/benchmarks/policy_value_architectures_20261228/details.md) and [scratch lab](https://github.com/yetiowin805/taikyoku_shogi/tree/ed0e8ed3598ea28b930b6b418b7f71d44295f1ca/research/policy_value_lab). For live feature semantics follow the engine at `af8ff49`, including the side-to-move evaluation in feature 36. The scratch lab is historical.

The [offline search lab](../search_review_20261224/lab/README.md) provides earlier replay tools and a public S3Ao evaluator. [Selective search](../../research/selective-search.md) and [neural tree search](../../research/neural-mcts.md) give context for alternatives. The original training labels for millions of moves and the complete v1 training pipeline are outside this package.
