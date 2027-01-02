# Should we train another neural evaluator?

2 January 2027 · Offline study. Adds one agent builder. Nothing in the engine, the tournament or any existing agent changes.
Answers direction 2 of [the policy v7 brief](../policy_seven_20270101/BRIEF.md).

**Yes, as a small correction learned from our own searches, and not as another large network.** All three rounds of that cycle scored above the one before, by less each time. The first two made
`pol7_FERTM_Ready_S12Q` stronger. That agent has every policy_v7 term and safe promotions. The result is a table that today's engine can already play:

| `Learned` against `pol7_FERTM_Ready_S12Q` | Starts | Pairs | Score | Last royals taken, lost |
|---|---|---:|---:|---:|
| **One second a move** | **Holdout games** | 40 | **59.7% ± 3.3** | 5, 2 |
| Equal depth 2 | Study games | 40 | 66.3% ± 3.0 | 4, 0 |
| 300 ms a move, both sides with [open lines](../missed_weaknesses_20270101/README.md) | Study games | 40 | 65.3% ± 4.2 | 5, 4 |

**And it can learn more from two simple facts about each piece:** whether it can move, and whether an enemy can take it. An engine with #417 keeps both as pieces move, for about 2% of its time.

| `LearnedFacts` against `Learned`, equal time | Starts | Pairs | Score | Last royals taken, lost |
|---|---|---:|---:|---:|
| **One second a move** | **Holdout games, none used above** | 40 | **61.8% ± 2.6** | 3, 1 |
| 300 ms a move | Study games | 80 | 61.2% ± 2.1 | 6, 4 |

**A third round gained a little more.** Both sides here have open lines and the facts. This result says the newest round is no worse in real play, and probably better:

| Round 3 against round 2 | Starts | Pairs | Score | Last royals taken, lost |
|---|---|---:|---:|---:|
| **One second a move, played on to 1,000 plies** | **Holdout games, none used above** | 40 | **56.7% ± 4.7** | 14, 12 |
| Equal depth 2 | Study games | 200 | 52.2% ± 1.4 | 24, 8 |

