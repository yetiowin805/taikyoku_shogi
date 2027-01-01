# First policy v7 tournament results

**1 January 2027, 23:20:32 UTC · 22,820 completed tournament games · 872 agents in one component.** This is a pre-#399 snapshot. All supplement games used the same custom engine (`bbbb8e0d` prefix). The speedup was deployed later. No new engine, model weights or tournament settings are included here.

The supplement adds **131 complete records and 99,538 plies** to the earlier kits, with events, move scores, search depths, iteration timings and clocks. It covers every additional completed game involving policy v5.1, v6 or v7. Of those, 125 involved v7. Seven earlier v7 games are in the [first snapshot](../README.md), so read both for a complete v7 record. Each matchup keeps its existing split. New matchups follow the original hash rule. The supplement has 99 study games, 31 holdout games and one example.

All 23 v7 agents appear across 132 games (65 completed pairs and two single legs). Connectivity scheduled 74 of the games and fast coverage scheduled 58. The scheduler reacts to results. A few very weak or very strong opponents can dominate a small sample.

## What can we infer?

**Q is the most interesting signal to check independently.** Records below are wins, draws and losses from the first group's perspective. Each game has one vote. The comparisons overlap.

- Within v7, agents with Q went **14–3–4** against agents without Q (73.8% of points). EQ contributed 11–2–3 and Q without E contributed 3–1–1. Only two reversed pairs directly compare S12EQ with S12E on the same base. FERTM Ready swept (22799–22800), while BEDT Light split (22771–22772, across the two snapshots).
- Against the three v6 Early controls, EQ went **11–0–1**, Q alone 5–0–1, E alone 2–2–4 and neither flag 14–6–12. Overall v7 scored 32–8–18. These groups vary in evaluation, source model and opponent mix. The results give little reason to credit E alone.
- Beyond those controls, v7 went **3–1–0 against the established ReadyS12** and 12–0–0 against the much weaker 256_v7_S1_C. The four ReadyS12 games carry most of the evidence against established strong opposition. The winning margin in Elo is poorly constrained.
- Of the 58 v7 internal games, Black won 19, drew 9 and lost 30. Use both colors when replaying a decision or comparing variants. This sample cannot establish a general White advantage.

The three v6 Early controls joined alongside v7. Treat their games separately from games against established v6 opponents. The fitted ratings use all tournament games, both clocks and a common Black adjustment. A single strongly connected component allows a fit but says little about precision across a sparse set of opponents. These are end-of-sample ratings. Using them to predict these same outcomes would leak future information.

Q filters unsafe promotions in quiescence. E allows early stops in ready-capture evaluation. Neither is the evaluation credit for a ready promotion. The [offline combination study](../../combinations_20270101/README.md) found a gain from Q on top of the combination, with many games adjudicated. These live games use adaptive pairing, different bases, other simultaneous changes and a clock. For a controlled comparison, restore Lab390 and Lab390Q or FERTM_Ready_S12 and FERTM_Ready_S12Q on identical boards. The [leaf speedup](../../leaf_tests_20270101/README.md) also changes the cost tradeoff for E. Group any later timed games by engine digest.

## Four examples for diagnosis

These are the first two reversed pairs against `pol6_FERTM_ReadyS12`. We chose them after seeing the results. Exclude both matchups from any new blind evaluation, even if the deterministic split lists one as holdout. Array plies below start at 1. The recorded evaluation is Black-positive. A terminal score reports the searcher's conclusion, which can be wrong.

- **22815 · S12EQ as Black, win in 819.** Black loses its King at 128. A Chariot Soldier moves to (34,9) at 375 and promotes at 797. The Shitennou takes the King at 815 and is recaptured. Black promotes a Lion Dog at 817 and takes the Crown Prince at 819. Investigate what White could have prevented before 815. A short rollout from 375 would miss the eventual use of the Soldier.
- **22816 · S12EQ as White, win in 576.** Black sweeps twice with a Great General and loses it at 80. White's Great General makes 20 moves from 82 through 148 and removes 99 opposing pieces. Follow its starting-square ID to distinguish it from other Generals. Compare the value of keeping a retreat available with the immediate capture count. The [piece-context study](../../piece_context_20270101/README.md) found a strong density effect, yet paying a blanket premium for it scored poorly.
- **22841 · S12L3 as Black, draw in 225.** Black took the Crown Prince at 35. During White's Flying Crocodile raid, Black steers a Chariot Soldier toward promotion at 191 and 195, promotes at 197 and eventually repeats checks. Look for White's last affordable way to stop the promotion or escape the checks. A material-only target could reward White's raid.
- **22842 · S12L3 as White, win in 82.** White takes the Crown Prince at 18. Black's Flying General clears file 1 at 73 and leaves it at 77. White steps onto that file at 78. Black's score goes from favorable at 77 to terminal against it at 79. White promotes at 80 and takes the King at 82. Compare alternatives before the file opens and after the threat is visible. The final move alone tells us little about how the attack was set up.

The v7 player in the first pair used Q. The one in the second did not. Both involved Shitennou tactics. Slots 22841 and 22842 retain the holdout label for compatibility, but are now disclosed. The records cannot establish whether Q found the moves, saved time or had no effect. At the same root, record the candidate list, surviving search depth and reply before attributing a decision to a feature.

## Reproduce offline

Keep this folder beside the [original reader and model assets](../README.md). From the repository root run

```sh
cd benchmarks/policy_seven_20270101
(cd update && sha256sum -c SHA256SUMS)
python3 preliminary.py --traces
python3 kit.py --update index > /tmp/v7-update.json
python3 kit.py --update replay 22842 > /tmp/22842.json
python3 kit.py --update events 22842 > /tmp/22842-events.json
python3 kit.py --update panel study > /tmp/v7-update-panel.jsonl
```

The flag reads the supplement alone. Without it, the original CLI still reads the first snapshot. In Python use `kit.update.index()`, `kit.update.games()`, `kit.update.events()` and `kit.update.panel("study")`. Use `kit.settings(include_update=True)` to include the additional model. The summary in `preliminary.py` combines both snapshots and counts each completed game once, including finished legs whose reverse game is pending. It reads the experiment flags from the model settings.

To restore the exact entrant, follow the [original network instructions](../README.md) and run `python3 kit.py --update model pol7_BED_Ready_Lab390Q "$work/6Cm.nnue" "$work"`. This reuses the original Lab390 checkpoint and changes only its name, weight seed and safe-promotions flag. The old `--safe` option creates a different offline name and seed.
