"""Reinstall a signed disposable module from encrypted backup before testing it."""

import os
from pathlib import Path
import runpy
import stat
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PKG = runpy.run_path(str(REPO / "scripts/ci/signed-candidate-packages.py"))
LAB = runpy.run_path(str(HERE / "laboratory.py"))
require = LAB["require"]
PARTS = {"plugin.so", "manifest.json", "manifest.sig"}


def private_dir(path):
    meta = path.lstat()
    require(stat.S_ISDIR(meta.st_mode) and meta.st_uid == os.geteuid() != 0
            and meta.st_mode & 0o777 == 0o700 and path.resolve() == path,
            "Expected an owner-private trial directory")


def file_digest(path):
    meta = path.lstat()
    require(stat.S_ISREG(meta.st_mode) and meta.st_uid == os.geteuid()
            and meta.st_nlink == 1 and not meta.st_mode & 0o077
            and 0 < meta.st_size <= 256 * 1024**2, "Untrusted package file")
    return PKG["digest"](path)


def inventory(root, provider):
    private_dir(root)
    folder = root / provider
    private_dir(folder)
    require({p.name for p in folder.iterdir()} == PARTS, "Unexpected package member")
    return {part: file_digest(folder / part) for part in PARTS}


def reinstall(root, provider):
    private_dir(root)
    require(provider in LAB["ROLES"], "Unexpected provider")
    policy = root / "policy.json"
    before = file_digest(policy)
    modules = root / "modules"
    original = inventory(root / "incoming", provider)
    require(inventory(modules, provider) == original, "Unexpected initial install")
    cli = REPO / "rust/target/debug/multi-backup-native"
    host = cli.with_name("multi-backup-plugin-host")
    with tempfile.TemporaryDirectory(dir=root, prefix="reinstall-") as raw:
        work = Path(raw)
        result = PKG["exercise_recovery"](provider, cli, host, work, root / "incoming" / provider,
                                           policy, original["plugin.so"])
        replay = work / "second-install"
        require(inventory(replay, provider) == original and file_digest(policy) == before,
                "Reinstallation changed content or trust")
        # No worker or server is running. Preserve the first copy until trial cleanup.
        previous = root / "initial-install"
        require(not os.path.lexists(previous), "Previous trial found")
        modules.rename(previous)
        try:
            replay.rename(modules)
        except OSError:
            previous.rename(modules)
            raise
    require(inventory(modules, provider) == original and file_digest(policy) == before,
            "Recovered package unavailable")
    LAB["private"](root, "reinstall.json", result)


if __name__ == "__main__":
    os.umask(0o077)
    try:
        require(os.environ.get("GITHUB_ACTIONS") == "true"
                and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
                and os.environ.get("GITHUB_REPOSITORY") == "desalvo/multi-backup"
                and os.environ.get("GITHUB_EVENT_NAME") == "push"
                and os.environ.get("GITHUB_REF") == "refs/heads/feature/r423-independent-virtual-storage",
                "Unexpected trial context")
        PKG["context"]()
        reinstall(Path(sys.argv[1]), sys.argv[2])
    except Exception:
        raise SystemExit("Failed to recover the disposable signed module") from None
