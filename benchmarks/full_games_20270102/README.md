# Do offline gains hold in full games?

2 January 2027 · 96 games at 60 s + 1 s, all played to their natural end · engine `a907388`

**Yes.** `pol7_FERTM_Ready_S12` scored **66.7% ± 4.3** against `pol6_FERTM_ReadyS12` over 48 color-reversed pairs: 57 wins, 14 draws, 25 losses. That is about
+120 Elo, with a 95% range of about +57 to +192. Offline, the same three additions had scored 63.2% ± 3.5 at 300 ms on phase tables, and 70.7% ± 3.3 at one second on another parent.

**Stopping early did not inflate the gain.** Stopped at 1,000 plies or a clear lead, these same games say 65.4%. Stopped at 500 plies they say only 57.5%.

**Later studies do not need natural endings, but 500 plies is too short for a final answer.** Use the 1,000-ply rule to confirm. It saves 28% of the plies.

`±` is one standard error over pairs.

## The match

The new agent adds ready promotions, 200 points for a Chariot Soldier against a last royal, and the front line credit. Everything else except the evaluation seed is equal, and neither has safe promotions.

| Starts | Pairs | Full game | 500-ply rule | 1,000-ply rule | 500 − full | 1,000 − full |
|---|---:|---:|---:|---:|---:|---:|
| **All** | 48 | **66.7% ± 4.3** | 57.5% ± 3.5 | 65.4% ± 4.0 | **−9.1 ± 2.6** | **−1.3 ± 1.3** |
| Openings | 24 | 64.6% ± 6.4 | 51.2% ± 4.9 | 61.4% ± 6.2 | −13.4 ± 3.9 | −3.2 ± 1.5 |
| Holdout positions | 24 | 68.8% ± 5.9 | 63.8% ± 4.8 | 69.5% ± 5.0 | −4.9 ± 3.3 | +0.7 ± 2.0 |

- **500-ply rule:** stop at 500 plies, or when one side's estimated winning chance stays above about 92% for eight turns. Earlier matches at 300 ms or less used it.
- **1,000-ply rule:** the same with 1,000 plies and about 98%. The earlier one-second matches used it.
- A stopped game scores the leader's estimated winning chance, from material and 500 points for a spare royal.

Mean plies played: 709 in full, 509 under the 1,000-ply rule, 308 under the 500-ply rule. The new agent searched slightly less deep, 5.95 plies against 6.16, so speed does not explain the gain.

## Why the short rule says too little here

The new agent is not ahead early. It trailed by 224 points on average at ply 100 and was level at ply 300. In the 53 games that lasted past ply 500 it went from 147 points behind at ply 100
to 688 ahead at ply 500, though that spread is wide (± 382). In the 28 games stopped by the 500-ply limit the rule gave it 54%, and it really scored 73%.

A likely reason is that ready promotions and the soldier price pay off late, and a count of material does not see them coming. I did not test that.

**So a short rule can be right about leaders and still wrong about an agent.** Over 407 recorded tournament games between v6 and v7 agents it gave the leader at a settled lead 93.9%, and the leader
really scored 93.6%. At the 500-ply limit it gave 72.6% against a real 75.0% ± 3.6. Nothing there warns of the 9-point gap above.

## What about the weak tournament result?

The tournament had v7 without safe promotions at 51% ± 6 against v6 over its first 21 pairings. **Early stopping cannot explain that gap.** Those are full games, and applying the rules to them gives 53% ± 5 and 52% ± 5.
More games then moved it to 61% ± 5 over 37.

**The pairings explain at least part of it.** They mix different evaluation families, and this exact pair has never met there. Ten pairings set a v7 agent with all three additions against a v6 agent of the same family
(`FERTM_Ready`), though some also differ in Shitennou or soldier pricing or early stops. They average 80% ± 9 (feed batch `1798863124`, slots 22841, 22901, 22903, 22975, 22979, 22981, 22995, 23001, 23009 and 23011). I picked that subset after seeing the tournament's results, so treat it as support and not as a test.

## Recommendations for later studies

1. **Screen** with the 500-ply rule, from middle-game positions. Do not use it from the opening, and do not drop an idea that acts late on its result alone.
2. **Confirm** with the 1,000-ply rule at one second or the tournament clock.
3. **Play to the end** only when draws or conversion are the question. This cost 5.4 hours on four cores for 96 games.

## Limits

- **One pair of agents.** The size of the 500-ply gap belongs to these additions. Others could be overstated instead.
- **Siblings, not the field.** A gain against a parent often shrinks against other agents.
- **Openings repeat.** Eight of the 48 pairs use the standard opening. The games part within the first 52 moves but are less independent than the error suggests. Without them the score is 64.4% ± 4.7.
- **Speed.** A native build without profile guidance, four games at once on a 2.6 GHz Xeon. The tournament machine differs.
- **Holdout positions** come from games other studies may also have used. Slots 22815, 22816, 22841 and 22842 and their matchups are left out.
- **A restart.** A file error stopped the first attempt after eight minutes. I discarded all of it and began again with the same list. I then looked at results while the match ran, but its length was fixed before the first game.

## Reproduce

`python3 results.py` prints every number of the match and of the 407 recorded games from `games.csv` and `live.csv`. `games.jsonl.xz` has all 96 games with scores, depths and clocks. `slot` and `ply` give each start.

To replay, apply `lab.patch` at `a907388` and build with `RUSTFLAGS="-C target-cpu=native" cargo build --release --locked --bin full_game`. Then, with the public `6Cm.nnue`:

```sh
python3 benchmarks/full_games_20270102/plan.py 6Cm.nnue WORK && cd WORK && mkdir games
full_game play jobs.jsonl games 4 600      # 600 = minutes after which no new game starts
full_game trace jobs.jsonl games models/pol7_FERTM_Ready_S12.json > trace.csv
python3 .../results.py build . games trace.csv
```

`live.py` prepares the tournament games for the same trace. Timed searches will not repeat exactly.
