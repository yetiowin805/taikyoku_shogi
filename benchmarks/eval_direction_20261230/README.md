# Where is the next evaluation gain?

31 December 2026 · Offline study on `2927bba` · No production code, agents or tournament settings changed

**Replace the network with a lookup table and a bonus for the side to move, and enter that agent.** It scored
60.6% ± 1.8 against `Reply20H_NQF` over 320 scratch games at equal time, or +74 Elo (+49 to +101). Do not
retrain the prices, or train a bigger network, on the games we have.

- **The network gives good advice and charges all of it back.** At equal depth, `Reply20H_NQF` without its 10%
  network scores 34.3% ± 2.2 against itself, about 110 Elo worse. At equal time it scores 49.4% ± 2.6, because
  it searches 1.5 times as fast.
- **Most of that advice is available almost free.** Nine tenths of the network's output is a lookup table, and
  most of that table is noise. Smoothing it helps a little. A bonus for the side to move, which no table can
  express, helps more.
- **The gain so far is in material.** Of the 31 games that ended with the last royal captured, the new agent
  won 13. That is too few to call a weakness, but the tournament is decided that way, so it needs watching.
- **Our recorded games are a poor teacher.** They mix the position with the habits of the players. When fresh
  players took over 577 recorded boards, the network's opinion of who stood better predicted nothing (t −0.2).
  The smoothed table with corrected prices still did (t 3.8).
- **There is a long-term signal left to learn, about 300 points per position.** Two different agents agree on
  it after the first exchanges. The network sees none of it.

## What to do next

1. **Enter the table-and-bonus agent beside `Reply20H_NQF`,** with the same search. It needs a production
   version of the table, about 90 lines in [the patch](lab.patch), and the engine must accept walking credit
   without a network, which `src/eval.rs:1504` now refuses. After 400 games the standard error is about 17
   Elo, enough to confirm a gain of this size. If you want a hedge, also enter the network with its table
   corrected (52.6% ± 2.0).
2. **Then try to add back what is missing with a very small network.** Keep the table and the bonus outside,
   and train a network 16 to 32 wide, in place of 256, to reproduce the rest of the current one. It needs no
   new games. Test it at equal depth first, then at equal time.
3. **Run a pilot with fresh players.** Take 2,000 boards from corrected-rules games and let two unlike agents
   each play one continuation of 100 plies at 100 ms. That is about 11 CPU-hours. Fit about 100 numbers to the
   average change of the lead from ply 16 to 100: prices by region of the board, and a dozen counts such as
   safe moves and progress toward promotion.
4. **Go or stop.** The shared signal is 10% of the variance. On games held out from the fit, the model must
   explain at least 4 of those 10 points. The new table manages 1.2 ± 0.7. If the pilot fails, stop: the
   signal exists, but not in features this simple. If it passes, label about 12,000 boards (some 70 CPU-hours)
   and train the small network from step 2 on them.

| The options you listed | Verdict |
|---|---|
| Retrain material values | **No.** If five suggested price changes were exactly right, they would save about zero points per move. Fits to winners do not repeat |
| A new network | **Not on recorded games.** It would mostly learn habits, and decision trees found nothing there that a straight line misses. A very small one, copied from the current network, is worth a try |
| New positional features | **Only through the pilot.** The best-looking one failed a randomized test |
| Something different | **Yes.** Make the evaluator cheaper now. Change the labels before the next model |

## What the network is worth, and why

