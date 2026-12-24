# V9 outcome study and second v8 search batch

The December 22 run used 16,369 finished games through slot 16459, frozen before any v9 games. A landmark is sampled before moving at each of 14 plies from 12 to 2000, if reached. The 186,001 landmarks contribute at most one game's weight per game before applying training weights. All labels are final scores from Black's side. There are no engine targets or 30-fold time weights.

The partition drops games sharing a reversed matchup or start seed across splits. The 295 reserved games each involve v8 or v8x and postdate the original material study (165 are entirely within those two generations). There are 13,470 training games and 2,604 development games. Development includes older games that helped produce the Balanced parent, and recurring players can occur across splits. The 50 development games between two v8-era agents warrant particular caution.

## Reading the results

[Development](results/development.tsv) has 150 trials. Each fit starts at Wide Balanced, uses regularized logistic loss and learns landmark-specific Black intercepts and positive scales. A common calibration procedure on the training games makes predicted outcomes comparable. Calibration and player offsets are omitted from the engine. `dev_v8` includes games involving at least one v8-era agent, `close` uses absolute parent material below 600, and the early and late subsets use ply ≤150 and ≥450. The last two columns measure disagreement with Balanced in score units and fraction of signs flipped.

[Selection](selection.json) records the 18 choices made on development performance, diversity and disagreement before examining [reserved results](results/holdout.tsv). Entries are game-weighted squared errors, changes relative to Balanced, and approximate 95% half-widths clustered by unordered opponent matchup. Smaller errors are better. They measure outcome prediction under the historical playing policies. They cannot establish playing strength, the causal price of a trade, or an unbiased winner among the 18. The 130 mixed matchups and 165 within-generation-group games are reported separately because most of the gains came against older opposition.

## Entrants

Each evaluation runs as Mat (no network), P01 (S3Ao's existing 1% residual), and B1 (P01 with the BROAD1 search settings). All three retain the Wide Balanced tactical prices. Mat and P01 use the v8 parent search. Only the new strategic evaluator replaces the raw material term. The `Hi` fits upweight games with one or two v8-era players to 31 or 81 times the training weight of older games. The lighter fresh weighting uses 9 or 15 times.

- Skill and SkillHi adjust for training-only, out-of-matchup player strength. Major refits individual major and royal prices with lighter fresh weighting.
- Counts, CopiesHi and Lead model presence, second copies and numerical superiority.
- Phase varies prices with range capturer and turning slider populations. EnemyHi uses remaining enemy pieces and majors. Density uses total pieces and majors.
- Match and MatchHi fit opposing piece identities. AlliesHi fits same-side combinations.
- Center uses advancement and edge distance. SpaceHi measures immediate empty, friendly and enemy neighbours of major pieces. SquaresHi includes advancement and promotion-zone proximity. Shelter focuses on royal neighbours. These are geometric proxies, not legal mobility counts.
- Mix and MixNew combine the best development blocks for counts, phase, interactions and placement, using pooled and fresh weighting respectively.

The separate `v8_experiments_2` cohort has B1HANG, B1CF and B1NOHR on four existing parents, plus Bal and Tac search prices on three other parent configurations. Bal transplants Wide Balanced tactical prices. Tac refits the 14 major/royal prices on recently disturbed positions with another capture or promotion in the next four plies, emphasizing imbalanced major counts. This is an outcome-trained proxy for tactical value. The six price experiments preserve their parent's raw table and residual. Fixed-point accumulation can affect rounding near half units.

## Reproduce on an analysis host

Use one thread for BLAS, OpenMP and Rayon. Work in an empty directory with RUN pointing to the corrected tournament and R pointing to the release replay tree at 46aff1ff5cd4b735b387c623a5473741690908b1 (one matching library per Rust dependency). The original frozen games.tsv, parent.json and v8 parent files are needed for exact repetition. On a fresh run replay.sh invokes freeze.py to create them. Use the same NumPy/SciPy environment as the material study.

```sh
V=/path/to/repo/training/v9
bash "$V/replay.sh"
python3 "$V/study.py"
cp "$V/selection.json" .
python3 "$V/holdout.py"
PYTHONPATH="$V" python3 -c 'import study; study.trial("tactical","tactical",sample="tactical",offset=.7)'
python3 "$V/entrants.py"
```

Admission is separate. Both binaries must support tournament-v9-protocol before registering strategic checkpoints. Never load them in older clients that ignore unknown fields. Keep the original parents and network blobs pinned.

## Before v10 — check for opening bias

In the original v9 analysis, MatchHi assigned the Bishop General negative
marginal value in 915 of 3,730 sampled side-positions. In 14 of 18 fits,
Capricorn ranked above Hook Mover. Either pattern could reflect what players
typically gain by giving up a piece in the opening. Neither establishes the
value of keeping that piece in a different position.

Use the newer tournament games to investigate before selecting v10 material
values.

- Repeat the full-game fit with the first 50, 100, 200 and 400 plies excluded
  in turn. Report remaining game counts and compare on the same surviving
  games to distinguish opening effects from selection for longer games.
- Hold out entire opening families, keeping both colors of each pair together.
  Track the frequency of negative Bishop General margins and the Capricorn
  minus Hook Mover gap across splits.
- Inspect losses of these pieces for compensation such as captures, promotion,
  opened lines or royal threats. Compare v9 with earlier agents in similar
  openings and check whether a safe alternative would have kept the gains.
- Compare unconstrained fits with fits requiring positive marginal values on
  the same held-out games. Check whether the constraint changes actual
  sacrifice decisions as well as prediction error.
