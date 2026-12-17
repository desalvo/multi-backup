#!/usr/bin/env python3
"""Verify the exact r563 adoption checkout against archived r562 CI receipts.

One-shot provenance check, not a perpetual product hash pin or release gate.
For later changes the locked native workflows independently requalify the graph.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import tomllib

def require(condition, label):
    if not condition:
        raise ValueError(label)

def verify(repo, evidence):
    data = json.loads(evidence.read_text(encoding="utf-8"))
    require(data["schema"] == 1, "receipt schema")
    require(re.fullmatch(r"[a-f0-9]{40}", data["source_commit"]), "source SHA")
    records = {x["platform"]: x for x in data["artifacts"]}
    require(len(data["artifacts"]) == 5 and set(records) == {
        "linux", "mac-arm", "mac-intel", "windows", "server"}, "platform coverage")
    required = {}
    for component, platforms, folder, source, blockers, count in (
        ("desktop", ("linux", "mac-arm", "mac-intel", "windows"),
         "rust-desktop", "src/main.rs", {"paste", "ttf-parser"}, 436),
        ("server", ("server",), "rust-server", "src/oidc.rs",
         {"chrono", "rsa", "openidconnect", "oauth2"}, 332),
    ):
        canonical = records[platforms[0]]["receipt"]
        for platform in platforms:
            entry = records[platform]
            receipt = entry["receipt"]
            require(all(type(entry[k]) is int and entry[k] > 0
                        for k in ("artifact_id", "job_id", "run_id")), "CI identifiers")
            require(re.fullmatch(r"[a-f0-9]{64}", entry["zip_sha256"]), "ZIP digest")
            require(receipt["component"] == component and
                    receipt["source_commit"] == data["source_commit"], "source/component binding")
            require(set(receipt["files"]) == {"Cargo.toml", "Cargo.lock"}, "receipt file set")
            require(receipt["files"]["Cargo.lock"] == canonical["files"]["Cargo.lock"], "lock consensus")
            if platform != "windows":
                require(receipt["files"] == canonical["files"] and
                        receipt["source_sha256"] == canonical["source_sha256"], "canonical consensus")
        expected = dict(canonical["files"])
        expected[source] = canonical["source_sha256"]
        for path, digest in expected.items():
            full = folder + "/" + path
            required[full] = digest
            require(hashlib.sha256((repo / full).read_bytes()).hexdigest() == digest,
                    "adopted file mismatch: " + full)
        if component == "desktop":
            windows = records["windows"]["receipt"]
            for path, digest in (("Cargo.toml", windows["files"]["Cargo.toml"]),
                                 (source, windows["source_sha256"])):
                raw = (repo / folder / path).read_bytes()
                require(b"\r" not in raw and hashlib.sha256(
                    raw.replace(b"\n", b"\r\n")).hexdigest() == digest,
                    "Windows CRLF receipt mismatch: " + path)
        packages = tomllib.loads((repo / folder / "Cargo.lock").read_text())["package"]
        require(len(packages) == count, "lock package count")
        require(not blockers.intersection(p["name"] for p in packages), "original blockers present")
        local = {p["name"] for p in packages if "source" not in p}
        require(local == {"multi-backup-core", "multi-backup-" + component}, "local package set")
        for p in packages:
            if "source" in p:
                require(p["source"] == "registry+https://github.com/rust-lang/crates.io-index" and
                        re.fullmatch(r"[a-f0-9]{64}", p.get("checksum", "")), "registry source/checksum")
    require(data["adopted_files"] == required, "adopted file mapping")
    return len(required)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path("."))
    args = parser.parse_args()
    print(f"PASS: {verify(args.repo, args.repo / 'docs/RC_DEPENDENCY_ADOPTION_R563.json')} exact adopted files; five CI receipts")

if __name__ == "__main__":
    main()
