#!/usr/bin/env python3
"""Offline signed plugin publication builder. Never uploads or executes code.

The signing key must be provisioned by the release owner outside the checkout.
The resulting public package and descriptor can be published independently of
the application. Sign the catalog only after all referenced blobs are verified.
"""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import tempfile
import time

ID = re.compile(r"[a-z0-9-]{1,80}\Z")
VERSION = re.compile(r"(?:0|[1-9][0-9]{0,8})(?:\.(?:0|[1-9][0-9]{0,8})){2}\Z")
DIGEST = re.compile(r"[0-9a-f]{64}\Z")
MAX_LIB = 16 * 1024 * 1024
MAX_BLOB = 32 * 1024 * 1024
MAX_FEED = 512 * 1024
ROLES = {"b-in", "b-out", "r-in", "r-out"}
PLATFORMS = {"linux": "plugin.so", "macos": "plugin.dylib", "windows": "plugin.dll"}
ARCHES = {"x86_64", "aarch64"}
CHANNELS = {"stable", "early-release"}
SPKI = bytes.fromhex("302a300506032b6570032100")
RELEASE_FIELDS = {"id", "version", "abi", "core_min", "core_max_exclusive", "os", "arch",
                  "sha256", "signer", "roles", "package_sha256", "package_bytes", "channel"}


def canonical(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=True, sort_keys=True).encode("utf-8")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read_regular(path, limit):
    path = Path(path)
    before = path.lstat()
    if not stat.S_ISREG(before.st_mode) or not 0 < before.st_size <= limit:
        raise ValueError("Expected bounded regular input file")
    with path.open("rb") as stream:
        after = os.fstat(stream.fileno())
        if not stat.S_ISREG(after.st_mode) or before.st_ino != after.st_ino or before.st_dev != after.st_dev:
            raise ValueError("Input file replaced")
        data = stream.read(limit + 1)
    if len(data) != before.st_size or len(data) > limit:
        raise ValueError("Input file size changed")
    return data


def private_key(path):
    path = Path(path)
    meta = path.lstat()
    if not stat.S_ISREG(meta.st_mode):
        raise ValueError("Signing key must be a regular file")
    if os.name == "posix" and (meta.st_uid != os.getuid() or meta.st_mode & 0o077):
        raise ValueError("Signing key must be owned by caller and mode 0600 or stricter")
    checkout = Path(__file__).resolve().parents[1]
    if path.resolve().is_relative_to(checkout):
        raise ValueError("Signing key must be outside source checkout")
    return path.resolve()


def public_raw(key):
    der = subprocess.run(["openssl", "pkey", "-in", str(key), "-pubout", "-outform", "DER"],
                         check=True, stdout=subprocess.PIPE).stdout
    if len(der) != len(SPKI) + 32 or not der.startswith(SPKI):
        raise ValueError("Expected an Ed25519 key")
    return der[len(SPKI):]


def sign(key, payload):
    # Ed25519 raw input requires a seekable input file with OpenSSL.
    with tempfile.TemporaryDirectory() as work:
        source = Path(work) / "payload"
        source.write_bytes(payload)
        signature = subprocess.run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", str(key),
                                    "-in", str(source)], check=True, stdout=subprocess.PIPE).stdout
    if len(signature) != 64:
        raise ValueError("Unexpected signature length")
    return signature


