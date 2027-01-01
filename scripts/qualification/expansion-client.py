#!/usr/bin/python3 -I
"""Stateful CLI protocol doubles, only for the loopback-only test namespace.

Input and output are restricted to generated, owner-private staging files and
fixture objects. No genuine SDK, vendor session or operating-system token is used.
"""

import json
import os
import re
import sys
from pathlib import Path


def require(condition):
    if not condition:
        raise ValueError("Invalid fixture operation")


def child(root, value):
    path = Path(value)
    require(path != root and path.is_relative_to(root) and path == path.resolve())
    return path


def put(path, data):
    require(0 < len(data) <= 1024 * 1024)
    with path.open("xb") as f:
        f.write(data)


class Store:
    def __init__(self, name):
        home = Path(os.environ["HOME"])
        require(home == home.resolve(strict=True))
        self.ram = next(p for p in home.parents if p.name == "ram")
        require(
            self.ram.stat().st_uid == os.geteuid()
            and self.ram.stat().st_mode & 0o077 == 0
        )
        require((self.ram / "client-role").read_text() == name)
        self.stage = child(self.ram, self.ram / "stage")
        self.state = child(self.ram, self.ram / "state")
        self.remote = child(self.ram, self.ram / "remote")
        if name in {"mega", "proton-drive"}:
            require(home == self.state)
        else:
            child(self.stage, home)

    def path(self, key):
        require(
            re.fullmatch(
                r"(?:(?:archive|restored)/)?[a-zA-Z0-9][a-zA-Z0-9._-]{0,127}", key
            )
        )
        return child(self.remote, self.remote / key)

    def get(self, key):
        data = self.path(key).read_bytes()
        child(self.ram, self.ram / "last-read").write_text(key)
        return data

    def drive(self, tool, args):
        prefix = "/my-files/lab/"
        if tool == "proton-drive":
            require(os.environ["PROTON_DRIVE_CACHE_DIR"] == str(self.state))
            require(os.environ["PROTON_DRIVE_CREDENTIALS_STORE"] == "keychain")
            require(
                os.environ["DBUS_SESSION_BUS_ADDRESS"] == f"unix:path={self.ram}/bus"
            )
            require((self.ram / "bus").is_socket())
            download = args[:2] == ["filesystem", "download"]
            if not download:
                require(
                    args[:-2]
                    == [
                        "filesystem",
                        "upload",
                        "--file-conflict-strategy",
                        "skip",
                        "--folder-conflict-strategy",
                        "skip",
                        "--skip-thumbnails",
                    ]
                )
            else:
                require(len(args) == 4)
        else:
            require(len(args) == 2)
            download = tool == "mega-get"
        source, target = args[-2:]
        if download:
            require(source.startswith(prefix))
            key = source[len(prefix) :]
            dest = child(self.stage, target)
            put(child(dest, dest / Path(key).name), self.get(key))
            return
        local = child(self.stage, source)
        for folder in ("archive", "restored"):
            if target == prefix + folder + ("/" if tool == "mega-put" else ""):
                remote = self.path(folder + "/" + local.name)
                if tool == "proton-drive" and remote.exists():
                    return
                put(remote, local.read_bytes())
                return
        raise ValueError("Unrecognized fixture folder")

    def uplink(self, args):
        require(
            args[0] == "--config-dir"
            and args[2:4] == ["--interactive=false", "--analytics=false"]
        )
        config = child(self.ram, args[1])
        access = child(config, config / "access.json")
        require(access.read_text() == '{"lab":"offline-fixture"}')
        binding = child(config, config / "grant")
        op = args[4:]
        prefix = "sj://lab/"
        if op[:2] == ["access", "restrict"]:
            child(self.stage, config)
            require(
                op[:-3]
                == [
                    "access",
                    "restrict",
                    "--access",
                    "lab",
                    "--readonly=false",
                    "--disallow-deletes=true",
                    "--disallow-lists=true",
                    "--disallow-writes=false",
                    "--not-after",
                    "+10m",
                    "--prefix",
                ]
            )
            require(
                op[-2:] == ["--import-as", "mb-create"] and op[-3].startswith(prefix)
            )
            self.path(op[-3][len(prefix) :])
            put(binding, op[-3].encode())
            return
        require(
            op[:2] == ["cp", "--access"]
            and len(op) == 6
            and op[3] == "--progress=false"
        )
        source, target = op[-2:]
        download = source.startswith(prefix)
        uri = source if download else target
        require(uri.startswith(prefix))
        if op[2] == "mb-create":
            child(self.stage, config)
            require(binding.read_text() == uri)
        else:
            require(op[2] == "lab" and download and config == self.state)
        key = uri[len(prefix) :]
        if download:
            put(child(self.stage, target), self.get(key))
        else:
            put(self.path(key), child(self.stage, source).read_bytes())

    def rclone(self, args):
        home = Path(os.environ["HOME"])
        require(
            args[:4]
            == [
                "--config",
                str(home / "rclone.conf"),
                "--cache-dir",
                str(home / "cache"),
            ]
        )
        require(
            child(home, args[1]).read_bytes()
            == b"[icloud]\ntype=iclouddrive\nservice=drive\n"
        )
        require(
            args[4:14]
            == [
                "--no-check-certificate=false",
                "--disable-http2",
                "--contimeout",
                "10s",
                "--timeout",
                "30s",
                "--retries",
                "1",
                "--low-level-retries",
                "1",
            ]
        )
        op = args[14:]
        if op[:6] == [
            "--transfers",
            "1",
            "--checkers",
            "1",
            "--multi-thread-streams",
            "0",
        ]:
            op = op[6:]
        if op == ["lsjson", "--max-depth", "1", "icloud:lab"]:
            print(json.dumps([{"Name": p.name} for p in self.remote.iterdir()]))
            return
        prefix = "icloud:lab/"
        require(op[-1].startswith(prefix))
        key = op[-1][len(prefix) :]
        if op[:-1] == ["cat"]:
            sys.stdout.buffer.write(self.get(key))
        else:
            require(op[:-1] == ["copyto", "--immutable", str(home / "payload")])
            put(self.path(key), child(home, op[2]).read_bytes())


