#!/usr/bin/env python3
"""Run a tournament with analysis, NNUE training, or four game workers on Linux."""

import argparse
import ctypes
import fcntl
import hashlib
import json
import os
import selectors
import signal
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

import label_storage

sys.path.insert(0, str(Path(__file__).resolve().parent))
import engine_updates
import storage_guard
import training_labels
import training_sidecar

ROOT = Path(__file__).resolve().parent.parent
STOPPING = False
SEARCH_HARD_SECONDS = 300
# Bound incomplete telemetry as well as completed JSON records.
MAX_ANALYZER_LINE_BYTES = 16 * 1024 * 1024
POLICY = "same-player-1000-window7-v1"


def stop_handler(*_):
    global STOPPING
    STOPPING = True


def read(path):
    return json.loads(Path(path).read_text())


def atomic(path, value):
    path = Path(path)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(json.dumps(value, indent=2) + "\n")
    os.replace(tmp, path)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def absolute(path):
    p = Path(path)
    return p if p.is_absolute() else ROOT / p


def catalogue(config):
    return "training-labels.sqlite" if config.get("label_teacher") else "catalogue.sqlite"


def connect(run, filename="catalogue.sqlite"):
    db = sqlite3.connect(run / "analysis" / filename)
    db.row_factory = sqlite3.Row
    db.executescript("""
        PRAGMA journal_mode=WAL;
        PRAGMA journal_size_limit=67108864;
        CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY, hash TEXT);
        CREATE TABLE IF NOT EXISTS moments(
            id TEXT PRIMARY KEY, magnitude INTEGER, status TEXT, payload TEXT, error TEXT);
        CREATE TABLE IF NOT EXISTS searches(key TEXT PRIMARY KEY, payload TEXT);
    """)
    db.execute("UPDATE moments SET status='pending' WHERE status='running'")
    db.commit()
    return db


def candidates(game):
    moves = game["moves"]
    for i in range(2, len(moves)):
        a, b = moves[i - 2], moves[i]
        if a["color"] != b["color"]:
            continue
        if not isinstance(a.get("eval"), int) or not isinstance(b.get("eval"), int):
            continue
        change = b["eval"] - a["eval"]
        if abs(change) >= 1000:
            # i is zero-based N+1, so the center's one-based number N is i.
            yield dict(
                center_ply=i,
                earlier_ply=i - 1,
                later_ply=i + 1,
                color=b["color"],
                earlier_eval=a["eval"],
                later_eval=b["eval"],
                change=change,
                magnitude=abs(change),
                plies=list(range(max(1, i - 3), min(len(moves), i + 3) + 1)),
            )


def scan(db, run, labels=False, label_candidates=None):
    state = read(run / "state.json")  # caller retries transient/incomplete state reads
    if labels:
        training_labels.scan_mates(sys.modules[__name__], db, run, state)
    for slot in state["slots"]:
        if slot["status"] != "done" or not slot.get("game_path"):
            continue
        path = absolute(slot["game_path"])
        if db.execute("SELECT 1 FROM files WHERE path=?", (str(path),)).fetchone():
            continue
        try:
            data = path.read_bytes()
            game = json.loads(data)
            if game.get("abort_reason") or game.get("result") is None:
                continue
            game_hash = digest(data)
            for moment in (label_candidates or training_labels.candidates)(game) if labels else candidates(game):
                policy = training_labels.POLICY if labels else POLICY
                key = digest(f"{policy}:{game_hash}:{moment['center_ply']}".encode())
                moment.update(id=key, game=str(path), game_hash=game_hash, game_id=game["game_id"], slot_id=slot["id"])
                db.execute(
                    "INSERT OR IGNORE INTO moments VALUES(?,?,'pending',?,NULL)",
                    (key, moment["magnitude"], label_storage.encode(db, moment)),
                )
            db.execute("INSERT INTO files VALUES(?,?)", (str(path), game_hash))
            db.commit()
            missing = sum(m.get("eval") is None for m in game["moves"])
            if missing:
                print(f"scan: {path.name}: {missing} moves lack search evaluations", flush=True)
        except (OSError, ValueError, KeyError, TypeError) as e:
            db.rollback()
            print(f"scan: retry {path}: {e}", file=sys.stderr, flush=True)


def parent_death_guard(parent):
    # Prevent an orphan search consuming the shared CPU after analyzer failure.
    def setup():
        if ctypes.CDLL(None, use_errno=True).prctl(1, signal.SIGKILL, 0, 0, 0) != 0:
            raise OSError(ctypes.get_errno(), "PR_SET_PDEATHSIG failed")
        if os.getppid() != parent:
            os.kill(os.getpid(), signal.SIGKILL)

    return setup


