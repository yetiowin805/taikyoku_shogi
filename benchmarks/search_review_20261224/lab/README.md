# Offline search lab

Why did a move look bad before search and good three plies later? Would another evaluator agree? Does the decision survive if the opponent gets to start from a specific reply?

This is a small companion to the [search review](../README.md). It contains **79 decisions from 16 games**, nine frozen tournament profiles and a command-line interface to the [existing tactical tree worker](../../../src/bin/tactical_tree_worker.rs). The game prefixes preserve move history. You can explore the original line or branch at any legal move. No tournament database, server credentials or training environment are needed.

The [complete game records](../corpus/README.md) include outcomes for all 16 sources, a larger recent sample, fitted ratings and the history of the 1% residual. Use the slot and one-based action index to join these records to the cases below. The small replay files in this directory still omit outcomes.

## Start here

If you only have the [portable archive](https://github.com/yetiowin805/taikyoku_shogi/releases/download/search-lab-20261224/search-lab-linux-x86_64.tar.gz), extract it and enter `search-lab/lab`. It already contains the Linux worker, both material controls and the review. The separate network is optional.

Use Python 3.11 or newer with the standard library. Run these commands from the directory containing `lab.py`. Listing the positions needs only the repository.

```sh
python3 lab.py list --tag gap
python3 lab.py fetch
python3 lab.py run 17341-211 --agents balanced-mat density-mat
```

`fetch` explicitly downloads the checksum-pinned Linux x86-64 worker from the [research release](https://github.com/yetiowin805/taikyoku_shogi/releases/tag/search-lab-20261224). No build is needed on that platform. The two material agents already work at this point.

To include the leading tournament profiles, fetch their **one shared 495 MiB network**. This is the scaled S3Ao P01 file. An unscaled v7 network of the same size has a different checksum.

```sh
python3 lab.py fetch --network
python3 lab.py run 17341-211 --agents broad1 hang density phase
```

For a disconnected machine, run the fetch on a connected Linux x86-64 machine and copy this whole directory, including the worker and `agents/s3ao-p01.nnue`. The `list`, `check` and `run` commands make no network requests. On another platform, see [Building from source](#building-from-source). A supplied executable is used as-is. `python3 lab.py check` verifies replay and the two controls. Add `--network` to check all nine profiles.

## What to look for

**Judgment versus calculation.** On 17341-211, the recorded BROAD1 agent evaluated the position at −345 before search and +994 after depth four. Compare evaluations on the same board. Do the agents disagree immediately, or only after searching?

```sh
python3 lab.py run 17341-211 --agents broad1 density phase --static
python3 lab.py run 17341-211 --agents broad1 density phase --depth 4 --ms 1500
```

**Discovering a reply versus understanding it.** On 17341-295 the same player's searched score went from −96 to −1177 four recorded actions later. Follow the actual line and see how early the objection becomes visible. Starting at a child gives the engine a fresh search there. A different view from the child can suggest where to look, but cannot tell you whether the parent pruned the move.

```sh
python3 lab.py run 17341-295 --agents broad1 retx
python3 lab.py run 17341-295 --after played played --agents broad1 retx
python3 lab.py run 17341-295 --after played played played played --agents broad1 retx
```

**Plausible alternatives.** Use `--legal` to see one-based move IDs and labels. Each number belongs to its own position. For example, inspect move 1, then list its replies. Use the ID shown in the search output to follow a preferred move. `played` is available only while the path matches the recorded prefix. Keep the worker version fixed when reusing IDs.

```sh
python3 lab.py run 17332-51 --legal
python3 lab.py run 17332-51 --after 1 --legal
python3 lab.py run 17332-51 --after 1 --agents broad1 hang
```

One point of disagreement surfaced in the [worker check](https://github.com/yetiowin805/taikyoku_shogi/actions/runs/51686975910). After Black's recorded action in 17332-51, both agents evaluated Black as ahead, but by different amounts. At depth two, BROAD1 preferred White's `10,26-9,25`, while Density preferred `31,33-0,2+`. Here is the comparison and each agent's view after forcing the other's choice.

```sh
python3 lab.py run 17332-51 --after played --agents broad1 density --depth 2
python3 lab.py run 17332-51 --after played 449 --agents broad1 density --depth 2
python3 lab.py run 17332-51 --after played 39 --agents broad1 density --depth 2
```

The move numbers refer to the released worker. Confirm the labels with `--after played --legal` on another build. A forced continuation changes the search horizon. Agreement there can help distinguish finding a candidate from recognizing its consequences.

**Where calculation stops.** `--q-only --depth 2` runs a standalone quiescence probe. It starts without the previous landing square or the normal leaf's context-dependent restrictions. `--q-depth 2` instead changes the configured quiescence limit inside the regular search. Other gates and caps still apply. Neither command exposes the full internal tree.

## Reading a result

- Scores use Black's perspective throughout. The recorded root line describes the original decision even when you branch. Output below it describes the position after the specified moves.
- By default, the original profile searches to depth three with a 1,000 ms limit. Each agent gets its own time budget. These are fresh searches without live clock management, past search caches or an exact reproduction of tournament timing. If the search stops early, compare completed iterations at like depths.
- `--json` exposes worker events, root candidates, timing, node counts and selected depth. Candidate scores are heuristic and can be bounds. Only the top twelve reported candidates are included. Their absence cannot establish that a move was skipped.
- Material is the direct piece-price sum. Static evaluation can also include contextual terms. Disagreement and large score movements are clues. A deeper search or a game outcome alone cannot establish the correct value.

## Which comparisons isolate a question?

The four source agents are `broad1`, `hang`, `density` and `phase`. Full tournament IDs and the source checkpoint fingerprints are in [agents.json](agents.json). The [profiles](agents/) retain the deployed weights and search defaults. Only the network path was made relative and JSON formatting changed. Source hashes refer to the original files.

- **Material and positional guidance.** `balanced-mat` and `balanced-p01` share a search and material table. `density-mat` and `density-p01` provide the corresponding comparison on v9 Density. P01 adds the scaled residual. A change in the final move may involve ordering, pruning or leaf values.
- **Tactical breadth and depth.** Compare `balanced-p01` with `broad1`, or `density-p01` with `density`. Each pair shares evaluation. The BROAD1 profiles change two quiescence settings together. `hang` changes the exposure threshold relative to `balanced-p01`.
- **Material context.** `broad1`, `density` and `phase` share search defaults and the P01 network. Density depends on remaining pieces and majors. Phase uses the populations of range capturers and turning sliders.
- **Recapture geometry.** `retx` shares the BROAD1 parent and adds the route-aware recapture trial.

## Building from source

The tournament used versioned neural inputs. The unmodified worker at the [reviewed revision](https://github.com/yetiowin805/taikyoku_shogi/commit/d082f9e218b22802677631d986b967e5c4ba1e1a) understands only v1. It will reject these weights. The [worker-only patch](nnue-v2.patch) incorporates the [v2 feature definitions](https://github.com/yetiowin805/taikyoku_shogi/blob/46aff1ff5cd4b735b387c623a5473741690908b1/src/nnue/features.rs) used by the tournament and makes the loader, feature rows and cache keys use the network's schema. It retains the reviewed revision's cache implementation and validation of the input schema, width, size and network checksum. This is a research build with the reviewed search code. It is not a bit-for-bit copy of the deployed tournament executable.

The [CI build](../../../.github/workflows/search-lab.yml) applies the patch to an isolated source checkout. To build natively on a Unix host with Git, Cargo and the pinned commit available locally, start in this directory. Use a scratch directory outside the repository.

```sh
set -eu
lab="$PWD"
src="$(mktemp -d)"
git -C "$lab/../../.." archive d082f9e218b22802677631d986b967e5c4ba1e1a Cargo.toml Cargo.lock src examples | tar -x -C "$src"
cd "$src"
git apply "$lab/nnue-v2.patch"
cargo build --locked --release --bin tactical_tree_worker
cp target/release/tactical_tree_worker "$lab/"
cd "$lab"
```

## Where the positions came from

The [case index](cases.json) uses `slot-action` identifiers. Action 1 is the first recorded decision. The engine's separate move number (`turn`) can differ on multi-step routes. Each compressed [record](records/) contains the start, the moves before the sampled positions and six recorded actions from the latest selected decision. It omits the result and machine-specific metadata. The source statistics live in the index.

From the 80 completed 1+1 games involving the four profiles through slot 17416, take two per profile per color, preferring a light start where available and avoiding repeated matchup/seed combinations. Order eligible games by SHA-256 of `lab-v1|slot` within start type. Fourteen starts were standard and two lightly shuffled.

For each game, consider decisions by the featured player with both scores available and at least 12 actions remaining. Select ordinary decisions from actions 11–100, 101–300 and 301 onward where available, by the lowest SHA-256 of `lab-v1|slot|tag|action`. Then select the largest absolute static-to-search gap and the largest absolute change in the same player's searched score four actions later. These two selections exclude the first and last 20 actions and require the relevant absolute scores to be at most 12,000. Each pick is at least ten actions away from previous picks. This yielded 47 ordinary positions, 16 gaps and 16 swings.

Positions within a game are related, and the two targeted groups exaggerate disagreement by construction. Use the sample to explore explanations. The [separate evidence tables](../evidence/README.md) cover broader tournament observations.
