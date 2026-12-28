"""Reconcile binary observations against the reviewed helper and asset inputs."""
from hashlib import sha256
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
TABLE = "packaging/trial/component-pins.json"
NOTICE = "packaging/trial/THIRD-PARTY-NOTICES.txt"
GUI = {"ubuntu-amd64": "usr/bin/multi-backup-rust", "windows-x64": "MultiBackupRust.exe",
       "macos-arm64": "Contents/MacOS/Multi Backup", "macos-x86_64": "Contents/MacOS/Multi Backup"}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def digest(data):
    return sha256(data).hexdigest()


def pins():
    obj = json.loads((ROOT / TABLE).read_bytes())
    require(digest((ROOT / NOTICE).read_bytes().replace(b"\r\n", b"\n")) == obj["notice_sha256"],
            "Component notice changed")
    return obj


def go_info(data):
    """Read bounded, inline Go build info without executing the program or exporting build flags."""
    magic = b"\xff Go buildinf:"
    pos = data.find(magic)
    require(pos >= 0 and pos % 16 == 0 and data.count(magic) == 1
            and data[pos + 14:pos + 16] == b"\x08\x02", "Missing or ambiguous Go metadata")
    start = pos
    pos += 32

    def segment():
        nonlocal pos
        size = 0
        for i in range(5):
            require(pos < len(data), "Truncated Go metadata")
            byte = data[pos]
            pos += 1
            size |= (byte & 127) << (7 * i)
            if byte < 128:
                break
        require(byte < 128 and 0 < size <= 2_000_000 and pos + size <= len(data),
                "Invalid Go metadata size")
        pos += size
        return data[pos - size:pos]

    version = segment().decode()
    raw = segment()
    require(re.fullmatch(r"go1[.]\d+[.]\d+", version) and len(raw) >= 34
            and raw[:16].hex() == "3077af0c9274080241e1c107e6d618e6"
            and raw[-16:].hex() == "f932433186182072008242104116d8f2"
            and raw[-17] == 10, "Invalid Go record")
    lines = raw[16:-16].decode().splitlines()
    require(lines and lines[0].startswith("path\t"), "Missing Go program")
    modules = []
    for line in lines[1:]:
        fields = line.split("\t")
        if fields[0] == "build":
            continue
        require(fields[0] in ("mod", "dep", "=>") and len(fields) in (3, 4)
                and re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._/-]*", fields[1])
                and re.fullmatch(r"[0-9A-Za-z._+()-]+", fields[2])
                and (len(fields) == 3 or not fields[3] or re.fullmatch(r"h1:[A-Za-z0-9+/]{43}=", fields[3])),
                "Unrecognized Go dependency")
        modules.append(fields[:3])
    require(modules, "Empty Go inventory")
    return dict(toolchain=version, metadata_sha256=digest(data[start:pos]), modules=modules)


def inspect(files, platform, expected):
    gui = files[GUI[platform]]
    for name, font in expected["fonts"].items():
        magic = bytes.fromhex(font["prefix"])
        at = gui.find(magic)
        require(at >= 0 and gui.count(magic) == 1
                and digest(gui[at:at + font["bytes"]]) == font["sha256"], "Unexpected embedded font " + name)
    for name, helper in expected["helpers"][platform].items():
        require(go_info(files[name]) == helper, "Go inputs changed for " + name)
    return dict(gui=GUI[platform], fonts={k: v["sha256"] for k, v in expected["fonts"].items()},
                helpers={k: v["metadata_sha256"] for k, v in expected["helpers"][platform].items()})


def expected_observations(platform):
    info = pins()
    return dict(gui=GUI[platform], fonts={k: v["sha256"] for k, v in info["fonts"].items()},
                helpers={k: v["metadata_sha256"] for k, v in info["helpers"][platform].items()})