def analyzer_for_agent(config, agent):
    if not agent.get("engine") and agent.get("engine_build"):
        bundle = engine_updates.verify(sys.modules[__name__], agent["engine_build"])
        if agent.get("engine_sha256") not in (None, bundle["engine_sha256"]):
            raise ValueError("game engine hash differs from recorded bundle")
        return bundle
    if not agent.get("engine"):
        return config
    path = absolute(agent["engine"]).resolve()
    entry = config.get("historical_engines", {}).get(str(path))
    if not entry:
        raise ValueError(f"no matching historical analyzer for {path}")
    if agent.get("engine_sha256") not in (None, entry["engine_sha256"]):
        raise ValueError(f"game engine hash differs from historical binding: {path}")
    if digest(path.read_bytes()) != entry["engine_sha256"]:
        raise ValueError(f"historical engine changed: {path}")
    if digest(Path(entry["analyzer_bin"]).read_bytes()) != entry["analyzer_sha256"]:
        raise ValueError(f"historical analyzer changed: {entry['analyzer_bin']}")
    return entry


def file_digest(path):
    h = hashlib.sha256()
    with Path(path).open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def validate_model_binding(original, model, *, artifact_digests=None):
    if digest(Path(original).read_bytes()) != model["sha256"]:
        raise ValueError(f"original model changed: {original}")
    expected = model.get("snapshot_sha256", model["sha256"])
    if digest(Path(model["snapshot"]).read_bytes()) != expected:
        raise ValueError(f"snapshot model changed: {model['snapshot']}")
    for artifact in model.get("artifacts", []):
        for key in ("original", "snapshot"):
            path = Path(artifact[key])
            if artifact_digests is None:
                actual = file_digest(path)
            else:
                # One validation pass only. Aliases of an unchanged file share a
                # read, but every pin is checked and replacements are rehashed.
                st = path.stat()
                identity = (st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns)
                if identity not in artifact_digests:
                    artifact_digests[identity] = file_digest(path)
                actual = artifact_digests[identity]
            if actual != artifact["sha256"]:
                raise ValueError(f"NNUE artifact changed: {path}")


def snapshot_model(source, data, control):
    """Pin NNUE dependencies and rewrite only the analysis snapshot's blob path."""
    import artifact_storage

    sha = digest(data)
    snapshot = control / "models" / (sha + ".json")
    binding = {"sha256": sha, "snapshot": str(snapshot)}
    checkpoint = json.loads(data)
    descriptor = checkpoint.get("weights", {}).get("nnue")
    if descriptor:
        original = (source.parent / descriptor["file"]).resolve()
        if file_digest(original) != descriptor["sha256"]:
            raise ValueError(f"NNUE artifact hash mismatch: {original}")
        blob = control / "models" / (descriptor["sha256"] + ".nnue")
        artifact_storage.snapshot_blob(original, blob, descriptor["sha256"])
        descriptor["file"] = str(blob)
        data = json.dumps(checkpoint, sort_keys=True).encode()
        binding["snapshot_sha256"] = digest(data)
        binding["artifacts"] = [{"original": str(original), "snapshot": str(blob), "sha256": descriptor["sha256"]}]
    snapshot.write_bytes(data)
    return binding


def validate_source(source):
    binary = Path(source["analyzer_bin"])
    if not os.access(binary, os.X_OK) or digest(binary.read_bytes()) != source["analyzer_sha256"]:
        raise ValueError(f"source analyzer missing or changed: {binary}")
    for original, model in source["models"].items():
        validate_model_binding(original, model)
    for engine in source.get("historical_engines", {}):
        analyzer_for_agent(source, {"engine": engine})


def historical_pair(source, previous, carried=()):
    """Resolve exact pinned bindings from a resumed or carried run before disk metadata."""
    for config in (previous, *carried):
        if str(source) in config.get("historical_engines", {}):
            return analyzer_for_agent(config, {"engine": str(source)})
    helper = source.with_name(source.name + ".analyze_position")
    meta = source.with_name(source.name + ".meta")
    if not os.access(source, os.X_OK) or not os.access(helper, os.X_OK):
        raise ValueError(f"missing historical engine/helper pair for {source}; run freeze_history.sh")
    fields = dict(line.split("=", 1) for line in meta.read_text().splitlines() if "=" in line)
    entry = dict(
        engine_sha256=digest(source.read_bytes()),
        analyzer_bin=str(helper),
        analyzer_sha256=digest(helper.read_bytes()),
        revision=fields.get("rev"),
    )
    if not entry["revision"] or any(entry[k] != fields.get(k) for k in ("engine_sha256", "analyzer_sha256")):
        raise ValueError(f"historical engine/helper metadata mismatch: {source}")
    return entry


