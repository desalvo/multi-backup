#!/usr/bin/python3 -I
"""Read-only local command fixture. Available only in the PVE lab namespace."""

import json
import os
import socket
import sys
from pathlib import Path


def resolve(root, command, args):
    node = socket.gethostname().split(".")[0]
    storage = root / "pve-local"
    archive = storage / "multi-backup-archives"
    name = "vzdump-lxc-101-2026_11_17-00_00_01.tar.zst"
    media = storage / name
    if (
        not root.is_absolute()
        or root.resolve(strict=True) != root
        or root.stat().st_uid != os.geteuid()
        or os.geteuid() == 0
        or root.stat().st_mode & 0o777 != 0o700
        or storage.resolve(strict=True) != storage
    ):
        raise ValueError("private unprivileged PVE fixture required")
    if (
        command == "pvesm"
        and args == ["path", f"local:backup/{name}"]
        and media.is_file()
        and not media.is_symlink()
    ):
        return str(media)
    if (
        command == "pvesh"
        and len(args) == 4
        and args[0] == "get"
        and args[2:] == ["--output-format", "json"]
    ):
        if args[1] == "/storage/local":
            return json.dumps({"type": "dir", "path": str(storage), "nodes": node})
        if args[1] == f"/nodes/{node}/storage/local/status":
            return json.dumps(
                {"active": int(archive.is_dir()), "enabled": 1, "type": "dir"}
            )
    raise ValueError("unsupported PVE fixture command")


if __name__ == "__main__":
    print(resolve(Path("@@LAB@@"), Path(sys.argv[0]).name, sys.argv[1:]))
