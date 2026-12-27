#!/usr/bin/env python3
"""Inputs and independent archive/readback checks for a disposable GitHub trial."""
import hashlib
import os
from pathlib import Path
import re
import stat
import sys


def require(value):
    if not value:
        raise ValueError("unapproved fixture or inconsistent evidence")


def number(value):
    # jq must represent approved IDs without rounding.
    require(re.fullmatch(r"[1-9][0-9]{0,15}", value) and int(value) < 2**53)


def validate(owner, user_id, source, repo_id, run_id, attempt):
    require(re.fullmatch(r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?", owner))
    require(owner.lower() != "desalvo" and "--" not in owner)
    require(source.startswith(owner + "/"))
    require(re.fullmatch(r"mb-field-[a-zA-Z0-9][a-zA-Z0-9_-]{0,70}", source.split("/", 1)[1]))
    for value in (user_id, repo_id, run_id, attempt):
        number(value)


def private(path, directory=False):
    st = path.lstat()
    require(path.is_absolute() and path.resolve(strict=True) == path)
    require(st.st_uid == os.geteuid() and st.st_mode & 0o077 == 0)
    if directory:
        require(stat.S_ISDIR(st.st_mode))
    else:
        require(stat.S_ISREG(st.st_mode) and st.st_nlink == 1 and st.st_size > 0)


def archive(root, source):
    owner, name = source.split("/")
    validate(owner, "1", source, "1", "1", "1")
    folder = Path(root) / "repositories" / owner / name / "native-snapshots"
    private(folder, True)
    candidates = list(folder.glob("*.tar.gz.age"))
    require(len(candidates) == 1)
    item = candidates[0]
    require(re.fullmatch(r"[0-9a-f]{64}\.tar\.gz\.age", item.name))
    private(item)
    sidecar = item.with_name(item.name + ".sha256")
    private(sidecar)
    require(item.stat().st_size <= 32 * 1024**3 and sidecar.stat().st_size <= 512)
    # Derive the pin from the encrypted bytes, independently of the sidecar.
    with item.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    require(sidecar.read_bytes() == f"{digest}  {item.name}\n".encode())
    return item, digest


def refs(path, source=False):
    require(0 < Path(path).stat().st_size <= 8 * 1024**2)
    result = {}
    for entry in Path(path).read_bytes().splitlines():
        oid, name = entry.split(b"\t")
        require(re.fullmatch(b"[a-f0-9]{40}", oid))
        if source and not name.startswith((b"refs/heads/", b"refs/tags/")):
            continue
        require(name.startswith((b"refs/heads/", b"refs/tags/")) and name not in result)
        require(len(name) <= 160 and all(32 < c < 127 for c in name))
        result[name] = oid
    require(1 <= len(result) <= 64 and any(k.startswith(b"refs/heads/") for k in result))
    return result


if __name__ == "__main__":
    try:
        mode, *args = sys.argv[1:]
        if mode == "validate":
            validate(*args)
        elif mode == "archive":
            print(*archive(*args), sep="\t")
        elif mode == "compare":
            original, recovered = args
            require(refs(original, source=True) == refs(recovered))
        else:
            raise ValueError
    except (ValueError, TypeError, OSError):
        sys.exit("GitHub trial stopped at fixture or evidence validation")
