# What do our evaluation and search still miss?

1 January 2027 · Offline study at `597ab9d` · Adds one setting, off by default. No agent or tournament setting changes.
Answers direction 1 of [the policy v7 brief](../policy_seven_20270101/BRIEF.md).

**Open lines.** Our score does not know whether a piece can move. Crediting the empty squares in front of light and medium pieces, and Great Generals that
stand further forward, scored **67.3% ± 3.8** at one second a move, over 40 pairs from holdout games. The opponent was the same agent without the
credit: `pol7_FERTM_Ready_S12Q`, which already has every policy_v7 term and safe promotions. Both had equal time.

- **It helps a second family too:** 61.7% ± 2.7 over 40 pairs for `pol7_BEDT_Light_Form` at 300 ms, also from holdout games.
- **Games found it, and fitting would not have.** In recorded games, 110 facts about a board barely predicted where the score went next. Three short
  rounds of games with randomly altered agents pointed to the two credited here.
- **More thinking is not the answer.** Just before our worst surprises, four times the thinking time improved the move by only 16 ± 14 points.

## What to do next

| Priority | What | Why |
|---:|---|---|
| 1 | **Enter `pol7_FERTM_Ready_S12Q` with the setting,** paired with its parent | The exact agent tested. Does the gain hold at 60 s + 1 s? About 100 games separate 120 Elo from nothing |
| 2 | Enter a second family with it, such as BEDT Light | Does it carry over? |
| 3 | Enter one agent with only the open lines (`general_rank` 0) | The Great General part [showed no gain of its own](#are-both-parts-needed) |
| 4 | **Run the screen again from the new agent** | Each round took under an hour on four cores. See [a learning cycle](#a-learning-cycle-that-works-now) |
| 5 | Give a neural evaluator the distance to the first blocker in each direction | Piece-square inputs cannot express open lines |

```sh
python3 deploy/policy_v6_agents.py RUN OUTPUT PARENT --combine open-lines
```

PARENT must be a walk40_p10 agent, as all policy_v5 to v7 agents here are. The builder names its output `pol6_…_Lines` whatever the parent's generation.

**If policy_v7 wins big,** this is the next step on top of it. **If v7 is level or disappoints,** try this on the v6 parents first. I tested it only on agents with
the v7 terms. If 1+1 games do not repeat the gain, suspect these short matches before building more on them.

## The matches

| Change | Parent | Time a move | Starts | Pairs | Score | Elo (95%) | Last royals taken, lost |
|---|---|---:|---|---:|---:|---:|---:|
| First version | `pol7_FERTM_Ready_S12Q` | 250 ms | Study | 60 | 56.5% ± 3.0 | +46 (+5 to +87) | 16, 6 |
| **Final version** | The same | **1 s** | **Holdout** | 40 | **67.3% ± 3.8** | +125 (+70 to +188) | 14, 4 |
| Final version | `pol7_BEDT_Light_Form` | 300 ms | Holdout | 40 | 61.7% ± 2.7 | +83 (+45 to +122) | 13, 5 |

Each pair is one start played from both sides. No match uses a recorded game twice, but the two holdout matches share 14 games. `±` is one standard error over pairs.

**How the one-second games ended.** Real finishes are the first two rows. The others are judged on material, with 500 points for a spare royal.

| Ending | Games | Score |
|---|---:|---:|
| Last royal taken | 18 | 77.8% |
| Draw | 3 | 50.0% |
| Stopped once a lead had held for eight turns | 28 | 79.8% |
| Stopped after 500 plies | 31 | 51.7% |

So 59 of 80 games never finished. The judge uses our own piece prices and does not count open lines. The final version reached the same depth as its parent, 4.82 against 4.83 plies.

The second family scored 68% after its first 23 pairs and 62% after all 40, so treat the one-second figure as likely to shrink too.

## Are both parts needed?

Perhaps not. I matched each part alone against `pol7_BEDT_Light_Form`, at 300 ms from the same 40 study starts.

| Part | Pairs | Score | Elo (95%) | Last royals taken, lost |
|---|---:|---:|---:|---:|
| Open lines only | 40 | 57.1% ± 4.0 | +49 (−6 to +108) | 14, 6 |
| Great Generals forward only | 40 | 48.5% ± 4.5 | −11 (−72 to +50) | 7, 12 |

Neither result is clear by itself, and the gap between them is 8.6 ± 6.4 points. So this leans towards open lines doing the work, but does not prove it. The same split on `pol7_FERTM_Ready_S12Q` had 13 and
14 pairs (60.1% ± 7.7 and 52.7% ± 6.4) when I stopped it, because a larger test of both parts on that agent had begun in the next combination study. Until that reports, keep the setting as tested and
enter a copy with `general_rank` 0 beside it.

## What the newer tournament games change

[The 131 games added on 1 January](../policy_seven_20270101/update/README.md) came after these tests. They support the choice of parent: v7 agents with safe promotions went 14–3–4 against v7 agents
without. They show no new weakness that calls for another screen. Agents lose 400 points by their next turn this often:

| Who was moving | Turns | Lose 400 or more | Still lost about five moves later |
|---|---:|---:|---:|
| v7 with safe promotions | 16,676 | 0.50% | 0.37% |
| v7 without | 49,743 | 0.74% | 0.63% |
| Everyone else in those games | 24,878 | 1.45% | 1.24% |

These groups met different opponents, so the gaps are not the effect of safe promotions. No match here used slots 22841 and 22842, which that report discusses.

## What the setting does

| Piece | Each open square forward | Sideways | Backward |
|---|---:|---:|---:|
| Light, priced 12 to 60 | 1.2 points | 0.5 | 0 |
| Medium, priced 60 to 300 | 0.8 | 0.3 | 0 |

A square is open if the piece could slide or step to it with nothing in between. Walkers, range capturers and two-movers are left out. A Great General also gets
4 points for each rank past the eleventh, and loses 4 for each rank before it.

**It is cheap because little changes.** Filling or emptying a square matters only to the piece on it and to the nearest piece in each of eight directions.
The count follows the board through each move ([code](../../src/board/open_lines.rs)). Keeping a count cost about 8% more time at the same depth in these matches. #405 has since made agents with the setting 3 to 4% faster.

## How I found it

**1. Ask what surprises us.** After each of 102,707 decisions by v6 and v7 agents, I compared the agent's score with its next one. On average they agree within 2 points.
So the search is honest about the next move, and what is missing must be slower.

**2. Ask what predicts a slow drift.** These are points that a position later gained beyond its depth-3 score by a v7 agent, for each unit of a fact (t in brackets).
They come from 6,322 positions in 342 study games, allowing for the score, material, ratings and the turn.

| Fact, ours minus theirs | After 20 plies | 60 | 150 |
|---|---:|---:|---:|
| Medium piece advanced to ranks 18–24 | +18 (2.2) | +52 (2.7) | +85 (2.8) |
| Light piece advanced to ranks 18–24 | +8 (1.2) | +34 (2.0) | +71 (2.4) |
| Major piece safe in their camp | +31 (2.7) | +60 (2.7) | +51 (1.3) |
| Major piece without a safe move | −16 (−2.0) | −33 (−1.9) | −45 (−1.6) |
| One rank forward for a range capturer | +0.5 (1.1) | +1.9 (2.1) | +3.2 (2.1) |
| One rank forward for a two-mover | −1.5 (−1.9) | −3.6 (−2.0) | −5.1 (−1.5) |
| One more move for a light piece | +0.18 (2.4) | +0.34 (1.9) | +0.51 (1.6) |
| One more move for a medium piece | +0.23 (2.9) | +0.20 (1.1) | +0.46 (1.4) |

All of it is weak. Together the facts predicted nothing extra on games left out of the fit. They were only a list of things to try.

**3. Let games decide.** Both players were the same agent, each with its own random dose of every term. One game then tests all terms at once.
Values are Elo for the dose shown. Each round started from what the one before had found.

| Round 1: 612 games, 60 ms | Elo | | | Elo |
|---|---:|---|---|---:|
| **Open lines of light and cheap pieces, 0.5 a square** | **+29 ± 7** | | Major pieces off ranks 11–17, 40 | +4 ± 6 |
| **Range capturers forward, 3 a rank** | **+27 ± 6** | | Cheap pieces forward, 1 a rank | +4 ± 7 |
| Front line, 15 more | +10 ± 7 | | Open lines of range capturers, 1 | +1 ± 6 |
| Open lines of medium pieces, 0.5 | +10 ± 7 | | Open lines of two-movers, 2 | +1 ± 7 |
| Medium pieces on ranks 18–24, 40 | +10 ± 7 | | Open lines of Free Kings, 2 | −1 ± 7 |
| Two-movers forward, 4 a rank | +9 ± 7 | | Promoted small pieces deeper, 2 a rank | 0 ± 7 |
| Fewer guards round the royals, 8 | +7 ± 7 | | Light and medium pieces off ranks 0–3, 8 | −3 ± 6 |
| Light pieces on ranks 18–24, 30 | −4 ± 6 | | Light and medium pieces on ranks 14–17, 15 | −5 ± 7 |

| Round 2: 439 games, 90 ms | Elo | | Round 3: 386 games, 100 ms | Elo |
|---|---:|---|---|---:|
| Open lines of light pieces, 0.5 | +18 ± 7 | | **Light and medium forward, 0.4** | **+33 ± 8** |
| Open lines of medium pieces, 0.25 | +14 ± 7 | | Light, beyond three squares, 0.5 | +20 ± 9 |
| Open lines of two-movers, 2 | +9 ± 7 | | Great Generals forward, 3 a rank | +13 ± 8 |
| Great Generals forward, 3 a rank | +6 ± 9 | | Light and medium towards the middle | +9 ± 8 |
| Medium pieces on ranks 18–24, 40 | 0 ± 6 | | Free Kings, first three squares, 5 | +7 ± 8 |
| Phase tables 25% stronger | −1 ± 8 | | Royals further back, 3 a rank | −3 ± 8 |
| Open lines of cheap pieces, 0.5 | −13 ± 7 | | Other range capturers forward, 1.5 a rank | −9 ± 8 |
| Other range capturers forward, 3 a rank | −17 ± 7 | | **Light and medium backward, 0.4** | **−20 ± 8** |

`python3 tables.py screens` prints every term. A screen of 13 to 16 terms will show one or two at twice their error by chance, so I trust the two that came back in later rounds: forward
lines clearly, and Great Generals less so.

## What did not hold

- **Advanced light and medium pieces.** The best predictor in recorded games was worth nothing when agents were paid for it.
- **Two-movers at home, Free King lines, guards round the royals, a stronger front line.** No clear effect.
- **Trapped majors.** They still predict trouble, as [an earlier study](../eval_direction_20261230/README.md#trapped-majors-a-good-story-that-failed) found before its
  experiment failed. Lines for majors gained nothing here either.
- **Generals forward needs care.** [Moving a Great General forward at random](../generals_20261231/README.md#does-the-square-matter) did not help before. Here the credit
  also works against leaving it at home.

## The sudden drops are not a search problem

On 1.1% of their turns, agents lose 400 points or more by their next turn. Gains of that size are as common. In 53% of the drops above 300 points that lasted, the reply that did it was a quiet move, and the move
before was four times as likely as usual to be by a Flying or Vice General. That looked like a search weakness, so I tested it.

| `pol7_FERTM_Ready_S12Q` | Turns | Changes its move with four times the time | Gains by changing | First score too high by |
|---|---:|---:|---:|---:|
| Before a large drop | 162 | 40% | 16 ± 14 | 157 ± 17 |
| Ordinary turns in the same games | 156 | 33% | 3 ± 5 | 46 ± 10 |

The agent is too optimistic there, but there was rarely a better move to find. The judge is the same agent with more time, so it cannot see a mistake it shares.
Clear misses do exist, such as slot 22365 ply 598, slot 22077 ply 35 and slot 22447 ply 27, each worth over 600 points.

I did not test overworked defenders or double threats as terms of their own.

## A learning cycle that works now

These three rounds are a small self-learning loop: play agents that differ at random, see which differences won, move the agent that way, repeat. It learns from who wins, so it does not
depend on whether our own search scores are right, and nothing in it is tied to open lines. I did the moving by hand.

To run it as a routine, keep 15 to 30 adjustable terms, play about 600 games a round, move each term by a share of its measured effect, and confirm every few rounds
at one second from unused starts. A round costs about three core-hours. The limit is that it can only tune terms someone has written down. A network could supply more of them.

## Limits

- **The clock.** One second for every move is near 60 s + 1 s, but it is not that clock. Large gains in short matches have shrunk before.
- **Close relatives.** Each match is against the agent's own parent. Gains against a sibling can be smaller against the field.
- **Stopping.** I planned 60 pairs at one second and cut that to 40 for time after seeing 6. The cut keeps the first 10 pairs on each core. Three more had finished, and with them
  the score is 66.2% ± 3.5. The screens were planned for 3,000 games each and stopped once the leading terms were clear.
- **Other work on the machine.** Builds and tests ran at low priority during parts of the matches. Both sides were slowed alike.
- **The final version was not matched against the first.** Its better score may come from the change, the clock, the starts or luck.
- **The fit to recorded games** uses the first 342 study games with these agents, up to slot 22302, because I stopped the scoring early.
- **Engine.** Matches ran on a lab build. The merged code, with #399 and #400, searched exactly the same number of positions to depth 3 on 20 boards, with the setting on and off.

## Reproduce

`python3 tables.py` prints the tables from the files here. It needs numpy and pandas.

```sh
lab=$PWD/benchmarks/missed_weaknesses_20270101
work=$(mktemp -d)
git worktree add --detach "$work/repo" 597ab9d
git -C "$work/repo" apply "$lab/lab.patch"
(cd "$work/repo" && cargo build --profile lab --bin lab)
probe=$work/repo/target/lab/lab
cd "$work"
curl -fLO https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/6Cm.nnue
python3 "$lab/lab.py" games && python3 "$lab/lab.py" model 6Cm.nnue && python3 "$lab/lab.py" terms
python3 "$lab/lab.py" jobs h1      # or s1, s2, s3, m1, i1, i2. For b1, j1 and j2, rerun model with pol7_BEDT_Light_Form. Prints the next command
$probe match base.json games.tsv h1.jobs final.bin h1.out
$probe dump base.json games.tsv positions.txt dump
$probe score base.json games.tsv positions.txt scores 3 2000
python3 "$lab/lab.py" features dump scores drift.csv
cut -d, -f1,2 "$lab/thinking.csv" | tail -n +2 | tr , ' ' > turns.txt
$probe regret base.json games.tsv turns.txt thinking 600 2400
```

`SHARD=0/4` to `3/4` splits any probe over four cores. Timed searches vary, so expect the averages and not the exact games.

| File | One row per |
|---|---|
| `games.csv` | game. `slot` and `ply` give the start, `a` and `b` each side's doses in the order of `lab.py`, and `leads_by_50` side A's lead every 50 plies |
| `drift.csv.xz` | position: Black minus White facts, the depth-3 score, and the recorded score later |
| `thinking.csv` | turn: quick and slow choice, and the slow score of each |
