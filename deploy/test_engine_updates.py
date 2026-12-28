import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("rolling_api", Path(__file__).with_name("tourney_analysis.py"))
a = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = a
spec.loader.exec_module(a)
u = a.engine_updates


class Updates(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.run = Path(self.tmp.name)
        self.control = self.run / "analysis"
        self.control.mkdir()
        self.engine = self.run / "engine"
        self.engine.write_text('#!/bin/sh\n[ "$1" != tournament-game-protocol ] || echo 1\n')
        self.engine.chmod(0o755)
        self.bundle = u.snapshot(a, self.run, self.engine, self.engine, "old")
        self.old_id = u.publish(a, self.run, self.bundle)
        self.model = self.run / "model.json"
        self.model.write_text("{}")
        (self.control / "models").mkdir()
        binding = a.snapshot_model(self.model, self.model.read_bytes(), self.control)
        self.config = dict(rolling_engines=True, models={str(self.model): binding})
        a.atomic(self.control / "config.json", self.config)
        a.atomic(
            self.control / "manifest.json",
            {
                "entrants": [
                    {"id": "normal", "model": str(self.model)},
                    {"id": "frozen", "model": "must-not-load", "engine": "historical"},
                ]
            },
        )
        self.args = SimpleNamespace(
            rollback_build=None,
            compatible_speedup=True,
            engine=str(self.engine),
            analyzer=str(self.engine),
            revision="new",
        )

    def tearDown(self):
        self.tmp.cleanup()

    def test_publish_rollback_and_rejection_leave_original_bytes_intact(self):
        old_bytes = Path(self.bundle["engine_bin"]).read_bytes()
        self.engine.write_text(self.engine.read_text() + "# new binary\n")
        u.update(a, self.args, self.run)
        new = u.active(a, self.run)
        self.assertNotEqual(new["engine_sha256"], self.bundle["engine_sha256"])
        self.assertEqual(Path(self.bundle["engine_bin"]).read_bytes(), old_bytes)
        self.args.rollback_build = self.old_id
        u.update(a, self.args, self.run)
        self.assertEqual(u.active(a, self.run), self.bundle)
        self.args.rollback_build = None
        self.model.write_text('{"changed":true}')
        with self.assertRaisesRegex(ValueError, "model changed"):
            u.update(a, self.args, self.run)
        self.assertEqual(u.active(a, self.run), self.bundle)

    def test_update_resolves_symlink_bindings_without_skipping_hash_validation(self):
        alias = self.run / "alias.json"
        alias.symlink_to(self.model)
        binding = self.config["models"].pop(str(self.model))
        self.config["models"][str(alias)] = binding
        a.atomic(self.control / "config.json", self.config)
        u.update(a, self.args, self.run)
        selected = u.active(a, self.run)
        self.assertEqual(selected["revision"], "new")
        self.model.write_text('{"changed":true}')
        with self.assertRaisesRegex(ValueError, "model changed"):
            u.update(a, self.args, self.run)
        self.assertEqual(u.active(a, self.run), selected)

    def test_shared_network_checks_every_pin_but_hashes_once_per_pass(self):
        blob = self.run / "net.nnue"
        blob.write_bytes(b"shared")
        artifact = dict(original=str(blob), snapshot=str(blob), sha256=a.file_digest(blob))
        binding = dict(self.config["models"][str(self.model)], artifacts=[artifact])
        cache = {}
        with patch.object(a, "file_digest", wraps=a.file_digest) as digest:
            a.validate_model_binding(self.model, binding, artifact_digests=cache)
            conflict = dict(binding, artifacts=[dict(artifact, sha256="wrong")])
            with self.assertRaisesRegex(ValueError, "NNUE artifact changed"):
                a.validate_model_binding(self.model, conflict, artifact_digests=cache)
            self.assertEqual(digest.call_count, 1)
            blob.write_bytes(b"replacement")
            with self.assertRaisesRegex(ValueError, "NNUE artifact changed"):
                a.validate_model_binding(self.model, binding, artifact_digests=cache)

    def test_shared_network_still_validates_each_checkpoint_on_both_binaries(self):
        other = self.run / "other.json"
        blob = self.run / "shared.nnue"
        blob.write_bytes(b"shared")
        descriptor = dict(file=blob.name, sha256=a.file_digest(blob))
        paths = [self.model, other]
        for path in paths:
            a.atomic(path, dict(name=path.stem, weights=dict(nnue=descriptor)))
        with patch("artifact_storage.settings", return_value={}):
            pinned = [(p, [a.snapshot_model(p, p.read_bytes(), self.control)]) for p in paths]
        seen = {"player": [], "analyzer": []}

        def validate(command, *, input, **kwargs):
            models = json.loads(input)
            seen[command[0]].extend(models)
            return subprocess.CompletedProcess(command, 0, f"validated-models-v1 {len(models)}", "")

        bundle = dict(engine_bin="player", analyzer_bin="analyzer")
        with patch.object(subprocess, "run", side_effect=validate):
            u.validate_pinned(a, bundle, pinned)
            for validated in seen.values():
                self.assertCountEqual(validated, [str(p) for p in paths])
            other.write_text("{}")
            with self.assertRaisesRegex(ValueError, "model changed"):
                u.validate_pinned(a, bundle, pinned)

    def test_batch_requires_all_models_and_never_retries_failed_batch_as_legacy(self):
        def result(count):
            return subprocess.CompletedProcess([], 0, f"validated-models-v1 {count}", "")

        groups = [["one", "two"]]
        with patch.object(subprocess, "run", side_effect=[result(0), result(1)]) as run:
            with self.assertRaisesRegex(ValueError, "failed to validate 2 models"):
                u.validate_groups(self.engine, "tournament-game-validate", groups)
            self.assertEqual(json.loads(run.call_args.kwargs["input"]), groups[0])

    def test_invalid_protocol_corruption_and_unenabled_run_fail_closed(self):
        self.engine.write_text("#!/bin/sh\necho incompatible\n")
        with self.assertRaisesRegex(ValueError, "protocol|support"):
            u.update(a, self.args, self.run)
        self.assertEqual(u.active(a, self.run), self.bundle)
        a.atomic(self.control / "config.json", dict(self.config, rolling_engines=False))
        with self.assertRaisesRegex(ValueError, "no rolling"):
            u.update(a, self.args, self.run)
        Path(self.bundle["engine_bin"]).chmod(0o755)
        Path(self.bundle["engine_bin"]).write_text("corrupt")
        with self.assertRaisesRegex(ValueError, "changed"):
            u.active(a, self.run)

    def test_clock_run_rejects_incompatible_update_before_publication(self):
        a.atomic(
            self.control / "config.json", dict(self.config, time_control=dict(initial_ms=900000, increment_ms=5000))
        )
        with self.assertRaisesRegex(ValueError, "support Fischer"):
            u.update(a, self.args, self.run)
        self.assertEqual(u.active(a, self.run), self.bundle)

    def test_game_analysis_remains_pinned_after_update(self):
        agent = dict(name="ab", engine_build=self.bundle)
        helper = a.analyzer_for_agent({}, agent)
        with self.assertRaisesRegex(ValueError, "hash differs"):
            a.analyzer_for_agent({}, dict(agent, engine_sha256="wrong"))
        self.engine.write_text(self.engine.read_text() + "# new\n")
        u.update(a, self.args, self.run)
        self.assertEqual(a.analyzer_for_agent({}, agent), helper)
        self.assertNotEqual(u.active(a, self.run)["analyzer_sha256"], helper["analyzer_sha256"])

    def test_teacher_request_switches_helper_and_cache_identity(self):
        def helper(score):
            self.engine.write_text(
                f"""#!/bin/sh\ncase "$1" in\n tournament-game-protocol) echo 1;;\n --validate-model|tournament-game-validate) exit 0;;\n *) echo '{{"completed_depth":1,"score":{score}}}';;\nesac\n"""
            )

        helper(10)
        u.update(a, self.args, self.run)
        game = self.run / "game.json"
        a.atomic(
            game,
            dict(
                black=dict(name="ab", model=str(self.model)),
                white=dict(name="ab", model=str(self.model)),
                moves=[dict(color="Black", eval=0)],
                result="Draw",
            ),
        )
        moment = dict(game=str(game), game_hash=a.file_digest(game))
        config = dict(
            self.config,
            run=str(self.run),
            label_teacher=dict(name="ab", model=str(self.model)),
            analyzer_bin=self.bundle["analyzer_bin"],
            analyzer_sha256=self.bundle["analyzer_sha256"],
        )
        db = a.connect(self.run)
        try:
            first = a.search_position(config, moment, 1, db)
            helper(20)
            u.update(a, self.args, self.run)
            second = a.search_position(config, moment, 1, db)
            self.assertEqual((first["score"], second["score"]), (10, 20))
            self.assertNotEqual(first["key"], second["key"])
            self.assertEqual(db.execute("SELECT count(*) FROM searches").fetchone()[0], 2)
        finally:
            db.close()

    def test_resume_keeps_selection_and_legacy_teacher_binding(self):
        cpus = sorted(os.sched_getaffinity(0))[:4]
        if len(cpus) < 4:
            self.skipTest("prepare requires four available CPUs")
        binaries = self.run / "target/release"
        binaries.mkdir(parents=True)
        for name in ("taikyoku_shogi", "analyze_position"):
            shutil.copy2(self.engine, binaries / name)
        manifest = self.run / "manifest.json"
        a.atomic(manifest, {"entrants": [dict(id="normal", model=str(self.model))]})
        args = SimpleNamespace(
            action="start",
            manifest=str(manifest),
            cpus=",".join(map(str, cpus)),
            depth=1,
            time_ms=10,
            rolling_engines=True,
            label_teacher="normal",
        )
        original_run = subprocess.run

        def command(argv, **kwargs):
            if argv[0] == "git":
                return SimpleNamespace(stdout="fixture-revision\n")
            return original_run(argv, **kwargs)

        with patch.object(a, "ROOT", self.run), patch.object(a.subprocess, "run", side_effect=command):
            config = a.prepare(args, self.run)
            a.atomic(self.control / "config.json", config)
            a.atomic(
                self.run / "state.json",
                dict(entrants=a.read(manifest)["entrants"], depth=1, max_time_ms=10, format="knockout", slots=[]),
            )
            self.engine.write_text(self.engine.read_text() + "# selected update\n")
            u.update(a, self.args, self.run)
            selected = u.active(a, self.run)
            args.action = "resume"
            resumed = a.prepare(args, self.run)
            self.assertTrue(resumed["rolling_engines"])
            self.assertEqual(u.active(a, self.run), selected)
            self.assertEqual(resumed["analyzer_sha256"], config["analyzer_sha256"])

    def test_update_requires_explicit_compatibility_assertion(self):
        self.args.compatible_speedup = False
        with self.assertRaisesRegex(ValueError, "compatible-speedup"):
            u.update(a, self.args, self.run)
        self.assertEqual(u.active(a, self.run), self.bundle)

    def test_expected_build_rejects_stale_or_invalid_publication_before_snapshot(self):
        self.args.expected_build = "0" * 64
        with patch.object(u, "snapshot") as snapshot:
            with self.assertRaisesRegex(ValueError, "active engine changed"):
                u.update(a, self.args, self.run)
            snapshot.assert_not_called()
        self.assertEqual(u.active(a, self.run), self.bundle)
        self.assertFalse((self.control / "last-engine-update.json").exists())
        self.args.expected_build = "not-a-build"
        with self.assertRaisesRegex(ValueError, "64-character"):
            u.update(a, self.args, self.run)
        self.assertEqual(u.active(a, self.run), self.bundle)

    def test_expected_build_accepts_current_selection_and_rejects_later_reuse(self):
        self.args.expected_build = self.old_id
        self.engine.write_text(self.engine.read_text() + "# PGO build\n")
        u.update(a, self.args, self.run)
        selected = u.active(a, self.run)
        self.assertEqual(selected["revision"], "new")
        with self.assertRaisesRegex(ValueError, "active engine changed"):
            u.update(a, self.args, self.run)
        self.assertEqual(u.active(a, self.run), selected)


if __name__ == "__main__":
    unittest.main()
