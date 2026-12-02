#!/usr/bin/env python3
"""Cyrus cold, single-partition data export and create-only extraction.
Requires an independently fenced source and a trusted, protected receipt.
Does not read live spools, start/stop services or restore into an existing tree.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import stat
import subprocess
import tarfile
import tempfile


def private_parent(path):
    parent = path.parent
    if not path.is_absolute() or parent.resolve(strict=True) != parent:
        raise ValueError("Use a canonical absolute parent")
    info = parent.stat()
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise ValueError("Parent must be owned by the service user and private")
    return parent


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def config_paths(config):
    if not config.is_absolute() or not config.is_file() or config.is_symlink():
        raise ValueError("Use an explicit regular configuration file")
    values = {}
    for line in config.read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        key, sep, value = line.partition(":")
        if not sep or key in values or key.startswith("@"):
            raise ValueError("Unsupported or duplicate configuration entry")
        values[key] = value.strip()
    if set(k for k in values if k.startswith("partition-")) != {"partition-default"}:
        raise ValueError("Only one explicit default partition is supported")
    if values.get("defaultpartition", "default") != "default":
        raise ValueError("Only default partition is supported")
    if any(k.startswith(("metapartition-", "archivepartition-", "searchpartition-")) or
           k.endswith("_db_path") for k in values):
        raise ValueError("External metadata/archive/search partitions or DB paths not supported")
    state, spool = (Path(values[k]) for k in ("configdirectory", "partition-default"))
    for p in (state, spool):
        if not p.is_absolute() or p == Path("/") or p.resolve(strict=True) != p or not p.is_dir():
            raise ValueError("Use canonical existing source directories")
        if p.stat().st_uid != os.getuid():
            raise ValueError("Run as the Cyrus data owner")
    if state == spool or state in spool.parents or spool in state.parents:
        raise ValueError("Source directories must be distinct and nonoverlapping")
    return state, spool


def inspect_tree(root):
    for base, dirs, files in os.walk(root, followlinks=False):
        for name in dirs + files:
            path = Path(base) / name
            mode = path.lstat().st_mode
            if not (stat.S_ISDIR(mode) or stat.S_ISREG(mode)):
                raise ValueError("Links and special files not supported in offline snapshot")


def export(args):
    if not args.offline_attested or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._@+-]{0,127}", args.instance):
        raise ValueError("Explicit offline snapshot attestation and valid instance label required")
    state, spool = config_paths(args.config)
    parent = private_parent(args.output)
    if args.output.suffix != ".tar" or any(p == parent or p in parent.parents for p in (state, spool)):
        raise ValueError("Export must be a new .tar outside source trees")
    receipt = Path(str(args.output) + ".receipt.json")
    if os.path.lexists(args.output) or os.path.lexists(receipt):
        raise FileExistsError("Refusing to overwrite export or receipt")
    inspect_tree(state)
    inspect_tree(spool)
    with tempfile.TemporaryDirectory(prefix=".mb-cyrus-", dir=parent) as tmp:
        tmp = Path(tmp)
        inventory = tmp / "mailboxes.json"
        with inventory.open("xb") as f:
            subprocess.run(["/usr/lib/cyrus/bin/ctl_mboxlist", "-C", str(args.config), "-d"],
                           stdout=f, check=True, timeout=300)
        if not inventory.stat().st_size:
            raise ValueError("Empty native mailbox inventory")
        # Hard-linked messages become independent regular members. The
        # snapshot is operator-fenced: no concurrent mutation is supported.
        staged = tmp / "export.tar"
        with tarfile.open(staged, "w", dereference=True) as tar:
            tar.add(state, arcname="state")
            tar.add(spool, arcname="spool")
            tar.add(inventory, arcname="mailboxes.json")
        with staged.open("rb") as f:
            os.fsync(f.fileno())
        record = {"schema": 1, "engine": "cyrus", "mailbox": args.instance,
                  "bytes": staged.stat().st_size, "sha256": digest(staged)}
        staged_receipt = tmp / "receipt.json"
        with staged_receipt.open("x") as f:
            json.dump(record, f)
            f.flush()
            os.fsync(f.fileno())
        os.link(staged, args.output)
        os.link(staged_receipt, receipt)
    print("Cyrus offline export complete; keep plaintext and receipt private")


def restore(args):
    private_parent(args.destination)
    if not args.archive.is_file() or args.archive.is_symlink() or args.max_bytes <= 0:
        raise ValueError("Verified regular archive and positive extraction ceiling required")
    args.destination.mkdir(mode=0o700)  # Atomic no-clobber; existing tree never touched.
    seen = set()
    total = 0
    try:
        with tarfile.open(args.archive, "r:") as tar:
            for member in tar:
                name = PurePosixPath(member.name)
                if (name.is_absolute() or str(name) != member.name.rstrip("/") or
                        ".." in name.parts or not name.parts or
                        name.parts[0] not in ("state", "spool", "mailboxes.json") or
                        (name.parts[0] == "mailboxes.json" and len(name.parts) != 1) or
                        not (member.isdir() or member.isfile()) or
                        str(name) in seen or len(seen) >= 1_000_000):
                    raise ValueError("Unsafe, duplicate or unsupported archive member")
                seen.add(str(name))
                target = args.destination.joinpath(*name.parts)
                if member.isdir():
                    target.mkdir(mode=0o700, parents=True, exist_ok=True)
                else:
                    total += member.size
                    if total > args.max_bytes:
                        raise ValueError("Extraction exceeds explicit byte ceiling")
                    target.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
                    with tar.extractfile(member) as source, target.open("xb") as output:
                        shutil.copyfileobj(source, output, 1024 * 1024)
        if not all((args.destination / p).is_dir() for p in ("state", "spool")) or not (args.destination / "mailboxes.json").is_file():
            raise ValueError("Incomplete Cyrus archive")
    except BaseException:
        shutil.rmtree(args.destination)
        raise
    print("Restored cold Cyrus data into new directory; validate isolated instance")


def main():
    if os.getuid() == 0:
        raise SystemExit("Run as dedicated Cyrus service user, never root")
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    exp = sub.add_parser("export")
    exp.add_argument("--config", type=Path, required=True)
    exp.add_argument("--instance", required=True)
    exp.add_argument("--output", type=Path, required=True)
    exp.add_argument("--offline-attested", action="store_true")
    res = sub.add_parser("restore")
    res.add_argument("--archive", type=Path, required=True)
    res.add_argument("--destination", type=Path, required=True)
    res.add_argument("--max-bytes", type=int, required=True)
    args = parser.parse_args()
    (export if args.command == "export" else restore)(args)


if __name__ == "__main__":
    main()