| `Reply20H_NQF` with this change | Against | Games | Score | Elo (95%) |
|---|---|---:|---:|---:|
| **Equal depth (3)** | | | | |
| No network | The network | 160 | **34.3% ± 2.2** | −113 (−147 to −80) |
| [New table](#the-new-table), no network | The network | 160 | **40.4% ± 2.6** | −68 (−106 to −31) |
| New table | The network's own table | 160 | 53.0% ± 2.2 | +21 (−9 to +51) |
| New table with a side-to-move bonus | New table | 160 | 54.1% ± 2.3 | +29 (−2 to +60) |
| **Equal time (200 ms a move)** | | | | |
| No network | The network | 160 | 49.4% ± 2.6 | −4 (−40 to +31) |
| New table, no network | The network | 320 | 52.6% ± 2.1 | +18 (−10 to +46) |
| Network, with its table replaced by the new one | The network | 320 | 52.6% ± 2.0 | +18 (−9 to +45) |
| **New table with a side-to-move bonus, no network** | The network | 320 | **60.6% ± 1.8** | **+74 (+49 to +101)** |

The network takes 1.5 times as long to reach the same depth, and the lookup table about 1.13 times as long as
no network. In the last match both sides used the same time (154 and 159 ms a move on 80 study positions), but
the new agent searched deeper: 3.55 plies on average against 3.27. Its score was the same on the two halves of
the openings, 59.4% and 61.7%.

[A doubling of speed](../search_directions_20261225/README.md) was worth about 100 Elo at fast time controls,
and it usually buys less as thinking time grows. If the network's advice keeps its value, this lead will
shrink at tournament time.

### Where its advice comes from

At 10% scale, the network adds 200 to 340 points (sd) to a position. I took it apart.

**Nine tenths of it is a piece-square table.** One number for each piece on each square, with a second set for
thin boards, reproduces 91% of its output on 36 reserved games.

**Most of that table is noise.** I averaged each piece's numbers over nearby squares. That splits the table
into broad preferences and a square-by-square remainder. Then I asked which part predicts how the material
lead moves from 20 to 170 turns later.

| Part of the network | Size (sd) | Later points per point: 1,156 old-rule games | 130 newer games | Predicts the winner (t): old, newer |
|---|---:|---:|---:|---:|
| All of it | 293 | 0.20 (t 4.0) | 0.53 (t 2.6) | 0.5, 1.4 |
| Broad preferences | 118 | **0.83 (t 6.1)** | **2.23 (t 4.8)** | **3.4, 2.9** |
| Square-by-square remainder | 179 | 0.17 (t 2.0) | 0.20 (t 0.7) | −0.3, 0.1 |
| What no table reproduces | 107 | 0.18 (t 1.7) | −0.06 (t −0.1) | −0.5, 1.7 |

**The remainder is a fingerprint.** When the same two agents play again with colours reversed, it follows the
player. Its correlation between the two games is about 0.5 after turn 60, over 578 pairs. The broad part
manages 0.11 to 0.21. [Earlier work](../../training/nnue/V8_EVIDENCE.md) found that our networks' opinions
repeat this way. This is the part that does it.

**A position that shows the noise.** Slot 20571, turn 180. With the network, both v10 and `Reply20H_NQF` slide
a Longbow Soldier two files sideways (`4,26-6,26`). The soldier is worth 14 points. The network pays 30 for
the step, and only 0.1 of that survives smoothing. Without the network, neither agent plays it. On 93 reserved
positions, v10 played 35 quiet moves only because of its network. They gained 11.8 points each on its table,
and 10.2 of that was remainder.

**The noise also makes small pieces worth less than nothing.** With a full board, the table cancels the whole
price of 27% of the pieces priced under 10. The agent gains by losing them.

**What no table reproduces scores zero on every one of these tests, yet without it the network loses most of
its strength.** The matches say so: the new table does at least as well as the old one, and still loses to the
network by about 70 Elo. I looked for its effect on material after 2 to 20 plies as well, and found nothing
reliable. One clue: it is only a tenth of what the network says about whole boards, but about 30% of what it
says about quiet moves. It may matter for choosing between moves more than for judging who stands better.

**Part of the gap is a bonus for the side to move,** which the parts above leave out. The network pays about
80 points on a full board and 20 on a thin one. Adding a bonus of 50 points, falling to 12, to the new table
gained 29 Elo (−2 to +60) at no cost. That leaves perhaps 40 Elo at equal depth for real interactions between
pieces, which is the prize for step 2.

### The new table

It keeps the network's broad part and drops the rest. It adds small corrections to prices and places, fitted
to later material in the old-rule games only. Everything but the prices fades as pieces leave, and no piece
may fall below a quarter of its price. The main changes, by rank, are Great General +70 to +270 and Hook Mover
−20 to −300, lowest near home.

| Extra variance explained, lead 20 to 170 turns later | 130 newer games | 36 reserved games |
|---|---:|---:|
| Network at 10% | 1.1% | 0.7% |
| New table | **6.0%** | 1.5% |

The reserved games are too few to settle it (slope 0.87 ± 0.56). At 80 to 320 turns they point the wrong way
(−0.66 ± 0.78). The table is not free of style either: its correlation between colour-reversed games is 0.08
to 0.26 on newer games, against 0.16 to 0.56 for the network.

## How to tell a real gain from an artifact

I suggest six tests, cheapest first. All of them ran here on four cores.

| Test | Question | Time | What it stopped here |
|---|---|---:|---|
| 1. Later material | Does it predict where the lead goes after the tactics settle, on games it was not fitted to? | Seconds | The network's square-by-square remainder |
| 2. Fingerprint | Does it follow the player when colours are reversed? | Seconds | The remainder again |
| 3. Stakes | If it were exactly right, how many points a move would it save? | 2 minutes | Price changes |
| 4. Fresh players | Does it still predict when other agents take over the board? When it is changed at random? | 20 to 30 minutes | Trapped majors |
| 5. Equal depth | Is the advice any good, if it were free? | 20 to 35 minutes | Replacing the network with a table |
| 6. Equal time | Is it worth its cost? | 35 to 65 minutes | The network's gain, at its present cost |

**The first four can tell you what to build, not what to delete.** They were right about the remainder, which
a match confirmed. They were silent about the last tenth of the network. My first draft said "drop the
network", and stopped there. Test 5 showed that the network knew something, which led to the bonus, which is
most of the gain. We have mostly skipped that test. It separates two questions that a tournament mixes: is the
idea wrong, or just slow?

### Fresh players: the test that separates them

I took 577 boards from 120 corrected-rules games and had two agents play each one on from there for 100 plies.
One has the network and one does not. The last column is what the original players did from the same boards.

| Later points per sd, plies 16 to 100 | Played on without the network | With it | Average | The recorded game |
|---|---:|---:|---:|---:|
| Network at 10% | −31 (t −0.6) | 17 (t 0.4) | **−7 (t −0.2)** | 163 (t 1.8) |
| Its broad part | 103 (t 2.3) | 75 (t 2.0) | 89 (t 3.0) | 218 (t 2.9) |
| Its remainder | −111 (t −2.6) | −16 (t −0.4) | −64 (t −2.0) | 51 (t 0.6) |
| New table | 82 (t 2.0) | 138 (t 3.9) | **110 (t 3.8)** | 249 (t 3.6) |

The network's opinion of a board looks useful in the recorded game and disappears when others take over: −0.03
± 0.16 later points per point. That cannot exclude a small real effect, but most of the recorded one belonged
to the players. The new table keeps about half of its effect. One agent matters here: without the 214 boards
from games of `pol3_6CmW10_Reply20H_NQF`, the new table falls to 76 (t 2.0).

### Trapped majors: a good story that failed

A major piece with fewer than three safe moves was the strongest positional signal in recorded games (t −8.2
in old ones, −4.2 in newer ones). Its owner went on to lose 15% to 26% of its price. It even survived fresh
players, weakly (t −2.0).

So I changed it at random. On 402 boards I moved a trapped major to an open square, or to another closed one,
by trading places with a small piece. Same pieces, same occupied squares. The recorded games predict a gain of
80 to 130 points for these pieces.

| Gain from the open square, after | 8 plies | 16 | 32 | 60 | 100 |
|---|---:|---:|---:|---:|---:|
| Agent without the network | +34 ± 13 | +43 ± 20 | −7 ± 27 | +7 ± 40 | +115 ± 62 |
| Agent with it | +49 ± 19 | +37 ± 24 | +29 ± 35 | −28 ± 45 | −26 ± 58 |
| Both | +41 ± 13 | +40 ± 17 | +11 ± 23 | −9 ± 29 | +45 ± 44 |

The gain is about 40 points, it comes early, and it does not grow. The search can already see it. Trapped
majors are mostly a sign of an undeveloped side, not the cause of its trouble.

### Fit to later material, not to the winner

I fitted the same price corrections to four targets on the same 1,156 games.

| Prices fitted to | Two halves of the games agree | Two families of agents agree | Predicts later material in newer games (t) | Predicts the winner there (t) |
|---|---:|---:|---:|---:|
| The winner | 0.22 | 0.12 | 3.0 | 2.4 |
| The lead now to 170 turns later | 0.93 | 0.92 | 6.0 | 2.6 |
| 20 to 170 turns later | 0.92 | 0.92 | 5.3 | 2.4 |
| 80 to 320 turns later | 0.83 | 0.87 | 4.7 | 2.6 |

The winner is one bit a game. That is the likely reason that retraining prices on results disappointed. Later
material predicts winners just as well, so the change costs nothing. More games of the same kind will not help
much: the fit had nearly stopped improving by 800.

### Stakes: most evaluation changes hardly matter

On 285 study positions, one evaluation picks a move and another judges it. The loss is what the first gives
away *if the judge is exactly right*. Both search to depth 3 unless noted.

| If this is right | and this one chooses | Points lost per move | Same move |
|---|---|---:|---:|
| No network, depth 3 | The same, depth 2 | **37 ± 8** | 56% |
| Network at 10% | No network | 18 ± 3 | 34% |
| Network at 10% | Its own piece-square table | 11 ± 3 | 49% |
| New table | No network | 7 ± 5 | 46% |
| Great General at 1,710 | At 855 | 3 ± 6 | 69% |
| Five prices corrected | Today's prices | −2 ± 5 | 80% |

**One more ply is worth twice as much as everything the network believes, even if the network were right.**
The figures carry some search noise, which is why one is negative.

## How much is left to find?

If two different agents both improve the same side from the same board, the position did it. If only one of
them repeats itself, that is its style. I had two agents play out 146 boards three times each.

| Change of the lead | Spread (sd) | One agent repeats itself | Both agents agree | Both agree, beyond the lead and the depth-3 score |
|---|---:|---:|---:|---:|
| Plies 0 to 100 | 1,045 | 49% | 26% ± 6 | 10% ± 4 |
| Plies 16 to 100 | 911 | 35% | 15% ± 5 | 12% ± 4 |

The 577 boards above give the same answer: 10.0% ± 3.9 after ply 16, once the lead is known. That is 300 to
310 points (sd) per position. **A depth-3 search explains the first 16 plies and nothing after them.** This is
the long-term advantage you asked about, and agreement between unlike agents is a direct way to score any
evaluator that claims to see it.

| Explains, of those 10.0 points | |
|---|---:|
| Network at 10% | 0.0 ± 0.2 |
| New table | 1.2 ± 0.7 |
| New table and nine simple counts, fitted on the same boards | 2.9 ± 1.2 (flattering) |

It also shows the danger of our own games as teachers: about half of what an agent repeats is its own habit.

## Sacrifices

I found 10,927 times that a side lost 150 points or more and was still down six plies later.

| The loser's search, six plies later | Losses | Average loss | Recovered after 24 more plies | After 100 |
|---|---:|---:|---:|---:|
| Sees 100+ points of compensation | 5,835 | 542 | +112 ± 9 | +65 ± 17 |
| Sees little either way | 3,022 | 441 | −48 ± 8 | −100 ± 19 |
| Expects to lose more | 2,070 | 478 | −218 ± 14 | −329 ± 29 |

The search recognizes compensation, but it is short-lived and rarely covers the loss. In 41% of the first
group the loser won back at least half. The best guide to *which* ones was the rating gap between the players
(AUC 0.65, where 0.5 is a coin toss). The size of the compensation managed 0.53. A model trained on sacrifices
in our games would mostly learn who was stronger. To learn sound ones, have equal players continue such
boards. The 625 from corrected-rules games are a start, and the pilot's tools would do it.

## What argues against this

- **The scratch matches are short and shallow.** They used 200 ms a move or depth 3, about a fifth of
  tournament time. Most were scored by material, after 400 plies or once one side was far ahead. Across the
  three equal-time matches without a network, those agents won 44 of the 97 games that ended with a royal
  captured. Such matches have misled us before. Ratings do agree that the network helps: v9 agents with it at
  1% rate 113 ± 54 above twins without it (18 pairs), and 10% rates [107 ± 47 above
  1%](../eval_next_steps_20261230/README.md#the-refinements).
- **One price may still be wrong.** The Great General at 1,710 scored [57.9% ±
  4.6](../piece_prices_20261226/README.md#the-great-general) in 240 scratch games, but tournament agents at
  1,300, 1,700 and 2,200 rate +80 ± 57, +25 ± 44 and −39 ± 57. The new table raises it by 70 to 270.
- **A counterexample.** Slot 20878, turn 87. Black leads by 244 but has 2,570 more points of major pieces
  still at home than White. The network says −359 for Black and the new table −718. By turn 257 Black led by
  1,386, and won.
- **Strong opinions are not much better than weak ones.** On 52 near-level boards where the new table felt
  most strongly, it had the direction right in 63%. Counting each game once, it was 55% of 20.
- **Later material shares our prices.** It cannot find a value that both sides misjudge in the same way.
- **The two test agents are cousins.** They share prices, walking credit and most of the search. What they
  agree on may still be a family habit. The pilot should use less similar ones.

## Limits

- `±` is one standard error, clustered by game. `t` is an estimate divided by it.
- Playouts ran at 50 ms a move, about depth 2. [Prices measured at 15 ms were
  misleading](../piece_prices_20261226/README.md), so the pilot should repeat a sample at 400 ms.
- I compared 26 features, several smoothing widths and six penalties. The widths and penalties were chosen on
  old-rule games. The network's tables were fitted on the study games. The reserved games chose between two
  ways of building them, so they are not untouched.
- Every match's size was fixed before it started, and every finished match is reported. The new table was
  designed after the first match. The last five were added because of the equal-depth result without the
  network, in steps, after seeing earlier results. The 480-game figure pools two of them, which I decided
  afterwards.
- Discarded, scores unseen: a 900-ply match that was too slow (2 games finished), a match of the network's raw
  table (1 finished), and a first run of the fresh players that another script of mine had slowed down. That
  last one was repeated in full.
- Matches start 12 to 60 plies into recorded openings. A game still open after 400 plies counts as the
  leader's estimated winning chance.
- Machine: 4 virtual cores, Xeon at 2.1 GHz. About seven and a half hours in all, five and a half of them
  matches.

## Related work

This environment blocks most paper sites. I read the Stockfish trainer's documentation and only search
extracts of the others.

- [Stockfish's trainer](https://github.com/official-stockfish/nnue-pytorch/blob/master/docs/nnue.md) switches
  between weight sets by the number of pieces on the board. The network here has one set. Its late table has
  nearly the shape of the early one (correlation 0.89) at a little over half the size, so fading may be
  enough.
- [Training only on quiet positions](https://arxiv.org/abs/2412.17948) and [learning from search scores
  instead of results](https://papers.nips.cc/paper/3722-bootstrapping-from-game-tree-search) both keep noise
  out of the labels (search extracts).
- [Threat inputs](https://stockfishchess.org/blog/2026/stockfish-18/) gave Stockfish 18 part of its gain
  (search extract). Interactions between pieces are what our table cannot express, so they are candidates for
  the small network's inputs.

## Reproduce

`python3 tables.py` prints the tables here from the files beside it in under a minute. Name a section to print
only that one, such as `python3 tables.py takeover`. It needs numpy and pandas, and scikit-learn for the
trees.

[`lab.patch`](lab.patch) adds an offline probe, `value_lab`, to a disposable checkout. It applies to `adc2baf`
and does not belong in a tournament build.

```sh
work=$(mktemp -d)
lab=$PWD/benchmarks/eval_direction_20261230
git worktree add --detach "$work/repo" adc2baf
git -C "$work/repo" apply "$lab/lab.patch"
(cd "$work/repo" && cargo build --locked --release --bin value_lab)
probe=$work/repo/target/release/value_lab
cd "$work"
curl -fL https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/6Cm.nnue -o 6Cm.nnue
python3 "$lab/lab.py" games
python3 "$lab/lab.py" models
# the network as tables
$probe sums v10.json games.jsonl 20 sums.0.bin
$probe deltas v10.json games.jsonl 160 deltas.0.bin
python3 "$lab/lab.py" readout
$probe table v10.json u_early.f32 net_early.f32
$probe table v10.json u_late.f32 net_late.f32
python3 "$lab/lab.py" tables
python3 "$lab/lab.py" cheap
# stakes, a match, fresh players
$probe stakes new.json 3 none.json 3 games.jsonl panel_study.txt > stakes.csv
python3 "$lab/lab.py" jobs reply_new_tempo reply_network 200 160   # add --depth 3 for equal depth
$probe match v10.json jobs.jsonl > match.csv
python3 "$lab/lab.py" boards
$probe playout v10.json games.jsonl takeover.txt none.json none.json 50 100 1 > takeover_none.csv
$probe playout v10.json games.jsonl takeover.txt reply_network.json reply_network.json 50 100 1 > takeover_network.csv
$probe swap v10.json games.jsonl swap.txt none.json 50 100 1 > swap_none.csv
```

`LAB_SHARD=0/4` to `3/4` splits any probe over four cores. To rebuild the evidence as well, run `track`,
`dump` and `squares` as listed at the top of `value_lab.rs` (stride 20, or 40 for `old/games.jsonl`), then
`lab.py evidence` and `lab.py losses`.

| File | One row per |
|---|---|
| `positions.csv.xz` | sampled position: features, parts of the network, the lead before and after |
| `placements.npz`, `states.csv` | the same positions: pieces by type and region, and how often each square was visited |
| `losses.csv.xz` | loss of 150+ that stood |
| `stakes.csv`, `swing.csv`, `speed.csv`, `moves.csv` | fixed-depth search, or a move it chose |
| `swaps.csv.xz`, `playouts.csv.xz`, `takeover.csv.xz` | continuation from a board |
| `matches.csv`, `openings.csv` | scratch game, starting position |
