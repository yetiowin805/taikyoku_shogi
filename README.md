# Taikyoku Shogi Engine

A Rust engine for **Taikyoku (Ultimate) Shogi** — 36×36 board, ~720 pieces, ~303 types — with a local web GUI for play and debug.

## Features

- Opening setup, legal move generation (two-step pieces, capturing-range generals, Free Eagle), promotion
- Win by capturing all opponent royals (King / Crown Prince); draw by 100-move rule or insufficient material
- Agents: heuristic (`mi`), random, royal-capture, alpha-beta (`ab`)
- Local web UI, debug REPL, JSON game history
- Versioned eval checkpoints under `models/`; Texel / Swiss / knockout training pipeline

## Building

```bash
cargo build
cd web && npm install && npm run build && cd ..
```

## Running

**GUI (recommended):**

```bash
cargo serve                 # optimized, fast-link GUI build
# http://127.0.0.1:3000
```

Use `cargo run --release -- serve` only when benchmarking the fully tuned
engine. Its ThinLTO/single-codegen-unit link is deliberately slower.

See [`web/README.md`](web/README.md) for hot-reload and Play / Debug usage.

**Self-play:**

```bash
cargo run -- play          # heuristic (mi)
cargo run -- play ab --depth 2 --model models/ab-seed.json
cargo run -- export-seed   # write models/ab-seed.json
```

`ab` loads `models/ab-seed.json` when present. Override with `--model`, `--depth`, or `TAIKYOKU_AB_MODEL` / `TAIKYOKU_AB_DEPTH` / `TAIKYOKU_AB_TIME_MS`. A model you name that cannot be loaded, or a setting that is not a number, stops the command. Games save under `games/`.

```bash
cargo run -- list
cargo run -- view games/game_1234567890.json
cargo run -- debug         # REPL; type help
cargo run --               # UCI stub (TSFEN1 / TM1)
cargo test
```

The default suite checks correctness without machine-speed thresholds. Run it in both
profiles with `cargo test` and `cargo test --release`. Search performance experiments
are opt-in: `cargo test --release --lib search::tests:: -- --ignored --nocapture --test-threads=1`.
Run these on an otherwise idle machine; their wall-time and node-rate thresholds are
hardware-dependent. The q0/q2/q4 ablation also covers the former q2/q4 smoke test.
Grid and checkpoint file tests use disposable seed fixtures. History integration tests
still need the repository's Git history and `models/history/manifest.json`; they check
eligible baseline IDs rather than a frozen total that breaks when history grows.

CLI usage: `cargo run --` with no args that match a subcommand, or any bad flag, prints the full command list (including training). Free Eagle sandbox: `cargo run --bin test_free_eagle`.

## Docs

| Where | What |
|---|---|
| [`src/README.md`](src/README.md) | Coordinates, TSFEN/TM1, debug REPL, alpha-beta / PathAware q (what it can miss) |
| [`src/training/README.md`](src/training/README.md) | Worker, Texel, grids, Swiss / knockout |
| [`web/README.md`](web/README.md) | Local GUI |
| [`deploy/README.md`](deploy/README.md) | Cloud workers, systemd, VPS |
| [`AGENTS.md`](AGENTS.md) | Git branches, eval/search history freeze |
| [Search review](benchmarks/search_review_20261224/README.md) and [offline lab](benchmarks/search_review_20261224/lab/README.md) | Compare nine agents on 79 saved positions and explore shallow search in Ultimate Shogi |
| [Search directions](benchmarks/search_directions_20261225/README.md) and [next step](research/selective-search.md) | Nine search directions ranked by potential, and a handoff note for the first |
| [Open research questions](research/README.md) | [Material fitting before v10](research/material-outcomes.md), search ideas, tournament questions and the [archive](research/archive/README.md) |

The [complete games, ratings and v7.5–v8 study](benchmarks/search_review_20261224/corpus/README.md) provide a starting dataset.

## Current scope

| Area | Status |
|---|---|
| Piece set, move gen, apply | Working |
| `mi` / random / royal / `ab` self-play | Working |
| Alpha-beta + PathAware q (`models/`) | Working (selective — see [`src/README.md`](src/README.md)) |
| Debug + JSON history | Working |
| Local web GUI | Working |
| UCI | Stub |
| TSFEN / TM1 | Working ([`src/notation.rs`](src/notation.rs)) |
| Continuous self-play | Working ([`deploy/README.md`](deploy/README.md)) |
