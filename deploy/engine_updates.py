"""Immutable engine bundles and atomic selection for future game processes."""

import fcntl
import json
import os
import subprocess
import time
from pathlib import Path

PROTOCOL = 1


def require_clock_support(binary):
    result = subprocess.run(
        [str(binary), "tournament-game-clock-protocol"], check=True, capture_output=True, text=True, timeout=30
    )
    if result.stdout.strip() != "1":
        raise ValueError("engine does not support Fischer clocks; publish a clock-capable bundle first")


def require_v9_support(bundle):
    require_eval_support(bundle, "v9")


def require_eval_support(bundle, version):
    """Older binaries silently ignore unknown fields in a checkpoint."""
    for exe in ("engine_bin", "analyzer_bin"):
        result = subprocess.run(
            [str(bundle[exe]), f"tournament-{version}-protocol"], check=True, capture_output=True, text=True, timeout=30
        )
        if result.stdout.strip() != "1":
            raise ValueError(f"{exe} does not support {version} strategic evaluation")


def require_search_support(binary, policies, trials=()):
    required = set(policies) - {"baseline"}
    for command, names in (
        ("tournament-search-experiments", required),
        ("tournament-search-trials", set(trials) - {"none"}),
    ):
        if not names:
            continue
        result = subprocess.run([str(binary), command], check=True, capture_output=True, text=True, timeout=30)
        supported = json.loads(result.stdout)
        if not isinstance(supported, list) or not names.issubset(supported):
            raise ValueError("engine does not support requested search experiments or trials")


def verify(api, bundle):
    if bundle.get("protocol") != PROTOCOL:
        raise ValueError("unsupported game worker protocol")
    for field in ("engine", "analyzer"):
        path = Path(bundle[field + "_bin"])
        if not path.is_absolute() or not os.access(path, os.X_OK) or api.file_digest(path) != bundle[field + "_sha256"]:
            raise ValueError(f"engine bundle missing or changed: {path}")
    return bundle


def active(api, run):
    return verify(api, api.read(Path(run) / "analysis/active-engine.json"))


def snapshot(api, run, engine, analyzer, revision):
    if not revision or not revision.strip():
        raise ValueError("a revision/build description is required")
    control = Path(run) / "analysis"
    directory = control / "engine-builds"
    directory.mkdir(parents=True, exist_ok=True)
    bundle = dict(protocol=PROTOCOL, revision=revision)
    for field, source in [("engine", engine), ("analyzer", analyzer)]:
        source = Path(source).resolve()
        if not os.access(source, os.X_OK):
            raise ValueError(f"missing executable: {source}")
        data = source.read_bytes()
        sha = api.digest(data)
        target = directory / (field + "-" + sha)
        if not target.exists():
            tmp = target.with_suffix(".tmp")
            tmp.write_bytes(data)
            tmp.chmod(0o555)
            os.replace(tmp, target)
        bundle[field + "_bin"] = str(target)
        bundle[field + "_sha256"] = sha
    verify(api, bundle)
    result = subprocess.run(
        [bundle["engine_bin"], "tournament-game-protocol"], check=True, capture_output=True, text=True, timeout=30
    )
    if result.stdout.strip() != str(PROTOCOL):
        raise ValueError("engine does not support rolling game processes; enable with a new coordinator first")
    return bundle


def publish(api, run, bundle):
    """Caller holds update.lock and has checked models before this single commit point."""
    control = Path(run) / "analysis"
    ident = api.digest(json.dumps(bundle, sort_keys=True).encode())
    api.atomic(control / "engine-builds" / (ident + ".json"), bundle)
    api.atomic(control / "active-engine.json", bundle)
    return ident


def _validator(binary, legacy_flag):
    """Only the empty probe may fall back. A failed real batch must abort publication."""
    result = subprocess.run([binary, "--validate-models"], input="[]", capture_output=True, text=True, timeout=30)
    batched = result.returncode == 0 and result.stdout.strip() == "validated-models-v1 0"

    def validate(paths):
        if not batched:
            for model in paths:
                subprocess.run([binary, legacy_flag, model], check=True, capture_output=True, text=True, timeout=120)
            return
        result = subprocess.run(
            [binary, "--validate-models"], input=json.dumps(paths), capture_output=True, text=True, timeout=120
        )
        if result.returncode or result.stdout.strip() != f"validated-models-v1 {len(paths)}":
            raise ValueError(
                f"{binary} failed to validate {len(paths)} models: {result.stderr.strip() or result.stdout}"
            )

    return validate


def validate_groups(binary, legacy_flag, groups):
    validate = _validator(binary, legacy_flag)
    for paths in groups:
        validate(paths)


