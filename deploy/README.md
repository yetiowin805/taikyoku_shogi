# Cloud continuous Texel workers

Run self-play on a cheap Linux VPS (Hetzner first), accumulate games under `data/raw/games`, then featurize / texel-fit on a quiet window. Same binary and systemd unit work later on a second host (including Oracle Always Free).

Local worker / Texel / tournament CLI: [`src/training/README.md`](../src/training/README.md).

## Run deployment tests

Run `python deploy/run_python_tests.py deploy` from the repository root to discover
the full deployment suite and run its modules across up to four processes. Workers
retain the full allowed CPU set so process/lease tests that require four CPU IDs
keep their existing coverage. Every child exit status and the complete set of
test IDs are checked. Use `--jobs 1` to execute serially in the current process.
For fast NNUE checks with the pinned dependencies installed, use
`python deploy/run_python_tests.py training/nnue --suite unit --jobs 1`.
The [NNUE testing guide](../training/nnue/README.md#run-tests) explains the
conditional process integrations and how to run the complete suite.

## Host recommendation

**Primary: Hetzner Cloud** (~€6–12/mo, under $20):

- Prefer **CAX21** (Arm, 4 vCPU / 8 GB) or **CX32** (x86, 4 vCPU / 8 GB)
- Ubuntu LTS, public IPv4, 40–80 GB disk
- Firewall: SSH (22); do **not** expose the GUI port publicly — use an SSH tunnel or Tailscale

**Optional later: Oracle Always Free** (Ampere ~2 OCPU / 12 GB after mid-2026 cuts). Signup/capacity is flaky. If you get an instance, install the **same** unit with a different `SEED_BASE` (or separate `OUTDIR`) and sync games back to the primary host. Do not design around OCI-specific APIs; treat Free as bonus CPU.

## Outside checklist (human)

1. Create the VPS + SSH key; open only port 22 (and Tailscale if used).
2. Create a system user: `sudo useradd -r -m -d /opt/taikyoku_shogi taikyoku` (or clone as that user under `/opt/taikyoku_shogi`).
3. Install a Rust toolchain (`rustup`) **or** copy a release binary built on matching arch.
4. Clone this repo into `/opt/taikyoku_shogi`, `cargo build --release`.
5. Ensure `models/ab-seed.json` (or your current model) is present; set `MODEL=` in the env file if needed.
6. Set `STARTS=random` (Fischer mirrored rank shuffle + powerful/royal ablations, fresh each game). Or `pool generate --count 128` and `STARTS=data/raw/starts`.
7. Set `SEED_BASE=0` for per-game OS-random seeds (default in the example env). Use a positive `SEED_BASE` only when you need a reproducible `N+index` sequence.
8. Install systemd unit + env (below); `systemctl enable --now taikyoku-worker`.
9. Calibrate: one short batch with `--jobs` equal to vCPUs, note wall time → games/hour.

## Install systemd

```bash
sudo mkdir -p /etc/taikyoku
sudo cp deploy/worker.env.example /etc/taikyoku/worker.env
sudo $EDITOR /etc/taikyoku/worker.env

sudo cp deploy/systemd/taikyoku-worker.service /etc/systemd/system/
# Optional: browse games via SSH tunnel without rsync
sudo cp deploy/systemd/taikyoku-serve.service /etc/systemd/system/
# Optional weekly starts refresh:
sudo cp deploy/systemd/taikyoku-pool.service deploy/systemd/taikyoku-pool.timer /etc/systemd/system/
# Daily game-count digest (skipped if training/match already notified ~same day):
sudo cp deploy/systemd/taikyoku-daily-digest.service deploy/systemd/taikyoku-daily-digest.timer /etc/systemd/system/
# Optional: every-N-games milestone instead/in addition:
# sudo cp deploy/systemd/taikyoku-notify-milestone.service deploy/systemd/taikyoku-notify-milestone.timer /etc/systemd/system/
sudo cp deploy/notify.env.example /etc/taikyoku/notify.env
# configure SMTP (msmtp) or NTFY_TOPIC in /etc/taikyoku/notify.env

sudo systemctl daemon-reload
sudo systemctl enable --now taikyoku-worker
# sudo systemctl enable --now taikyoku-serve
# sudo systemctl enable --now taikyoku-pool.timer
# sudo systemctl enable --now taikyoku-daily-digest.timer
```

Make deploy scripts executable after clone: `chmod +x deploy/*.sh`.

Control:

```bash
sudo systemctl stop taikyoku-worker    # SIGTERM → drain current batch, then exit
sudo systemctl start taikyoku-worker
sudo systemctl status taikyoku-worker
journalctl -u taikyoku-worker -f
```

Alternate stop without systemd: `touch data/run/STOP` (cleared when the daemon exits).

## Status and inspection

Progress file (updated every batch):

```bash
cat data/run/status.json
# games_completed, games_failed, last_game_id, disk_free_gb, config, running
```

Count finished games: `ls data/raw/games/*.json 2>/dev/null | wc -l`

Aborted mid-game runs (e.g. illegal/`make_move` failures) are written under **`data/raw/games/partial/`** as the same `GameRecordV2` JSON with `abort_reason` set and moves played so far — listed in the GUI alongside finished games.

### GUI via SSH tunnel (recommended)

Enable the serve unit (binds **127.0.0.1:3000** only):

```bash
sudo systemctl enable --now taikyoku-serve
```

Or run once: `./target/release/taikyoku_shogi serve 3000`

On your laptop:

```bash
ssh -L 3000:127.0.0.1:3000 user@vps
# open http://127.0.0.1:3000 — load games from data/raw/games via the GUI
```

No full `rsync` required to browse. Pull only what you need with e.g. `rsync -avz --include='*.json' --latest …` if you want a local copy.

## Overnight multi-regimen tournament

Fit several Texel hyperparameter settings on the same features, then round-robin them (plus seed) with Elo. Default `--games-per-pair 24` is intentionally large so it keeps going until you cancel; the schedule interleaves matchups so pairs stay roughly even. Stop anytime; resume later.

```bash
# one-shot (stops worker, fits, then tours)
chmod +x deploy/*.sh
cargo build --release
nohup ./deploy/run_overnight_tourney.sh --jobs "$(nproc)" \
  >data/run/tourney.log 2>&1 &

# stop (aborts in-flight games, writes standings so far + ntfy)
touch data/run/TOURNEY_STOP

# resume
nohup ./deploy/run_overnight_tourney.sh --resume --run-id tourney-YYYYMMDDTHHMMSSZ --skip-fit \
  >data/run/tourney.log 2>&1 & disown
```

For ordinary 1+1 coverage, first maximize the number of coverage shortfalls improved. Sample among tied opponents with weight `[p(1-p)]² / (max(1, |Elo gap|) × (previous games + 2))`. Here `p` is the color-neutral Elo expectation, and the game count includes reserved 1+1 games between the two agents in the coverage component.

Adaptive pairs use the standard opening on first meeting. A matchup also gets a standard 15+5 pair if it has no completed or reserved standard 15+5 game, even if earlier 15+5 games used light starts. Both colors share the same start. This rule only affects newly scheduled pairs.

Fischer starts shuffle each eligible rank independently with 20% probability. Light starts skip entire ranks with powerful pieces or royals. Left/right pieces stay in their original half of their rank, and White mirrors Black. A light start can still yield the standard board. When upgrading the generator, finish any partially played shuffled pairs first because the same seed can produce a different board across versions.

Starts: `light` = shuffle-only ranks without powerful/royals (no ablations). Standings live under `data/raw/tourney/<run_id>/standings.md`.

```bash
# latest run: standings + knockout trees
./deploy/tourney_status.py
# latest top11-c2 run; trees only; one tree
./deploy/tourney_status.py top11-c2
./deploy/tourney_status.py --tree
./deploy/tourney_status.py --tree 1
./deploy/tourney_status.py --all-trees
```

Incomplete exits (stop file / aborted slots) now fail the tournament binary with a non-zero status so notify says stopped/incomplete rather than “done”.

### Loud-grid continuous Glicko Swiss (preferred)

3×3×3 material grid (Hook H ∈ {90,100,110}% × Capricorn C ∈ {80,100,120}% × other two-movers O ∈ {80,100,110}%; capturers stay at seed; center `H100C100O100` = seed). Continuous Swiss uses an elite pool (`r + RD + RD_leader >` current max `r`, always including the top 2 by `r`), prioritizes agents below 4 counted games before elite gating, inflates sit-out RD every 10 finished games, keeps at least 2 rating-window opponents (expand by alternating higher/lower from the closer side), and after 4 games prefers not to rematch someone who already has more than half of an agent's games. Once every agent has 4 games, 10% of pairings are the current leader vs a random opponent who fails the UCI elite bar. Prefer `--detach` (or the systemd unit) so SSH logout cannot kill the job.

All Swiss wrappers complete grid/manifest/resume/lock checks before detaching.
They publish a PID and print `Running` only after the engine acknowledges startup;
the acknowledgement has a 60-second deadline, configurable with
`TOURNEY_START_TIMEOUT_SECONDS`. Use a freshly built engine with these wrappers:
an older binary without startup acknowledgement fails rather than appearing to
launch successfully. Failed prerequisites print their step on stderr and exit
nonzero. No PID or success message is published for a failed start.

**One-shot as root** (pulls `main`, builds with the `taikyoku` user’s cargo PATH, regenerates grid, starts 1s/move Swiss):

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_loud_swiss.sh
# defaults: --time-ms 1000 --depth 8 --detach --jobs $(nproc)
tail -f data/run/loud-swiss.log
```

Or after a local `cargo build --release`:

```bash
# fresh (detach from terminal); soft 1s budget + depth ceiling 8
./deploy/run_loud_swiss.sh --detach --jobs "$(nproc)" --time-ms 1000 --depth 8

# resume
./deploy/run_loud_swiss.sh --detach --resume --run-id loud-swiss-YYYYMMDDTHHMMSSZ --skip-gen

pgrep -af tournament
tail -f data/run/loud-swiss.log
```

Stop with `touch data/run/TOURNEY_STOP`. Cooperative stop exits 0 (continuous Swiss has no “done” round count). Overlapping tournament processes are refused (`exit 3`).

Optional systemd (survives reboot if enabled):

```bash
sudo cp deploy/tourney.env.example /etc/taikyoku/tourney.env
sudo cp deploy/systemd/taikyoku-tourney.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now taikyoku-tourney
# stop: sudo touch /opt/taikyoku_shogi/data/run/TOURNEY_STOP
#   or: sudo systemctl stop taikyoku-tourney
```

### PST-grid continuous Glicko Swiss

3×3×3 fast rank-PST grid (promo P ∈ {110,120,130}% × opp-half H ∈ {25,50,75}% of mid→promo gap × back B ∈ {25,50,75}%; slow PST / material unchanged):

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_pst_swiss.sh
# defaults: --time-ms 1000 --depth 8 --detach --jobs $(nproc)
tail -f data/run/pst-swiss.log
```

Or after a local release build:

```bash
./deploy/run_pst_swiss.sh --detach --jobs "$(nproc)" --time-ms 1000 --depth 8
```

### File-PST continuous Glicko Swiss

5×3×3 grid (45 agents): file F{edge}C{center} ∈ {100/100, 90/110, 80/120, 70/150, 50/200} × back B ∈ {50,60,75}% × tropism T ∈ {10,15,20} (`eg_tropism_scale` 1.0/1.5/2.0). Seed cell `F100C100B60T15` = seed copy. File PST applies to pieces with both wing dirs except royals and an enumerated asymmetric denylist.

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_file_pst_swiss.sh
tail -f data/run/file-pst-swiss.log
```

### Two-mover mobility Swiss

18 C×K×A cells (curve Lin/Sqrt/Logi × k 40/100/200 × apply raw/rank; file apply omitted — seed `file_factor` is flat) plus `SEED` (mobility off, B65/T12) and history `BASE_*` / `LOGIC_*` from [`models/history/manifest.json`](../models/history/manifest.json). Freeze pinned binaries first (`./deploy/freeze_history.sh`).

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_two_mob_swiss.sh
tail -f data/run/two-mob-swiss.log
```

### Top-11 Texel inspection fits

Eleven chassis from the mix-tournament top 11, each `texel-fit --only-large` with `--init` = that chassis. Same mix-game features. Only range two-movers + range capturers move; mid table / PST / tropism / `k` stay on the parent. Then `deploy/compare_top11_texel.py` writes a /Pawn %Δ table. Re-fit without re-sampling: `--skip-featurize`.

```bash
cd /opt/taikyoku_shogi
# latest mix run if you omit --games-dir
./deploy/run_top11_texel_fits.sh \
  --games-dir data/raw/tourney/top4-mix-swiss-20260820T061654Z
# table: models/top11-texel/compare.md
# re-print: ./deploy/run_top11_texel_fits.sh --compare-only
```

Do **not** bake onto `models/ab-seed.json`. This is the look-at-deltas step before a large-piece transplant / 22-agent knockout (see [`FUTURE_NOTES.md`](../research/archive/FUTURE_NOTES.md#top-11-texel-twins-22-agent-knockout)).

### Top-11 + C2 history knockout

Mix-tournament top 11, leftover playable history (`BASE_PRELOUD`, `BASE_T150C50`, `BASE_T150C120`, `BASE_H105O105`, `BASE_P120H75B60`, `LOGIC_H105`, `LOGIC_HANGQ_ANY`), and C2K50A1 mobility twins of every weight chassis except `C2K50A1` and `SEED` (`C2K100A1D50` keeps D50 → `C2K50A1D50`). 32 agents. Same 1s / depth-8 PathAware setup as the mix tourney. Freeze pinned binaries first (`./deploy/freeze_history.sh`).

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_top11_c2_swiss.sh --branch cursor/top11-c2-swiss
tail -f data/run/top11-c2-swiss.log
```

### Hang-q A/B mini knockout

Four mix-tournament weights (`T150_P120_T12`, `H120_P120_T15`, `AVG_T150_H120`, `C2K50A1`) × current / dest-MultiLeg A / dest-PathClear B / AB (16 agents). Same 1s / depth-8 PathAware setup as the mix tourney.

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_hang_q_ab_swiss.sh --branch cursor/hang-q-ab-flags
tail -f data/run/hang-q-ab-swiss.log
```

### R / S1 / S2 search-twin knockout

Seven experimental chassis (`H120_P120_T15`, `AVG_P120_SEED_C2`, `SEED`, `BASE_P120H50B75_C2`, `T150_P120_T12_C2`, `C2K100A1D50`, `C2K50A1`) each with current / R / S1 / S2 search twins, plus five leftover-history baselines (`BASE_T150C120`, `BASE_P120H75B60`, `LOGIC_HANGQ_ANY`, `BASE_T150C50`, `BASE_H105O105`). 33 agents. Same 1s / depth-8 PathAware setup. Freeze pinned binaries first (`./deploy/freeze_history.sh`). Do not bake R/S onto `models/ab-seed.json`.

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_q_rs_swiss.sh --branch cursor/q-rs-grid
tail -f data/run/q-rs-swiss.log
```

### AVG_P120_SEED_C2 L / alignment / S2 knockout

`AVG_P120_SEED_C2` and `BASE_P120H50B75_C2` × current/S2 × {none, L, A, LA} (16) plus leftover-history baselines from q-rs (`BASE_T150C120`, `BASE_P120H75B60`, `LOGIC_HANGQ_ANY`, `BASE_T150C50`, `BASE_H105O105`) and pinned `LOGIC_PRE_LRCHECK` (parent of last-royal-in-check, `ee580c4`). 22 agents. Last-royal-in-check is always on in the in-process binary. Same 1s / depth-8 PathAware setup. Freeze pinned binaries first (`./deploy/freeze_history.sh`). Do not bake onto `models/ab-seed.json`.

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_royal_s2_swiss.sh --branch cursor/royal-l-align-s2
tail -f data/run/royal-s2-swiss.log
```

### Royal-s2 title-winner rematch (3s)

The 11 agents with at least one knockout title in `royal-s2-swiss-20260828T064125Z` (`BASE_P120H75B60`, `AVG_P120_SEED_C2S2`, `AVG_P120_SEED_C2A`, `AVG_P120_SEED_C2L`, `AVG_P120_SEED_C2S2L`, `AVG_P120_SEED_C2`, `AVG_P120_SEED_C2LA`, `BASE_P120H50B75_C2`, `AVG_P120_SEED_C2S2A`, `AVG_P120_SEED_C2S2LA`, `BASE_T150C120`). Same cells as the 22-agent grid, filtered; no logic-engine pins. Soft budget **3s**/move, depth 8. Do not bake onto `models/ab-seed.json`.

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_royal_s2_champs_swiss.sh --branch cursor/royal-s2-champs-3s
tail -f data/run/royal-s2-champs-swiss.log
```

### Royal-s2 AVG / H50 twins (3s)

`AVG_P120_SEED_C2` and `BASE_P120H50B75_C2` × current/S2 × {none, L, A, LA} (16). No leftover-history baselines. Soft budget **3s**/move, depth 8. Do not bake onto `models/ab-seed.json`.

```bash
cd /opt/taikyoku_shogi
./deploy/pull_build_royal_s2_twins_swiss.sh --branch cursor/royal-s2-twins-3s
tail -f data/run/royal-s2-twins-swiss.log
```

### Scale-sample Swiss (legacy ±10% samples)

```bash
./deploy/run_scale_swiss.sh --detach --jobs "$(nproc)"
# resume: --detach --resume --run-id swiss-… --skip-gen
```

Note: `tournament --format swiss` is now continuous Glicko (finite `--swiss-rounds` is ignored). Correlate multipliers vs score / rating:

```bash
python3 deploy/scale_sample_corr.py \
  --samples models/scale-sample/samples.json \
  --state data/raw/tourney/swiss-YYYYMMDDTHHMMSSZ/state.json
# optional: --metric elo   --include-controls
```

### Notifications (email / ntfy)

Install `msmtp` (or use [ntfy.sh](https://ntfy.sh)) and set `/etc/taikyoku/notify.env` from `deploy/notify.env.example` (`NOTIFY_TO=…` is prefilled in the example).

Three kinds of mail/push:

1. **Training** — `deploy/run_texel_cycle.sh` emails games count, ~mean moves, position count, avg pos/game, model path, loss line.
2. **Strength test** — `deploy/run_match.sh` emails model A vs B, pairs/depth, and scoreboard from the match log.
3. **Daily digest** — `taikyoku-daily-digest.timer` emails finished/partial game counts + worker status. Skipped if training or match already stamped `data/run/last_notify_activity` within ~20h (`FORCE=1` to send anyway).

Kick off a fit and walk away:

```bash
# worker can keep running during featurize/fit
nohup ./deploy/run_texel_cycle.sh \
  --games-dir data/raw/games \
  --out-model models/ab-texel-v1.json \
  >data/run/texel_cycle.log 2>&1 &
```

Match (stop the worker first — CPU-heavy, long games):

```bash
sudo systemctl stop taikyoku-worker
nohup ./deploy/run_match.sh \
  --model-a models/ab-seed.json --model-b models/ab-texel-v1.json \
  --games 16 --depth 2 \
  >data/run/match.log 2>&1 &
```

Manual daily: `FORCE=1 ./deploy/daily_digest.sh`

### HTTP status without the full GUI

With `serve` running (tunnel as above):

```bash
curl -s http://127.0.0.1:3000/api/training/status | jq .
```

Returns the contents of `data/run/status.json` (404 if the daemon has never written it).

## Texel cadence

Event-driven featurize (capture bursts + quiet stride, decided at ~1.5× piece lead, even subsample to **150**/game by default):

```bash
# Optional: stop workers for a quiet disk window
sudo systemctl stop taikyoku-worker

./deploy/run_texel_cycle.sh \
  --games-dir data/raw/games \
  --out-model models/ab-texel-v1.json

# After a good match vs seed, point MODEL= at the new checkpoint:
#   sudo $EDITOR /etc/taikyoku/worker.env   # MODEL=models/ab-texel-v1.json
sudo systemctl start taikyoku-worker
```

Manual equivalent:

```bash
./target/release/taikyoku_shogi featurize --games-dir data/raw/games --out data/derived/positions
./target/release/taikyoku_shogi texel-fit --features data/derived/positions --out models/ab-texel-v1.json
```

Pull games/models to a laptop anytime with `rsync`/`scp`.
## Throughput sketch

Wall time for one batch ≈ `(BATCH / JOBS) * mean_game_seconds` when CPU-bound. Games/hour ≈ `JOBS * 3600 / mean_game_seconds` (minus overhead). Re-measure after changing depth or model.

## Success checks

- `systemctl stop` finishes the in-flight batch and leaves existing game files intact
- `systemctl start` resumes and increments `games_completed` in `status.json`
- `GET /api/training/status` (via tunnel) matches `status.json`
- Same env + unit on a second VM (e.g. Oracle Free) with only hostname / `SEED_BASE` changes

### Host-local PGO for rolling tournament engines

The shared updater can build and verify PGO from the exact source archive used
by a rolling tournament, including an archive without Git metadata:

```sh
./deploy/update_tourney_engine.sh "$RUN" --compatible-speedup --pgo \
  --source-dir /absolute/path/to/exact-source --out /absolute/path/to/NEW-pgo-build \
  --llvm-profdata auto --cpu ID --prepare-only
```

`--prepare-only` retains the build, profile and verification evidence without
publishing. Omit it to publish after successful verification. With `--source-dir`,
the updater never fetches or substitutes `main`; without it, the optional positional
Git ref retains the existing `origin/main` default. A PGO request never falls back
to a native build. Both paths use the installed deployment helpers.

PGO trains the compiler, not the NNUE weights. The helper selects bounded,
disjoint training/verification games and frozen active checkpoints, compares
same-source native/PGO signatures and process CPU time, then publishes only if
the aggregate paired CPU ratio improves and the original active build is still
selected. Inspect per-model results and game-cluster uncertainty before wider
use; a small host-local check is not a strength or whole-tournament gain.

Build on the destination CPU with matching Rust/LLVM tools. Defaults use one
build job and niceness 19. `--cpu` pins profiling/verification; it does not claim
a tournament CPU lease, so use an idle or maintenance CPU. Existing games and the
coordinator are not restarted. See [rolling updates](ROLLING_ENGINES.md#host-local-pgo)
for model/game controls, retained provenance and publication of prepared pairs.

### Sample live tournament CPU use

See [short CPU profiles](PROFILING.md) for the bounded live `perf` collector,
private evidence, game/model-pair attribution and a matched replay experiment
that measures observer cost. Sampling is separate from compiler PGO training;
the tools do not install recurring collection or publish another engine.

### Tournament with continuous swing analysis (four Linux CPUs)

Build with `cargo build --release --bins`. The combined Python launcher requires
only Python's standard library. Run it as the tournament repository user:

```bash
python3 deploy/tourney_analysis.py resume --run-dir data/raw/tourney/royal-s2-twins-swiss-20260904T070539Z
python3 deploy/tourney_analysis.py status --run-dir data/raw/tourney/royal-s2-twins-swiss-20260904T070539Z
python3 deploy/tourney_analysis.py stop --run-dir data/raw/tourney/royal-s2-twins-swiss-20260904T070539Z
```

For a new run, use `start --run-dir data/raw/tourney/NEW_ID --manifest PATH`
(default depth ceiling 8, 3000 ms/move). Resume reads the original entrants,
depth and time budget from saved state; it never regenerates a grid or bakes
weights. Stop the legacy tournament before switching launchers. The legacy
stop file is checked at game boundaries; SIGTERM to its verified engine PID
requests interruption between moves. Interrupted slots restart from their
initial positions on resume; completed games and ratings remain intact.

The launcher detaches after checking child readiness. It chooses the first four
allowed CPUs, or accepts `--cpus 0,1,2,3`. Three tournament threads each own a CPU.
The fourth thread and analyzer share an exclusive lock and CPU: analysis requests
prevent new fourth-worker games, then wait for its current game to finish.
An empty analysis queue gives that CPU back. Analyzer failure is visible in
status and releases the CPU while the tournament continues. Stop/resume restarts
the analyzer. Do not use a legacy launcher's kill/rebuild wrapper while this pair
is running.

Each run's `analysis/` contains `catalogue.sqlite` (the only copy of completed
moments and searches), content-addressed checkpoint/binary snapshots, in-flight
search progress JSON, and separate supervisor/tournament/analyzer/search stderr logs.
Status reports backlog, completed/failed moments and cached search count.
SQLite is authoritative for discovery and completion; interrupted moments retry,
while failed moments remain recorded for inspection and are not hot-looped.

Only completed tournament slots are scanned. Same-player evaluations two plies
apart must differ by at least 1000 (either direction, Black-positive convention).
Every batch selects the 20 largest pending swings and analyzes the seven
surrounding pre-move positions, clipping at game boundaries. Adjacent moments
remain separate but share cached searches. New games are discovered between
batches, or every 10 seconds when idle.

Future move records include optional `completed_depth`. Analysis targets that
depth plus one with a five-minute watchdog; old/missing/zero depths use a
30-second budget and depth ceiling 64. Every finished iteration is flushed before
deeper work, allowing the watchdog to retain its deepest received result.
Results include the best move (not a separately reconstructed PV), Black-positive
score, original telemetry, actual completed depth, timing and model identity.
Terminal positions carry `terminal: true`. Unsupported historical-engine games,
changed checkpoints, malformed records and failed searches are diagnosed rather
than silently analyzed using a different agent.

Rollback: stop the combined launcher, then resume with
`./deploy/run_royal_s2_twins_swiss.sh --detach --resume --run-id RUN_ID --skip-gen --jobs 4 --depth 8 --time-ms 3000`.
Use the backed-up original binary via `--bin` if rolling back executable changes.

### Switch the fourth CPU from analysis to NNUE training

Merge and pull the training-sidecar changes first. Prepare/copy the training
inputs and run the read-only preflight in
[the training guide](../training/nnue/README.md#continue-training-beside-the-tournament)
while the existing tournament and analyzer are still running. No grid generation,
seed bake, field replacement, or engine rebuild is needed for this tooling change.

After preflight succeeds, back up the run state/config and switch the existing
run with a brief stop/resume:

```bash
run=$(cat data/run/royal-nnue-current-run.txt)
python3 deploy/tourney_analysis.py stop --run-dir "$run"
backup="data/run/before-training-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$backup"
cp "$run/state.json" "$backup/"
cp "$run/analysis/config.json" "$backup/analysis-config.json"
python3 deploy/tourney_analysis.py resume --run-dir "$run" --sidecar training \
  --training-config data/run/nnue-training-v2.json
python3 deploy/tourney_analysis.py status --run-dir "$run"
```

Stop aborts in-flight games; resume requeues them from their starts. Completed
games, ratings, bracket progress, entrant models and analysis results remain
intact. Three workers play while the trainer owns the fourth CPU. Training
completion or failure releases it for a fourth game worker. The analyzer is
not launched in training mode, including after training finishes. New training
exports do not replace tournament models.

`resume` without `--sidecar` retains the saved mode and pinned training job.
An interrupted job resumes from completed epochs. `--sidecar none` runs four
game workers immediately; `--sidecar analysis` restores the original analyzer.
Change modes through stop/resume, never by starting a second supervisor.
Rollback to analysis requires the same stop/resume with `--sidecar analysis`;
the existing catalogue continues from its saved state.

### Training-label analysis (adaptive three games / one analyzer)

Use the existing analysis sidecar with `--label-teacher NNUE_W512_v2` to collect
training labels rather than only the largest swings. This is label collection,
not online training: deployed models remain immutable. Stop/resume is required
when changing modes; unfinished games restart, completed results are preserved.

```sh
python3 deploy/tourney_analysis.py stop --run-dir "$run"
# Back up state.json and analysis/ before resuming.
python3 deploy/tourney_analysis.py resume --run-dir "$run" --sidecar analysis \
  --label-teacher NNUE_W512_v2
python3 deploy/tourney_analysis.py status --run-dir "$run"
```

Each newly discovered completed game contributes up to 20 unique positions:
12 hash-selected progress-stratified samples, up to five spaced finite-score
swings >=1000, and up to three pre-ending samples in decisive games. Endings are
a cheap proxy, **not a royal-threat detector**. Missing/nonfinite/mate-range
scores are excluded. Historical-engine games are excluded from this new sampler;
the original analyzer still supports them. No new engine comparisons or attack
map computation are needed to select samples. Candidates are processed in hash
order, not swing order, so ordinary positions receive most of the analysis.
The actual proportions depend on eligibility and overlap.

A single frozen teacher evaluates each position before the selected move for
10 seconds (depth ceiling 64), retaining the deepest completed iteration and
the existing five-minute external watchdog. Full original game prefixes are
replayed. The helper retains the original agent's optional quiescence-depth
setting; that context is recorded. Labels are black-absolute. Per-iteration
scores/best moves/nodes/times are stored; the helper does not emit full PVs.
Teacher model and analyzer identities are pinned and included in cache keys.
Changing the teacher or analyzer binding requires a new run/catalogue.

The separate `analysis/training-labels.sqlite` leaves the original catalogue
untouched. Completed records (moment payloads in SQLite) carry
policy-specific IDs, game hashes, result, original agent/evaluation, teacher,
selection reason/pool/quota, and deterministic train/validation group. The group
hash uses the original start and first 64 move routes, excluding evaluations and
agent names. It is a conservative initial split, not a guarantee against every
opening-family overlap. Selection is deterministic; pool/quota metadata is not
an unbiased inclusion-probability estimate. Consumers must deduplicate identical
trajectories and can select only representative records or reweight per game.
No dataset is automatically published or model trained from these labels.

Resume keeps this policy/teacher. Errors remain visible in the catalogue/log;
interrupted searches retry and completed searches persist immediately. A worker
failure or empty backlog returns the shared CPU to games. `--sidecar none`
pauses collection and runs four game workers. Carried older catalogues are kept,
but this initial training sampler processes only this run's completed games.

#### Add the 2048v3 teacher to an already-running v3 tournament

`deploy/dual_label_sidecar.py` keeps the tournament supervisor and all game
processes running. It replaces only the 512v2 analysis process with a separate
service on the same fourth CPU. Each selected position gets a 512v2 and a 2048v3
search with a 30-second maximum per teacher. The engine stops before a deeper
iteration when the last iteration took more than half the remaining time; it
also returns the last fully completed iteration at the deadline. Earlier 10-second
512v2 searches remain in the cache, while both 30-second searches get new keys.
The two scores are stored separately in each moment's
`searches` array with model and analyzer hashes; they are never averaged.

On the VPS, first run the read-only preflight:

```sh
run=$(cat data/run/royal-nnue-current-run.txt)
model=/opt/nnue-generation3-20260925/results/NNUE_W2048_v3/model.json
python3 deploy/dual_label_sidecar.py check --run-dir "$run" --model "$model"
```

Prepare the pinned second model while the original analyzer still runs. Then
signal **only** the analyzer PID shown by `tourney_analysis.py status`. Wait
until it has exited and `analysis.request` is absent; the supervisor keeps the
tournament alive. Launch the new sidecar:

```sh
python3 deploy/tourney_analysis.py status --run-dir "$run"
python3 deploy/dual_label_sidecar.py prepare --run-dir "$run" --model "$model"
kill -TERM ANALYZER_PID
# Wait for the old analyzer to exit and its request to clear.
systemd-run --unit=taikyoku-dual-labels --property=Restart=on-failure \
  --property=RestartSec=10 --property=WorkingDirectory=/opt/taikyoku_shogi \
  /usr/bin/python3 /opt/taikyoku_shogi/deploy/dual_label_sidecar.py run --run-dir "$run"
python3 deploy/dual_label_sidecar.py status --run-dir "$run"
```

The separate `dual_paired` table tracks completed pairs, and `dual_failures`
retains errors for investigation. A restart resumes from committed labels. When
the tournament stops, the sidecar exits. `pilot_snapshot.py` preserves both
searches in its label archive; downstream training recipes must select their
teacher policy explicitly.

## V4 training and order-neutral admission

`v4_training.py CONFIG` borrows one flexible CPU for dataset preparation, then
up to two for training, using the existing eight-worker CPU locks and demand
protocol. Games finish before a CPU is borrowed. Worker 0 and the top-two
worker 2 remain game players. The ordinary analysis service pauses for this
run and resumes on completion or failure. Each phase has a six-hour watchdog;
failures retain completed epochs and leave the existing field in place.

The JSON configuration supplies `repo`, `run`, `out`, `python`, `cpus` (eight),
`dataset` (frozen v3), `base` (its material checkpoint), `parent` (512v3),
`runs`, `catalogues`, `nnue_tool`, `ratings_bin`, and SHA-256 maps
`code_hashes` and `input_hashes`. Output must be a separate experiment directory.
Run under systemd with `KillMode=control-group` and
`ExecStopPost=/usr/bin/python3 .../deploy/v4_training.py CONFIG --recover`.
Admission and recovery launch the resumed coordinator in an independent systemd
oneshot unit with `RemainAfterExit=yes`, so trainer cleanup cannot terminate
the resumed games. `systemd-run` is required; launch failure is fatal.
The recovery entrypoint restores a stopped coordinator after an interrupted
admission and restarts analysis. See `status.json`, phase logs,
`dataset/report.json`, `NNUE_W512_v4/metrics.json`, and `validation.json` there.

After validation, a **normal coordinator restart** admits 512v4 and retires the
then-lowest order-neutral active agent. In-flight games requeue from their
starts; completed results persist. The authoritative rollback backup is taken
after shutdown's final checkpoint. Existing brackets retain their entrants;
new brackets use the updated active pool. Retired entrants remain historical
reference nodes in the rating fit and are not eligible for new leader pairs.
The selected game-engine bundle is unchanged by this coordinator migration.

Live coordinators now use order-neutral ratings for seeding and standings.
Legacy Glicko/Elo state remains readable; the compatibility maps mirror fitted
ratings with RD zero, and no Glicko or passive-RD update runs in this mode.
Within each strongly connected component (SCC), ratings are ordinary
Bradley–Terry maximum likelihood fits. SCC shifts minimize summed squared
agent adjustments subject to each directed winning edge placing the winner's
lowest rating at least 100 above the loser's highest. Each disconnected group
centers its active agents at 1500. `separated` and `disconnected` rankings are
provisional; their between-component gaps are not measured strength estimates.

The supplemental worker first bridges the two smallest disconnected active
groups (their best active agent each), otherwise tests the worst active member
of the SCC containing the leader against the best active outsider, otherwise
plays the top two. Ties use reproducible randomness; committed color-swapped
pairs survive restart. Analysis teacher selection follows the ranking as described
below, including provisional component rankings.

After the recovery ExecStopPost, also run
`register_training_models.py RUN_DIR`. This registers newly admitted model
bindings with the paired-teacher service without changing any existing binding,
so a future qualified v4 champion can become the teacher. It pauses only the
analysis manager while updating its configuration; games continue.

The automatic analysis teacher follows the highest-rated active entrant in the
order-neutral ranking, including provisional component rankings. There is no
minimum rating lead; legacy `auto_champion.margin` values are ignored. Exact
ties retain the current active teacher, otherwise ties use entrant ID. Frozen
checkpoint validation still applies. Teacher changes apply to new analysis work;
completed labels remain valid and are never automatically requeued just because
a different agent leads. Teacher switches do not copy the label database.

At the first collector restart after this change, legacy teacher-refresh jobs with
valid saved labels are restored to completed status. Current and archived search
results and their provenance remain unchanged. The migration runs while holding
`dual-label.lock`, before any workers start, and creates one verified compressed
rollback backup before modifying queued rows. Its audit is committed with the
changes in `analysis_migrations` and copied to `backfill_retirement` in
`dual-label-config.json`; interrupted publication is safe to retry. Refresh jobs
without a valid saved label remain unchanged and emit a diagnostic. Newly selected
positions, including previously unlabelled positions from older games, continue
to be analysed normally. This does not alter position selection or search limits.

## Disk reserve and durable tournament checkpoints

Keep the growing tournament tree on the attached data volume. Stop the
coordinator and analysis before moving an existing run; copy with `rsync -aH`,
verify with a checksum dry run, then switch the canonical path using a symlink.
Remove the old copy only after verification. Model and game paths must continue
to resolve at their original locations. Do not restart from a truncated state.

`storage_guard.py` refuses startup if a required mount is absent, a filesystem
is below its configured reserve, or the saved checkpoint is invalid JSON.
`storage.json.example` reserves 3 GiB on `/` and 5 GiB on the attached volume.
The supervisor also checks an installed `/etc/taikyoku/storage.json` policy
every 30 seconds, including supervisors launched by model admission. Override
the policy location with `TAIKYOKU_STORAGE_CONFIG` if needed. A policy is optional
for local development; the production service's explicit preflight requires it.

Install the policy as `/etc/taikyoku/storage.json`, adjusting the run, volume,
and managed unit names. Write `/etc/taikyoku/coordinator.env` with
`RUN_DIR=/opt/taikyoku_shogi/data/raw/tourney/<run-id>`. The existing
`analysis/config.json` must already contain a tested resume command using the
patched coordinator. Install `systemd/taikyoku-coordinator.service`, the
`taikyoku-storage-guard.{service,timer}` and `taikyoku-logrotate.{service,timer}`
units in `/etc/systemd/system/`. Install `taikyoku-dual-labels-storage.conf` as
`/etc/systemd/system/taikyoku-dual-labels.service.d/storage.conf` and
`logrotate.conf` as `/etc/logrotate-taikyoku.conf`. Adjust mount paths in the
units too. Run `systemctl daemon-reload`, then enable/start the coordinator,
storage guard timer, and logrotate timer. Stop any old coordinator first to
avoid a competing supervisor.

The guard timer checks every minute and stops the named analysis/coordinator
units if a reserve is exhausted. It writes its health result to
`/run/taikyoku-storage-status.json` (tmpfs) and logs failures to the journal.
Inspect it with `systemctl status taikyoku-storage-guard.service` and
`journalctl -u taikyoku-storage-guard.service`. After freeing space or expanding
the volume, run the guard without `--enforce`, then explicitly restart the
coordinator and analysis. There is no automatic restart loop after disk failure.
The hourly logrotate timer retains four rotated copies of each diagnostic log
(run analysis and training logs, and training-run logs on the volume) with a
50 MiB rotation threshold; log size can exceed that threshold between checks.
It does not delete games, labels, or models. Dataset growth still needs
capacity planning; the reserve safely halts writes when capacity runs low.
Install `journald-taikyoku.conf` as `/etc/systemd/journald.conf.d/taikyoku.conf`
and restart `systemd-journald` to cap the journal at 200 MiB.

Label catalogues truncate their SQLite WAL to 64 MiB after checkpoints.
`prune_run_artifacts.py RUN` (dry run; add `--apply`) removes redundant files
from runs written by older builds: game-worker iteration sidecars, committed
search progress files, and `analysis/moments/*.json` copies (no longer written;
SQLite holds every moment). It never rewrites game files, whose byte SHA-256
identifies them to label catalogues and NNUE datasets.

The coordinator writes game records, state, ratings, and standings through
synced temporary files and an atomic rename. `state.json.previous` retains the
previous complete checkpoint. A failed write leaves the published file intact
and stops admission of new games. An unexpected coordinator exit makes the
supervisor fail rather than appear successful. These changes apply to the
coordinator; a rolling game engine can remain pinned to its existing bundle.

For offline recovery when no current checkpoint parses, `recover_tournament`
accepts `BACKUP.json FIELDS.json EVENTS.json OUTPUT.json`. It is for an
order-neutral knockout run: `FIELDS` contains the intact top-level fields and
slot ledger from a damaged later checkpoint, and `EVENTS` is an array of newly
completed slot IDs in their actual completion order. First validate every
completed ledger result against its game record. The tool replays bracket
advancement from the full backup and refuses missing events or changed
pairings, colors, and starts. It writes a new file only; never install that file
until the completed-game ledger and recomputed ratings have been verified.
Unfinished games resume from their original starts. Keep all recovery inputs.

## Model snapshot sharing and teacher-backup retention

Install `artifact-storage.json.example` as `/etc/taikyoku/artifact-storage.json`
to enable a shared content-addressed NNUE snapshot store on the attached volume.
Adjust its mount and store paths for the host. `TAIKYOKU_ARTIFACT_CONFIG` can
select another policy file; without a policy, snapshots remain local copies.
Every snapshot path and JSON binding stays valid, but its `.nnue` file becomes
an atomic symlink to one verified shared copy. The store is read-only to normal
writers and never aliases a mutable training-source inode. Originals, training
resume checkpoints, games, and label datasets retain their existing contents.
Do not delete a shared blob while any run references it; there is no automatic
model garbage collection. The required volume must remain mounted.

Teacher changes now create a gzip-compressed SQLite rollback backup, verify its
decompressed SHA-256, and atomically publish the complete backup directory before
changing the teacher. A successful switch retains the latest **three** backups
created by this mechanism. Incomplete backups and pre-existing legacy backups
are not automatically deleted. A failed backup leaves the teacher unchanged.

To compact existing snapshot copies and legacy teacher databases, pause the
analysis collector (games can continue), then inspect a dry run:

```sh
python3 deploy/compact_artifacts.py --run-dir /absolute/tournament/run \
  --snapshot-root /absolute/tournament/root
```

Repeat `--snapshot-root` for other tournament/experiment directories and add
`--apply` after inspecting the report. The command acquires `dual-label.lock`;
stop any other collector using the supplied snapshot roots as well. It only
shares hash-named `.nnue` files in `analysis/models` or `admission-bindings/models`.
It validates closed legacy SQLite backups, compresses them losslessly, and
checks the decompressed hash before removing the uncompressed duplicate. It
preserves snapshots with outstanding journals for inspection. Restart analysis
afterward. Legacy archives remain available as `.sqlite.gz` plus their original
configuration; only future managed backups have bounded retention.

For rollback, stop analysis, decompress a chosen `training-labels.sqlite.gz`
to a separate file, verify it against `sha256` in `backup.json` (or legacy
`archive.json`), and run SQLite `PRAGMA quick_check`. Preserve the current live
database/config and any WAL files before installing the restored database and
its matching `dual-label-config.json`. This backup concerns labels and teacher
selection, not tournament game results.

### Graceful clock transitions

For a clock transition after all current games finish, the scheduler-upgrade
utility also accepts `--initial-time-ms 60000 --increment-ms 1000` (1 minute
plus 1 second). It holds the assignment gate, waits without an elapsed-time
cutoff, backs up state/configuration, then restarts with the new clock and
verifies that it was applied. Pass the existing coordinator binary to change
only the clock, and list external CPU holders with `--external-service` as
usual. Completed records, ratings, pairings and models are preserved; each game
retains its actual clock in `stats.clock.control`. Ratings consequently include
both clock regimes unless explicitly filtered in a separate comparison.

In adaptive 1+1 tournaments, one in every six new top-five-information pairs uses 15 minutes plus a five-second increment. The first eligible pair starts the cycle. Both color legs share the assigned clock, which survives interrupted games and coordinator restarts. Other scheduling lanes use the tournament clock. Fitted ratings give completed 15+5 results 30 times the weight of ordinary results. Records, opponent coverage and pair counts count each played game once. Historical results without a per-slot clock retain unit weight.

Current search uses the increment remaining after move setup as the base of its
bank-sensitive limits. The next iteration is estimated at three times the last
iteration; it must fit within `increment + 1% of remaining bank`, counting search
time already spent. At most one iteration extends beyond the increment budget.
The hard search deadline is `increment + 10% of remaining bank`, retaining the
one-second clock reserve and the last completed iteration. At 1+1 with a full
60-second bank, those limits are approximately 1.6 and 7 seconds. Publish this
clock-aware game engine before applying the shorter clock.

### Incremental completed-model admission

`training_admission.py CONFIG --watch` admits each completed model independently,
including its held-out evaluation, without waiting for other models or the trainer
service to exit. Each model has a resumable transaction under
`OUT/admission/MODEL/`; the aggregate status lists admitted and waiting models.

The running coordinator handles a durable admission request under the same lock
as game claims and results. It does not need idle CPUs or a restart. Per-model
requests and receipts survive retry, and an invalid model does not prevent other
ready models from being attempted. Configure the explicit `admission_models` list
and run the watcher with failure restarts and no runtime cutoff. See
[`LIVE_TOURNAMENT_TASKS.md`](LIVE_TOURNAMENT_TASKS.md) for details and legacy upgrades.

## Verified archive and training cache

Install `archive-storage.json.example` as `/etc/taikyoku/archive-storage.json`,
with an absolute control directory on the data volume, the existing private
rclone remote, required mounts, and filesystem reserves. The policy and recovery
indexes contain host paths and object keys; keep them outside the repository.
`TAIKYOKU_ARCHIVE_CONFIG` selects another policy for tests or development. Python,
zstd and a configured rclone client are required. Without a policy, local training
keeps its existing storage behavior.

`archive_storage.py archive PATH... --category features` creates compressed packs
(default 128 MiB input), uploads immutable objects, downloads every byte again,
and verifies both pack and original-content hashes. It publishes and verifies the
remote recovery index before any local removal. `evict PATH...` or
`evict --cache-bytes BYTES` removes only verified, unchanged, unpinned `features`
and `closed-training` files. Game/model backups are never evicted by this tool.
Partial transfers leave sources intact. New checkpoint generations retain their
older remote objects and immutable index generations. There is no remote object
deletion policy; preservation of historical dependencies takes precedence over
remote garbage collection.

`archive_storage.py restore PATH...` restores original paths and modes after full
hash/size checks, with atomic publication that refuses a different existing
file. `recover-index` rebuilds an empty local index from the private remote index;
maintenance policies select the last fully completed, hash-bound backup marker.
The recovery command skips legacy auto-import so an absent old index cannot block
disaster recovery. Restore original mount locations on a replacement host. Keep the
policy, credentials, and original layout in the private operations inventory.
`legacy_manifest` can import the earlier completed, verified six-file offload
without downloading or repackaging its objects. Gzip originals restore as gzip
originals; decompress explicitly if a legacy recipe requires an uncompressed file.

Current trainers hydrate their complete input set before mmap, hold process-owned
shared locks for its lifetime, and reserve peak space for missing inputs, archive
staging, two checkpoint generations and model publication. Concurrent reservations
share a filesystem budget. PID plus process-start identity reaps dead reservations;
a slow live process never loses its pins through an age timeout. Set soft free
space targets to 8 GiB on root and 10 GiB on the volume, retaining hard reserves of
3 GiB and 5 GiB. Oversized new jobs fail before downloading while existing games
continue. Supervisors and the legacy wrapper also stop optional writers at the soft target
during preparation, preserving completed checkpoints and the lower game reserves.
SQLite backup space is reserved before its snapshot copy is allocated.
Declared schema, sample-view, and feature hashes must match verified archive
entries before cache cleanup or a completed-backup marker is published.
Pre-existing compressed indexes must be restored and registered once; an unknown
missing dependency fails maintenance instead of silently skipping its backup.
Pins override cache quotas. Historical games and retired models remain
local until their consumers also have hydration gates.

Set `maintenance.temporary_dataset_roots` to absolute scratch directories
such as `["/tmp"]` on hosts that also run tests. Training still pins the
inputs it uses. Datasets under these directories do not become permanent
backup obligations, including registrations left by older clients. The
default list is empty. Explicit `maintenance.datasets` entries and dependencies
of permanent datasets remain required wherever they live.

For a frozen older training program, hold the same input lease around its command:

```sh
python3 training/nnue/dataset_storage.py /absolute/dataset -- python3 /absolute/legacy-trainer.py ARGS
```

Completed trainers archive their resumable checkpoint when
`archive_completed_checkpoints` is enabled, after releasing peak reservations.
The pilot checkpoint includes the selected best state as well as the current
resume state. Failed/interrupted training retains its last committed checkpoint;
uncommitted progress and incomplete archives remain available for diagnosis.
Model exports and frozen parents share verified content-addressed blobs, and
frozen experiment games share an immutable byte-preserving game store configured
with `game_store` in the artifact-storage policy. No mutable training inode is
used as an immutable source.

Weighted v5 datasets now use `sample-view.json` and a float64 override file instead
of rewriting common JSONL metadata. The view binds its immutable source and the
override bytes by hash. Readers reconstruct original sample order, splits,
position identities, teacher provenance and exact numerical weights. Legacy
JSONL remains readable. Freeze `dataset_storage.py`, `archive_storage.py` and
`artifact_storage.py` along with the trainer; the continuation sidecar does this
automatically. Keep old frozen recipes and their original hashes unchanged.

`storage_maintenance.py` backs up completed games, immutable models and bindings,
versioned runtime metadata, and a consistent SQLite snapshot. It archives configured
feature dependencies and completed checkpoint directories, then trims only the
unpinned verified cache. Dataset preparation registers new immutable manifests,
so future training outputs join maintenance without editing a static path list.
Sample metadata and override files share the same pin and archive lifecycle. It retains the latest consistent label snapshot locally,
keeps a bounded local runtime snapshot set, and performs an actual game restore
to scratch on every successful pass. The private status records free space,
bytes by producer, and growth since the previous pass; the existing storage guard
includes that report. Install the optional
`systemd/taikyoku-storage-maintenance.{service,timer}` after a successful manual
pass, adjusting host paths and `RequiresMountsFor` to the actual data volume.
The daily timer resumes after downtime and failures are visible in the journal.
Remote packs and index generations remain recoverable; they are not a substitute
for retaining the private policy and credentials independently of this VPS.

## Compact label catalogue storage

Moments now reference exact search results in `searches`, including prior teacher
history. Source moves are retained once per game hash and ply. The `label_storage`
reader reconstructs the previous payload for collectors, snapshots and dataset
builders; JSON sampling and winner-teacher metadata stays directly queryable.
Scores, PVs, budgets, depths, engine/model hashes and search identities are retained.

Before migrating an existing catalogue, stop its collectors and deploy all updated
readers. Run `python3 deploy/label_storage.py /absolute/analysis/training-labels.sqlite`.
The command takes `dual-label.lock`, makes and checks a consistent
`.before-normalization` rollback database, verifies every reconstructed moment,
commits the migration transaction, and compacts the database. Retries recognize a
completed migration; an existing unfinished rollback needs inspection. Keep the
rollback until an off-site verified backup and live read checks have passed.
For rollback, stop collectors, preserve the current database and WAL, restore the
rollback database and matching older reader scripts, then verify SQLite integrity.
The live game engine and tournament state do not change during this migration.

### v8_experiments

`v8_experiments.batch(parents)` takes the six original checkpoint dictionaries keyed by entrant ID. Each parent gets the same 16 suffixes. Use the original v8 parent as the baseline. The IDs use `v8x_` and require the explicit generation `v8_experiments`. Check both binaries support the optional search gates before admission. Old binaries may silently ignore them.

The dashboard shortens `v8x_wide_balanced_Q240_v6Cm_P01_ATKHI` to `v8x Bal240 6Cm P01 ATKHI`. The four material families are Bal (wide balanced), IDs, Sett (wide settled) and Late (IDs late). The number after the family is the capture floor. A missing number means the inherited default. P01 keeps 1% of the named network's positional correction. Mat uses material alone. The final tag names the search variant. Use the full ID for saved games and tournament operations.

- HANG lowers the mover threshold for pruning hanging captures. CAT instead checks range two-movers and the range-capturer class (including unpromoted Free King). Royal movers keep the legacy rule. Both use the actual learned values for the exchange.
- CF isolates retry-context restoration, which is also active in QH, RFQH and the attack trials. QH enables capture history in quiescence. RFQH combines it with refilling the search quota.
- ATK protects quiet moves creating a new major threat from reductions. ATKHI adds a calibrated victim floor, ATKN raises it, and ATKHIPR combines the ATKHI floor with guarded use of partial root results.
- NOHR removes history-based reductions. Compare S to NOHR because the sacrifice policy replaces those reductions.
- QD1 and QD3 change quiescence depth from two to one or three. BROAD disables the large-destination-only option, which also removes its specific previous-landing entry condition. BROAD1 does that at depth one. RECAP narrows candidates to destination recaptures when a previous landing exists, with the engine's royal and promotion exceptions.

### V10 and v8_experiments_5

Run `python3 deploy/v10_agents.py "$RUN" "$OUT"` to generate the two rosters.
Use the explicit generation keys in `roster.json` for separate live admissions.
Both executables must support `tournament-v10-protocol`. Older builds can
silently ignore the extra field. Existing agents have no new defaults.

Each parent contributes 17 v10 and three v8x5 models. AoB1 and AoShiL share
the S3Ao network, 6CmB uses v6Cm. P03 and P10 multiply the parent's already
discounted P01 output by 3 or 10 before rounding. GG and FK suffixes replace
the Great General or Free King price, including its tactical price.
Prince values a spare Crown Prince at 900. PrincePhase interpolates 450 to
900 from 350 to 620 pieces. HookOpen discounts Hook Movers by 25% at 700+
pieces, fading linearly to zero discount at 500. Both phase terms use the
current piece count and leave capture ordering prices alone.

W20/40/80 credit the indicated percentage of promotion gain times progress
from the home rank to rank 25. W40Q squares progress, W40M limits credit to
the Serpent, Fire and Water Generals and Old Kite, and W40C adds the Chariot
Soldier to the ordinary seven walkers. GG1700 also increases the walking
gain for the Fire General. W40Order applies only the change in walking
credit to quiet history ordering. See [promotion research](../research/promotion-walks.md).

### v10_experiments

Run `python3 deploy/v10_agents.py "$RUN" "$OUT" --experiments` to build
only this generation. Use a fresh output directory. Validate the roster on
both binaries with the new v10 trial variants before admission. The
original v10 protocol alone does not guarantee support for these variants.

The 24 `v10x` agents inherit the original conventional search and material
settings from 6CmB (9), AoShiL (8) and AoB1 (7). Each starts from W40 with
a 10% NNUE residual unless noted. Each family gets these seven variants.

- C40 adds the Chariot Soldier at 40% credit. C20 gives only that piece 20%.
- Q40 squares progress for the original walkers. CQ40 also includes the
  Chariot Soldier and applies the same curve to it.
- FG60 gives the Fire and Water Generals 60% credit. S20 gives the
  Poisonous Serpent 20%. Other walkers retain 40% in both cases.
- W40_P03 keeps standard walking credit with a 3% residual.

BLOCK (6CmB and AoShiL) halves a walker's credit if every forward first
step is off the board or occupied by a friendly piece. An enemy capture
counts as a way forward. This geometric check ignores royal safety.
It consults the current board at evaluation time because an unrelated
move can open the path. DENSE (6CmB only) scales total walking credit
linearly from half at 804 pieces to full at 402 or fewer.

### policy_v1

Run `python3 deploy/policy_v1_agents.py "$RUN" "$NETWORK_DIR" "$OUT"`.
Use the resulting `roster.json` with generation `policy_v1`. The generator
needs the live parent checkpoints and the matching trained exports
`fast.json`, `full.json` and `tiny.json`. Each model embeds the policy
weights it needs, independently of its parent NNUE file. Both executables
must report `1` for `tournament-policy-v1-protocol` before admission.

The three prefixes inherit evaluation, quiescence, search trial and clock
settings from these parents.

- `pol1_6CmW10` inherits `v10_6CmB_W40_P10`.
- `pol1_AoW10` inherits `v10_AoShiL_W40_P10`.
- `pol1_6CmP03` inherits `v8x5_6CmB_P03`.

Each parent gets eight move-selection variants. The learned policies start
at three plies remaining. At the root, score once upon reaching that depth
and keep the incumbent through iterative deepening. Preserve royal captures,
table moves, and last-royal evasions. Skip policy selection in null probes.
The normal capture safety checks still apply.

- `Order` screens all moves with Fast, reorders its best 30 with Full,
  then appends the remaining moves in their original order.
- `Top10H` takes ten from the same two-stage ranking plus up to ten
  additional quiet moves ranked by killer and history information.
- `Tiny10H` uses Tiny on the whole move list with the same history backup.
- `Quiet30` retains captures, loud promotions and killers alongside up to
  30 other quiet moves selected by Tiny.
- `Top10X` takes the two-stage top ten, the ten best estimated net
  exchanges and quiet killers, keeping a move only once.
- `Top10R` uses Top10H with no late-move reduction on the first five
  searched moves and at most one ply thereafter.
- `Exchange` orders by immediate net gain less an approximate reply cost.
- `ThreatLMR` removes one ply of reduction if a move lowers an estimated
  threat worth at least 100 by at least 75.

The last two variants start at two plies remaining and use no move network.
The exchange estimate can miss lines and does not determine legality.

The training data use the [policy lab](https://github.com/yetiowin805/taikyoku_shogi/pull/339)
split and the BROAD1 teacher. Reconstruct the board before each target move.
Score all legal moves at one reply ply, then rescore a selection at two
reply plies. Include the first pass's top 40, the hand ranking's top 30,
the played move and eight random draws. Cap unrefined scores at 150 below
the best refined score when the deeper pass succeeds. Hold evaluation
games out of training. Feature 36 uses the side-to-move evaluation directly.

Fast and Tiny use hidden widths 32 and 32. Full uses 128 and 32.
Fast zeros columns 42 and 48, so only the shortlisted moves need the
extra threat calculation in a two-stage search. All three share training
targets and use 20 epochs, seed 0, 24 positions per batch, the top 32 and
up to 64 sampled alternatives per position, temperature 40, and AdamW
with peak learning rate 0.0015. Preserve the three exports together.

### policy_v2 (first wave)

Run `python3 deploy/policy_v2_agents.py "$RUN" "$NETWORK_DIR" "$OUT"` with
the original policy_v1 `full.json`. Admit the roster under `policy_v2`
after validating it with both new executables. Old readers reject these
recipes. The shared policy descriptor uses only its 128-wide second network.
The same three parents supply the evaluator, search settings and clock.

All variants score the eligible list directly at three or more plies left.
The root ranks moves once. H and X use the existing history and exchange
backups respectively. Narrowing retains protected moves and the incumbent.
The following widths count neural picks only.

- All three parents get Full10H (fixed ten) and Full60H (60 at root depth
  three, 20 at depth four and ten thereafter). Interior width is ten.
- 6CmW10 and AoW10 also get Full10X, Full60X and FullOrder, which ranks
  the entire list without a policy cutoff.
- 6CmW10 adds Full30H (30/15/10), Full100H (100/30/15), and four
  variations of Full60H. Root60H leaves interior search conventional.
  ReplyOrder60H keeps the full ranked list on the opponent's turns,
  and Reply20H gives that side 20 neural picks. Phase60H raises the
  minimum width from ten towards 100 as the board falls from 320 to
  160 pieces, then switches to ordering only at 160 or fewer.
