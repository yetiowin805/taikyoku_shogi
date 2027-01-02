# Learning from the differences between moves of one board

2 January 2027, lab build on revision `597ab9d`. It follows up the last recommendation of [piece_context](../piece_context_20270101/README.md).

## Short answer

**It works at depth 2 and fades at one second. Do not enter it.** A correction learned this way scored 58.4% ± 1.9 at equal depth 2, but
only **52.3% ± 2.1** at one second a move on holdout starts. The table learned from *later* scores kept its gain there
([59.7% ± 3.3](../neural_evaluator_20270102/README.md)), so that is the target to keep. The two matches used different starts.

- **Cheap data.** Half a core-hour of depth 2 searches on 6,089 recorded boards gave a correction that scored **58.4% ± 1.9** at equal depth 2.
  The same labeling time spent on later scores in self-play, the target of the neural evaluator study, gave 53.0% ± 2.2. That study's full table, from
  about 14 times the data, scored 57.0% ± 1.9 on the same starts.
- **It fades.** The labels look only two plies further than the score, plus captures. A search that is already about 4.8 plies deep finds most of that by itself. This is my reading, not a
  separate test.
- **It stops early.** A second round, labeled by the improved agent, scored 50.0% ± 1.5 against the first. On top of the study's full table the
  correction scored 52.6% ± 1.8 against that table. It is not a learning cycle of its own.

## The idea

Training on "who stood better later" mostly teaches who was already ahead. Two moves from one board share everything except what the moves
change, so their difference leaves only that. And one board gives about eleven labels instead of one.

For each of 6,089 boards from study games, at plies 20 to 480:

1. Search to depth 2 and take the best four root moves, then every fourth of the next 28.
2. After each move, note our static score and our own depth 2 search score.
3. The label is search minus static, less the board's median. Differences above 400 points are dropped, because those are tactics.
4. A ridge regression on the pieces each move took away and put down gives a value for each kind of piece and square, early and late. Values are
   built from coarse parts (price class and rank) to fine ones (kind and 6 by 6 region).

On unseen games it explains 20% of these differences, with a slope of 1.04. The typical correction to a move is 36 points.

## Results

Same 100 study starts in the first five rows, both colors, games stopped after 300 plies. Errors are over pairs.

| Agent | Against | Limit | Pairs | Score | Royals captured |
| --- | --- | --- | --- | --- | --- |
| **Move differences** | parent | depth 2 | 100 | **58.4% ± 1.9** | 12 to 9 |
| The same, differences up to 200 points only | parent | depth 2 | 100 | 56.7% ± 1.8 | 17 to 11 |
| Later scores, equal labeling cost | parent | depth 2 | 100 | 53.0% ± 2.2 | 12 to 12 |
| Later scores, all data (R2L) | parent | depth 2 | 100 | 57.0% ± 1.9 | 20 to 9 |
| R2L plus move differences | R2L | depth 2 | 100 | 52.6% ± 1.8 | 11 to 12 |
| Move differences, second round | first round | depth 2 | 150 | 50.0% ± 1.5 | 16 to 6 |
| Move differences, holdout starts | parent | 1 s a move | 60 | **52.3% ± 2.1** | 5 to 4 |

The parent is `pol7_FERTM_Ready_S12Q_Shared`, which scores original and promoted copies alike and plays level with `pol7_FERTM_Ready_S12Q`.
On the same starts the first row beats the third by 5.4 ± 2.8 points. "Later scores" averages our depth 2 search scores 4, 8, 16 and 32 plies later in self-play.
For the equal-cost row I took 7% of those games, 13,544 boards, and the best of three training lengths by test fit.

**Most games ended on a material lead and few on a captured royal.** A table trained on search scores may be good at winning material in particular.

## What it learned

Mostly caution with what has just moved. Great Generals lose 45 to 106 points early in the game and Tengu 46 to 139. Flying Generals
gain about 100 at home and lose up to 34 far forward, and Bishop Generals go from +24 to −75. So the search finds that advanced pieces get taken, and the table
passes that on to the leaves.

For Great Generals this is the opposite of their average worth. Removing a Great General costs *more* than its price, by about 100 points ([piece_context](../piece_context_20270101/README.md)),
yet at depth 2 the score plays better when it values one less. Worth and the best price for choosing moves are different things.

## Recommendation

- **Development:** nothing to enter. Enter the table learned from later scores instead (#411).
- **Learning:** keep later scores as the target. Judge every new target at one second as well as at depth 2, since a depth 2 gain alone did not carry over.
- **Cheap test left, low priority:** label the moves with a depth 3 or 4 search on about 3,000 boards. If that correction beats its parent by 55% or more at one second, the
  idea is alive, and it uses a tenth of the data. At 52% or less, drop it. Another possible use is as an extra term next to later scores.

## Limits

- One parent, one family of agents. No agents without phase tables can use it.
- Labels look two plies past the move. They cannot teach plans.
- All starts are level middlegames (ply 50 to 240) from recorded games.

## Reproduce

`lab.patch` applies to `597ab9d` and includes the neural evaluator study's table code. Set up the work directory as in
[piece_context](../piece_context_20270101/README.md), then:

```sh
$CTX siblings boards.jobs games.tsv 4 > labels.jsonl     # jobs: {"slot", "ply", "a": agent, "depth": 2}
python3 differences.py check labels.jsonl
python3 differences.py fit labels.jsonl shared_early.f32 shared_late.f32 OUT
```

The tables themselves are not stored. `fit` on `results/labels.jsonl.xz` rebuilds the tested ones bit for bit. The file holds the slot and ply of every board. `labels_round2` and `labels_on_r2l` are those of the two follow-ups.
`match_*.csv` has every game with slot and ply; read them with `../piece_context_20270101/checks.py scores FILES`.
