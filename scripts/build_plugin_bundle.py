#!/usr/bin/env python3
"""Build a private offline first-install bundle; never creates local approvals."""
import argparse
import os
from pathlib import Path

from plugin_release import read_regular, sha, version, MAX_FEED, MAX_BLOB, PLATFORMS, ARCHES, CHANNELS
from publish_plugin_release import raw_public, verify_feed, verify_blob


def private_write(path, data):
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "wb") as stream:
        stream.write(data)
        stream.flush()
        os.fsync(stream.fileno())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, required=True)
    parser.add_argument("--catalog-public", type=Path, required=True)
    parser.add_argument("--publisher-public", type=Path, action="append", default=[])
    parser.add_argument("--packages", type=Path, required=True)
    parser.add_argument("--os", choices=PLATFORMS, required=True)
    parser.add_argument("--arch", choices=ARCHES, required=True)
    parser.add_argument("--channel", choices=CHANNELS, required=True)
    parser.add_argument("--core", default="0.1.0")
    parser.add_argument("--abi", type=int, default=1)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    public = raw_public(args.catalog_public)
    trusted = {sha(public): public}
    for path in args.publisher_public:
        raw = raw_public(path)
        trusted[sha(raw)] = raw
    raw = read_regular(args.catalog, MAX_FEED)
    feed = verify_feed(raw, public)
    core = version(args.core)
    selected = {}
    for r in feed["releases"]:
        if (r["os"], r["arch"], r["abi"]) != (args.os, args.arch, args.abi):
            continue
        if not version(r["core_min"]) <= core < version(r["core_max_exclusive"]):
            continue
        if r["channel"] != "stable" and args.channel != "early-release":
            continue
        if r["signer"] not in trusted:
            raise ValueError("Bundle contains a release from an unapproved publisher")
        if r["id"] not in selected or version(selected[r["id"]]["version"]) < version(r["version"]):
            selected[r["id"]] = r
    if not selected:
        raise ValueError("No compatible packages available for bundle")
    if len(selected) > 256:
        raise ValueError("Bundle exceeds store inventory limit")
    output = args.output.absolute()
    output.parent.mkdir(parents=True, exist_ok=True)
    # Reserve the destination directory create-only; on failure leave no
    # published catalog, so the client refuses partial bootstrap.
    output.mkdir(mode=0o700)
    for r in selected.values():
        name = "mbp-" + r["package_sha256"] + ".json"
        data = read_regular(args.packages / name, MAX_BLOB)
        verify_blob(data, r, trusted)
        private_write(output / name, data)
    private_write(output / "catalog.json", raw)
    print("Verified offline bundle:", len(selected), "packages; local exact approvals still required")


if __name__ == "__main__":
    main()
