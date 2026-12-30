#!/usr/bin/env bash
# Pull a branch, release-build as the taikyoku user (with cargo on PATH), freeze
# history if the grid needs it, then start run_grid_swiss.sh detached.
#
# From root on the VPS:
#   cd /opt/taikyoku_shogi && ./deploy/pull_build_grid_swiss.sh GRID
#
# Options (ours first; the rest goes to run_grid_swiss.sh):
#   --jobs N  --time-ms MS  --depth N  --branch main  --skip-pull  --skip-build
#   --no-detach  --resume --run-id ID --skip-gen
#   --kill-running   SIGKILL any running tournament first. Without it, a running
#                    tournament makes this script stop with exit code 3.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

source "$ROOT/deploy/tournament_launch.sh"

TAIKYOKU_LAUNCH_STEP="arguments"
tourney_check_grid "${1:-}"
GRID="$1"
shift
NAME="$GRID-swiss"

# Grids with pinned history engines need their binaries. The others skip the
# freeze, so an old build problem cannot stop them.
FREEZE=1
DEFAULT_TIME_MS=1000
case "$GRID" in
  loud | pst | file-pst) FREEZE=0 ;;
  royal-s2-champs | royal-s2-twins) FREEZE=0; DEFAULT_TIME_MS=3000 ;;
esac

REPO_USER="${REPO_USER:-taikyoku}"
BRANCH="${BRANCH:-main}"
REMOTE="${REMOTE:-origin}"
TIME_MS="${TIME_MS:-$DEFAULT_TIME_MS}"
DEPTH="${DEPTH:-8}"
JOBS="${JOBS:-$(nproc 2>/dev/null || echo 2)}"
DETACH="${DETACH:-1}"
SKIP_PULL="${SKIP_PULL:-0}"
SKIP_BUILD="${SKIP_BUILD:-0}"
KILL_RUNNING="${KILL_RUNNING:-0}"

FORWARD=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-detach) DETACH=0; shift ;;
    --skip-pull) SKIP_PULL=1; shift ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    --kill-running) KILL_RUNNING=1; shift ;;
    --branch) BRANCH="$2"; shift 2 ;;
    --user) REPO_USER="$2"; shift 2 ;;
    --time-ms) TIME_MS="$2"; shift 2 ;;
    --depth) DEPTH="$2"; shift 2 ;;
    --jobs) JOBS="$2"; shift 2 ;;
    --) shift; FORWARD+=("$@"); break ;;
    *) FORWARD+=("$1"); shift ;;
  esac
done

# Run a bash script string as REPO_USER with cargo/rustup on PATH.
run_as_repo() {
  local script="$1"
  local home
  home="$(getent passwd "$REPO_USER" | cut -d: -f6)"
  if [[ -z "$home" ]]; then
    echo "unknown user: $REPO_USER" >&2
    exit 1
  fi
  local wrapper
  wrapper=$(
    cat <<EOF
set -euo pipefail
cd $(printf '%q' "$ROOT")
export HOME=$(printf '%q' "$home")
if [[ -f "\$HOME/.cargo/env" ]]; then
  # shellcheck disable=SC1091
  source "\$HOME/.cargo/env"
fi
export PATH="\$HOME/.cargo/bin:\${CARGO_HOME:+\$CARGO_HOME/bin}:/usr/local/cargo/bin:\$PATH"
if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo not found for user $REPO_USER (expected \$HOME/.cargo). Install rustup for that user." >&2
  exit 1
fi
$script
EOF
  )
  if [[ "$(id -un)" == "$REPO_USER" ]]; then
    bash -lc "$wrapper"
  else
    sudo -u "$REPO_USER" -H bash -lc "$wrapper"
  fi
}

mkdir -p "$ROOT/data/run"

TAIKYOKU_LAUNCH_STEP="existing tournament check"
if [[ "$KILL_RUNNING" == "1" ]]; then
  echo "Stopping any running tournament…"
  run_as_repo 'touch data/run/TOURNEY_STOP' || true
  pkill -9 -f 'taikyoku_shogi.*tournament' 2>/dev/null || true
  for _ in 1 2 3 4 5; do
    pgrep -f 'taikyoku_shogi.*tournament' >/dev/null 2>&1 || break
    sleep 1
  done
  run_as_repo "rm -f data/run/TOURNEY_STOP data/run/$NAME.lock" || true
elif pgrep -f 'taikyoku_shogi.*tournament' >/dev/null 2>&1; then
  echo "A tournament process is already running:" >&2
  pgrep -af 'taikyoku_shogi.*tournament' >&2 || true
  echo "Stop it first (touch data/run/TOURNEY_STOP) or pass --kill-running." >&2
  exit 3
fi

TAIKYOKU_LAUNCH_STEP="pull"
if [[ "$SKIP_PULL" != "1" ]]; then
  echo "Pulling $REMOTE/$BRANCH as $REPO_USER…"
  run_as_repo "
git fetch $(printf '%q' "$REMOTE")
git checkout $(printf '%q' "$BRANCH")
git pull --ff-only $(printf '%q' "$REMOTE") $(printf '%q' "$BRANCH")
"
fi

TAIKYOKU_LAUNCH_STEP="build"
if [[ "$SKIP_BUILD" != "1" ]]; then
  echo "Native CPU release build as $REPO_USER…"
  run_as_repo './deploy/build_native.sh --release'
fi

BIN="${BIN:-$ROOT/target/release/taikyoku_shogi}"
TAIKYOKU_LAUNCH_STEP="build output"
if [[ ! -x "$BIN" ]]; then
  echo "Missing binary after build: $BIN" >&2
  exit 1
fi

TAIKYOKU_LAUNCH_STEP="freeze"
if [[ "$FREEZE" == "1" ]]; then
  echo "Freezing historical logic binaries if missing…"
  run_as_repo './deploy/freeze_history.sh'
fi

# Build argv for run_grid_swiss (always as REPO_USER so logs/pid/games aren't root-owned).
swiss_cmd=(./deploy/run_grid_swiss.sh "$GRID"
  --jobs "$JOBS"
  --depth "$DEPTH"
  --time-ms "$TIME_MS"
  --bin "$BIN")
[[ "$DETACH" == "1" ]] && swiss_cmd+=(--detach)
swiss_cmd+=("${FORWARD[@]+"${FORWARD[@]}"}")

quoted=""
for a in "${swiss_cmd[@]}"; do
  quoted+=" $(printf '%q' "$a")"
done

TAIKYOKU_LAUNCH_STEP="tournament launch"
echo "Starting $NAME (depth=$DEPTH time_ms=$TIME_MS jobs=$JOBS detach=$DETACH)…"
run_as_repo "$quoted"
if [[ "$DETACH" == "1" && ( ! -f "data/run/$NAME.pid" || ! -f "data/run/$NAME.log" ) ]]; then
  echo "Missing data/run/$NAME.pid or .log after detach" >&2
  exit 1
fi
