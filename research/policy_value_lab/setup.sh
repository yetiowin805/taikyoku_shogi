#!/usr/bin/env bash
# Build the experiment engine beside the repository and lay out a work directory. setup.sh WORK_DIR
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$lab" rev-parse --show-toplevel)
work=$(mkdir -p "$1" && cd "$1" && pwd)
base=8f769b8f949cba1243fa8cf859bf1fe8ac796225
corpus=$repo/benchmarks/search_review_20261224
git -C "$repo" worktree add --detach "$work/engine" "$base"
git -C "$work/engine" apply "$lab/engine/engine.patch"
cp -r "$lab/engine/src/." "$work/engine/src/"
(cd "$work/engine" && cargo build --locked --release --bin nnx --bin nnj --bin nny --bin nnp --bin nnv --bin nnq --bin duel)
mkdir -p "$work"/{bin,games,d,out,m}
cp "$work"/engine/target/release/{nnx,nnj,nny,nnp,nnv,nnq,duel} "$work/bin/"
cp "$corpus/lab/agents/broad1.json" "$work/agent.json"
cp "$lab"/positions/*.jsonl "$work/d/"
python3 - "$corpus/corpus" "$work/games" <<'PY'
import json
import pathlib
import sys

sys.path.insert(0, sys.argv[1])
from read_games import iter_games

for game in iter_games(recent_only=True):
    pathlib.Path(sys.argv[2], f"{game['slot']}.json").write_text(json.dumps(game))
PY
echo "Ready: $work. Put s3ao-p01.nnue beside agent.json (see $corpus/lab/README.md)."
