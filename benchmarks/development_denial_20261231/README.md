# Where is the Elo in development and denial?

1 January 2027 · Offline study at `cfa65c7`, last matches on #372 (`0f7288f`) · Adds two settings, off by default. No agent or tournament setting changes.
Answers the development and denial brief in [#371](https://github.com/yetiowin805/taikyoku_shogi/pull/371).

**Mostly in seeing promotion threats sooner, not in knowing better squares.** Crediting a promotion that is ready to play gained about 50 to 80 Elo on top of
the ready captures of #372. It held at 500 ms a move from holdout games and on a phase-table agent. The setting is merged, off by default, and **ready to enter**.
A second setting, for an intact front line, is [probably a small gain](#the-second-round-the-front-line-and-less-walking).

- **Our sense of where pieces belong is close to as good as it can cheaply get.** Thirteen preferences, tried together in 774 games, each came out within
  about 10 Elo of zero. Moving pieces by hand and playing on agrees.
- **Developing big pieces early can hurt.** A Free King or Vice General moved from home to an open, unattacked square cost its side about 80 to 180 points.
- **Denial is undervalued but rarely misplayed.** Stopping a ready promotion is worth 180 points more than our search says, yet the search
  usually stops it anyway. Perfect pricing would win about 40 points each time.
- **My first candidate faded.** Crediting ready promotions scored 60.2% ± 2.4 at 200 ms a move, then 52.3% ± 2.2 at 500 ms from holdout games.
- **Learning long-term value did not scale.** With twice the boards, simple counts explain about 2% of it on unseen games, far short of the 15% I had set for going on.

## How much each direction could be worth

| Direction | Elo | How I know |
|---|---:|---|
| Ready captures at the leaf ([#372](https://github.com/yetiowin805/taikyoku_shogi/pull/372)) | about +85 | Measured by that study: 62.1% ± 2.9 at one second a move |
| **Ready promotions on top of those** | about +50 to +80 | Measured here: 57.2% to 61.5% in three matches, up to 500 ms a move |
| Ready promotions alone | 0 to +40 | Measured here at 500 ms: +16 ± 15 |
| Perfect choices between promoting, denying and something else | about 30 at most | 41 to 67 points per decision, a few decisions a game¹. Seeing threats sooner can add more, because it also steers the moves before |
| Better squares for any one kind of piece | under 15 | The screen below. Several real effects could add up to more |
| Stopping a quarter of enemy promotions at no cost | about 25 | They gain 690 points a side per scratch game¹ |
| **An intact front line and half the walking credit** | 0 to +50 | Measured here at 300 ms from holdout games: +26 (−1 to +54) |
| Long-term value nobody sees yet | unknown, and simple counts cannot reach it | Worth 400 to 570 points (sd) per board, shared by both replays |

¹ Uses 0.15 Elo per point of final lead on a board of 500 pieces, from the same formula that scores unfinished games. Treat it as an order of magnitude.

## What to run

| Priority | What | Parent | Question |
|---|---|---|---|
| 1 | **Ready promotions: 50% for the side to move, 30% against it** | An agent that has `ready_capture` | **Enter it.** Does it hold on the tournament clock? About 200 games, colors swapped |
| 2 | **The front line and half the walking credit** | An agent with both ready credits | Is it worth about 25 Elo? Put it in the next agent we build on ready promotions. A test of its own needs about 700 games to see 25 Elo |

I would not spend games on route-aware walking credit, more walking credit, bonuses for unblocking or advancing Free Kings, Vice Generals or Chariot Soldiers,
general advancement of any class, or credit for attacking a royal at the leaf.

## The matches

| Candidate | Opponent | Starts from | Time a move | Games | Score | Elo (95%) | Last royals taken, lost |
|---|---|---|---:|---:|---:|---:|---:|
| Ready promotions, 50% for both sides | Rank 1² | Study | 200 ms | 160 | **60.2% ± 2.4** | +72 (+38 to +106) | 29, 4 |
| The same | Rank 1 | Holdout | 500 ms | 72 | 51.9% ± 3.8 | +13 (−38 to +65) | 9, 2 |
| The same, both sides with mate detection | Rank 1 | Holdout | 500 ms | 82 | 52.6% ± 2.6 | +18 (−17 to +53) | 5, 4 |
| Walkers keep 33% of their credit once cut off | Rank 1 | Study | 200 ms | 160 | 50.7% ± 2.1 | +5 (−23 to +33) | 8, 15 |
| **Ready promotions, 50% to move and 30% against, plus ready captures** | Rank 1 plus ready captures | Study | 150 ms | 244 | **58.5% ± 1.7** | +60 (+36 to +83) | 29, 12 |
| **The same** | The same | Holdout | 500 ms | 90 | **57.2% ± 2.6** | +50 (+15 to +87) | 10, 1 |
| **The same, on phase tables**³ | Phase tables plus ready captures | Study | 300 ms | 120 | **61.5% ± 2.4** | +81 (+47 to +117) | 20, 3 |
| **Front line credited, walking credit halved** | Phase tables plus both ready credits | Holdout | 300 ms | 200 | **53.8% ± 2.0** | +26 (−1 to +54) | 15, 12 |
| Credits for attacked royals, 150 and 75 points | Phase tables plus both ready credits | Study | 200 ms | 160 | **43.5% ± 2.1** | −45 (−74 to −17) | 16, 21 |

² `pol5_6CmW10_Reply20H_NQF_Both_ExactDeep`.
³ The equivalent of `pol5.1_R20_B_ED_Temp`, with tables I rebuilt from the evaluation study.

Each start is turn 60 to 240 of a recorded game that its player scored within 500 points of level. Both colors are played.
A game ends with a royal captured, a draw, a lead that has predicted the winner with 92% confidence for eight turns, or after 300 plies.
Unfinished games count as the leader's estimated winning chance. Match sizes were fixed in advance, although I looked while they ran.

**Why did the gain fade?** I changed both the time and the starting games, so I cannot fully separate them. The likely reason is depth. At 200 ms agents search 2.9 plies
and at 500 ms 4.0, and one more ply sees a ready promotion without help. Much of the early lead was also 29 last royals to 4, mostly from promoting
beside them, and that did not repeat.

**The new version held where the first faded.** Two things differ: it pays the opponent's threat less, because we may still stop it, and both players already see ready
captures. I have not tested which matters. In the 500 ms match I replayed 18 games that my other work on the machine had slowed down. Nobody has tested it together with the
conditional Shitennou and Chariot Soldier prices of [the royal study](../royal_gains_20270101/README.md), and the gains may overlap.

**To enter it,** run `python3 deploy/policy_v6_agents.py RUN OUTPUT PARENT --ready promotions`, where PARENT already has ready captures. It writes the agent and a `pair.json` against its parent.

## Where pieces stand

**A screen of sixteen preferences at once.** Both players were the rank 1 agent, and each got its own random mix: every preference on or off, or for or against.
Every game then tests all sixteen. 774 games at 80 ms a move, from turns 8 to 150, both colors with the same mixes.

| Preference at full dose | Elo | | Preference at full dose | Elo |
|---|---:|---|---|---:|
| **40 points for having the move**⁴ | **+28 ± 8** | | Medium pieces defend ranks 8–13 | +6 ± 5 |
| **Ready promotions at 50%**⁴ | +15 ± 9 | | Clear squares in front of leaders | +2 ± 5 |
| Advance small promoters | +8 ± 5 | | Light pieces leave home | +1 ± 5 |
| Advance Chariot Soldiers | +7 ± 4 | | Centralize bigger pieces | +1 ± 4 |
| Sliders leave home | +7 ± 5 | | 50% more walking credit | −1 ± 4 |
| Vice Generals leave home | −1 ± 5 | | Free Kings leave home | −4 ± 4 |
| Weigh enemy walkers 30% above, our own 30% below | −4 ± 5 | | Advance infantry | −5 ± 4 |
| Promoted pieces go deeper | −5 ± 5 | | Cut-off walkers lose 67%⁴ | −15 ± 9 |

⁴ On or off. The others compare a dose with the parent, estimated from a dose for and a dose against.

With sixteen tries, one or two at twice their error are expected by chance. The bonus for having the move clears that at this speed, and matches the
[evaluation study](../eval_direction_20261230/README.md). But #372 gave 70 points at 200 ms and scored 47.5% ± 2.1, so I would not rely on it alone.

**Then I changed boards by hand.** I moved a few unattacked pieces of one side to empty, unattacked squares further up, then did the same for the other side, and played
both boards on for 100 plies. Half the difference is what the change is worth.

| Change for one side | Boards | Evaluation says | After 32 plies | After 100 |
|---|---:|---:|---:|---:|
| Two walkers, 6 ranks up | 83 | +226 | +169 ± 28 | +97 ± 53 |
| Six light pieces, 3–6 ranks up | 83 | +13 | +59 ± 34 | +21 ± 57 |
| One Chariot Soldier, 6–8 ranks up | 84 | +15 | +66 ± 35 | −26 ± 54 |
| Four sliders, 5–9 ranks up | 83 | +13 | −31 ± 33 | +7 ± 55 |
| Twelve cheap pieces, 3 ranks up | 84 | −1 | −11 ± 28 | +12 ± 55 |
| **One Free King, 6–14 ranks up** | 84 | **+55** | **−136 ± 39** | −93 ± 59 |
| **One Vice General, 6–14 ranks up** | 45 | +9 | **−177 ± 63** | **−183 ± 49** |
| Two free moves, captures allowed | 82 | +669 | +566 ± 72 | +574 ± 85 |
| Six light pieces *removed* from the front line, not the rear | 239 | n/a | −11 ± 18 | −89 ± 34 |

- **Exposed leaders become targets.** These squares were safe when I chose them, and the loss appears within 16 plies. They were random squares, so a well-chosen one may be fine.
- **The front line is real but small.** Light pieces 8 to 10 ranks from home predicted 38 to 57 extra points each in two separate sets of boards. Removing them showed
  about 15 ± 6. Most of the prediction was that sides with an intact front are doing well for other reasons. This is the one cheap form of early denial I found.
- **The walking credit decays.** It is right for 30 plies and looks about twice too high after 60, perhaps because defenders catch up.

## The second round: the front line, and less walking

I repeated the screen on the stronger parent, phase tables with both ready credits, at 120 ms a move. This time I also varied the credits themselves.

| 1,024 games, one dose against the parent⁵ | Elo | | | Elo |
|---|---:|---|---|---:|
| **12 points for each light or medium piece on ranks 8–13** | **+16 ± 4** | | Our ready promotion, ±25 points of share | +4 ± 4 |
| **Walking credit, ±50%** | **−12 ± 4** | | Their ready promotion, ±20 | +1 ± 4 |
| Our ready sweep, 51% or 100% instead of 85% | −8 ± 4 | | 24 points for having the move | −2 ± 4 |
| Their ready sweep, ±20 | +7 ± 4 | | Advance infantry | −5 ± 4 |
| Our other ready capture, ±25 | +4 ± 4 | | Sliders leave home | +3 ± 4 |

**The merged credits are about the right size.** None moved by more than twice its error. Having the move, which looked best in the first screen, is worth nothing here.

A third screen of 813 games split the front line up. Light pieces cost 12 to 60 points, medium ones 60 to 300, cheap ones less.

| On, against off | Elo | | On, against off | Elo |
|---|---:|---|---|---:|
| **36 points for each light piece on ranks 8–10** | **+23 ± 9** | | 6 points for each cheap piece on ranks 8–10 | −13 ± 9 |
| The same on ranks 11–13 | −9 ± 9 | | Full walking credit instead of 25% | −10 ± 9 |
| 36 points for each medium piece on ranks 8–10 | +8 ± 10 | | Free Kings leave home, per dose⁵ | −3 ± 4 |
| The same on ranks 11–13 | +10 ± 9 | | Vice Generals leave home, per dose⁵ | −4 ± 5 |

⁵ Estimated from a dose for and a dose against, as above.

**These agree with the boards I changed by hand.** There too, light pieces on the front line were worth about 15 points each, the walking credit looked twice too high, and
sending leaders out early did not pay. Three kinds of evidence point the same way, which is why I trust the direction more than the size.

**Then I fixed one setting and matched it on holdout games.** It pays 30 points for each light piece on ranks 8–10, 15 and 12 for medium pieces on ranks 8–10 and 11–13,
and halves the walking credit. It scored 53.8% ± 2.0 at equal time and searched as deep as its parent. The interval just includes zero, so call it probable. It promotes less, 642 points
a game against 735, and wins anyway. I did not test its parts separately.

To build it, run `python3 deploy/policy_v6_agents.py RUN OUTPUT PARENT --formation`, where PARENT already has both ready credits.

## What each kind of move is worth

I took real positions from the study games and let the agent pick two moves: its favourite inside a class, such as "stops a ready promotion",
and its favourite outside it. It then played both on against itself for 100 plies at 50 ms a move. If the evaluation priced the class
correctly, the two columns on the left and right would agree.

| Best move of this kind, against the best other move | Positions | Our search says (depth 3) | After 16 plies | After 32 | After 100 |
|---|---:|---:|---:|---:|---:|
| **Stop a promotion that is ready** | 389 | +163 | **+337 ± 43** | +342 ± 46 | +362 ± 68 |
| **Promote a Chariot Soldier now** | 230 | −60 | **−451 ± 53** | −438 ± 66 | −355 ± 98 |
| Promote a Free King now | 255 | −133 | −130 ± 40 | −138 ± 53 | −225 ± 85 |
| Advance a walker¹ | 174 | −27 | −69 ± 27 | +8 ± 42 | −57 ± 84 |
| Clear a path for a Free King | 168 | −41 | +21 ± 25 | +35 ± 30 | −35 ± 76 |
| Clear a path for a Chariot Soldier | 64 | −50 | 0 ± 49 | +15 ± 74 | −11 ± 124 |
| Cut an enemy runner's safe route early | 73 | −36 | +30 ± 48 | +10 ± 79 | +16 ± 162 |

¹ Poisonous Serpent, Fire General, Water General or Old Kite. Points are material plus walking credit, for the side that moved. The last four rows leave out
positions where the search called the move more than 100 points worse.

**The promotion can wait.** After the soldier promotes, its side loses a median 335 points over the next eight plies, while the other move
gains a median 505, exactly the price of the promotion. The new Shitennou itself is seldom lost: 8% within eight plies.
So the cost is the tempo. Even where the search preferred promoting by 344 points on average, it came out at −108 ± 42.

**It is not an artifact of fast play.** I repeated 100 of each at 500 ms a move, where the agents reach depth 4.

| After 16 plies | 50 ms a move | 500 ms, same boards |
|---|---:|---:|
| Promote a Chariot Soldier now | −373 ± 80 | −359 ± 72 |
| Stop a promotion that is ready | +413 ± 102 | +326 ± 78 |

**A Free King is different.** The search already prices its promotion correctly at 16 and 32 plies. It becomes a Great General for only 164 points,
and is the most reliable developer we have: 2% are taken at once, 84% live 60 more plies, and they net 610 points
in that time. That is a description, not proof that promoting them sooner would help. Played out, sooner did not help.

**But the search already chooses well.** A wrong price matters only when it changes the choice. Where the search turned a denial down, the denial was worth
+49 ± 58. The best fixed correction would win 41 points per denial decision and 67 per Chariot Soldier decision after 16 plies, and less after 100. Both are fitted on the same
positions, so they flatter. That is why a large error in value turned into a small gain in games.

## Denial

An opponent's safe promotion worth 160 or more becomes available 6.7 times a game.

| The reply | Stops it | Leaves it |
|---|---:|---:|
| Takes the piece | 141 | |
| Captures something else | 72 | 465 |
| Quiet move | 704 | 840 |

- **59% are left standing after the first reply,** and 39% of those are played on the very next move.
- **Late denial works.** The gain from stopping one is visible within eight plies and does not fade. The threat only has to be recognized two plies earlier.
- **It matters whose turn it is.** On 716 boards, a depth-4 search ended up worth 0.49 ± 0.09 points more per point the side to move could gain by promoting,
  and 0.33 ± 0.06 less per point its opponent could. The last candidate uses 50% and 30%.
- **Early denial is unproven.** Walkers that promote cross rank 13 a median of 22 to 38 plies before they do, so there is time. But cutting the route early
  gained 16 ± 162 points. The sample is small, and could hide a gain of 300.

**Route matters more than distance.** I followed walkers that had reached rank 13 and asked whether they went on to promote and live ten more plies.

| Ranks from home edge | Safe route, study | Cut off, study | Safe route, holdout | Cut off, holdout |
|---|---:|---:|---:|---:|
| 13–15 | 37% | 12% | 44% | 22% |
| 16–18 | 43% | 14% | 55% | 9% |
| 19–21 | 46% | 19% | 44% | 8% |
| 22–24 | 49% | 9% | 49% | 8% |

This survives controls for the material lead, rank, piece and being attacked (z = −3.8 on study, −2.2 on holdout). A safe route is one
the piece can walk without landing on an attacked square. Yet charging for it scored 50.7%. It is a good predictor that changes few decisions: one position in five has such a walker,
and most of those have a safe route.

## Development

**Most Free Kings never get out.** Of those that start a game, 61% are captured without having moved, and 16% promote. Those shut in at home from
turn 150 to 400 promote 18% of the time, against 77% of those with a safe two-move route (only 26 observations). That looks like an argument for unblocking them, and
it is why I tested it. The gain was 21 ± 25 points after 16 plies and −35 ± 76 after 100. So the blocked ones mostly belong to sides that are cramped for other reasons. An
[earlier study](../eval_direction_20261230/README.md#trapped-majors-a-good-story-that-failed) of trapped majors ended the same way.

**The walking credit is right for the next few moves.** On boards where the search was close to indifferent, one more step by a walker was worth nothing extra.
[Earlier work](../eval_next_steps_20261230/README.md#the-refinements) found that 80% was too much and 20% about the same.

**Which promotions last?** All 561 games. Net captures exclude the promoting move.

| Piece | Promotions | Taken at once | Taken within 60 plies | Net captures in 60 plies |
|---|---:|---:|---:|---:|
| Free King | 360 | 2% | 16% | 610 |
| Fire General | 198 | 3% | 13% | 383 |
| Poisonous Serpent | 241 | 1% | 9% | 201 |
| Vice General | 648 | 59% | 75% | 361 |
| Chariot Soldier | 828 | 33% | 50% | 126 |

Vice Generals usually promote at the end of a raid that has already won 966 points. The promotion is incidental.

## The examples in the brief

- **21679, White 292.** The soldier's promotion was ready from turn 289, and Black used both replies for Hook Mover moves. Neither the parent nor the candidate
  stops it at depth 4. The term makes such threats matter more, but it does not see that this one mates.
- **21649, Black 119.** At depth 4 the parent repeats the game's 118th move. The candidate plays 18,28-16,29 instead.
- **21545, White 106.** Both keep the game's move and let the Vice General promote.
- **21558, Black 167.** The Free King's promotion was ready for four of White's turns. At turn 164 the candidate plays 1,23-7,17 where the parent
  plays 23,24-24,24. I have not checked whether either change is better.

## The policy cannot see that a piece is defended

The policy asks whether a square is attacked by the side that already occupies it. The engine always answers no, because a piece cannot
land on its own color. So the check for "will they recapture?" never fires when a capture lands on an enemy piece.
On eight study games, 6,503 of 6,748 such captures could be recaptured, and the query reported none.

It affects `best_take` and `approx` in [`features.rs`](../../src/search/policy_v1/features.rs), which feed the reply features, the exact features and the exchange order, and also the "defended" flags.
The networks were trained on these numbers, so correcting the code alone would feed them inputs they have never seen. Relabel, retrain, then compare.
This belongs to the search work. I did not measure its cost in strength.

## What else does the leaf miss?

I compared the leaf score, with both credits, to a depth-4 search on 1,786 boards from the study games. The typical gap is 210 points. Eleven simple facts about each side explain 17% of
what is left, so the remaining threats are worth less than the two already credited.

| At the leaf | The deeper search adds | Share of boards |
|---|---:|---:|
| A royal of the side to move is attacked | −150 ± 30 | 6% |
| The side to move attacks a royal | +78 ± 20 | 4% |
| Its best safe capture under 240 points, per point | +0.45 ± 0.11 | 67% |
| The opponent's best safe capture, per point | −0.17 ± 0.07 | 76% |

**Paying for attacks on royals lost games.** I added the first two rows to the leaf score, and it scored 43.5% ± 2.1. A likely reason is that a check is easy to give and easy to
answer, so the agent chases it instead of anything lasting. I have not confirmed that. The lesson for a learned correction is that predicting a deeper search is not enough.
Every term still has to win games.

## Could we learn development instead?

**Not this way.** Every screen plays each starting board twice, so the two games show what lies in the board itself and not in luck. They agree on a later lead that our static score misses,
with a standard deviation of 400 to 800 points. That is a lot of value. I asked how much of it eleven simple counts could learn, such as the front line, rank totals and safe promotion squares.

The first two sets of boards looked promising: 8% one way and 4% the other. The rule I set was to stop under 15% on held-out games. The later screens doubled the boards, so I could check
without new continuations. These are five-fold tests that keep each recorded game on one side.

| Boards fitted on | Share of the shared part explained | Slope (1 is perfect, 0 is nothing) |
|---:|---:|---:|
| 250 | 0.0% | 0.26 ± 0.19 |
| 500 | 0.9% | 0.46 ± 0.19 |
| 1,000 | 1.3% | 0.52 ± 0.17 |
| 1,504 | 2.3% | 0.64 ± 0.19 |

There is a real signal, but it grows slowly. The earlier 4 and 8% were also scored more kindly: they let the prediction be rescaled after seeing the answers. **So I would not run the 10 CPU-hour version
with these counts.** Small decision trees did no better.

**What could still work** is a network that sees the whole board, trained on outcome minus search score, because most of the value is in something the counts do not describe. That needs far more boards
than the 7,000 I proposed, so the tournament's own games are the natural source. Better still are changes made by hand: the front line looked three times better in observed games than when I changed it.

Learning *which* promotions to deny is cheaper, since the effect arrives by ply 16 with half the noise. But only about 40 points per decision are left there.

## Limits

- These games are shorter and faster than tournament games, and such matches [have overstated gains before](../eval_next_steps_20261230/README.md#two-rules). Mine did.
- The screen runs at 80 ms, about two plies. A preference that only helps a deep search would not show.
- I stopped the front-line test at 239 of 397 boards, the other changes at about half of 165 and the screens at 774 and 1,024 of 2,400 and 813 of 1,600 games, to free the machine. Results were visible when I did.
- `±` is one standard error, clustered by game for positions and by start for matches.
- The agent chooses both moves of a pair. The favourite of 500 moves is overrated more than the favourite of five, which flatters the small class a little. The
  Chariot Soldier result goes the other way.
- Continuations use one agent against itself. A better defender might punish waiting more.
- "Safe" means not attacked now. The term counts only landings on empty squares.
- I dropped one planned class, denying Flying General promotions (115 points), before playing any of it out.

## Reproduce

`python3 tables.py` prints the tables from the files here, or name a section, such as `python3 tables.py matches`. It needs numpy, pandas and statsmodels, and scikit-learn for `learn`.
To rebuild them, take `kit.py` from #371 and apply [`lab.patch`](lab.patch) to a disposable checkout of `0f7288f`, the head of #372. The matches with ready captures
and the fits of the leaf score ran there. Everything else ran the same probes on `cfa65c7`. It never belongs in a tournament build.

```sh
lab=$PWD/benchmarks/development_denial_20261231
export KIT=/path/to/policy_four_20261231
work=$(mktemp -d)
git worktree add --detach "$work/repo" 0f7288f
git -C "$work/repo" apply "$lab/lab.patch"
(cd "$work/repo" && cargo build --release --locked --bin dev_lab)
probe=$work/repo/target/release/dev_lab
cd "$work"
curl -fLO https://github.com/yetiowin805/taikyoku_shogi/releases/download/policy-v1-lab-20261228/6Cm.nnue
python3 "$KIT/kit.py" model 1 6Cm.nnue > rank1.json     # add --mates for the matches with mate detection
python3 "$lab/lab.py" games
python3 "$lab/lab.py" models rank1.json
for s in study holdout; do
  $probe scan rank1.json games_$s.jsonl 10 110 > scan_$s.csv
  $probe threats rank1.json games_$s.jsonl 110 > threats_$s.csv
done
python3 "$lab/lab.py" join && python3 "$lab/lab.py" positions
mkdir arms && $probe arms rank1.json games_study.jsonl c_deny.txt deny > arms/deny.0     # and the other classes
python3 "$lab/lab.py" branches
$probe branches rank1.json games_study.jsonl rank1.json branches.jsonl 50 100 1 > branches.csv
python3 "$lab/lab.py" jobs ready50 rank1 200 80 study m1 jobs.jsonl
$probe match rank1.json jobs.jsonl > match.csv
$probe defended rank1.json games_study.jsonl 40
# second round: the screen, changed boards, ready promotions on top of ready captures
python3 "$lab/lab.py" screen 1200 80
for k in 0 1 2 3; do
  $probe screen rank1.json screen.$k.jsonl > screen.$k.csv
  $probe dump rank1.json screen.$k.jsonl > dump.$k.csv
  $probe features rank1.json screen.$k.jsonl > features.$k.csv
  $probe safe rank1.json screen.$k.jsonl
done > safe.jsonl
python3 "$lab/lab.py" front && python3 "$lab/lab.py" surgery
$probe branches rank1.json games_study.jsonl rank1.json surgery.0.jsonl 50 100 1 > surgery.0.csv
$probe choose cap.json games_study.jsonl c_deny.txt 4 0 > ready.csv     # mine: a sample of 720 threats and the turns after them
python3 "$lab/lab.py" jobs cap_promo cap 150 240 study m3 jobs.jsonl     # then 500 60 holdout m4
# the later screens and the formation match, where tab_promo is the phase-table agent with both ready credits
for name in credits front formation; do
  python3 "$lab/lab.py" rerun $name
  $probe screen rank1.json $name.0.jsonl > $name.0.csv     # and .1 to .3
done
$probe leaf cap_promo.json games_study.jsonl boards.txt 4 > leaf.csv     # eight random turns a game
```

`LAB_SHARD=0/4` to `3/4` splits any probe over four cores. The probes print search diagnostics to stderr. Timed searches vary, so expect the averages and not the exact games.

| File | One row per |
|---|---|
| `branches.csv.xz`, `branches_500ms.csv` | position played on from two moves, `_i` inside the class and `_o` outside |
| `matches.csv`, `screen.csv.xz`, `screen2.csv.xz` | scratch game, game with random preferences (`_a` and `_b`) |
| `surgery.csv.xz` | continuation of a changed board, `b` if Black's was changed |
| `boards.csv.xz` | starting board: Black minus White counts, and Black's later lead in two games |
| `leaf.csv.xz` | position: leaf score, depth-1 and depth-4 scores, and what each side has ready (`m_` to move, `h_` opponent) |
| `ready.csv` | position searched to depth 4, with the best ready promotion of each side |
| `threats.csv.xz` | turn on which the opponent could promote safely next |
| `walkers.csv.xz`, `free_kings.csv.xz` | sampled piece, every ten turns |
| `lives.csv.xz`, `promotions.csv.xz` | starting piece, promotion |
