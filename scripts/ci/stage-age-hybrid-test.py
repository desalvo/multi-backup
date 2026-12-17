#!/usr/bin/env python3
"""Stage two pinned age 1.4 binaries for ephemeral Linux qualification only.

No installer payload, global PATH modification, download at runtime, or
arbitrary archive extraction. The caller downloads the fixed official URL.
"""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import stat
import tarfile

VERSION = "v1.4.0"
# Official FiloSottile/age release asset metadata, release ID 464878894.
# https://github.com/FiloSottile/age/releases/tag/v1.4.0
PINS = {
    "amd64": (19429511, "63d2f666efd5456eff86c956449ecb322f2b6eb6c5a5af4714ebb318650867cd"),
    "arm64": (17791351, "2d6f8a8c3eb30f365103993601a71fce71e57eeccf6a4c43c42192f899eab436"),
}
MEMBERS = {"age/age": "age", "age/age-keygen": "age-keygen"}
MAX_BINARY = 64 * 1024 * 1024

def stage(archive, destination, expected_size, expected_digest):
    if not stat.S_ISREG(archive.lstat().st_mode):
        raise ValueError("archive must be an ordinary file")
    with archive.open("rb") as stream:
        if os.fstat(stream.fileno()).st_size != expected_size:
            raise ValueError("archive size mismatch")
        if hashlib.file_digest(stream, "sha256").hexdigest() != expected_digest:
            raise ValueError("archive digest mismatch")
        stream.seek(0)
        # mkdir without exist_ok deliberately forbids reuse or a symlink.
        destination.mkdir(mode=0o700)
        try:
            with tarfile.open(fileobj=stream, mode="r:gz") as bundle:
                found = set()
                for member in bundle:
                    if member.name not in MEMBERS:
                        continue
                    if member.name in found or not member.isfile() or not 1 <= member.size <= MAX_BINARY:
                        raise ValueError("ambiguous or unsafe age binary member")
                    payload = bundle.extractfile(member)
                    if payload is None:
                        raise ValueError("missing age binary bytes")
                    target = destination / MEMBERS[member.name]
                    with payload, target.open("xb") as out:
                        shutil.copyfileobj(payload, out)
                    if target.stat().st_size != member.size:
                        raise ValueError("truncated age helper")
                    target.chmod(0o700)
                    found.add(member.name)
                if found != set(MEMBERS):
                    raise ValueError("missing age executable or keygen")
        except Exception:
            shutil.rmtree(destination)
            raise

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", choices=sorted(PINS), required=True)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--destination", type=Path, required=True)
    args = parser.parse_args()
    size, digest = PINS[args.arch]
    stage(args.archive, args.destination, size, digest)
    print("PASS pinned official age 1.4 archive and two ordinary helper files")

if __name__ == "__main__":
    main()