def validate_roster(api, bundle, config, manifest):
    # A run can refer to one model through a symlink and its resolved path.
    # Resolve once per binding, retaining all aliases to detect conflicting pins.
    bindings = {}
    for path, binding in config["models"].items():
        bindings.setdefault(api.absolute(path).resolve(), []).append(binding)

    pinned = []
    for agent in manifest["entrants"]:
        if agent.get("engine"):
            continue
        path = api.absolute(agent["model"]).resolve()
        if path not in bindings:
            raise ValueError(f"model has no pinned binding: {path}")
        pinned.append((path, bindings[path]))
    validate_pinned(api, bundle, pinned)


def validate_pinned(api, bundle, pinned):
    """Finish all checks on one NNUE while its pages are still in the OS cache."""
    groups = {}
    policies, trials = [], []
    v9 = v10 = policy_v1 = False
    for path, pins in pinned:
        model = api.read(path)
        defaults = model.get("search_defaults", {})
        policies.append(defaults.get("experiment", "baseline"))
        trials.append(defaults.get("trial", "none"))
        weights = model.get("weights", {})
        v9 |= bool(weights.get("v9"))
        v10 |= bool(weights.get("v10"))
        policy_v1 |= bool(weights.get("policy_v1"))
        descriptor = weights.get("nnue")
        # Resolve relative filenames per checkpoint. Keep every descriptor field
        # in the key so incompatible headers cannot share a validation batch.
        if descriptor:
            descriptor = dict(descriptor, file=str((path.parent / descriptor["file"]).resolve()))
        groups.setdefault(json.dumps(descriptor, sort_keys=True), []).append((path, pins))

    if v9:
        require_v9_support(bundle)
    if policy_v1:
        require_eval_support(bundle, "policy-v1")
    if v10:
        require_eval_support(bundle, "v10")
    require_search_support(bundle["engine_bin"], policies, trials)
    if not groups:
        return
    player = _validator(bundle["engine_bin"], "tournament-game-validate")
    analyzer = _validator(bundle["analyzer_bin"], "--validate-model")
    artifacts = {}
    for group in groups.values():
        for path, pins in group:
            for binding in pins:
                api.validate_model_binding(path, binding, artifact_digests=artifacts)
        paths = [str(path) for path, _ in group]
        player(paths)
        analyzer(paths)


def update(api, args, run):
    control = run / "analysis"
    config = api.read(control / "config.json")
    if not config.get("rolling_engines"):
        raise ValueError("run has no rolling coordinator; stop/resume once with --rolling-engines")
    if not args.rollback_build and not args.compatible_speedup:
        raise ValueError("update requires --compatible-speedup; behavior changes need new entrant identities/run")
    with (control / "update.lock").open("a+") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        before = active(api, run)
        expected = getattr(args, "expected_build", None)
        if expected is not None:
            if len(expected) != 64 or any(c not in "0123456789abcdef" for c in expected):
                raise ValueError("expected build must be a saved 64-character build ID")
            if api.digest(json.dumps(before, sort_keys=True).encode()) != expected:
                raise ValueError("active engine changed since preparation; refusing stale publication")
        if args.rollback_build:
            ident = args.rollback_build
            if len(ident) != 64 or any(c not in "0123456789abcdef" for c in ident):
                raise ValueError("rollback build must be a saved 64-character build ID")
            bundle = verify(api, api.read(control / "engine-builds" / (ident + ".json")))
        else:
            bundle = snapshot(api, run, api.absolute(args.engine), api.absolute(args.analyzer), args.revision)
        if config.get("time_control") or (
            (run / "state.json").exists() and api.read(run / "state.json").get("time_control")
        ):
            require_clock_support(bundle["engine_bin"])
        # Verify all default-engine models, including the label teacher. Frozen
        # historical agents keep their original executable/helper and schema.
        manifest = api.read(control / "manifest.json")
        validate_roster(api, bundle, config, manifest)
        # Nothing above changes a running process or the active selection.
        ident = api.digest(json.dumps(bundle, sort_keys=True).encode())
        api.atomic(
            control / "last-engine-update.json",
            dict(
                build=ident,
                previous=before,
                selected=bundle,
                time=time.time(),
                effect="future games and teacher analysis requests",
            ),
        )
        publish(api, run, bundle)
        print(json.dumps(dict(build=ident, selected=bundle, running_games="unchanged"), indent=2))


def status(api, run):
    control = run / "analysis"
    bundle = active(api, run)
    ident = api.digest(json.dumps(bundle, sort_keys=True).encode())
    slots = {s["id"] for s in api.read(run / "state.json")["slots"] if s["status"] == "running"}
    games = []
    for path in (control / "game-workers").glob("slot-*.request.json"):
        try:
            slot = int(path.name.split("-")[1].split(".")[0])
            if slot in slots:
                request = api.read(path)
                games.append(dict(slot=slot, bundle=request["bundle"]))
        except (OSError, ValueError, KeyError):
            continue  # A worker may be creating/removing its request concurrently.
    return dict(build=ident, selected=bundle, running_games=games)
