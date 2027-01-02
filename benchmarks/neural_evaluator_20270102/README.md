# Should we train another neural evaluator?

2 January 2027 · Offline study. Adds one agent builder. Nothing in the engine, the tournament or any existing agent changes.
Answers direction 2 of [the policy v7 brief](../policy_seven_20270101/BRIEF.md).

**Yes, as a small correction learned from our own searches, and not as another large network.** The first two rounds of that cycle each made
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

The plain table runs at its parent's speed, because it only changes numbers in the phase tables. Both sides reached the same depth, 4.7 plies. Of the 80 one-second games, 7 took the last royal and the
table won 5 of them. Another 23 stopped at a lasting lead, where it scored 76%. Two were drawn, and 48 reached 240 plies, where it scored 51%. See [limits](#limits).

## What to do next

| Priority | What | Why, and what would change our mind |
|---:|---|---|
| 1 | **Enter `pol7_FERTM_Ready_S12Q` with the learned table**, paired with its parent. Needs no engine code | Does the gain hold at 60 s + 1 s? About 100 games separate 120 Elo from nothing. Below 50% after 100, learning from depth-2 searches does not survive deeper play |
| 2 | **Enter the same with `--facts`**, paired with the plain table and with the parent. Needs an engine with #417 | The facts should add to the table. Below 50% against it after 40 games, they do not last in full games |
| 3 | The learned table with open lines on both sides. Needs an engine with #402 | The gains add at 300 ms, 65.3% ± 4.2. If the learned agent wins alone but not here, the two teach the same thing |
| 4 | **Keep the cycle running.** Round three is [described below](#the-next-rounds) | Each round costs about 10 core-hours, and nothing has levelled off |

```sh
python3 deploy/learned_table_agents.py RUN OUTPUT PARENT...            # the learned table
python3 deploy/learned_table_agents.py RUN OUTPUT PARENT... --facts    # with the facts, for an engine with #417
```

**Update the engine before using `--facts`.** An older engine silently ignores the setting and plays without those points.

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

Round 1 also scored 56.7% ± 3.4 at 500 ms a move over 50 pairs. So the gains shrink with depth, which is why the one-second result matters most.

**Are we strong enough for self-learning?** Yes, for this form of it. The search is stronger than the score it starts from, and two rounds have paid. What
stands in the way now is what the evaluator can see, and how many boards it has seen. Playing strength does not.

## Tournament games or self-play?

Use both, but label tournament games again with one agent.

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

| Round | Data | Model | Cost | Go on if |
|---|---|---|---|---|
| 3 | 300,000 self-play boards by `Learned`, with the facts, and about 500 random tournament games searched again | Table | About 10 core-hours | At least 52% over 200 pairs at depth 2 against round 2, and not below 50% at one second |
| 4 | 1 million boards | Table and network, side by side | About 30 core-hours | The network wins at equal time. Otherwise drop it |
| 5 | 1 million boards by round 4 | The better one | About 50 core-hours | It beats round 4 at one second |

**Stop** when two rounds in a row gain less than 1% at depth 2 although each doubled its data. Then the inputs are the limit, not the data.
**Raise the depth** of the labels to 3 if a round gains at depth 2 but not at one second. That costs about three times as much for each board.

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
- **Who won.** Most games stopped at a lead of 2,500 points held for 16 plies, or at 200 plies (240 at one second). They count by material: 1.12 logits for 1,000 points, as fitted to finished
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

Run one `lab.py` command at a time in a directory. They share working files.

| File | What it holds |
|---|---|
| `learned.f32.xz` | the table: points for each piece key, 144 regions and two phases, then the points for having the move |
| `learned_with_facts.f32.xz`, `facts.i16` | the table fitted together with the facts, and the points of the facts as #417 reads them |
| `matches/*.csv` | one row a game: start (slot and ply, or `light` and a seed), result for the first agent, lead, depths, times and the lead every 50 plies |
| | File names are `A_B_speed`, or `A_speed` against the parent. `R1L`, `R2L`: tables of rounds 1 and 2. `R1`, `R2N`, `R3N`: networks. `T…`: tournament boards only. `G2L`: round 2's games only. `kr…`: first tests on 35,000 boards. `R2S…`: with facts, against `R2Lx`, the same table without. `d2` is depth 2, a number is milliseconds |
| `lab.patch`, `trainer/`, `lab.py` | the lab engine, the trainer and everything else. The patch also holds the facts of #417 in an earlier form |
