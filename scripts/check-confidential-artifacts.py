#!/usr/bin/env python3
"""Public repository boundary: no private architecture artifacts, even encrypted."""
from pathlib import Path, PurePosixPath
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]

def forbidden(name):
    parts = PurePosixPath(name).parts
    folded = tuple(p.casefold() for p in parts)
    return (
        folded[:2] == ("docs", "private")
        or (bool(folded) and folded[-1] in {
            "create_private_architecture.py", "architecture-encrypted.pdf",
            "handoff_private.md", "operational-secrets.kdbx",
            "multi-backup-private.tar.gz.age",
        })
    )

def tracked_private_paths():
    data = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT,
                          stdout=subprocess.PIPE, check=True).stdout
    return [v.decode("utf-8", errors="surrogateescape") for v in data.split(b"\0")
            if v and forbidden(v.decode("utf-8", errors="surrogateescape"))]

def validate(paths):
    if any(forbidden(name) for name in paths):
        # Do not echo potentially sensitive filenames into public logs.
        raise ValueError("Private architecture or custody artifact tracked in public Git")

if __name__ == "__main__":
    try:
        validate(tracked_private_paths())
        print("Public confidentiality boundary: PASS")
    except (ValueError, OSError, subprocess.SubprocessError):
        print("Public confidentiality boundary: FAIL; inspect staged/tracked paths privately",
              file=sys.stderr)
        sys.exit(1)