def search_position(config, moment, ply, db):
    # Carried games keep their original analysis engine/checkpoint bindings while
    # results are written into the new run's catalogue and CPU lease.
    destination = config["run"]
    for source in [] if config.get("label_teacher") else config.get("analysis_sources", []):
        if Path(moment["game"]).resolve().parent == Path(source["run"]).resolve():
            config = dict(source, run=destination)
            break
    data = Path(moment["game"]).read_bytes()
    if digest(data) != moment["game_hash"]:
        raise ValueError("game changed since scan")
    game = json.loads(data)
    move = game["moves"][ply - 1]
    original_agent = game["black" if move["color"].lower() == "black" else "white"]
    agent = config.get("label_teacher") or original_agent
    if agent["name"] != "ab":
        raise ValueError("only ab agents are supported")
    helper = analyzer_for_agent(config, agent)
    if config.get("label_teacher") and config.get("rolling_engines"):
        # Freeze once for this request; an in-flight search keeps its helper.
        helper = engine_updates.active(sys.modules[__name__], Path(destination))
    model_key = str(absolute(agent["model"]).resolve())
    model = config["models"][model_key]
    if digest(Path(model_key).read_bytes()) != model["sha256"]:
        raise ValueError(f"original model changed: {model_key}")
    recorded_depth = move.get("completed_depth")
    depth = recorded_depth + 1 if isinstance(recorded_depth, int) and recorded_depth > 0 else 64
    budget = 300_000 if isinstance(recorded_depth, int) and recorded_depth > 0 else 30_000
    if config.get("label_teacher"):
        depth, budget = 64, config.get("label_budget_ms", 10_000)
    identity = dict(
        policy=training_labels.POLICY if config.get("label_teacher") else POLICY,
        game=moment["game_hash"],
        ply=ply,
        agent=agent,
        model=model["sha256"],
        binary=helper["analyzer_sha256"],
        depth=depth,
        budget=budget,
    )
    key = digest(json.dumps(identity, sort_keys=True).encode())
    cached = db.execute("SELECT payload FROM searches WHERE key=?", (key,)).fetchone()
    if cached:
        return label_storage.decode_search(db, cached["payload"])
    run = Path(config["run"])
    log_path = run / "analysis/search.stderr.log"
    start = time.monotonic()
    best = None
    iterations = []
    hard_timeout = False

    def accept_iteration(line):
        nonlocal best
        if len(line) > MAX_ANALYZER_LINE_BYTES:
            raise ValueError("analyzer record exceeds the telemetry size limit")
        result = json.loads(line)
        if result["completed_depth"] > 0 or result.get("terminal"):
            best = result
            iterations.append(dict(result))
            # Durable iteration output even if this controller is interrupted.
            atomic(run / "analysis" / (key + ".progress.json"), result)

    env = {k: v for k, v in os.environ.items() if not k.startswith("TAIKYOKU_AB_")}
    command = [helper["analyzer_bin"], moment["game"], str(ply), model["snapshot"], str(depth), str(budget)]
    if agent.get("engine"):
        command.append("--allow-historical")
    with log_path.open("ab") as err:
        proc = subprocess.Popen(
            command, stdout=subprocess.PIPE, stderr=err, env=env, preexec_fn=parent_death_guard(os.getpid())
        )
        selector = selectors.DefaultSelector()
        try:
            os.set_blocking(proc.stdout.fileno(), False)
            selector.register(proc.stdout, selectors.EVENT_READ)
            pending = bytearray()
            stdout_eof = False
            while True:
                remaining = SEARCH_HARD_SECONDS - (time.monotonic() - start)
                if STOPPING or remaining <= 0:
                    hard_timeout = not STOPPING
                    proc.kill()
                    break
                if stdout_eof:
                    try:
                        proc.wait(timeout=min(0.2, remaining))
                    except subprocess.TimeoutExpired:
                        continue
                    break
                events = selector.select(min(0.2, remaining))
                if events:
                    # Read readiness promises available bytes, not a complete
                    # line. A blocking readline here bypasses stop/deadline
                    # checks whenever a helper flushes only part of a record.
                    try:
                        chunk = os.read(proc.stdout.fileno(), 64 * 1024)
                    except BlockingIOError:
                        continue
                    if not chunk:
                        if pending:
                            accept_iteration(pending)
                            pending.clear()
                        selector.unregister(proc.stdout)
                        stdout_eof = True
                        continue
                    pending.extend(chunk)
                    consumed = 0
                    while (end := pending.find(b"\n", consumed)) != -1:
                        accept_iteration(pending[consumed:end])
                        consumed = end + 1
                    if consumed:
                        del pending[:consumed]
                    if len(pending) > MAX_ANALYZER_LINE_BYTES:
                        raise ValueError("analyzer record exceeds the telemetry size limit")
            proc.wait(timeout=5)
        finally:
            if proc.poll() is None:
                proc.kill()
            proc.wait()
            proc.stdout.close()
            selector.close()
    if STOPPING:
        raise InterruptedError("analysis stopped")
    if not best:
        raise ValueError(f"no completed iteration (exit {proc.returncode}); see {log_path}")
    if proc.returncode != 0 and not hard_timeout:
        raise ValueError(f"search failed (exit {proc.returncode}); see {log_path}")
    best.update(
        key=key,
        ply=ply,
        agent=agent,
        original_agent=original_agent,
        iterations=iterations,
        score_perspective="black-absolute",
        game_hash=moment["game_hash"],
        game_result=game.get("result"),
        original_quiescence_depth=original_agent.get("quiescence_depth"),
        model_sha256=model["sha256"],
        analyzer_sha256=helper["analyzer_sha256"],
        engine_sha256=helper.get("engine_sha256"),
        original_eval=move.get("eval"),
        original_static_eval=move.get("static_eval"),
        original_depth=recorded_depth,
        original_move=move,
        target_depth=depth,
        budget_ms=budget,
        hard_timeout=hard_timeout,
        wall_ms=int((time.monotonic() - start) * 1000),
    )
    db.execute("INSERT OR REPLACE INTO searches VALUES(?,?)", (key, label_storage.encode_search(db, best)))
    db.commit()
    # The committed row supersedes the interrupt checkpoint.
    (run / "analysis" / (key + ".progress.json")).unlink(missing_ok=True)
    return best


