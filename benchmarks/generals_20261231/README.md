# Can we get more out of our Great Generals?

31 December 2026 · Offline study on the engine of `cfa65c7` with the [policy kit](../policy_four_20261231/README.md).
Answers [the range capturer brief](../policy_four_20261231/generals.md). Adds one engine option, off by default. No live agent changes.

**Yes, by letting the search see the captures that are ready where it stops looking.**

- **Our search is blind to a sweep it could play next.** Where it stops on a quiet board, the score ignores it. A deeper search
  ends up worth about 0.85 points more for every point of the best sweep the side to move has ready.
- **Counting those sweeps makes Great Generals more effective.** With Great Generals alone the agent scored 56.0% ± 1.8 at 200 ms.
- **The same blind spot covers every capture of a major piece.** Counting those too scored **65.3% ± 1.5** in fast games and
  **62.1% ± 2.9** at one second a move. Played until a royal fell, it won 49 games and lost 13.
- **Pricing or placing generals differently gained nothing.** A general's price is about right, and infiltration makes it busier
  without helping its side.

## What to do next

| Priority | Proposal | What it could be worth | Status |
|---|---|---|---|
| 1 | Enter the parent with [`ready_capture`](#the-engine-option) in the tournament | About 85 Elo from the one-second games below (95% range 45 to 130). The full 200 ms games say about 200, and the gain may shrink with more time | Built, and in the tournament since 1 January |
| Done | Make the credit cheaper | At most about 20 Elo: winning back all of the lost speed is half a doubling, and [a doubling is worth about 38 Elo](../quiet_search_20261231/README.md) at tournament time | [Built](#a-cheaper-version). No measurable gain in 240 fast games |
| Stop | Learn the leaf correction from depth-4 scores | Almost nothing. The credits already capture [nearly all that such facts can explain](#is-there-more-to-learn-at-the-leaf) | Dropped |
| Low | Price a Vice General near 400 | 51.4% ± 1.1 in 239 fast games: between a small loss and about 25 Elo | No clear gain. Not worth a tournament place yet |
| Stop | A dearer Great General, a bonus for advancing, a guarded back rank term, a longer root shortlist for generals | None gained anything | Covered below |

These Elo figures are rough. They turn a score into Elo directly, and the one-second games were mostly cut off and scored on material, which pulls scores toward 50%.

## Captures that are ready

A sweep is a slide by a range capturer, which takes everything on its way. The search stops at a set depth. If nothing large has just
been taken, it scores the board as it stands. I compared that score with a depth-4 search on 1,530 boards from 369 games.

| Known at once | Share of the difference explained | Points per point, side to move | Other side |
|---|---:|---:|---:|
| Best Great General sweep | 9% | 0.76 ± 0.08 | −0.14 ± 0.05 |
| Best sweep by any range capturer | 21% | 0.85 ± 0.05 | −0.20 ± 0.04 |
| Best other capture of a piece worth 240 or more | 17% | 0.71 ± 0.06 | −0.08 ± 0.02 |
| Both of the last two | **42%** | 0.83 and 0.76 | −0.38 and −0.17 |

Each capture counts what it takes, less the capturer if it can be retaken. The shares were measured on games left out of the fit.

I then added such a credit to the score at the end of the search, and played each version against its parent, the rank 1 agent of the kit.

| Counted where the search stops | Time | Games | Score | Mean depth, against the parent |
|---|---:|---:|---:|---:|
| All sweeps, both sides | 200 ms | 230 | 57.1% ± 1.4 | 2.72, 2.86 |
| Only our own sweeps | 200 ms | 160 | 55.0% ± 1.6 | 2.62, 2.70 |
| Only the enemy's sweeps | 200 ms | 160 | 45.9% ± 1.5 | 2.60, 2.73 |
| **Great General sweeps, both sides** | 200 ms | 160 | 56.0% ± 1.8 | 2.70, 2.74 |
| | 1,000 ms | 76 | 54.1% ± 2.2 | 4.03, 4.16 |
| **All sweeps, and our captures of majors** | about 100 ms | 160 | **65.3% ± 1.5** | 1.72, 2.08 |
| | 1,000 ms | 50 | **62.1% ± 2.9** | 3.68, 4.01 |
| Control: 70 points for having the move | 200 ms | 42 | 47.5% ± 2.1 | 2.63, 2.64 |

Longer games confirm it. These ran at 200 ms a move from fresh starting positions.

| All sweeps, and our captures of majors | Games | Score | How they ended |
|---|---:|---:|---|
| Until a lead had predicted the winner with 92% confidence for eight turns | 91 | 75.9% ± 3.6 | Stopped early, 160 were planned |
| Until a royal fell or the game was drawn | 68 | **76.2% ± 4.5** | 49 wins, 13 losses, 4 draws, 2 unfinished after 2,000 plies |

**The gain is in attack.** Fearing the enemy's sweeps alone made the agent worse. It is not just a bonus for having the move, because
the control gained nothing.

**What refutes our choices is mostly quiet.** On the 62 turns where a general move was [overlooked](#what-our-agents-miss), the best
reply to the agent's choice was a sweep or slide by a range capturer worth 30 or more only 11% of the time. So this change does not fix those turns.

### The engine option

`weights.ready_capture` in a checkpoint turns it on. [The code](../../src/search/ready_capture.rs) is separate from the lab's version and
gave the same moves, scores and node counts on 12 boards, for both trials below.

```sh
parent=pol5_6CmW10_Reply20H_NQF_Both_ExactDeep
python3 deploy/policy_v6_agents.py RUN OUTPUT $parent --ready all       # or: --ready generals
```

builds a trial of the rank 1 agent and a manifest that pairs it with its parent. `all` counts everything, and `generals` counts Great
Generals alone. I would enter `all` first.

### A cheaper version

**Off by default.** `ready_capture.early_stops` turns on everything here that can change a move. Without it an agent plays as it did before the
change: on 119 boards and seven settings, all 833 searches gave the same move, score and node count as `9cc0305`, in 11% to 27% less time.

Added 1 January 2027. The credit now stops as soon as the search window is settled, and keeps each slide as one line instead of a list of
squares. Quiescence also compares a capture with the score without the credit, since the credit goes once the capture is played.

| Boards | Depth | Setting | Positions searched | Total time |
|---|---:|---|---:|---:|
| 88 logged boards | 3 | Option off | 2.84 million | 21.1 s |
| | | Merged version | 2.93 million | 34.8 s |
| | | **Cheaper version** | 2.56 million | **27.5 s** |
| 36 logged boards | 4 | Merged version | 3.14 million | 46.2 s |
| | | **Cheaper version** | 2.50 million | **35.6 s** |
| 59 turns of [the two blowup games](../policy_v6_qsearch/README.md) | 2 | Majors only, merged | 1.68 million | 15.7 s |
| | | **Majors only, cheaper** | 1.64 million | **7.8 s** |
| | | `light` credits, merged | 1.09 million | 10.4 s |
| | | **`light` credits, cheaper** | 1.05 million | **10.7 s** |
| | | `all`, merged | 1.14 million | 12.3 s |
| | | **`all`, cheaper** | 1.06 million | **11.3 s** |

These times predate the general speedups of #380. With them, the cheaper version still reached depth 3 on the 88 boards 1.13 ± 0.02 times as fast as
the merged one (32.7 s and 26.1 s in total, against 18.8 s with the option off). So the option still costs about 40% more time to depth 3, down from about 75%.

These are single runs on a shared machine with other matches running, so small time differences mean nothing. It played the same move on 75 of the 88 boards and 31 of the 36. At 200 ms a move it scored **51.2% ± 1.3** against the merged version over 240 games.
That rules out a large loss and is too few games to show a gain this small.

**An early stop can spoil the next depth.** My first version returned limits everywhere. In the first iteration those scores order the root moves, and at
slot 22081, ply 72, the spoiled order took 66,003 positions at depth 2 instead of 13,721. The first iteration now gets exact scores,
and that turn takes 12,157. The blowups of the majors-only setting remain. They have another cause.

### Is there more to learn at the leaf?

I compared the static score with the option's own depth-4 search again, on 415 logged boards and on 404 boards after one more random move, which
looks more like where a search stops. Both come from about 229 games.

| Share of the difference explained | Logged boards | After a random move |
|---|---:|---:|
| The three credits, as set | 53% | 72% |
| The same three, refitted | 54% | 72% |
| With 20 more facts: second and smaller captures, safe promotions, threats to royals, the enemy's majors | 56% | 76% |
| A small tree model with all of them | 50% | 74% |
| A depth-2 search | 80% | 91% |

So a learned correction from such facts has 3 or 4 points left to find. What remains needs search. This judge uses the credits itself, which favors them.

**Two hanging majors at once** stood out: the side to move can save only one, and lost about 0.7 of the second. Charging for it changed the move on
1 of 40 boards and cost 15% of the speed, so I dropped it without a match.

### Two more attempts that gained nothing

Each played the agent with the credit as it is. The 200 ms games start from study games, the one-second games from holdout games.

| Change | Time | Games | Score | Mean depth, against the opponent |
|---|---:|---:|---:|---:|
| After a quiet move, no capture search for a hanging major or a promotion | 200 ms | 240 | 54.8% ± 1.2 | 3.30, 2.80 |
| The same, with [`safe_promotions`](../tree_blowups_20270101/README.md) | 1,000 ms | 74 | **49.5% ± 1.4** | 4.64, 3.98 |
| No cap on what one capture can earn, instead of 900 points | 200 ms | 240 | **49.6% ± 1.1** | 2.94, 2.93 |

**More depth is not worth much when it comes from skipping captures.** The credit and the capture search at quiet leaves mostly find the same captures. Dropping the
search makes the agent 1.7 times as fast at depth 3 and keeps 41 of 48 moves, and it won fast games. At one second it searched 0.66 plies deeper and
won nothing. I stopped that match at 74 of 134 planned games, so a gain or loss of about 20 Elo is still possible.

**A more accurate credit did not play better.** On 840 boards, 10% of them hold 72% of the credit's squared error, and sweeps worth more than 900 points are the largest
part. Without the cap the credits explain 74% of the gap to a depth-4 search instead of 69%, counting gaps up to 3,000 points. It still gained nothing in games.
I would stop improving the score at the leaf here.

## Why captures predict wins

I took the 460 decisive games that had 300 plies before the mate scores, and looked at plies 101 to 300.

| Lead of the winner in | More | Fewer | Correlation with the result |
|---|---:|---:|---:|
| Pieces taken by Great Generals | 274 | 73 | 0.49 |
| Net value won by Great Generals | 275 | 75 | 0.48 |
| Net value won by everything else | 285 | 175 | 0.35 |
| Material, already at ply 100 | 345 | 115 | **0.59** |

Put together in one regression, a thousand points won by a general move the result by 0.23 ± 0.02, and a thousand won by
other pieces by 0.20 ± 0.03. The capture counts add nothing (t = 0.1 and 0.2). Great Generals matter because they take 21%
of all enemy value, and take many small pieces at a time. That is why counting pieces makes them look unique.

## Can we tell in advance?

I used every Great General on boards 40 plies apart, fitted on the study and example games and tested on the holdout.
The "simple" forecast knows the lead, phase, remaining pieces, turn, best sweep available now and whether the general
is attacked. "Placement" adds 15 facts, such as rank, safe moves, enemy value on its lines and the sweeps it could threaten next.

| Variance explained, best of two models | Simple | With placement |
|---|---:|---:|
| What this general takes in 60 plies | 30.6% | 32.4% |
| In 150 plies | 28.6% | 28.1% |
| Change of its side's lead in 60 plies | 10.6% | 10.5% |
| In 150 plies | 9.6% | 9.3% |

**Fresh players inherit the captures more than the advantage.** I let the agent play both sides from 314 of these
boards. Beyond the simple facts, the general's captures correlate 0.30 with the recorded game, and its side's lead only 0.10.
My reading is that a busy general partly does work that other pieces would have done, while the enemy gains elsewhere.

## Does the square matter?

This is a randomized test. On 325 boards I moved one Great General to three random empty squares where it was not
attacked, and played each on for 60 plies. Effects are points of lead per standard deviation of each fact, given the sweep available at once.

| | After 8 plies | 16 | 60 | The general's own captures |
|---|---:|---:|---:|---:|
| **Further advanced** (7 ranks) | −6 (t −0.9) | −9 (t −1.1) | **−19 (t −1.1)** | **+26 (t 2.4)** |
| Nearer the side edge (5 files) | +12 (t 1.6) | +10 (t 1.1) | +13 (t 0.7) | +44 (t 3.5) |
| More safe moves (15) | +8 (t 1.1) | +8 (t 1.0) | +13 (t 0.8) | +25 (t 2.0) |
| More enemy value on its lines (318) | +40 (t 3.1) | +41 (t 2.9) | +36 (t 1.7) | +62 (t 3.3) |
| Better sweeps to threaten next (110) | +29 (t 2.9) | +24 (t 2.2) | +30 (t 1.4) | +43 (t 2.3) |

**Infiltration makes a general busier without helping its side.** A bonus for advancing would reward the wrong thing.
Targets on its lines do help, but the gain arrives within 8 plies and does not grow, so search can already see most of it.
With no sweep available, the best of up to four squares was worth 36 ± 11 points after 8 plies.

I tried the one signal that held up as a bonus: 8% of the enemy value on each general's lines. It scored
[50.8% ± 1.0](#matches).

## What is a general worth?

**Take it away.** On the same 325 boards I also removed the general. The difference includes its 855 points.

| | After 8 plies | 16 | 32 | 60 |
|---|---:|---:|---:|---:|
| All boards | 906 ± 19 | 907 ± 24 | 934 ± 32 | 994 ± 47 |
| Plies 20 to 60 | 997 ± 63 | 920 ± 74 | 1,004 ± 88 | 1,140 ± 104 |
| Plies 301 to 450 | 890 ± 21 | 930 ± 42 | 962 ± 60 | 796 ± 114 |

It may be worth more early and when the enemy has none (1,035 ± 57 against 894 ± 83 after 60 plies). Neither difference is clear.

**A Vice General may cost too much.** The same test on 331 boards gave 516 ± 22 points after 8 plies and only 376 ± 49 after 60, against
a price of 577. Unlike the Great General, its value fades. But a price of 400 scored 51.4% ± 1.1 over 239 games against the same agent with the usual price.

**Decline the trade.** Of 1,770 Great Generals taken after moving, 1,376 fell to the reply to their own move, after a
median last sweep of 1,322 points. That is mostly deliberate. I replayed 245 such trades worth 500 to 1,700 points, once as
played and once with the move of an agent that prices a general at 1,800.

| After | Gain from declining | Price at which it breaks even (90% interval) |
|---|---:|---:|
| 16 plies | −85 ± 38 | 1,083 (919 to 1,263) |
| 32 | −16 ± 46 | 896 (685 to 1,103) |
| 60 | −47 ± 64 | 997 (683 to 1,337) |
| 100 | +24 ± 75 | 780 (430 to 1,173) |

**Raise the price.** At 1,300 the agent kept a third of a general more than its opponent, and scored [49.5% ± 1.0](#matches).

This disagrees with our earlier result, [57.9% ± 4.6 at 1,710](../piece_prices_20261226/README.md#the-great-general). That was an
older engine without a policy, playing 240 games from 60 positions at 100 and 200 ms. Tournament ratings at 1,300, 1,700 and 2,200
[never separated from zero](../eval_next_steps_20261230/README.md#the-refinements). I would no longer call that change ready to build.

## Defending against raids

**Raids end on the back rank.** After ply 100, 46% of the sweeps worth 100 or more that were not punished at once landed there.
But the back rank is already well guarded: until ply 500, on average at most two of its 36 squares lack a recapture. The general
probably gets away because its sweep removes the guards on its way.

More unguarded squares do go with more captures at plies 100 to 300 (54 per standard deviation, t 3.6), but not with a clear gain
in the lead (26, t 1.0). After ply 300 it is the other way round: no more captures, and 46 points (t 2.8). With no consistent link
I did not build a term. I did not test guards at random, so this part is only a correlation.

## What our agents miss

On 385 turns where the side to move had a Great General, the agent chose a move in 800 ms. I then scored every general move by
searching the reply to depth 2, and searched the best one and the agent's choice two plies deeper.

| Another general move looks better by | Turns | Better in the deeper search by | Better at all |
|---|---:|---:|---:|
| 20 or more | 139 | 26 ± 14 | 60% |
| **100 or more** | **62 (16%)** | **85 ± 20** | **77%** |

**A longer shortlist does not help.** Keeping the ten best general moves at the root at every depth changed 6% of choices, and gained
2 ± 4 points on the 62 turns.

**The choice was overrated.** On those 62 turns the agent's own score was 169 ± 29 above the deeper value of its choice, against
68 ± 26 on 62 others. With five times as long it dropped its choice on 61% of the 62 turns and 50% of the others, but took the general move on only 10% of the 62. Some gap
is expected, because I selected turns where the choice did badly.

Examples, with the deeper values of both moves:

| Slot, ply | Played | Better general move |
|---|---|---|
| 21522, 55 | `30,15-3,15`, 480 | `22,8-26,12`, 1,021 |
| 21493, 92 | `22,0-23,0`, 2,376 | `4,21-34,21`, 2,713 |
| 21463, 42 | `29,18-30,18`, −128 | `25,18-4,18`, 151 |
| 21274, 319 | `29,0-30,1`, 13 | `30,19-1,19`, 274 |
| 21619, 454 | `24,34-24,33`, 1,987 | `28,25-20,17`, 2,242 |

All five better moves are quiet and land safely.

## Matches

Each candidate played its parent, the rank 1 agent of the kit, from 190 boards with a Great General at plies 20 to 300. Both
colours, 200 ms a move, up to 120 plies. An unfinished game counts as the leader's estimated winning chance.

| Candidate | Score | From plies 20–60 | 61–150 | 151–300 | Mean depth, against the parent |
|---|---:|---:|---:|---:|---:|
| Great General at 1,300 | 49.5% ± 1.0 | 46.1% ± 2.2 | 49.0% ± 1.7 | 51.4% ± 1.5 | 2.88, 2.88 |
| 8% of the enemy value on its lines | 50.8% ± 1.0 | 47.9% ± 1.8 | 51.5% ± 1.4 | 51.6% ± 1.7 | 2.80, 2.83 |

The number of games was fixed before the start. I looked at the score twice on the way, and changed nothing.

## Limits

- **Speed.** The replays used 60 ms a move, about depth 2, with the network replaced by a bonus for the side to move. Matches
  reached depth 2.8. At tournament time the same agent reaches about 4 to 6. A plan that needs long, accurate play could be missed here.
- **How the ready capture matches ran.** I stopped the 230-game match early, after it was clearly ahead, and the control after 42. The
  other sizes were fixed in advance, except that the slower match had 44 more games that overlapped another match. Those scored 49.5% ± 2.7 at
  about half the time, and are in the file. The 65.3% match ran wholly in such an overlap. Both sides always had the same time.
  I also dropped a first full-length match, of all sweeps without majors, after 28 games at 41.1% ± 8.7 to try stronger versions first.
- **The choice of 240 points and the credits** came from the 1,530 boards. I tried no other settings in games.
- **Unfinished games.** 88% of the price and placement games stopped at 120 plies and were scored on material, which pulls scores toward 50%. A gain
  that shows only in the mating phase would be invisible. Material was counted with the general at 855, which is slightly unfair
  to the dearer price: its extra generals would add about 140 points a game to a lead of −44.
- **One family of players.** The recorded games, the replays and the judge of the missed moves share prices and most of the search.
- **Vice Generals** were tested by [taking them away](#what-is-a-general-worth), at about depth 2, and in one short match at a lower price.
  In the records, 70% of the 511 lost were taken where they stood, most often by a Great General.
- **Many comparisons.** I looked at about 27 facts about each general. Treat a lone t of 2 or 3 as a lead.
- The coefficient of 8% came from the placement test. The match boards were not used there, but some come from the same games.
- `±` is one standard error, `t` an estimate divided by it, both clustered by game or start. About seven hours on 4 cores.

## Reproduce

`python3 tables.py` prints the figures here in about two minutes, or name one section, such as `python3 tables.py trades`. It needs
numpy, pandas, scikit-learn and statsmodels. The Vice General counts and the five examples were read off separately, from the
kit's events and from `overlook.csv`.

[`lab.patch`](lab.patch) adds the probes to a disposable checkout. It contains the
[earlier value lab](../eval_direction_20261230/README.md#reproduce) and does not belong in a tournament build.

```sh
lab=$PWD/benchmarks/generals_20261231
work=$(mktemp -d)
git worktree add --detach "$work/repo" 15d1919
git -C "$work/repo" apply "$lab/lab.patch"
(cd "$work/repo" && cargo build --locked --profile lab --bin value_lab)
probe=$work/repo/target/lab/value_lab
cd "$work"
curl -fL https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/6Cm.nnue -o 6Cm.nnue
python3 "$lab/lab.py" games
$probe gfeat net.json games.jsonl 40 > gfeat.csv
$probe holes net.json games.jsonl 40 > holes.csv
python3 "$lab/lab.py" pack
python3 "$lab/lab.py" boards
$probe garms net.json games.jsonl arms.txt fast.json 60 60 3 > arms.csv
$probe trade net.json games.jsonl trades.txt fast.json price1800.json 800 60 200 > trades.csv
$probe overlook net.json games.jsonl overlook.txt net.json 800 2 > overlook.csv
$probe versus net.json games.jsonl overlook.txt net.json keep10.json 800 4 > root_width.csv
python3 "$lab/lab.py" jobs price1300.json 190
$probe match net.json jobs.jsonl > matches.csv
# Ready captures. Positions and choices come from the data files.
tail -n +2 "$lab/ready.csv" | cut -d, -f1,2 | tr , ' ' > ready.txt
$probe ready games.jsonl ready.txt net.json 4 > ready_scores.csv
$probe leaf net.json games.jsonl ready.txt > ready_captures.csv
python3 "$lab/lab.py" jobs both.json 190
python3 "$lab/lab.py" jobs generals.json 80 --fresh --skip 140    # also attack, defense, ready and tempo
python3 "$lab/lab.py" jobs generals.json 60 --fresh --skip 80 --ms 1000
python3 "$lab/lab.py" jobs ready.json 60 --fresh --skip 220 --ms 1000
python3 "$lab/lab.py" jobs ready.json 80 --fresh --cap 600                   # the last 34 starts with --cap 2000 --to-the-end
tail -n +2 "$lab/vice_arms.csv" | cut -d, -f1,2 | uniq | tr , ' ' > vice.txt
LAB_PIECE=vice $probe garms net.json games.jsonl vice.txt fast.json 60 60 0 > vice_arms.csv
```

[`speed.patch`](speed.patch) adds the tools of the cheaper version to a checkout of this revision: `cmp` times models on given boards, `duel` plays two
checkpoints against each other, and `facts` writes `leaf_facts.csv`. `weights.ready_old` in a checkpoint selects the version merged in #372.

The replays stop when you stop them. I played the first 325 boards of `arms.txt` and 261 of `trades.txt`, a few minutes at a time
on four cores. Timed searches vary, so expect the averages and not the exact games.

| File | One row per |
|---|---|
| `generals.csv.xz` | Great or Vice General on a sampled board, its surroundings, and what it and its side did next |
| `arms.csv.xz` | board played on with the general left, removed or moved |
| `trades.csv.xz` | recorded trade, played or declined. `l` is the lead without Great Generals, `g` their difference |
| `matches.csv` | match game |
| `ready.csv` | board with its score at once and at depth 4, and each side's best captures by kind |
| `ready_speed.csv` | search of the merged and the cheaper credit |
| `leaf_facts.csv.xz` | board with its static and searched scores, and 14 facts about each side |
| `vice_arms.csv` | board played on with a Vice General left or removed |
| `ready_matches.csv` | match game of the ready capture study. `shared` marks games played while another match ran |
| `overlook.csv`, `root_width.csv`, `recheck.csv` | turn checked for a better general move, the longer shortlist, and longer searches |