def verify(public, payload, signature):
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        (folder / "pub.der").write_bytes(SPKI + public)
        (folder / "payload").write_bytes(payload)
        (folder / "signature").write_bytes(signature)
        subprocess.run(["openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER",
                        "-inkey", str(folder / "pub.der"), "-in", str(folder / "payload"),
                        "-sigfile", str(folder / "signature")], check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def version(value):
    if not isinstance(value, str) or not VERSION.fullmatch(value):
        raise ValueError("Expected numeric semantic version")
    return tuple(map(int, value.split(".")))


def validate_release(release):
    if set(release) != RELEASE_FIELDS or not ID.fullmatch(release["id"]):
        raise ValueError("Invalid release fields or ID")
    version(release["version"])
    if version(release["core_min"]) >= version(release["core_max_exclusive"]):
        raise ValueError("Invalid core compatibility interval")
    roles = release["roles"]
    if not roles or len(set(roles)) != len(roles) or not set(roles) <= ROLES:
        raise ValueError("Invalid plugin role set")
    if release["os"] not in PLATFORMS or release["arch"] not in ARCHES or release["channel"] not in CHANNELS:
        raise ValueError("Invalid plugin target/channel")
    if type(release["abi"]) is not int or not 1 <= release["abi"] <= 2**32-1:
        raise ValueError("Invalid ABI")
    if type(release["package_bytes"]) is not int or not 0 < release["package_bytes"] <= MAX_BLOB:
        raise ValueError("Invalid package size")
    for field in ("sha256", "signer", "package_sha256"):
        if not DIGEST.fullmatch(release[field]):
            raise ValueError("Invalid release digest")


def create_only(path, data):
    with Path(path).open("xb") as stream:
        stream.write(data)
        stream.flush()
        os.fsync(stream.fileno())


def build_package(args):
    key = private_key(args.key)
    public = public_raw(key)
    library = read_regular(args.binary, MAX_LIB)
    manifest = {"id": args.id, "version": args.version, "abi": args.abi, "os": args.os,
                "arch": args.arch, "library": PLATFORMS[args.os], "sha256": sha(library),
                "roles": args.roles}
    raw = canonical(manifest)
    signature = sign(key, raw)
    verify(public, raw, signature)
    package = canonical({"schema": 1, "manifest": base64.b64encode(raw).decode(),
                         "signature": base64.b64encode(signature).decode(),
                         "library": base64.b64encode(library).decode()})
    release = {k: v for k, v in manifest.items() if k != "library"}
    release.update(core_min=args.core_min, core_max_exclusive=args.core_max_exclusive,
                   signer=sha(public), package_sha256=sha(package),
                   package_bytes=len(package), channel=args.channel)
    validate_release(release)
    args.output.mkdir(parents=True, exist_ok=True)
    name = "mbp-" + release["package_sha256"]
    create_only(args.output / (name + ".json"), package)
    create_only(args.output / (name + ".release.json"), canonical(release))
    print(name)


def build_catalog(args):
    key = private_key(args.key)
    public = public_raw(key)
    if not 0 < args.sequence < 2**64 or not 0 < args.valid_hours <= 7 * 24:
        raise ValueError("Invalid monotonic sequence or catalog lifetime")
    trusted = {sha(public): public}
    for path in args.publisher_public:
        raw = read_regular(path, 64)
        if len(raw) != 32:
            raise ValueError("Publisher key must be raw Ed25519 public key (32 bytes)")
        trusted[sha(raw)] = raw
    releases = []
    seen = set()
    for path in args.releases:
        r = json.loads(read_regular(path, 16384))
        validate_release(r)
        k = (r["id"], r["version"], r["os"], r["arch"])
        if k in seen:
            raise ValueError("Duplicate plugin version/target")
        seen.add(k)
        package = read_regular(path.parent / ("mbp-" + r["package_sha256"] + ".json"), MAX_BLOB)
        if len(package) != r["package_bytes"] or sha(package) != r["package_sha256"]:
            raise ValueError("Package integrity mismatch")
        parsed = json.loads(package)
        if set(parsed) != {"schema", "manifest", "signature", "library"} or parsed["schema"] != 1:
            raise ValueError("Invalid package envelope")
        raw = base64.b64decode(parsed["manifest"], validate=True)
        signature = base64.b64decode(parsed["signature"], validate=True)
        library = base64.b64decode(parsed["library"], validate=True)
        if len(raw) > 16384 or len(signature) != 64 or not 0 < len(library) <= MAX_LIB:
            raise ValueError("Invalid package member size")
        manifest = json.loads(raw)
        expected = {k: r[k] for k in ("id", "version", "abi", "os", "arch", "sha256", "roles")}
        expected["library"] = PLATFORMS[r["os"]]
        if manifest != expected or sha(library) != r["sha256"] or r["signer"] not in trusted:
            raise ValueError("Manifest or publisher mismatch")
        verify(trusted[r["signer"]], raw, signature)
        releases.append(r)
    if len(releases) > 1024:
        raise ValueError("Too many releases")
    now = int(time.time())
    payload = canonical({"schema": 1, "sequence": args.sequence, "issued_at": now,
                         "expires_at": now + args.valid_hours * 3600,
                         "releases": sorted(releases, key=lambda r: (r["id"], version(r["version"]), r["os"], r["arch"]))})
    signature = sign(key, payload)
    verify(public, payload, signature)
    catalog = canonical({"payload": payload.decode(), "signature": signature.hex()})
    if len(catalog) > MAX_FEED:
        raise ValueError("Catalog size exceeds client limit")
    create_only(args.output, catalog)
    print("Signed catalog ready; publish package blobs first, catalog last. No files uploaded.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    package = sub.add_parser("package")
    for name in ("id", "version", "core-min", "core-max-exclusive"):
        package.add_argument("--" + name, required=True)
    package.add_argument("--abi", type=int, default=1)
    package.add_argument("--os", choices=PLATFORMS, required=True)
    package.add_argument("--arch", choices=ARCHES, required=True)
    package.add_argument("--channel", choices=CHANNELS, required=True)
    package.add_argument("--roles", choices=ROLES, nargs="+", required=True)
    for name in ("key", "binary", "output"):
        package.add_argument("--" + name, type=Path, required=True)
    package.set_defaults(run=build_package)
    catalog = sub.add_parser("catalog")
    catalog.add_argument("--key", type=Path, required=True)
    catalog.add_argument("--sequence", type=int, required=True)
    catalog.add_argument("--valid-hours", type=int, default=24 * 7)
    catalog.add_argument("--publisher-public", type=Path, action="append", default=[])
    catalog.add_argument("--output", type=Path, required=True)
    catalog.add_argument("releases", type=Path, nargs="+")
    catalog.set_defaults(run=build_catalog)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