**Beside open lines, use the table only together with the facts.** [Another study](https://github.com/yetiowin805/taikyoku_shogi/pull/421) found that the table alone adds nothing there at one second, 49.8% ± 4.2 over 72 games. At 300 ms it had
looked like 65.3%. With the facts, at the same one second, its first count is 60.7% ± 4.1 over 70 games. My own match of the facts beside open lines gave 56.3% ± 2.7 at 300 ms over 60 pairs.

The plain table runs at its parent's speed, because it only changes numbers in the phase tables. Both sides reached the same depth, 4.7 plies. Of the 80 one-second games, 7 took the last royal and the
table won 5 of them. Another 23 stopped at a lasting lead, where it scored 76%. Two were drawn, and 48 reached 240 plies, where it scored 51%. See [limits](#limits).

## What to do next

| Priority | What | Why, and what would change our mind |
|---:|---|---|
| 1 | **Enter `pol7_FERTM_Ready_S12Q` with `--open-lines --facts 3`**, paired with the same parent with open lines alone. Needs an engine with #402 and #417 | Does learning still pay beside open lines at 60 s + 1 s? 55% or more over 40 games supports it, 50% or less undermines it |
| 2 | The same with `--open-lines --facts`, which is round 2 | Is round 3 better than round 2? Expect about 52% to 57%, so this needs hundreds of games and has lower priority |
| 3 | The parent with the plain table or with `--facts`, without open lines | 59.7% ± 3.3, and 61.8% ± 2.6 more for the facts. Useful if the engine has no open lines |
| 4 | **Round 4 only after that**, [as below](#the-next-rounds) | The cycle paid three times, but less each time, and no better labels or inputs turned up |

Ken's stop on new generations from 2 January, 17:00 UTC, comes first. These wait for Ken until it is lifted.

```sh
python3 deploy/learned_table_agents.py RUN OUTPUT PARENT...            # the learned table
python3 deploy/learned_table_agents.py RUN OUTPUT PARENT... --facts    # with the facts, for an engine with #417
python3 deploy/learned_table_agents.py RUN OUTPUT PARENT... --open-lines --facts 3    # round 3
```

**Update the engine before using `--facts`.** An older engine silently ignores the setting and plays without those points. Test: a copy of the model with a wrong `piece_facts.sha256` must be refused.

Round 3 was fitted and played on top of open lines with 4 points a rank for advanced Great Generals. The builder leaves those 4 points out, because they gained nothing. I have not played that exact agent.

Each trial comes with a `pair.json` of itself and its parent. The parent must score with phase tables and without the neural network, as the FERTM and BEDT families do.
It may already have open lines. The table was fitted to the parent named above, so it may fit others less well. I have tested no other.

## The cycle

1. An agent plays itself at depth 2 from varied starts: shuffled light openings and boards from study games, half of them with 6 or 14 pieces moved about.
2. Each third board is labeled with the average of the agent's own search scores 4 to 32 plies later.
3. A table learns what that adds to the parent's score: points by piece, 3×3 region, side and phase. Training takes under a minute on four cores.
4. The agent with the table plays the next round.

| Step, at equal depth 2 | Against | Pairs | Score |
|---|---|---:|---:|
| Round 1: 102,000 boards of the parent's games | Parent | 80 | 62.9% ± 2.2 |
| Round 2: 94,000 more, played by round 1 | Round 1 | 100 | 54.7% ± 2.0 |
| Round 2 | Parent | 80 | 64.9% ± 2.3 |
| Round 2 as a small network, 30 hidden units | Round 2 as a table | 100 | 53.9% ± 1.9 |
| The network, with relabeled tournament games added | The network | 100 | 53.0% ± 1.8 |
| Round 3 as a table, with facts and open lines on both sides | Round 2 as a table, with the same | 200 | 52.2% ± 1.4 |

Round 3 drew on 737,000 boards. 312,000 were new: 93,000 played by round 2 with open lines and the other 219,000 by the same agent with the facts. 276,000 came from rounds 1 and 2, and **149,000, or 20%, from
tournament games**. All old ones were searched again by the newest agent. After leaving out the test games, lopsided boards and the first plies, 493,000 trained the table, 74,000 of them (15%) from tournament games.

Round 3 predicted its own kind of game better, 15.9% of the error removed 30 plies ahead against 11.7% for round 2. On tournament games the two were level, 12.2% and 11.3%. Errors are about ±1.5.

Round 1 also scored 56.7% ± 3.4 at 500 ms a move over 50 pairs. So the gains shrink with depth, which is why the one-second result matters most.

**Are we strong enough for self-learning?** Yes, for this form of it. The search is stronger than the score it starts from, and two rounds have paid. What
stands in the way now is what the evaluator can see, and how many boards it has seen. Playing strength does not.

## Tournament games or self-play?

Use both, but label tournament games again with one agent. **Board for board they are about equally good**, so take every tournament game there is and fill up with self-play.

Round 3 settled that with a direct comparison. Three tables learned from 74,000 boards each, all labeled by one agent, and played each other at equal depth 2:

| Trained on | Against | Pairs | Score | Last royals taken, lost |
|---|---|---:|---:|---:|
| Self-play | Tournament games | 150 | 54.8% ± 1.7 | 11, 3 |
| Half of each | Self-play | 150 | 50.0% ± 1.6 | 9, 9 |
| Half of each | Tournament games | 150 | 49.2% ± 1.7 | 7, 12 |

The first line favors self-play, the other two together do not. All three fitted at once put self-play 2.8 ± 1.4 points ahead. That is small, and the matches themselves are depth-2 games like its training games. The 74,000 tournament boards come
from few games, at most 700.

Recorded scores come from many evaluators. A table trained on them learns which agent was scoring, and that does not carry over. With the boards searched again at depth 2 by
one agent, each source helps on the other. Percent of the error removed 30 plies ahead, on games left out of training:

| Trained on | Recorded scores: self-play | Tournament | Searched again: self-play | Tournament |
|---|---:|---:|---:|---:|
| Self-play | 7.5 ± 1.0 | 0.9 ± 0.8 | 7.5 ± 1.0 | 5.8 ± 1.0 |
| Tournament | **−4.3 ± 1.1** | 11.6 ± 1.8 | **2.4 ± 0.8** | 8.3 ± 1.4 |
| Both | 5.5 ± 1.2 | 10.8 ± 1.7 | **8.2 ± 1.3** | **10.0 ± 1.4** |

In games against the parent at equal depth 2, 80 pairs each, tournament boards alone scored 53.6% ± 2.6 with recorded scores, 55.6% ± 2.3 searched again, and 58.7% ± 2.1 labeled with
the parent's plain score of later boards. Those three do not differ beyond error. Plain scores of later boards did worse than searches on self-play: 42.7% ± 2.2.

Self-play is cheaper by the board: about 35,000 boards in a core-hour, where the tournament plays about 2,400 plies. Tournament games are already paid for, though.
Searching 150,000 boards again took 20 minutes on four cores.

**What the cycle needs from the tournament:** the moves of about 500 random games a round. They should be drawn evenly from all finished games, or be all games between the top 20 agents. Start position,
moves, slot, players and result are enough, because we make our own scores. The [rolling feed](https://github.com/yetiowin805/taikyoku_shogi/pull/408) gives moves for at most 12 games a
batch, and only its three random controls are an even sample. One export a week of random games, about 500, would do. The cycle can also run without them: self-play alone carried the first two rounds.

## Network or table?

Use the table until there is more data. On 102,000 boards the network lost to it, 46.7% ± 2.0. On 196,000 it won, 53.9% ± 1.9. It costs up to 10% more time and new engine code.
A bigger network is not worth trying below a million boards.

Percent of the error removed 90 plies ahead by the amount of data shows no levelling off. Errors are about ±1:

| Boards of round 1 | 13,000 | 26,000 | 52,000 | 102,000 |
|---|---:|---:|---:|---:|
| Table | 3.2 | 4.4 | 5.4 | 6.2 |
| Network | 2.2 | 3.3 | 5.4 | 6.6 |

## What to teach it next

The evaluator does not know whether a piece can move or be taken. I gave the table those two facts for each piece. Against the same table without them, at equal depth 2:

| Facts | Pairs | Score | Last royals taken, lost |
|---|---:|---:|---:|
| Mobility in four classes, and attacked by a cheap or a dear piece | 60 | **70.3% ± 2.3** | 7, 0 |
| Can move, and attacked by a piece that only steps or slides | 40 | 63.4% ± 2.8 | 4, 1 |
| Can move | 40 | 56.4% ± 3.2 | 6, 2 |

The lab version counted from scratch and was about eight times slower. What matters is equal time:

| Way of keeping the facts | Slower by | Pairs | Score at 300 ms |
|---|---:|---:|---:|
| Updated at every move | 19% | 40 | 51.1% ± 3.3 |
| **Updated only when a position is scored** ([#417](https://github.com/yetiowin805/taikyoku_shogi/pull/417)) | 2% | 80 | **61.2% ± 2.1** |

Both rows played the same learned points, fitted to all the data, against `Learned`. An earlier try with less training data stood at 47.7% ± 4.7 when I stopped it after 16 pairs.

**Attackers that jump or sweep add nothing to prediction:** 6.0%, 7.0% and 6.1% of the error removed 90 plies ahead on the three sources, against 6.3%, 6.8% and 5.9% without them. I did not play that version. Four mobility classes and
the price of the attacker may still be worth adding.

Some handcrafted terms can go. Fitted without the phase tables, the walking credit and the front line, the table played level with the one that had them: 50.5% ± 2.0 over 100 pairs. It
lost more royals, 19 against 9, so I kept them for now. Ready captures, ready promotions and the Shitennou prices look at
several pieces at once, which no table of single pieces can replace.

**Equal pieces share their numbers.** An original Great General and a promoted one move alike and cannot promote, so they have one row. The same holds for every such pair.

## The next rounds

**Pause here until live games confirm the gains.** Round 3 met its rule, at least 52% at depth 2 and not below 50% at one second, but only just. I then looked for a better round 4 and found no cheap one:

| Idea for round 4 | Result | Verdict |
|---|---|---|
| **More boards** | Round 3, from 493,000 boards, scored 57.0% ± 1.5 against a table from 71,000 of them, 150 pairs at depth 2 | Still pays, about 2.5 points for each doubling |
| Deeper labels | Depth 3 cost six times as much and gave almost the same table, correlation 0.997. It scored 47.8% ± 1.5 over 150 pairs | No |
| A small network, 30 or 60 hidden units | Predicts no better than the table | No |
| Exact squares in place of 3×3 regions | Predicts no better | No |
| Four mobility classes and the price of the attacker | At most half a point of error more | Too little to pay for |
| Whether an attacked piece is defended | At most 0.3 points more. Only 2% of pieces are under attack at all | No |
| Distance to the royals, and how many are left | Up to 1.4 points more on tournament games, nothing on self-play | Maybe later |

Percent of the error removed 30 plies ahead on unseen games, all trained on round 3's boards. The errors shown hold for each figure alone. Differences between rows are surer than that, because the games are the same:

| | Self-play | Tournament |
|---|---:|---:|
| **Table with yes/no facts, as in round 3** | 17.9 ± 1.0 | 12.3 ± 2.0 |
| 30 hidden units | 17.9 ± 1.0 | 11.5 ± 1.9 |
| 60 hidden units | 17.9 ± 1.0 | 11.0 ± 2.0 |
| Exact squares | 17.9 ± 1.0 | 10.8 ± 2.0 |
| Twelve states | 18.3 ± 1.0 | 12.9 ± 2.0 |
| Twelve states, 30 hidden units | 18.4 ± 1.0 | 11.3 ± 2.0 |
| Defended or not | 18.1 ± 1.0 | 12.5 ± 2.0 |
| Royals left on each side | 17.7 ± 1.0 | 12.7 ± 1.9 |
| Distance to the enemy's nearest royal | 18.0 ± 1.0 | 13.7 ± 1.8 |
| Distance to one's own | 17.8 ± 1.0 | 13.1 ± 1.9 |

**Why deeper labels do not help.** A label is the average of four later searches, so most of what it says comes from the moves played, not from the depth. And on the board itself, a search of depth 3 predicts 30 plies ahead no better than one of depth 2:

| Error removed 30 plies ahead, half the boards | Self-play | Tournament |
|---|---:|---:|
| Round 3's table, no search | 22.8 ± 2.6 | 9.6 ± 2.6 |
| Search of depth 2 | 25.7 ± 2.0 | 18.6 ± 2.0 |
| Search of depth 3 | 25.7 ± 2.0 | 19.5 ± 2.1 |

On self-play the table alone now nearly matches a depth-2 search at that distance. So what single pieces can teach is mostly learned, and the rest needs boards, or inputs about groups of pieces.

1. **If live games confirm the gain, play round 4 as it is with twice the data**, every tournament game with moves and the rest self-play. About 750,000 new boards take about 24 core-hours with the relabeling, six hours on four cores. Expect two to three points at depth 2. Judge it at one second with open lines on both sides and games played on to 1,000 plies.
2. **If they do not, stop.** Then these gains belong to short searches.

**Stop** also when two rounds in a row gain less than 1% although each doubled its data.

**Differences between moves of one board are not a better target.** [A separate study](https://github.com/yetiowin805/taikyoku_shogi/pull/412) got 58.4% ± 1.9 that way at depth 2, but only 52.3% ± 2.1 at one second.

All of this fits in our free cloud sessions. Rented, a million boards would cost about one dollar at $0.034 a core-hour, so price is no reason to hurry or wait. On the VPS it would
take cores from the tournament. There is no case yet for the 100 million positions that chess networks use.

## What did not work

- **Predicting the current search score instead of later ones:** 54.6% ± 2.2, against 56.0% ± 2.7 for later ones. That match was stopped at 67 of 80 pairs.
- **Recorded tournament scores mixed into self-play:** 41.1% ± 6.2 after 14 pairs, stopped early. It is the same trouble as above.
- **Round 2's games alone,** without round 1's: 52.0% ± 1.9 against round 1. Keep the older data.
- **A network on little data.** It learned the training games and did worse than no correction on others.
- **The learned changes are not prices to copy by hand.** Great Generals gained about 56 points early and Hook Movers lost about 85, in regions where they usually stand, but
  [pricing a Great General by hand lost games](../piece_context_20270101/README.md).

## Limits

- **The clock.** One second for every move is near 60 s + 1 s, but it is not that clock.
- **Who won.** Most games stopped at a lead of 2,500 points held for 16 plies, or at 200 plies (240 at one second, except 1,000 for round 3). They count by material: 1.12 logits for 1,000 points, as fitted to finished
  tournament games. The judge uses our own piece prices.
- **A close relative.** Every match is between agents of one family.
- **Study starts.** Matches at depth 2 begin from study games, and some training boards come from those too. The one-second match begins from holdout games that no training used.
- **Error bars** are one standard error over pairs of games with colors reversed. I looked at matches while they ran. Those I stopped early say so.

## Reproduce

Needs numpy, pandas and `6Cm.nnue` from the policy-v1-lab-20261228 release. The patch applies to `a3b5811`. Most matches ran on the same lab code at `1e4c14e`, before open lines and the fast facts. Both score the agents here identically on 60 boards. `mini_lab` prints no help, so see the comments above its commands.

```sh
study=$PWD/benchmarks/neural_evaluator_20270102
work=$(mktemp -d)
git worktree add --detach "$work/repo" a3b5811
git -C "$work/repo" apply "$study/lab.patch"
(cd "$work/repo" && cargo build --release --bin mini_lab)
cp -r "$study/trainer" "$work/trainer" && (cd "$work/trainer" && RUSTFLAGS="-C target-cpu=native" cargo build --release)
mkdir "$work/run" && cd "$work/run"
cp "$work/repo/target/release/mini_lab" "$work/trainer/target/release/trainer" .
python3 "$study/lab.py" setup PATH/TO/6Cm.nnue
./mini_lab gen base.json study.jsonl 0 3660 4 2 120 3 self1.bin          # first and last start, threads, depth, plies, a board every 3
python3 "$study/lab.py" train R1L search self1.bin
./mini_lab gen R1L.json study.jsonl 10000 13300 4 2 120 3 self2.bin
python3 "$study/lab.py" train R2N relabeled self1.bin self2.bin@R1L --hidden 30
./mini_lab conv base.json study.jsonl 4 3 tour2.bin R2N.json 2           # tournament boards, searched again at depth 2
python3 "$study/lab.py" train Learned relabeled self1.bin self2.bin@R1L tour2.bin --fold
./mini_lab match Learned.json base.json holdout.jsonl 0 40 4 1000ms 240 2500 out.csv
python3 "$study/lab.py" score out.csv
```

For the facts, `LAB_PLAIN=1 ./mini_lab rerel base.json study.jsonl OLD.bin NEW.bin` counts them again with ordinary attackers only, and `train --flags yesno` uses them. The 63.4% match also counted a few
sliders that pass over pieces as attackers. The later ones do not.

For round 3, `Lines` is the parent with open lines and `LinesFacts` the same with round 2's table and facts. Keep `Lines` as `base.json`, under the parent's name:

```sh
export LAB_PLAIN=1
./mini_lab gen LinesLearned.json study.jsonl 20000 22340 4 2 120 3 new0.bin       # before the facts were ready
./mini_lab gen LinesFacts.json study.jsonl 23000 28500 4 2 120 3 new.bin
./mini_lab relabel Lines.json study.jsonl OLD.bin AGAIN.bin LinesFacts.json 2     # for new0, self1, self2 and tour2
python3 "$study/lab.py" train R3 relabeled new.bin@Facts new0.bin self1.bin self2.bin tour2.bin --flags yesno --fold
```

`Facts` is round 2's table from the same command on rounds 1 and 2. `--quota 74261 0`, `0 115000` and `37130 37130` with `--epochs 5` made the three tables of the comparison.

`D2` and `D3` learned from every second game of new0 and tour2, with 6 epochs. `./mini_lab defend - study.jsonl IN.bin OUT.bin` adds whether attacked pieces are defended, for `inputs.py defended`.

Run one `lab.py` command at a time in a directory. They share working files.

| File | What it holds |
|---|---|
| `learned.f32.xz` | the table: points for each piece key, 144 regions and two phases, then the points for having the move |
| `learned_with_facts.f32.xz`, `facts.i16` | the table of round 2 fitted together with the facts, and the points of the facts as #417 reads them |
| `learned_with_facts_3.f32.xz`, `facts_3.i16` | the same for round 3 |
| `matches/*.csv` | one row a game: start (slot and ply, or `light` and a seed), result for the first agent, lead, depths, times and the lead every 50 plies |
| | File names are `A_B_speed`, or `A_speed` against the parent. `R1L`, `R2L`: tables of rounds 1 and 2. `R1`, `R2N`, `R3N`: networks. `T…`: tournament boards only. `G2L`: round 2's games only. `kr…`: first tests on 35,000 boards. `R3Fast`: round 3, `LinesFacts`: round 2, both with facts and open lines. `D2`, `D3`: 71,000 boards labeled at depth 2 or 3. `EqS`, `SrcT`, `EqB`: 74,000 boards of self-play, tournament games or both. `R2S…`: with facts, against `R2Lx`, the same table without. `d2` is depth 2, a number is milliseconds |
| `inputs.py` | the trials of other inputs and models for round 4 |
| `lab.patch`, `trainer/`, `lab.py` | the lab engine, the trainer and everything else. The patch also holds the facts of #417 in an earlier form |
