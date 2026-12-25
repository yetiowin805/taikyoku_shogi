# Complete games and the material breakthrough

The [offline lab](../lab/README.md) lets you follow alternative moves. This snapshot connects its **16 source games** to their actual outcomes and includes a separate, outcome-independent sample of **240 recent games**. Nine games belong to both sets. The [archive](games.columns.jsonl.xz) contains **247 distinct games**, 293,986 recorded actions and 103 players in 9.4 MB.

## Read the games

Use Python 3.10+ from this directory. To export a single full record, run `python3 read_games.py 17341 > slot17341.json`. To work one game at a time, use the [reader](read_games.py).

```python
from read_games import iter_games

for game in iter_games(recent_only=True):
    black, white = (game[color]["model"] for color in ("black", "white"))
    target = {"BlackWins": 1, "WhiteWins": 0, "Draw": 0.5}[game["result"]]
    for action, (move, clock) in enumerate(zip(game["moves"], game["stats"]["clock"]["moves"], strict=True), 1):
        case_id = f"{game['slot']}-{action}"
        # Both scores and target use Black's perspective, including on White's turn.
        gap = move["eval"] - move["static_eval"]
        elapsed_ms = clock["elapsed_ms"]
```

- **For outcome analysis**, start with `recent_only=True`. These are the 240 highest completed slot IDs at the cutoff, spanning 17204–17445. Black won 112, White won 104 and 24 were draws. All used 60 seconds plus one second per move. The scheduler selected the matchups. Hundreds of decisions in a game share one outcome. Give each game appropriate weight and keep both colors of an opening pair together when splitting data.
- **For the lab**, use `iter_games()` and filter on `game["lab"]`. Join [cases.json](../lab/cases.json) using the one-based action index above. The board before action 211 follows 210 records. The engine's `move_number` can differ. The lab deliberately includes large gaps and swings, so this subset will exaggerate their frequency.
- **Fields.** The XZ stream contains one JSON object per line. The reader expands the two column-oriented move lists into ordinary v2 records. Each has the start, seed, full moves, result, agent IDs in `black.model` and `white.model`, and clock statistics. Moves retain exact route data, static and searched scores, nodes, completed depth, optional selected depth and iteration timings in microseconds. Clock entries give elapsed and remaining milliseconds. Model IDs replace machine paths. Other host and build metadata were omitted.
- **Ratings.** [Standings](ratings.csv) cover all 618 agents in the coordinator's combined fit on 17,359 completed games as of 24 December 2026, 23:46 UTC. The records in that file cover both time controls. These are retrospective ratings that include the outcomes in this sample. Using them as pregame features leaks information. See [snapshot metadata](snapshot.json) for the file digest and counts.

## How the breakthrough happened

**First we turned down the network.** Six strong v6/v7 configurations kept the inherited material table and search while we scaled the additive NNUE residual. We tried 75% and 50%, then 25% and 10%, then 1% and zero. Zero bypasses the network. Two parents shared a search recipe, leaving five distinct zero controls. The 1% setting was a deliberately small test of whether retaining a little positional guidance helped. It was never established as an optimum.

The [standings](ratings.csv) give these median fitted ratings, rounded to the nearest point. Select the six original agents with `v75_parent=1` and group generation `v7.5` by its final suffix.

| Residual retained | Full parents | P75 | P50 | P25 | P10 | P01 | P00 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Agents | 6 | 6 | 6 | 6 | 6 | 6 | 5 |
| Median rating | 1175 | 1066 | 1220 | 1229 | 1319 | 1502 | 1471 |

**Then we refit material to game outcomes.** On 20 December we froze 15,348 corrected-rules games through slot 15424. Up to 14 landmarks per game from ply 12 to 2000 gave 174,871 observations before splitting. A regularized logistic fit used signed piece counts, with a Black intercept and a positive calibration slope by landmark. Targets were wins, draws and losses scored 1, ½ and 0. Evaluation gave each game equal weight across its available positions. The training labels came directly from results.

Keeping opening seeds and unordered matchups separate left 9,316 fit games, 2,367 development games, 1,456 earlier slow games and 634 fresh fast games, with 1,575 excluded. The [original leaderboard](material-study.tsv) compares 100 candidates with the old table. Only 22 candidates reached the reserved comparisons. Empty cells are untested. Wide Balanced gave four times the relative training weight to positions where major counts differed by at most one. Its fresh-game mean squared error was **0.1630**, down from **0.1784** for the recalibrated inherited table. That measures outcome prediction under the policies that generated those games. It cannot tell us the causal value of a particular trade.

**How much came from each change?** The Ao family gives an unusually useful comparison. These agents share the same search defaults. P00 and the original Wide Balanced control differ only in piece values. The two P01 agents use the same scaled network.

| Ao search | No network | 1% residual |
|---|---:|---:|
| Inherited material | 1330 | 1602 |
| v8 Wide Balanced | 1690 | 1793 |

The original full-strength Ao residual scored **1132** on this rating scale. Keeping its material table and shrinking the residual to 1% corresponds to **+470 points**. Changing material at 1% corresponds to a further **+191**. At zero the material gap was **+360**. These are differences between fitted ratings with unequal opponents and sample sizes. The order of comparison matters. Changing piece values can also move captures across search thresholds. A clean allocation of the gain to evaluation, ordering or pruning is unavailable.

The [head-to-head counts](comparisons.csv) provide a separate check. P01 went **9–2–5** against P00 in 1+1, including **7–2–3** when matching the entire ID before the percentage suffix. The eight original network-free v8 agents together went **16–1–15** against v7.5. The 15 initial v8 P01 transfers went **37–2–9** against v7.5, but those transfers used just five selected tables. Selection and schedule differences make that a poor estimate of the marginal value of 1%. Rows give A's wins, draws and losses against B in all explicitly timed 1+1 games through the snapshot involving a full parent, v7.5 or v8. Original v8 IDs have neither a Q threshold suffix nor a P01 suffix. Initial P01 transfers lack a Q threshold suffix.

## How to treat earlier notes

There is **no established list of recurring errors for the current leaders**. The [November review questions](../../../research/archive/FUTURE_NOTES.md#recurring-game-review-conversion-and-tactical-awareness-2026-11-13) came from v6 search games. Their references to last-royal conversion, trapped pieces and jumping attacks are hypotheses. Start from the current games and look for counterexamples too. Even when agents disagree and the game has a clear result, later play can overturn an earlier advantage. Conversely, agreement among profiles sharing the same network or tactical prices may reflect a shared blind spot.
