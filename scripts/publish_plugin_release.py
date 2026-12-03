#!/usr/bin/env python3
"""Publish an independently signed plugin catalog, using the owner's gh session.

Two non-latest prereleases must already exist: plugin-packages-v1 and
plugin-catalog-v1. One release operator at a time; upload immutable blobs
first, verify the remote bytes, then replace the catalog. No signing key is
accepted by this script. Dry-run is the default.
"""
import argparse
import base64
import json
from pathlib import Path
import subprocess
import tempfile
import time

from plugin_release import (canonical, read_regular, sha, verify, validate_release,
                            MAX_FEED, MAX_BLOB, MAX_LIB, PLATFORMS)

REPO = "desalvo/multi-backup"
PACKAGES = "plugin-packages-v1"
CATALOG = "plugin-catalog-v1"


def raw_public(path):
    raw = read_regular(path, 64)
    if len(raw) != 32:
        raise ValueError("Expected raw 32-byte Ed25519 public key")
    return raw


def verify_feed(raw, public, *, require_current=True):
    env = json.loads(raw)
    if set(env) != {"payload", "signature"}:
        raise ValueError("Invalid catalog envelope")
    payload = env["payload"].encode()
    signature = bytes.fromhex(env["signature"])
    if len(signature) != 64:
        raise ValueError("Invalid catalog signature")
    verify(public, payload, signature)
    feed = json.loads(payload)
    if set(feed) != {"schema", "sequence", "issued_at", "expires_at", "releases"} or feed["schema"] != 1:
        raise ValueError("Invalid catalog schema")
    seq, start, end = feed["sequence"], feed["issued_at"], feed["expires_at"]
    if any(type(n) is not int for n in (seq, start, end)) or not 0 < seq < 2**64 or not 0 < end-start <= 7*86400:
        raise ValueError("Invalid catalog sequence/lifetime")
    now = int(time.time())
    if require_current and (start > now + 300 or end <= now):
        raise ValueError("Catalog not currently valid")
    if len(feed["releases"]) > 1024:
        raise ValueError("Too many releases")
    seen = set()
    for r in feed["releases"]:
        validate_release(r)
        k = (r["id"], r["version"], r["os"], r["arch"])
        if k in seen:
            raise ValueError("Ambiguous plugin release")
        seen.add(k)
    return feed


def verify_blob(raw, release, trusted):
    if len(raw) != release["package_bytes"] or sha(raw) != release["package_sha256"]:
        raise ValueError("Package integrity mismatch")
    p = json.loads(raw)
    if set(p) != {"schema", "manifest", "signature", "library"} or p["schema"] != 1:
        raise ValueError("Invalid package envelope")
    manifest = base64.b64decode(p["manifest"], validate=True)
    signature = base64.b64decode(p["signature"], validate=True)
    binary = base64.b64decode(p["library"], validate=True)
    if len(signature) != 64 or len(manifest) > 16384 or not 0 < len(binary) <= MAX_LIB:
        raise ValueError("Invalid package member size")
    expected = {k: release[k] for k in ("id", "version", "abi", "os", "arch", "sha256", "roles")}
    expected["library"] = PLATFORMS[release["os"]]
    if json.loads(manifest) != expected or sha(binary) != release["sha256"]:
        raise ValueError("Package manifest mismatch")
    verify(trusted[release["signer"]], manifest, signature)


def gh(*args, capture=False):
    return subprocess.run(["gh", "release", *args, "--repo", REPO], check=True,
                          stdout=subprocess.PIPE if capture else None).stdout


def release_assets(tag):
    release = json.loads(gh("view", tag, "--json", "tagName,isDraft,isPrerelease,assets", capture=True))
    if release["tagName"] != tag or release["isDraft"] or not release["isPrerelease"]:
        raise ValueError("Plugin transport release must be a published prerelease")
    return {a["name"] for a in release["assets"]}


def download(tag, name, directory, limit):
    path = directory / name
    gh("download", tag, "--pattern", name, "--dir", str(directory))
    data = read_regular(path, limit)
    path.unlink()
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, required=True)
    parser.add_argument("--catalog-public", type=Path, required=True)
    parser.add_argument("--publisher-public", type=Path, action="append", default=[])
    parser.add_argument("--packages", type=Path, required=True)
    parser.add_argument("--first-publication", action="store_true")
    parser.add_argument("--confirm", choices=["PUBLISH-INDEPENDENT-PLUGINS"])
    args = parser.parse_args()
    if args.catalog.name != "catalog.json":
        raise ValueError("Catalog asset must be named catalog.json")
    public = raw_public(args.catalog_public)
    trusted = {sha(public): public}
    for path in args.publisher_public:
        raw = raw_public(path)
        trusted[sha(raw)] = raw
    raw = read_regular(args.catalog, MAX_FEED)
    feed = verify_feed(raw, public)
    packages = {}
    for r in feed["releases"]:
        name = "mbp-" + r["package_sha256"] + ".json"
        path = args.packages / name
        verify_blob(read_regular(path, MAX_BLOB), r, trusted)
        packages[name] = (path, r)
    if not args.confirm:
        print("Verified dry-run: sequence", feed["sequence"], "package blobs", len(packages))
        return
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        before = release_assets(CATALOG)
        package_assets = release_assets(PACKAGES)
        if "catalog.json" in before:
            previous = verify_feed(download(CATALOG, "catalog.json", folder, MAX_FEED),
                                   public, require_current=False)
            if args.first_publication or feed["sequence"] <= previous["sequence"]:
                raise ValueError("New catalog must have a strictly greater sequence")
        elif not args.first_publication:
            raise ValueError("Missing previous catalog: explicit first-publication required")
        for name, (path, r) in packages.items():
            if name not in package_assets:
                # Never use --clobber for a content-addressed package.
                gh("upload", PACKAGES, str(path))
            verify_blob(download(PACKAGES, name, folder, MAX_BLOB), r, trusted)
        # Re-read the current feed immediately before replacement to detect
        # an intervening publisher. Operators must serialize publication.
        if "catalog.json" in release_assets(CATALOG):
            current = verify_feed(download(CATALOG, "catalog.json", folder, MAX_FEED),
                                  public, require_current=False)
            if current["sequence"] >= feed["sequence"]:
                raise ValueError("Catalog advanced concurrently")
        elif "catalog.json" in before:
            raise ValueError("Catalog disappeared during publication")
        command = ["upload", CATALOG, str(args.catalog)]
        if "catalog.json" in before:
            command.append("--clobber")
        gh(*command)
        if download(CATALOG, "catalog.json", folder, MAX_FEED) != raw:
            raise ValueError("Remote catalog readback mismatch")
    print("Published and readback-verified catalog sequence", feed["sequence"])


if __name__ == "__main__":
    main()
