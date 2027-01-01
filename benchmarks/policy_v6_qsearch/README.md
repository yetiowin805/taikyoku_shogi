# Why does a faster evaluator sometimes get stuck at depth two?

**Open question for policy search.** Can we predict which root moves really need a full search, or improve the cheap probe so it agrees more often with verification? A reduction in retries is useful only if the agent still finds good moves. Investigate the mechanism before tuning the coefficients.

## What we observed

In policy_v6's first five Major losses (22077, 22078, 22081, 22082, 22088), Major had higher median nodes per second in each game over the first 150 plies. It stopped at depth two on 28 of its 375 turns, versus three turns at depth two or below for its opponents. All 28 stopped between iterations. The [clock](../../src/training/clock.rs) normally estimates that the next iteration costs three times the last. These games used 1+1.

Major credits ordinary captures of valuable pieces at the search horizon. Ready also credits range sweeps for the side to move and discounts enemy sweeps. Light uses smaller coefficients. A zero sweep weight does not bypass every sweep calculation in [ReadyCapture::adjust](../../src/search/ready_capture.rs). The credit affects stand pat, search bounds and potentially the size of the tree.

[Depth-two replays](depth2.csv) compare the exact same boards with the two actual configurations from each matchup, starting from cold searches. All 28 selected turns came from three games. Major searched 3,330,462 nodes against 1,428,636 for its opponents, with 1,879,779 of the 1,901,826 excess nodes in quiescence. These positions were selected because Major struggled. They cannot estimate typical speed, playing strength or how often this happens.

**A clue upstream of quiescence.** In all 20 positions where Major visited over 1.5 times as many quiescence nodes, it also had a higher reported root fail-high percentage. In the other eight this happened once. This is a retrospective split. The [root loop](../../src/search.rs) increments `root_fail_high` when a narrow probe beats its threshold and triggers a wider search. The diagnostic is an integer percentage over root probes across iterations. It does not tell us how many retries actually raised alpha or where they spent their nodes.

## Two useful contrasts

- **22081, ply 84.** Major and Ready both scored 1,200 root moves across iterations. Major reported 34% fail-high and 95,463 quiescence nodes. Ready reported 0% and 6,478. Holding the ordinary coefficient at .75 and adding only our sweep credit gave 6,439. Adding only the enemy penalty gave 97,448. The original parent took 3,668. Check whether a common tactical threat makes hundreds of quiet moves look better in the probe than they do in verification.
- **22082, plies 111 and 113.** Major sent each Flying General up the board to be taken immediately. At ply 111 Major and Ready both reported 0% fail-high and about 146k quiescence nodes, yet Ready avoided the sacrifice. Major also avoided both sacrifices at depth three in fresh searches. Use this to separate move quality from computational cost.

## Reproduce without the VPS

The two JSON files contain the first 150 moves only. Major was White in 22081 and Black in 22082. Both faced Light. Use one-based indices in the move list, not `move_number`. Player and timing metadata are placeholders. The CSV also includes 22078 (BEDT Major against Ready) as measurements only. Elapsed milliseconds are single runs on a shared tournament VPS. Prefer node counts. The original worker used #372 and #373 on the deployed policy_v5.1 base. Later builds may differ.

Use the [offline kit](../policy_four_20261231/README.md) and its public 6Cm evaluator. Rank 1 is BED. From the repository root on a build machine, set `NET` to the file path. Enemy is an offline ablation that retains Major and adds only the opponent's sweep term.

```sh
work=$(mktemp -d)
pack=benchmarks/policy_v6_qsearch
python3 benchmarks/policy_four_20261231/kit.py model 1 "$NET" > "$work/parent.json"
cargo build --locked --release -j1 --bin analyze_position
analyzer=target/release/analyze_position
python3 - "$work" <<'PY'
import json, sys
from pathlib import Path
work = Path(sys.argv[1])
for name, ours, theirs, major in [
    ("Major", 0, 0, .75), ("Attack", .85, 0, .75),
    ("Enemy", 0, .20, .75), ("Ready", .85, .20, .75),
    ("Light", .55, .13, .50),
]:
    cp = json.loads((work / "parent.json").read_text())
    cp["name"] = "pol6_BED_" + name
    cp["weights"]["ready_capture"] = dict(
        sweep=ours, enemy_sweep=theirs, major=major, generals_only=False
    )
    (work / (name + ".json")).write_text(json.dumps(cp))
PY
for pos in 22081:84 22082:111; do
  for model in Major Attack Enemy Ready Light parent; do
    echo "$pos $model"
    "$analyzer" "$pack/${pos%:*}.json" "${pos#*:}" "$work/$model.json" 2 10000
  done
done
```

Read the final depth-two line on stdout and the `ab diag` line on stderr. Discard incomplete searches. The 10-second ceiling is a guard, not the tournament clock.

## What would resolve it?

1. Attribute nodes to the first narrow probe and to each verification, by depth and root move. Record alpha, probe threshold, returned bounds, verification score, how often the retry improves the incumbent, and the largest repeated tactical lines. Check whether the extra nodes come from many retries or expensive subtrees even without retries.
2. Separate move ordering, differences between scout and full quiescence, stand-pat cutoffs and the sweep credit itself. Try to disprove the retry explanation. Avoid discarding sacrifices just because a probe is expensive.
3. Check unselected positions from the offline kit, both quiet and tactical, with the same parent and equal budgets. Include Ready against its parent. Report node and time distributions, depth reached and move quality against a stronger reference. A useful finding should generalize beyond rescuing Major. Keep proposed changes offline until reviewed.
