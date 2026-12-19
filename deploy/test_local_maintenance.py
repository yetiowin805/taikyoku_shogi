import fcntl
import os
import subprocess
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch

import local_maintenance as maintenance


class LocalMaintenanceTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.git("init", "-q")
        (self.root / "Cargo.toml").write_text('name = "taikyoku_shogi"')
        self.git("add", "Cargo.toml")
        self.git("-c", "user.name=Test", "-c", "user.email=test@example.org", "commit", "-qm", "init")
        self.debug = self.root / "target/debug"
        self.cache = self.debug / "deps"
        self.cache.mkdir(parents=True)
        (self.debug.parent / "CACHEDIR.TAG").write_text("Signature: 8a477f597d28d172789f06886806bc55")
        self.lock = self.debug / ".cargo-lock"
        self.lock.touch()
        self.artifact = self.cache / "artifact"
        self.artifact.touch()
        self.cutoff = time.time() - 30 * maintenance.DAY

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.root, check=True)

    def age(self, *paths):
        for path in paths:
            os.utime(path, (1, 1), follow_symlinks=False)

    def test_debug_preview_and_apply_preserve_launchers_and_data(self):
        keep = ["target/debug/taikyoku_shogi", "target/gui/app", "target/release/app", "data/nnue-test/training.tmp"]
        for name in keep:
            path = self.root / name
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_text("keep")
        self.age(self.debug, *self.debug.rglob("*"), path)
        maintenance.clean_debug(self.root, self.cutoff, set(), False)
        self.assertTrue(self.artifact.exists())
        maintenance.clean_debug(self.root, self.cutoff, set(), True)
        self.assertFalse(self.cache.exists())
        for name in keep:
            self.assertEqual((self.root / name).read_text(), "keep")

    def test_fresh_busy_locked_or_tracked_debug_is_preserved(self):
        self.age(self.debug, self.cache, self.lock)
        maintenance.clean_debug(self.root, self.cutoff, set(), True)
        self.assertTrue(self.artifact.exists())
        self.age(self.artifact)
        maintenance.clean_debug(self.root, self.cutoff, {self.artifact}, True)
        self.assertTrue(self.artifact.exists())
        with self.lock.open() as handle:
            fcntl.flock(handle, fcntl.LOCK_EX)
            maintenance.clean_debug(self.root, self.cutoff, set(), True)
            self.assertTrue(self.artifact.exists())
        self.git("add", "-f", "target/debug/deps/artifact")
        maintenance.clean_debug(self.root, self.cutoff, set(), True)
        self.assertTrue(self.artifact.exists())

    def test_redirected_target_is_skipped(self):
        self.age(self.debug, *self.debug.rglob("*"))
        target = self.root / "target"
        target.rename(self.root / "other")
        target.symlink_to(self.root / "other")
        maintenance.clean_debug(self.root, self.cutoff, set(), True)
        self.assertTrue(self.artifact.exists())

    def test_only_registered_unlocked_nested_worktrees(self):
        nested = self.root / ".worktrees/one"
        self.git("worktree", "add", "-q", "--detach", str(nested))
        (nested.parent / "unknown").mkdir()
        self.assertEqual(list(maintenance.worktrees(self.root)), [self.root, nested])
        self.git("worktree", "lock", str(nested))
        self.assertEqual(list(maintenance.worktrees(self.root)), [self.root])

    def test_only_git_confirmed_old_idle_packs(self):
        directory = self.root / ".git/objects/pack"
        old, busy, fresh, other, linked = [directory / ("tmp_pack_" + char * 6) for char in "abcde"]
        for path in (old, busy, fresh, other):
            path.touch()
        linked.symlink_to(other)
        self.age(old, busy, other, linked)
        preview = "".join(
            f"Removing stale temporary file .git/objects/pack/{p.name}\n" for p in (old, busy, fresh, linked)
        )
        with patch.object(maintenance, "git", return_value=preview):
            maintenance.clean_packs(self.root, self.cutoff, {busy}, False)
            self.assertTrue(old.exists())
            maintenance.clean_packs(self.root, self.cutoff, {busy}, True)
        self.assertFalse(old.exists())
        for path in (busy, fresh, other, linked):
            self.assertTrue(path.exists())

    def test_timer_pins_script_and_refuses_to_retarget_another_checkout(self):
        home = self.root / "user"
        with patch.object(maintenance.subprocess, "run") as run:
            maintenance.install_weekly(self.root, home)
            run.assert_called_with(
                ["systemctl", "--user", "enable", "--now", "taikyoku-local-maintenance.timer"], check=True
            )
            service = home / ".config/systemd/user/taikyoku-local-maintenance.service"
            self.assertIn(f"WorkingDirectory={self.root}", service.read_text())
            self.assertIn('maintenance.py" --apply', service.read_text())
            self.assertNotIn("--install-weekly", service.read_text())
            copy = home / ".local/share/taikyoku-local-maintenance/maintenance.py"
            self.assertEqual(copy.read_bytes(), Path(maintenance.__file__).read_bytes())
            with self.assertRaises(ValueError):
                maintenance.install_weekly(self.root / "other", home)
