"""Normalize only the complete set from the current Actions attempt."""
import argparse
import os
from pathlib import Path
import re
import runpy

RECEIPTS = frozenset({"automated-control-evidence", "scoped-provider-recovery",
                      "windows-unix-pg16-proof", "signed-candidate-package-matrix"})
INSTALLERS = frozenset(runpy.run_path(str(Path(__file__).with_name(
    "verify-platform-artifacts-r217.py")))["SOURCES"])
GROUPS = {"receipts": RECEIPTS, "platform-assets": INSTALLERS}


def normalize(root, attempt):
    if (not re.fullmatch(r"[1-9][0-9]*", attempt) or root.name not in GROUPS
            or root.is_symlink() or not root.is_dir()):
        raise ValueError("Invalid attempt or artifact root")
    paths = {root / f"try-{attempt}-{name}": root / name for name in GROUPS[root.name]}
    if (set(root.iterdir()) != paths.keys()
            or any(p.is_symlink() or not p.is_dir() for p in paths)):
        raise ValueError("Missing or mixed attempt artifacts")
    for p, target in paths.items():
        p.rename(target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("group", choices=GROUPS)
    args = parser.parse_args()
    normalize(Path(args.group), os.environ["GITHUB_RUN_ATTEMPT"])
