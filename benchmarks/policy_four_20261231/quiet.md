# 4 · Which quiet moves deserve search time?

[Shared kit](README.md). Look for a general way to recover important preparations and preventive moves. A specialized Great General or royal feature is useful as a diagnostic, but seek evidence on other pieces too.

## Where to look

Read the [search control investigation](../search_control_study_20261230/README.md), [tree comparison](../tree_search_20261231/README.md) and [giveaway experiments](../eval_next_steps_20261230/README.md). The low-ranked refutations in the tree report came from a different search. Test whether the current alpha–beta players have the same problem.

Trace a candidate through [policy selection](../../src/search/policy_v1.rs), [features](../../src/search/policy_v1/features.rs), [frontier filtering](../../src/search/policy_v3.rs) and [search](../../src/search.rs). Reply20H treats opponent replies differently from our own continuations. ExactDeep reranks at most 30 below the root in the exact stage. Other protected moves and filters matter. Don't infer the final searched set from this number. Ranks 2 and 3 are useful matched controls for deep versus root-only reranking.

```sh
python3 "$kit/cases.py" setup study > "$work/setup.jsonl"
python3 "$kit/kit.py" panel study > "$work/ordinary.jsonl"
```

The setup screen finds 6,290 surviving, non-promoting moves with no removals where the same UID takes ≥5 enemies in one move within 12 plies. The `following` triples are [ply, enemies, friendlies]. Checks can qualify. One attack can produce several rows. Future captures select examples, never training inputs. This screen misses preventive moves, sacrifices, partner-piece threats and quieter wins. Sample the ordinary panel too, including candidates that failed to make the played line.

- 21545, White 152 before the sweeps at 154 and 156. What would the defender have to recognize one move earlier?
- 21558, Black 169 and 171 after promoting at 167. How many quiet moves deep is the useful signal?
- 21592, before White 870 and Black 871. The [royal brief](royals.md) describes a mate score disappearing at greater depth. Check the same root move and its best defense before assuming a search bug.

## Decision

Separate an ungenerated move, a move dropped by policy, a reduced or pruned continuation, an incomplete iteration and an evaluation error. Which accounts for the most recoverable loss at equal time? Check both players' replies with a broader or different judge. Try selective quiet extensions, a threat gate or policy training if justified. If proposing training, identify where to mine hard negatives and valuable omitted replies. Compare ordinary positions at the same wall time so a slower search cannot win by construction. Include costs, frequency and an example of where the idea fails.