def analyzer(config):
    run = Path(config["run"])
    control = run / "analysis"
    os.sched_setaffinity(0, {config["cpus"][3]})
    db = connect(run, catalogue(config))
    request = control / "analysis.request"
    try:
        while not STOPPING:
            try:
                scan(db, run, labels=bool(config.get("label_teacher")))
                for source in [] if config.get("label_teacher") else config.get("analysis_sources", []):
                    scan(db, Path(source["run"]))
            except (OSError, ValueError, KeyError) as e:
                print(f"scan state retry: {e}", file=sys.stderr, flush=True)
            order = "id" if config.get("label_teacher") else "magnitude DESC,id"
            batch = db.execute(f"SELECT * FROM moments WHERE status='pending' ORDER BY {order} LIMIT 20").fetchall()
            backlog = db.execute("SELECT count(*) FROM moments WHERE status='pending'").fetchone()[0]
            atomic(
                control / "analyzer-status.json",
                {"state": "waiting_for_cpu" if batch else "idle", "backlog": backlog, "updated": time.time()},
            )
            if not batch:
                request.unlink(missing_ok=True)
                for _ in range(100):
                    if STOPPING:
                        break
                    time.sleep(0.1)
                continue
            request.touch()
            with (control / "shared.lock").open("a+") as lease:
                while not STOPPING:
                    try:
                        fcntl.flock(lease, fcntl.LOCK_EX | fcntl.LOCK_NB)
                        break
                    except BlockingIOError:
                        time.sleep(0.2)
                if STOPPING:
                    break
                for row in batch:
                    if STOPPING:
                        break
                    moment = label_storage.decode(db, row["payload"])
                    atomic(
                        control / "analyzer-status.json",
                        {"state": "analyzing", "moment": row["id"], "backlog": backlog, "updated": time.time()},
                    )
                    db.execute("UPDATE moments SET status='running' WHERE id=?", (row["id"],))
                    db.commit()
                    try:
                        moment["searches"] = [search_position(config, moment, p, db) for p in moment["plies"]]
                        moment["status"] = "completed"
                        db.execute(
                            "UPDATE moments SET status='completed',payload=?,error=NULL WHERE id=?",
                            (label_storage.encode(db, moment), row["id"]),
                        )
                        print(f"completed {row['id']} swing={row['magnitude']}", flush=True)
                    except InterruptedError:
                        db.execute("UPDATE moments SET status='pending' WHERE id=?", (row["id"],))
                        break
                    except Exception as e:
                        db.execute("UPDATE moments SET status='failed',error=? WHERE id=?", (str(e), row["id"]))
                        print(f"analysis failed {row['id']}: {e}", file=sys.stderr, flush=True)
                    finally:
                        db.commit()
    finally:
        request.unlink(missing_ok=True)
        db.close()


def process_identity(pid):
    try:
        fields = Path(f"/proc/{pid}/stat").read_text().split(") ", 1)[1].split()
        return fields[19] if fields[0] != "Z" else None
    except (OSError, IndexError):
        return None


def alive(info):
    return info and process_identity(info["pid"]) == info["identity"]


def sidecar_result(mode, code):
    return "completed" if mode == "training" and code == 0 else "failed"


