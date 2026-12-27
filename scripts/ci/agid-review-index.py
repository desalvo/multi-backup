#!/usr/bin/env python3
"""Build a read-only index of tracked candidate evidence for the internal review sessions."""
import argparse
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("controls", Path(__file__).with_name("check-agid-security.py"))
gate = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(gate)


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root, stderr=subprocess.DEVNULL)


def clean_source(root, expected):
    if not re.fullmatch("[0-9a-f]{40}", expected):
        raise ValueError("Full source commit required")
    if git(root, "rev-parse", "HEAD").decode().strip() != expected:
        raise ValueError("Unexpected source")
    git(root, "diff", "--quiet", "--no-ext-diff", "--")
    git(root, "diff", "--cached", "--quiet", "--no-ext-diff", "HEAD", "--")


def review_index(root, expected):
    clean_source(root, expected)
    files = {}
    for entry in git(root, "ls-files", "--stage", "-z").split(b"\0"):
        if not entry:
            continue
        meta, name = entry.split(b"\t", 1)
        mode, blob, stage = meta.decode().split()
        if mode not in ("100644", "100755") or stage != "0":
            raise ValueError("Unmerged or special file")
        files[name.decode()] = blob
    if gate.MATRIX not in files:
        raise ValueError("Untracked control matrix")
    matrix = json.loads((root / gate.MATRIX).read_bytes(), object_pairs_hook=gate.unique_pairs)
    digest = gate.tracked_digest(root)
    pending = gate.validate(matrix, root, digest=digest)
    controls = []
    refs = {}
    for control in matrix["controls"]:
        paths = control["existing_evidence_candidates"]
        if len(set(paths)) != len(paths):
            raise ValueError("Duplicate candidate")
        for path in paths:
            if (path not in files or path.startswith(gate.REVIEW_DIR)
                    or not re.fullmatch(r"[a-zA-Z0-9._/-]+", path)):
                raise ValueError("Untracked or excluded evidence")
            refs[path] = files[path]
        controls.append({"id": control["id"], "pending": control["id"] in pending,
                         "candidate_paths": sorted(paths)})
    clean_source(root, expected)
    return {"schema": 1, "scope": "review_index_only", "source_commit": expected,
            "source_sha256": digest, "matrix_blob": files[gate.MATRIX],
            "pending": sorted(pending), "controls": sorted(controls, key=lambda row: row["id"]),
            "blobs": refs}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    try:
        index = review_index(ROOT, args.commit)
        with args.output.open("x", encoding="utf-8") as out:
            json.dump(index, out, sort_keys=True, indent=2)
            out.write("\n")
        print("Review index only", len(index["blobs"]), "tracked inputs,",
              len(index["pending"]), "pending controls. No approvals issued.")
        return 0
    except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError):
        print("Unable to bind review index to clean source", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
