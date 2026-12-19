"""Preview or remove stale local Git and Cargo files from the primary checkout (Linux)."""

import argparse
import fcntl
import os
import re
import shutil
import stat
import subprocess
import sys
import time
from contextlib import ExitStack
from pathlib import Path

DAY = 86400
DEBUG_CACHES = ("incremental", "deps", "examples", "build", ".fingerprint")


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root, env=dict(os.environ, LC_ALL="C"), text=True)


def open_paths():
    # Include executables and memory maps as well as open file descriptors.
    output = subprocess.check_output(["lsof", "-nP", "-w", "-F0n", "-u", str(os.getuid())], text=True)
    return {Path(line[1:]) for line in output.split("\0") if line.startswith("n/")}


def worktrees(root):
    yield root
    for record in git(root, "worktree", "list", "--porcelain").split("\n\n"):
        lines = record.splitlines()
        if not lines or any(line.startswith(("locked", "prunable")) for line in lines):
            continue
        path = Path(lines[0].removeprefix("worktree "))
        if path.parent == root / ".worktrees" and path.resolve() == path and (path / ".git").is_file():
            yield path


def clean_debug(tree, cutoff, busy, apply):
    debug = tree / "target/debug"
    tag = debug.parent / "CACHEDIR.TAG"
    lock = debug / ".cargo-lock"
    if not debug.is_dir() or debug.resolve() != debug or not tag.is_file() or not lock.is_file():
        return
    if tag.is_symlink() or not tag.read_bytes().startswith(b"Signature: 8a477f597d28d172789f06886806bc55"):
        return
    if git(tree, "ls-files", "--", "target/debug") or any(p.is_relative_to(debug) for p in busy):
        return

    with ExitStack() as stack:
        for path in debug.glob(".cargo*lock"):
            if path.is_symlink() or not path.is_file():
                return
            handle = stack.enter_context(path.open("rb"))
            try:
                fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return

        caches = [debug / name for name in DEBUG_CACHES if (debug / name).is_dir()]
        if not caches or any(p.is_symlink() or p.is_mount() for p in caches):
            return
        # Any recent activity in the profile protects the whole build.
        if debug.stat().st_mtime >= cutoff:
            return
        for path in debug.rglob("*"):
            info = path.lstat()
            if info.st_mtime >= cutoff or (stat.S_ISDIR(info.st_mode) and path.is_mount()):
                return

        print("Removing" if apply else "Would remove", "Cargo caches in", debug)
        if apply:
            for path in caches:
                shutil.rmtree(path)


def clean_packs(root, cutoff, busy, apply):
    directory = root / ".git/objects/pack"
    if directory.resolve() != directory:
        raise ValueError("Refusing redirected Git pack directory")
    # Never run a real git prune. Its output can also include recoverable loose objects.
    preview = git(root, "prune", "--dry-run", "--expire=7 days ago")
    names = re.findall(r"^Removing stale temporary file \.git/objects/pack/(tmp_pack_[a-zA-Z0-9]{6})$", preview, re.M)
    candidates = {}
    for name in names:
        path = directory / name
        info = path.lstat()
        if stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_mtime < cutoff and path not in busy:
            candidates[path] = info

    size = sum(s.st_blocks * 512 for s in candidates.values())
    print("Removing" if apply else "Would remove", len(candidates), f"stale temporary packs ({size / 2**30:.2f} GiB)")
    if apply:
        for path, before in candidates.items():
            if path.lstat() != before:
                raise RuntimeError(f"Pack changed during cleanup: {path}")
            path.unlink()


UNIT = "taikyoku-local-maintenance"


def install_weekly(root, home):
    """Pin this script so future branch changes cannot replace the scheduled code."""
    if not re.fullmatch(r"/[a-zA-Z0-9_./ -]+", str(root)):
        raise ValueError("Unsupported checkout path for systemd")
    units = home / ".config/systemd/user"
    installed = home / ".local/share" / UNIT / "maintenance.py"
    service = f"""[Unit]
Description=Clean old Taikyoku debug caches and temporary Git packs

[Service]
Type=oneshot
WorkingDirectory={root}
ExecStart=/usr/bin/python3 -I "%h/.local/share/{UNIT}/maintenance.py" --apply
"""
    timer = """[Unit]
Description=Weekly Taikyoku local maintenance

[Timer]
OnCalendar=Sun *-*-* 10:00:00
Persistent=true

[Install]
WantedBy=timers.target
"""
    units.mkdir(parents=True, exist_ok=True)
    installed.parent.mkdir(parents=True, exist_ok=True)
    files = {units / f"{UNIT}.service": service, units / f"{UNIT}.timer": timer}
    for path, content in files.items():
        if path.is_symlink() or (path.exists() and path.read_text() != content):
            raise ValueError(f"Refusing to replace a different unit: {path}")
    if installed.is_symlink():
        raise ValueError(f"Refusing to replace a symlink: {installed}")
    installed.write_bytes(Path(__file__).read_bytes())
    for path, content in files.items():
        path.write_text(content)
    subprocess.run(["systemctl", "--user", "daemon-reload"], check=True)
    subprocess.run(["systemctl", "--user", "enable", "--now", f"{UNIT}.timer"], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true", help="delete eligible files (default is preview only)")
    parser.add_argument("--install-weekly", action="store_true", help="with --apply, install a Sunday 10:00 user timer")
    args = parser.parse_args()
    if args.install_weekly and not args.apply:
        parser.error("--install-weekly requires --apply")
    root = Path.cwd()
    if not (root / ".git").is_dir() or git(root, "rev-parse", "--git-common-dir").strip() != ".git":
        parser.error("Run from the primary checkout root")
    if 'name = "taikyoku_shogi"' not in (root / "Cargo.toml").read_text():
        parser.error("Expected the taikyoku_shogi project")
    now = time.time()
    busy = open_paths()
    for tree in worktrees(root):
        clean_debug(tree, now - 30 * DAY, busy, args.apply)
    for path in (root / "data").glob("nnue-*/training.tmp"):
        if path.is_file() and path.lstat().st_mtime < now - 30 * DAY:
            print("Review only, preserving old training file:", path)
    clean_packs(root, now - 7 * DAY, busy, args.apply)
    if args.install_weekly:
        install_weekly(root, Path.home())


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Local maintenance incomplete: {error}")
