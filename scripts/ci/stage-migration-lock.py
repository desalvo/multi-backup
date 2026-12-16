#!/usr/bin/env python3
"""Stage public, exact candidate manifest+lock only after runtime and strict audit."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import tomllib

SOURCES = {"desktop": ("rust-desktop", "src/main.rs", "multi-backup-desktop"),
           "server": ("rust-server", "src/oidc.rs", "multi-backup-server")}

def checksum(raw):
    return hashlib.sha256(raw).hexdigest()

def validate_lock(raw, component):
    _, _, local = SOURCES[component]
    packages = tomllib.loads(raw.decode("utf-8"))["package"]
    if not packages:
        raise ValueError("empty candidate lock")
    local_names = set()
    for package in packages:
        name = package["name"]
        if "source" not in package:
            if name not in {local, "multi-backup-core"}:
                raise ValueError("unexpected local dependency")
            local_names.add(name)
        elif package["source"] != "registry+https://github.com/rust-lang/crates.io-index" or not re.fullmatch(
                r"[a-f0-9]{64}", package.get("checksum", "")):
            raise ValueError("unexpected registry or missing dependency checksum")
    if local_names != {local, "multi-backup-core"}:
        raise ValueError("local workspace graph incomplete")

def stage(repo, component, commit, job, output):
    if not re.fullmatch(r"[a-f0-9]{40}", commit) or not re.fullmatch(r"[A-Za-z0-9_.-]{1,100}", job):
        raise ValueError("invalid source or job identifier")
    folder, source, _ = SOURCES[component]
    source_path = repo / folder / source
    manifest = repo / folder / "Cargo.toml"
    lock = repo / folder / "Cargo.lock"
    raw = lock.read_bytes()
    validate_lock(raw, component)
    contents = {"Cargo.lock": raw, "Cargo.toml": manifest.read_bytes()}
    # No arbitrary file paths, binary, runtime logs, metadata or private profile.
    output.mkdir(mode=0o700, parents=True, exist_ok=False)
    for name, data in contents.items():
        (output / name).write_bytes(data)
    receipt = {"schema": 1, "scope": "tested candidate dependency inputs, not release approval",
               "component": component, "source_commit": commit, "job": job,
               "source_sha256": checksum(source_path.read_bytes()),
               "files": {name: checksum(data) for name, data in contents.items()}}
    (output / "receipt.json").write_text(json.dumps(receipt, sort_keys=True, indent=2)+"\n", encoding="utf-8")
    print(json.dumps(receipt, sort_keys=True))

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--repo", type=Path, default=Path("."))
    p.add_argument("--component", choices=SOURCES, required=True)
    p.add_argument("--commit", required=True)
    p.add_argument("--job", required=True)
    p.add_argument("--output", required=True, type=Path)
    a = p.parse_args()
    stage(a.repo, a.component, a.commit, a.job, a.output)

if __name__ == "__main__":
    main()
