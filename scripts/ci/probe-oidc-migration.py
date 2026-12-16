#!/usr/bin/env python3
"""Disposable OIDC dependency migration; never publish lockfiles or binaries."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import tomllib

ORIGINAL_SOURCE_SHA256 = "5369effeba3a3c89a051a3830184b72a361f82849863d4739fc0c4985a1647a7"
OLD = 'openidconnect = { version = "=4.1.0", default-features = true }'
NEW = ('reqwest = { version = "=0.12.28", default-features = false, features = ["rustls-tls"] }\n'
       'jsonwebtoken = { version = "=12.0.0", default-features = false, features = ["aws_lc_rs"] }')
DEV = '[dev-dependencies]\naws-lc-rs = { version = "=1.19.0", features = ["ring-io"] }\n'
PINNED = {"reqwest": "0.12.28", "jsonwebtoken": "12.0.0", "aws-lc-rs": "1.19.0"}
BLOCKERS = {"chrono", "rsa", "openidconnect", "oauth2"}

def prepare_manifest(raw):
    before = tomllib.loads(raw)
    if raw.count(OLD) != 1 or "dev-dependencies" in before:
        raise ValueError("unexpected operational OIDC baseline")
    expected = before["dependencies"].pop("openidconnect")
    if expected != {"version": "=4.1.0", "default-features": True} or any(
        name in before["dependencies"] for name in ("reqwest", "jsonwebtoken")
    ):
        raise ValueError("unexpected OIDC manifest")
    raw = raw.replace(OLD, NEW).rstrip() + "\n\n" + DEV
    before["dependencies"].update(tomllib.loads(NEW))
    before.update(tomllib.loads(DEV))
    if tomllib.loads(raw) != before:
        raise ValueError("unexpected manifest changes")
    return raw

def prepare(manifest, source, candidate):
    old = source.read_bytes()
    if hashlib.sha256(old).hexdigest() != ORIGINAL_SOURCE_SHA256:
        raise ValueError("operational OIDC source changed; rebase required")
    updated = prepare_manifest(manifest.read_text(encoding="utf-8"))
    replacement = candidate.read_bytes()
    if not replacement or replacement == old:
        raise ValueError("missing migration candidate")
    manifest.write_text(updated, encoding="utf-8")
    source.write_bytes(replacement)

def inspect(lock, metadata):
    packages = tomllib.loads(lock)["package"]
    versions = {}
    for p in packages:
        versions.setdefault(p["name"], set()).add(p["version"])
    for name, version in PINNED.items():
        matches = [p for p in packages if p["name"] == name]
        if len(matches) != 1 or matches[0]["version"] != version:
            raise ValueError("unexpected selected package: " + name)
        selected = matches[0]
        if selected.get("source") != "registry+https://github.com/rust-lang/crates.io-index" or not re.fullmatch(
            r"[0-9a-f]{64}", selected.get("checksum", "")
        ):
            raise ValueError("nonregistry or unchecked selected package: " + name)
    jwt = [p["id"] for p in metadata["packages"] if p["name"] == "jsonwebtoken" and p["version"] == PINNED["jsonwebtoken"]]
    if len(jwt) != 1:
        raise ValueError("expected exactly one resolved JWT package")
    nodes = [n for n in metadata["resolve"]["nodes"] if n["id"] == jwt[0]]
    if len(nodes) != 1:
        raise ValueError("JWT resolver node unavailable")
    features = set(nodes[0]["features"])
    if "aws_lc_rs" not in features or features & {"rust_crypto", "use_pem"}:
        raise ValueError("incorrect JWT crypto backend selection")
    blocked = sorted(BLOCKERS & versions.keys())
    return {"schema": 1, "scope": "disposable OIDC migration; not release approval",
            "versions": PINNED, "jwt_features": sorted(features),
            "remaining_original_blockers": blocked, "original_blockers_removed": not blocked}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["prepare", "inspect", "gate"])
    parser.add_argument("--manifest", type=Path, default=Path("rust-server/Cargo.toml"))
    parser.add_argument("--source", type=Path, default=Path("rust-server/src/oidc.rs"))
    parser.add_argument("--candidate", type=Path, default=Path("scripts/ci/oidc-migration-candidate.rs"))
    parser.add_argument("--lock", type=Path, default=Path("rust-server/Cargo.lock"))
    parser.add_argument("--metadata", type=Path, default=Path("oidc-cargo-metadata.json"))
    parser.add_argument("--report", type=Path, default=Path("oidc-probe-report.json"))
    args = parser.parse_args()
    if args.command == "prepare":
        prepare(args.manifest, args.source, args.candidate)
        return
    report = inspect(args.lock.read_text(encoding="utf-8"), json.loads(args.metadata.read_text(encoding="utf-8")))
    if args.command == "inspect":
        args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(report, sort_keys=True))
    elif not report["original_blockers_removed"]:
        raise SystemExit("Original OIDC dependencies still resolved: " + ", ".join(report["remaining_original_blockers"]))

if __name__ == "__main__":
    main()