def supervise(config):
    storage_policy = os.environ.get("TAIKYOKU_STORAGE_CONFIG", "/etc/taikyoku/storage.json")
    storage_guard.require_healthy(storage_policy)
    run = Path(config["run"])
    control = run / "analysis"
    mode = config.get("sidecar", "analysis")
    worker = None
    with (control / "supervisor.lock").open("a+") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        global_lock = (ROOT / "data/run/tourney-analysis.lock").open("a+")
        fcntl.flock(global_lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        request = control / "analysis.request"
        request.unlink(missing_ok=True)
        (ROOT / "data/run/TOURNEY_STOP").unlink(missing_ok=True)
        env = dict(
            os.environ, TAIKYOKU_COMPUTE_DIR=str(control), TAIKYOKU_COMPUTE_CPUS=",".join(map(str, config["cpus"]))
        )
        if config.get("rolling_engines"):
            env["TAIKYOKU_ENGINE_POINTER"] = str(control / "active-engine.json")
        else:
            env.pop("TAIKYOKU_ENGINE_POINTER", None)
        if mode != "none":
            request.touch()  # Reserve before a fourth game can be admitted.
        log_path = run / "training/trainer.log" if mode == "training" else control / "analyzer.log"
        log_path.parent.mkdir(parents=True, exist_ok=True)
        with (control / "tournament.log").open("ab") as tlog, log_path.open("ab") as slog:
            tourney = subprocess.Popen(config["command"], cwd=ROOT, env=env, stdout=tlog, stderr=tlog)
            meta = {
                "pid": os.getpid(),
                "identity": process_identity(os.getpid()),
                "tournament_pid": tourney.pid,
                "analyzer_pid": None,
                "sidecar_pid": None,
                "sidecar_mode": mode,
                "sidecar_state": "disabled" if mode == "none" else "running",
                "state": "starting",
            }
            try:
                if mode != "none":
                    action = "_train" if mode == "training" else "_analyze"
                    worker = subprocess.Popen(
                        [sys.executable, str(Path(__file__).resolve()), action, "--run-dir", str(run)],
                        cwd=ROOT,
                        stdout=slog,
                        stderr=slog,
                        preexec_fn=parent_death_guard(os.getpid()),
                    )
                    meta["sidecar_pid"] = worker.pid
                    if mode == "analysis":
                        meta["analyzer_pid"] = worker.pid
                time.sleep(2)
                if tourney.poll() is not None:
                    raise RuntimeError("tournament exited during startup; see tournament.log")
                # Training prerequisites were checked before launch. A runtime
                # training failure, even an immediate one, must not stop games.
                if mode == "analysis" and worker and worker.poll() is not None:
                    raise RuntimeError("sidecar failed during startup; see its log")
                meta["state"] = "running"
                atomic(control / "supervisor.json", meta)
                next_storage_check = 0.0
                while not STOPPING and tourney.poll() is None:
                    if time.monotonic() >= next_storage_check:
                        storage_guard.require_healthy(storage_policy)
                        next_storage_check = time.monotonic() + 30
                    if worker and worker.poll() is not None and meta["sidecar_state"] == "running":
                        request.unlink(missing_ok=True)
                        meta.update(
                            sidecar_state=sidecar_result(mode, worker.returncode), sidecar_exit=worker.returncode
                        )
                        atomic(control / "supervisor.json", meta)
                        print(f"{mode} {meta['sidecar_state']}; tournament continues with four CPUs", flush=True)
                    time.sleep(0.5)
            finally:
                if worker and worker.poll() is None:
                    worker.send_signal(signal.SIGTERM)
                    try:
                        worker.wait(timeout=25)
                    except subprocess.TimeoutExpired:
                        worker.kill()
                        worker.wait()
                request.unlink(missing_ok=True)
                if tourney.poll() is None:
                    tourney.send_signal(signal.SIGTERM)
                tourney.wait()
                meta.update(state="stopped" if STOPPING else "failed", tournament_exit=tourney.returncode)
                atomic(control / "supervisor.json", meta)
            if not STOPPING:
                raise RuntimeError(
                    f"tournament exited unexpectedly ({tourney.returncode}); tournament is not running; see tournament.log"
                )


def game_clock(args, state):
    initial = getattr(args, "initial_time_ms", None)
    increment = getattr(args, "increment_ms", None)
    if (initial is None) != (increment is None):
        raise ValueError("--initial-time-ms and --increment-ms must be supplied together")
    clock = (
        dict(initial_ms=initial, increment_ms=increment) if initial is not None else (state or {}).get("time_control")
    )
    if clock:
        if not 1000 < clock["initial_ms"] <= 86_400_000 or not 0 < clock["increment_ms"] <= 3_600_000:
            raise ValueError("invalid Fischer clock: initial >1s, <=1 day; increment >0, <=1 hour")
        if getattr(args, "time_ms", None) is not None:
            raise ValueError("cannot combine Fischer clocks with --time-ms")
    return clock


def prepare(args, run):
    if args.action == "resume" and not (run / "state.json").is_file():
        raise ValueError("resume requires an existing state.json")
    if args.action == "start" and (run / "state.json").exists():
        raise ValueError("run already exists; use resume")
    state = read(run / "state.json") if args.action == "resume" else None
    clock = game_clock(args, state)
    previous = read(run / "analysis/config.json") if state and (run / "analysis/config.json").exists() else {}
    rolling = getattr(args, "rolling_engines", False) or previous.get("rolling_engines", False)
    if rolling and previous:
        validate_source(previous)
    mode = getattr(args, "sidecar", None) or previous.get("sidecar", "analysis")
    training = None
    if mode != "training" and getattr(args, "training_config", None):
        raise ValueError("--training-config requires --sidecar training")
    sources = previous.get("analysis_sources", [])
    carry = getattr(args, "carry_analysis_from", None)
    if carry:
        if state:
            raise ValueError("--carry-analysis-from is for a new run only; resume keeps saved sources")
        old_run = absolute(carry).resolve()
        if old_run == run:
            raise ValueError("cannot carry analysis from the new run itself")
        old = read(old_run / "analysis/config.json")
        if not (old_run / "state.json").is_file() or not (old_run / "analysis/catalogue.sqlite").is_file():
            raise ValueError("source run has no saved state/catalogue")
        # Make a flattened snapshot of bindings. Never substitute the new engine
        # for an old in-process game merely because it has the same agent name.
        sources = [dict(old, analysis_sources=[])] + old.get("analysis_sources", [])
    for source in sources:
        validate_source(source)
    entrants = state["entrants"] if state else read(absolute(args.manifest))["entrants"]
    allowed = sorted(os.sched_getaffinity(0))
    cpus = list(map(int, args.cpus.split(","))) if args.cpus else allowed[:4]
    if len(cpus) not in (4, 8) or len(set(cpus)) != len(cpus) or not set(cpus) <= set(allowed):
        raise ValueError("four or eight distinct available CPUs are required")
    if len(cpus) == 8 and mode != "none":
        raise ValueError("eight CPUs require --sidecar none and the adaptive dual-label pool")
    binaries = [ROOT / "target/release/taikyoku_shogi", ROOT / "target/release/analyze_position"]
    if rolling and previous:
        # Existing catalogue entries bind this helper; rolling teacher requests
        # use the active bundle independently. A new coordinator must not rebind it.
        binaries[1] = Path(previous["analyzer_bin"])
    for path in binaries:
        if not os.access(path, os.X_OK):
            raise ValueError(f"missing executable {path}; build --release --bins first")
    # Avoid overlapping the legacy launcher or another run.
    for proc in Path("/proc").iterdir():
        if not proc.name.isdigit():
            continue
        try:
            argv = (proc / "cmdline").read_bytes().split(b"\0")
            if len(argv) > 1 and argv[1] == b"tournament" and b"taikyoku_shogi" in argv[0]:
                raise ValueError(f"tournament already running as PID {proc.name}; stop it first")
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            pass
    if mode == "training":
        training = training_sidecar.prepare(
            sys.modules[__name__],
            getattr(args, "training_config", None),
            run,
            previous.get("training"),
            entrants=entrants,
        )
    validated = []
    historical = {}
    for ent in entrants:
        validator = binaries[1]
        if ent.get("engine"):
            engine = absolute(ent["engine"]).resolve()
            entry = historical_pair(engine, previous, sources)
            historical[str(engine)] = entry
            validator = Path(entry["analyzer_bin"])
        source = absolute(ent["model"]).resolve()
        data = source.read_bytes()
        json.loads(data)
        subprocess.run([str(validator), "--validate-model", str(source)], check=True, capture_output=True, text=True)
        if rolling and not ent.get("engine"):
            subprocess.run(
                [str(binaries[0]), "tournament-game-validate", str(source)],
                check=True,
                capture_output=True,
                text=True,
                timeout=120,
            )
        validated.append((source, data))
    control = run / "analysis"
    control.mkdir(parents=True, exist_ok=True)
    for name in ["models", "bin"]:
        (control / name).mkdir(exist_ok=True)
    model_map = {}
    for source, data in validated:
        model_map[str(source)] = snapshot_model(source, data, control)
    # Pin the executables too; a later build cannot change a running analysis policy.
    if carry:
        destination = control / "catalogue.sqlite"
        if destination.exists():
            raise ValueError("new run already has a catalogue; refusing to overwrite it")
        with sqlite3.connect(f"file:{old_run / 'analysis/catalogue.sqlite'}?mode=ro", uri=True) as source_db:
            with sqlite3.connect(destination) as destination_db:
                source_db.backup(destination_db)

    def freeze(binary):
        if binary.resolve().parent == (control / "bin").resolve():
            return binary
        data = binary.read_bytes()
        target = control / "bin" / (binary.name + "-" + digest(data))
        if not target.exists():
            target.write_bytes(data)
            target.chmod(0o755)
        return target

    frozen = [freeze(binary) for binary in binaries]
    # Keep legacy game analysis bound to its original engine when enabling or
    # resuming rolling updates. New records carry their own exact build.
    base_helper = previous.get("analyzer_bin", str(frozen[1])) if rolling else str(frozen[1])
    base_hash = (
        previous.get("analyzer_sha256", digest(frozen[1].read_bytes())) if rolling else digest(frozen[1].read_bytes())
    )
    historical_map = {}
    for ent in entrants:
        if not ent.get("engine"):
            continue
        original = str(absolute(ent["engine"]).resolve())
        entry = historical[original].copy()
        engine_target = freeze(Path(original))
        entry["analyzer_bin"] = str(freeze(Path(entry["analyzer_bin"])))
        historical_map[original] = entry
        historical_map[str(engine_target)] = entry
        ent["engine"] = str(engine_target)
    manifest = control / "manifest.json"
    atomic(manifest, {"entrants": entrants})
    depth = getattr(args, "depth", None)
    if depth is None:
        if clock and not (state or {}).get("time_control"):
            depth = 64
        else:
            depth = state["depth"] if state else 8
    budget = state.get("max_time_ms") if state else (args.time_ms if args.time_ms is not None else 3000)
    if clock:
        if any(e.get("engine") for e in entrants):
            raise ValueError("Fischer clocks do not support historical think-loop engines")
        engine_updates.require_clock_support(frozen[0])
    command = [
        str(frozen[0]),
        "tournament",
        "--manifest",
        str(manifest),
        "--run-id",
        run.name,
        "--outdir",
        str(run.parent),
        "--jobs",
        str(len(cpus)),
        "--depth",
        str(depth),
        "--format",
        getattr(args, "format", None) or (state.get("format", "knockout") if state else "knockout"),
    ]
    if command[command.index("--format") + 1] != "adaptive" and (
        getattr(args, "top_two_worker", False) or "--top-two-worker" in previous.get("command", [])
    ):
        command.append("--top-two-worker")
    if args.action == "resume":
        command.append("--resume")
    if clock:
        command += ["--initial-time-ms", str(clock["initial_ms"]), "--increment-ms", str(clock["increment_ms"])]
    elif budget is not None:
        command += ["--time-ms", str(budget)]
    teacher_id = getattr(args, "label_teacher", None) or previous.get("label_teacher_id")
    teacher = None
    if previous.get("label_teacher_id") and teacher_id != previous["label_teacher_id"]:
        raise ValueError("label teacher is immutable within a run; use a new run for a different teacher")
    if teacher_id:
        matches = [e for e in entrants if e["id"] == teacher_id and not e.get("engine")]
        if len(matches) != 1:
            raise ValueError("label teacher must name one non-historical entrant")
        teacher = dict(name="ab", model=str(absolute(matches[0]["model"]).resolve()))
        if previous.get("label_teacher"):
            old_key = previous["label_teacher"]["model"]
            if (
                teacher != previous["label_teacher"]
                or model_map[teacher["model"]] != previous["models"][old_key]
                or base_hash != previous["analyzer_sha256"]
            ):
                raise ValueError("label teacher/model/search binding changed; use a new run")
    if rolling:
        with (control / "update.lock").open("a+") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            if previous.get("rolling_engines"):
                selected = engine_updates.active(sys.modules[__name__], run)
                if clock:
                    engine_updates.require_clock_support(selected["engine_bin"])
            else:
                revision = subprocess.run(
                    ["git", "rev-parse", "HEAD"], cwd=ROOT, check=True, capture_output=True, text=True
                ).stdout.strip()
                bundle = engine_updates.snapshot(sys.modules[__name__], run, frozen[0], frozen[1], revision)
                engine_updates.publish(sys.modules[__name__], run, bundle)
        # A resume may have a newer coordinator, but must understand the protocol.
        probe = subprocess.run(
            [str(frozen[0]), "tournament-game-protocol"], check=True, capture_output=True, text=True, timeout=30
        )
        if probe.stdout.strip() != "1":
            raise ValueError("coordinator does not support rolling game processes")
    return dict(
        time_control=clock,
        rolling_engines=rolling,
        label_teacher=teacher,
        label_teacher_id=teacher_id,
        run=str(run),
        cpus=cpus,
        sidecar=mode,
        training=training,
        models=model_map,
        command=command,
        historical_engines=historical_map,
        analysis_sources=sources,
        analyzer_bin=base_helper,
        analyzer_sha256=base_hash,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "action",
        choices=[
            "start",
            "resume",
            "stop",
            "status",
            "check-training",
            "update-engine",
            "_supervise",
            "_analyze",
            "_train",
        ],
    )
    parser.add_argument("--run-dir", required=True)
    parser.add_argument("--manifest", default="models/royal-s2-twins-grid/manifest.json")
    parser.add_argument(
        "--carry-analysis-from", help="continue a previous run catalogue with its original engine bindings"
    )
    parser.add_argument("--cpus", help="four or eight CPU IDs; defaults to first four allowed")
    parser.add_argument(
        "--sidecar", choices=["analysis", "training", "none"], help="resume keeps the saved mode unless overridden"
    )
    parser.add_argument("--training-config", help="configuration generated by training/nnue/continuation.py prepare")
    parser.add_argument("--label-teacher", help="collect training labels with this frozen entrant (10s/position)")
    parser.add_argument(
        "--rolling-engines",
        action="store_true",
        help="launch each game with an immutable engine bundle; resume preserves this mode",
    )
    parser.add_argument("--engine", default="target/release/taikyoku_shogi")
    parser.add_argument("--analyzer", default="target/release/analyze_position")
    parser.add_argument("--revision", help="revision/build description for update-engine")
    parser.add_argument(
        "--compatible-speedup", action="store_true", help="attest this update preserves fixed-depth search behavior"
    )
    parser.add_argument("--rollback-build", help="select a previously published build ID for future work")
    parser.add_argument("--expected-build", help="update-engine: publish only if this build ID is still selected")
    parser.add_argument(
        "--top-two-worker", action="store_true", help="reserve one game worker for order-neutral top-two pairs"
    )
    parser.add_argument("--format", choices=["knockout", "swiss", "round_robin", "adaptive"])
    parser.add_argument("--depth", type=int)
    parser.add_argument("--time-ms", type=int)
    parser.add_argument("--initial-time-ms", type=int, help="Fischer initial clock per side; 900000 for 15+5")
    parser.add_argument("--increment-ms", type=int, help="Fischer increment per completed move; 5000 for 15+5")
    args = parser.parse_args()
    run = absolute(args.run_dir).resolve()
    control = run / "analysis"
    signal.signal(signal.SIGTERM, stop_handler)
    signal.signal(signal.SIGINT, stop_handler)
    if args.action == "update-engine":
        return engine_updates.update(sys.modules[__name__], args, run)
    if args.action == "check-training":
        training_sidecar.prepare(sys.modules[__name__], args.training_config, run, dry_run=True)
        print("Training prerequisites passed; live processes are unchanged.")
        return
    if args.action == "_train":
        # Pass the module itself so signal updates to STOPPING remain visible.
        return training_sidecar.run(sys.modules[__name__], read(control / "config.json"))
    if args.action == "_analyze":
        return analyzer(read(control / "config.json"))
    if args.action == "_supervise":
        return supervise(read(control / "config.json"))
    meta = read(control / "supervisor.json") if (control / "supervisor.json").exists() else None
    if args.action == "status":
        counts = {}
        config = read(control / "config.json") if (control / "config.json").exists() else {}
        db_path = control / catalogue(config)
        if db_path.exists():
            with sqlite3.connect(f"file:{db_path}?mode=ro", uri=True) as db:
                counts = dict(db.execute("SELECT status,count(*) FROM moments GROUP BY status"))
                counts["cached_searches"] = db.execute("SELECT count(*) FROM searches").fetchone()[0]
        config = read(control / "config.json") if (control / "config.json").exists() else {}
        mode = config.get("sidecar", "analysis")
        trainer = None
        if mode == "training":
            progress = Path(config["training"]["out"]) / "progress.json"
            trainer = {
                "status": read(run / "training/status.json") if (run / "training/status.json").exists() else None,
                "progress": read(progress) if progress.exists() else None,
            }
            width = (trainer["progress"] or {}).get("current_width")
            detail = Path(config["training"]["out"]) / f"w{width}.status.json"
            trainer["current"] = read(detail) if width and detail.exists() else None
        requested = (control / "analysis.request").exists()
        pool_status = (
            read(control / "dual-label-status.json") if (control / "dual-label-status.json").exists() else None
        )
        allocation = ("3/1" if requested else "4/0") if alive(meta) else "stopped"
        if len(config.get("cpus", [])) == 8 and alive(meta):
            demand = read(control / "analysis-demand.json") if (control / "analysis-demand.json").exists() else {}
            healthy = process_identity(demand.get("pid")) is not None and time.time() - demand.get("updated", 0) < 30
            reserved = len(demand.get("assigned", [])) if healthy else 0
            adaptive = "adaptive" in config.get("command", [])
            allocation = dict(
                tournament=(8 if adaptive else 7) - reserved,
                top_two=0 if adaptive else 1,
                analysis_reserved=reserved,
                analysis_active=len((pool_status or {}).get("active_cpus", [])) if healthy else 0,
            )

        print(
            json.dumps(
                {
                    "time_control": config.get("time_control"),
                    "supervisor": meta,
                    "alive": bool(alive(meta)),
                    "catalogue": counts,
                    "engine_updates": engine_updates.status(sys.modules[__name__], run)
                    if config.get("rolling_engines")
                    else None,
                    "sidecar": mode,
                    "label_teacher": config.get("label_teacher_id"),
                    "allocation": allocation,
                    "analysis_pool": pool_status,
                    "training": trainer,
                    "analyzer": (
                        read(control / "analyzer-status.json") if (control / "analyzer-status.json").exists() else None
                    )
                    if mode == "analysis"
                    else {"state": "paused"},
                },
                indent=2,
            )
        )
        return
    if args.action == "stop":
        if not alive(meta):
            raise ValueError("no live supervisor for this run")
        os.kill(meta["pid"], signal.SIGTERM)
        print("Stop requested; waiting for the tournament to checkpoint.")
        while alive(meta):
            time.sleep(0.5)
        return
    if alive(meta):
        raise ValueError("this run already has a live supervisor")
    # Serialize CLI startup before writing configuration or spawning children.
    (ROOT / "data/run").mkdir(parents=True, exist_ok=True)
    startup_lock = (ROOT / "data/run/tourney-analysis-start.lock").open("a+")
    fcntl.flock(startup_lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    config = prepare(args, run)
    atomic(control / "config.json", config)
    (control / "supervisor.json").unlink(missing_ok=True)
    with (control / "supervisor.log").open("ab") as log:
        child = subprocess.Popen(
            [sys.executable, str(Path(__file__).resolve()), "_supervise", "--run-dir", str(run)],
            cwd=ROOT,
            stdout=log,
            stderr=log,
            start_new_session=True,
        )
    for _ in range(100):
        if child.poll() is not None:
            raise RuntimeError("supervisor failed; tournament did not start successfully; see supervisor.log")
        if (control / "supervisor.json").exists():
            info = read(control / "supervisor.json")
            if info["state"] == "running":
                print(f"Running supervisor={child.pid}; logs/catalogue: {control}")
                return
        time.sleep(0.1)
    child.terminate()
    raise RuntimeError("startup readiness timed out; stop requested; see supervisor.log")


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        suffix = (
            "; tournament did not start successfully"
            if len(sys.argv) > 1 and sys.argv[1] in ("start", "resume")
            else ""
        )
        print(f"tourney_analysis: {exc}{suffix}", file=sys.stderr)
        sys.exit(1)
