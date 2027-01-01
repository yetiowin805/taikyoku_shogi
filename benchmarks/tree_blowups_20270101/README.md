# Why do small evaluation changes blow up the search tree?

1 January 2027 · Offline study answering the open question of
[the depth-two note](../policy_v6_qsearch/README.md) (#379). Experiments ran on `4ebc944`. One finding became an opt-in
engine setting, `safe_promotions`.

## Short answer

**Quiescence spends at least 90% of its moves on promotions, and about nine in ten of them just lose the piece.** A Flying General that
can reach the far camp promotes by capturing something cheap there and is taken straight back. Loud promotions are exempt from
the delta, hang and top-N rules, so every leaf tries all of them. In a two-ply quiescence each one is then answered by all of
the enemy's own.

Failed root probes are real, but they multiply this waste more than they cause it. Skipping a promotion that the enemy takes
back at a loss removes both the blowups and about half of the ordinary tree.

| Same depth, with the rule | Nodes | Time | Same move | Same score |
|---|---:|---:|---:|---:|
| Major, the 19 turns of #379 in slots 22081 and 22082, depth 2 | 0.12× | 0.14× | 19 of 19 | 19 |
| Ready, the same turns | 0.25× | 0.26× | 19 of 19 | 19 |
| **Ready, 48 ordinary positions, depth 3** | **0.49×** | **0.56×** | 47 of 48 | 45 |
| Ready, 122 positions around a real promotion, depth 4 | 0.49× | 0.65× | 109 of 122 | 104 |
| Rank 1 parent, 48 ordinary positions, depth 3 | 0.51× | 0.74× | 35 of 48 | 24 |

**It has not been shown to win games at one second a move.** Ready with the rule scored 53.0% ± 1.2 at about a quarter of a second,
and 49.8% ± 1.5 at one second on held-out starts, where it reached 0.33 plies deeper. What it does reliably is remove the stalls: with
the tournament clock on the 19 turns, Major reaches depth 3.7 on average instead of 2.0, and Ready 3.9 instead of 2.9.

Ordinary positions are one random turn per pairing from the policy kit's study panel. They were not chosen for being slow.

## The mechanism

**1. The reduced probe cannot see a waiting threat.** At depth 2, late quiet root moves are first tried at depth 0. That is a
static score with the opponent to move. If the opponent already has a strong sweep ready, the probe misses it for every quiet
move at once, hundreds of moves look better than the best one, and each is searched again.

| Depth 2, 17,652 root moves over 19 turns | Major | Ready | Rank 1 parent |
|---|---:|---:|---:|
| Probes that failed high | 6,364 | 648 | 1,799 |
| Of those, reduced to the horizon | 6,349 | 641 | 1,699 |
| Of those, beat the best move when verified | **46** | 16 | 40 |
| Refuted by the turn's most common reply | 4,552 | 601 | 1,453 |
| Nodes in verification | 1,088,675 | 137,099 | 96,976 |
| Nodes in first probes | 498,636 | 430,547 | 399,593 |

This is how a small evaluation change matters. Ready's credit for the side to move's sweeps puts the threat into the static
score, so the probe already knows about it. Major has no such credit. In slot 22081, ply 84, 517 probes failed, none was
right, and one sweep, `26,13-26,35`, refuted 490 of them.

**2. Promotions make each search expensive.** They are 93% of Major's capture moves on these turns, 95% of Ready's and 97% of
the parent's, and 90% to 92% on ordinary positions. A verification searches two plies of quiescence, so the promotions of both
sides multiply. That is why a failed probe cost Major about 170 nodes when one reply refutes it.

**3. The waste needs no retries.** In slot 22082, ply 111, every agent visits about 145,000 quiescence nodes with at most
four failed probes. #379 listed this turn as a counterexample to the retry explanation, and it was right to.

| Largest over smallest tree among Major, Ready and the parent, same turn | Median | Largest |
|---|---:|---:|
| Today | 8.9 | 13.3 |
| With the rule | 1.24 | 1.49 |

**Was it root order?** The range capturer study suggested that poor depth-1 scores order the root badly. For Major, 62% of
failed probes came after the best move had already been found, so order can explain at most the other 38%.

## The rule

After making a loud promotion in quiescence, skip it if the enemy attacks the landing square and the promoter was worth more
than the net material it took. Promotions that take a royal, and recaptures of a major piece, are always searched. The main
search is unchanged, so a promotion sacrifice can still be found there. The check runs after the move because the attack query
does not see that a piece is defended by its own side.

**The parent's moves change more than Ready's, and that looks like a correction.** One ply of quiescence used to credit such a
promotion in full, because it stopped before the recapture. Ready and Major probably cancel most of it
already, because their credit for a capture that is ready counts the recapture. If so, part of what ready captures gained was this. I did
not test that.

## Is it tactically safe?

I looked for harm where it should show, at turns up to two plies before a Free King or sliding general really promoted.

| Moves that changed at equal depth, judged by longer searches without the rule | Turns | Ready as judge | Parent as judge |
|---|---:|---:|---:|
| Ready, around promotions | 13 of 122 | −11, median −26 | −20, median −4 |
| Parent, ordinary positions | 13 of 48 | +23, median +10 | +71, median +12 |

Points are the new move minus the old one. For Ready that averages about one to two points a turn lost at equal depth, against
half of the nodes saved. These are small samples and the judges still believe the promotions the rule removes.

**What it can miss:** the piece that takes back may be worth more than the promoter and be lost in return. I built a version that checks
this. It keeps 2% of the promotions the rule skips, agrees with today's move on 112 of 122 turns instead of 109, and takes 9% more time. That is
too little to justify the extra code now, but it would be the first thing to try if the rule loses games. Neither version notices when the piece that takes back is
pinned to a royal.

## What else I tried

All at depth 2 on the 19 turns and depth 3 on the 48 ordinary ones.

| Change | Major, 19 turns | Ready, ordinary | Verdict |
|---|---:|---:|---|
| Verify with a null window and short quiescence first | 0.48× | 0.99× | Helps only the selected turns. With the rule on it adds nothing |
| The same with full quiescence | 1.02× | | The saving above comes from the shorter quiescence, not the window |
| Verify with short quiescence only | 0.46× | | Changes 9 of the parent's 19 moves |
| Never reduce a root move to the horizon | 0.66× | | Ready 1.83×, parent 1.51× |
| Skip promotions whose gain cannot reach alpha | 0.85× | | Too weak. The gain looks large until the recapture |
| One promotion per piece, on top of the rule | 0.12× | 0.48× | No further gain |
| Check ordinary captures after the move too | | 1.00× | Nothing to save |

I did not try another search paradigm. The recent [tree search study](../tree_search_20261231/README.md) already favors
alpha–beta, and this waste would have hurt any search that uses the same quiescence.

## Matches

Both colors from each start, up to 100 plies, on a running clock. An unfinished game is scored by a 1.5-second search of the rank 1 parent, turned into
an expected score by 1 / (1 + e^(−lead / 1400)). `±` is one standard error over starts.

| With the rule, against the same agent without it | Increment a move | Starts | Games | Score | Ahead / behind by 300 | Mean depth, with / without |
|---|---:|---|---:|---:|---:|---:|
| Ready | 250 ms | Study | 150 | 53.0% ± 1.2 | 64 / 43 | 3.11 / 2.77 |
| **Ready** | **1,000 ms** | **Holdout** | **62** | **49.8% ± 1.5** | 27 / 25 | 4.64 / 4.31 |
| Rank 1 parent | 250 ms | Study | 40 | 55.0% ± 2.2 | 20 / 6 | 2.96 / 2.90 |

- I stopped the parent's match at 20 of 75 starts, to free the machine for the one-second games. It was ahead at the time, so treat its score as flattering.
- At one second the 95% range is about 47% to 53%. That leaves room for a gain of around 20 Elo and for a loss of the same size.
- A gain that fades as time grows fits the [quiet search study](../quiet_search_20261231/README.md#4-the-odd-even-swing), where going from depth 4 to 5 improved the move
  chosen by only 0.8 points. The small loss in move quality at equal depth above could also cancel part of it.

## What to run

1. **Ready and the rank 1 agent, each with `safe_promotions` against itself, at 1+1.** `policy_v6_agents.py --safe-promotions` builds the trial
   and its pair. Start with about 200 games each as a check that it does no harm. A 20 Elo gain needs 1,000 or more to confirm.
2. **Major with the rule.** Its results so far come from games where it often stopped at depth 2, so they say little about its evaluation.
3. **Do not make it the default yet.** If it holds at 1+1, revisit the ready-capture coefficients too, which were chosen with this waste in the tree.

**Larger ideas, in the order I would try them**

1. **A real exchange count for quiescence.** ([Checked since](../search_limits_20270101/README.md): it changes 4 moves in 100 and is not worth building.) Value a capture by playing out the takes on its landing square. It would replace the
   separate hang, delta and exemption rules and cover the two cases above.
2. **Do not open quiescence for a promotion that only loses.** The leaf still generates all of them to find out. This is a speedup
   with the same moves, and belongs with the speed study's work.
3. **Give the root probe the waiting threat.** One pass search at the root finds the reply that refutes most quiet moves. Trying that
   reply first would replace hundreds of blind probes. The rule makes this less urgent.

## Limits

- **One evaluator and a slow machine.** Everything uses 6Cm on a shared four-core container, which searches less deeply than the tournament.
- **The 19 turns were selected** because Major stalled there. The ordinary positions are the estimate of the usual gain.
- **Times were measured under load.** Compare them only within one run. Node counts are exact.
- **The matches ran before the speedups of #380 and #385.** On `5232c90`, which has both, the rule saves as much as before on the 48 ordinary
  positions: Ready 0.51× the nodes and 0.59× the time, the parent 0.51× and 0.74×. No match was played on that build.

## Reproduce

`python3 tables.py` prints every table from [results](results). In those files `ps` is the rule, `nw1` and `nw2` the two-stage
verification, `vs` short verification, `rk` no reduction to the horizon, `pd` the promotion delta with a margin of 100 and `pd1` with none,
`pk` one promotion per piece, `ps3` the version
that checks whether taking back loses, and `pt` the check after ordinary captures.

[lab.patch](lab.patch) adds these switches, per-move root traces and a bench, `tree_lab`. Never use it in the tournament. The engine's
setting gave the same move and node count as the patch in 24 of 24 depth-3 searches, 12 with it on and 12 with it off.

```sh
work=$(mktemp -d)
git worktree add --detach "$work/repo" 4ebc944
git -C "$work/repo" apply "$PWD/benchmarks/tree_blowups_20270101/lab.patch"
(cd "$work/repo" && cargo build --locked --profile lab --bin tree_lab)
bench=$work/repo/target/lab/tree_lab
"$bench" run GAMES.jsonl TASKS.jsonl VERSIONS.json 0 1 > runs.jsonl
"$bench" match GAMES.jsonl STARTS.jsonl VERSIONS.json 0 1 100 > games.out
```

`GAMES.jsonl` and the match starts come from `lab.py games` and `lab.py starts` of the
[quiet search study](../quiet_search_20261231/README.md#reproduce). A task is `{"game": "slot21428", "ply": 41}`, and a version is
`{"name", "model", "sw": "ps=1", "depth" or "ms" or "bank"}`. Build Ready and Major from the kit's rank 1 model as in #379.
In a match, the first version is the base, the second scores the final position and the others are candidates.