def afs(tool, args):
    cell = "qualification.invalid"
    ro = Path("/mnt/afs/qualification.invalid/fixture")
    rw = Path("/mnt/afs/.qualification.invalid/fixture")
    require(ro.samefile(rw) and ro.stat().st_uid == os.geteuid())
    require(
        os.statvfs(ro).f_flag & os.ST_RDONLY
        and not os.statvfs(rw).f_flag & os.ST_RDONLY
    )
    if tool == "tokens":
        require(not args)
        print(
            f"User's (AFS ID {os.geteuid()}) tokens for afs@{cell} [Expires offline-fixture]"
        )
        return
    if args == ["getcrypt"]:
        print("Security level is currently crypt (data security).")
        return
    cmd, flag, value = args
    path = Path(value)
    require(
        path == path.resolve(strict=True)
        and (path in {ro, rw} or path.parent in {ro, rw})
    )
    require(flag == ("-dir" if cmd == "lsmount" else "-path"))
    if cmd == "whichcell":
        print(f"'{path}' lives in cell '{cell}'")
    elif cmd == "lsmount" and path in {ro, rw}:
        print(f"'{path}' is a mount point for volume '#{cell}:fixture'")
    elif cmd == "getfid":
        node = 1 if path in {ro, rw} else path.stat().st_ino
        print(f"'{path}' (42.{node}.1) located in cell {cell}")
    elif cmd == "getcalleraccess" and path in {ro, rw}:
        print(f"Access for '{path}' is " + ("rl" if path == ro else "rliw"))
    else:
        raise ValueError("Unknown metadata request")


def main():
    os.umask(0o077)
    require(
        os.geteuid() != 0
        and [
            line.split(":")[0].strip()
            for line in Path("/proc/net/dev").read_text().splitlines()[2:]
        ]
        == ["lo"]
    )
    tool = Path(sys.argv[0]).name
    args = sys.argv[1:]
    if tool in {"fs", "tokens"}:
        afs(tool, args)
    elif tool == "rclone":
        Store("icloud").rclone(args)
    elif tool == "uplink":
        Store("storj-native").uplink(args)
    else:
        require(tool in {"mega-put", "mega-get", "proton-drive"})
        Store("mega" if tool.startswith("mega-") else "proton-drive").drive(tool, args)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, StopIteration, IndexError):
        sys.exit(2)
