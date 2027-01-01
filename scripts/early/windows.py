"""Cross-check Windows inputs before signing and the public subset before sealing."""

import hashlib
import json
import os
import runpy
import stat
import struct
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
DESKTOP = runpy.run_path(str(HERE.parent / "ci/native-payload-inventory.py"))[
    "WIN_FILES"
]
AGENT = {
    "Pillow-13.0.0.zip",
    "multi-backup-agent.exe",
    "AGENT-README.md",
    "LICENSE",
    "LICENSE.age",
    "age.exe",
    "age-keygen.exe",
}
GUI = "multi-backup-0.1.0-rc3-r654-windows-x64"
AG = GUI.replace("multi-backup-", "multi-backup-agent-")
PORTABLE = GUI + ".zip"
PE = {"MultiBackupRust.exe", "bin/multi-backup-native.exe"}
CERT = "RC3-Windows-LAB.cer"
REPORT = "RC3-Windows.json"


def check(ok):
    if not ok:
        raise ValueError("Invalid RC3 Windows evidence")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def normalized(raw, signed):
    # PE32+ Authenticode updates checksum, security directory and end-of-file certificate.
    check(raw[:2] == b"MZ")
    nt = struct.unpack_from("<I", raw, 60)[0]
    opt = nt + 24
    check(raw[nt : nt + 4] == b"PE\0\0" and raw[opt : opt + 2] == b"\x0b\x02")
    sec = opt + 112 + 8 * 4
    offset, size = struct.unpack_from("<II", raw, sec)
    if signed:
        check(
            offset > sec + 8
            and size > 8
            and offset % 8 == 0
            and offset + size == len(raw)
        )
        raw = raw[:offset]
    else:
        check(offset == size == 0)
    return sha(
        raw[: opt + 64]
        + bytes(4)
        + raw[opt + 68 : sec]
        + bytes(8)
        + raw[sec + 8 :]
        + bytes(-len(raw) % 8)
    )


def members(path, expected, signed=False):
    names = {n.lower(): n for n in expected}
    result = {}
    with zipfile.ZipFile(path) as z:
        check(
            len(z.infolist()) <= len(names) + 1
            and len(z.namelist()) == len(set(z.namelist()))
        )
        for info in z.infolist():
            check(info.filename == info.orig_filename)
            if info.filename == "bin/" and expected == DESKTOP and info.file_size == 0:
                continue
            name = names.get(info.filename.lower())
            check(
                name
                and name not in result
                and 0 < info.file_size <= 128 * 1024**2
                and stat.S_IFMT(info.external_attr >> 16) in (0, stat.S_IFREG)
            )
            data = z.read(info)
            result[name] = normalized(data, signed) if name in PE else sha(data)
            if name.endswith("Pillow-13.0.0.zip"):
                check(
                    result[name]
                    == json.loads((HERE / "pillow.json").read_bytes())["windows-x64"][
                        "zip"
                    ]
                )
    check(set(result) == expected)
    return result


def prepare(folder, stage):
    assets = stage / "assets"
    (assets / PORTABLE).rename(folder / "desktop.zip")
    for name in (GUI, AG):
        (assets / (name + ".exe")).unlink()
    evidence = {"payload": members(folder / "desktop.zip", DESKTOP)}
    members(folder / "agent.zip", AGENT)
    with Path(os.environ["GITHUB_OUTPUT"]).open("a") as out:
        for key in ("desktop", "agent"):
            evidence[key] = sha((folder / (key + ".zip")).read_bytes())
            print(key + "=" + evidence[key], file=out)
    (stage / "windows.json").write_text(json.dumps(evidence, sort_keys=True))


def accept(folder, stage):
    evidence = json.loads((stage / "windows.json").read_bytes())
    files = {GUI + ".exe", AG + ".exe", PORTABLE}
    check({f.name for f in folder.iterdir()} == files | {REPORT, CERT})
    check(
        all(
            f.is_file() and not f.is_symlink() and f.stat().st_size
            for f in folder.iterdir()
        )
    )
    check(members(folder / PORTABLE, DESKTOP, True) == evidence["payload"])
    record = json.loads((folder / REPORT).read_bytes())
    check(
        record
        == dict(
            source=os.environ["GITHUB_SHA"],
            run=os.environ["GITHUB_RUN_ID"],
            trust="disposable-lab-only",
            publicly_trusted=False,
            cert_sha256=sha((folder / CERT).read_bytes()),
            desktop=evidence["desktop"],
            agent=evidence["agent"],
            tamper="HashMismatch",
            verified=7,
            installed=2,
            files={f: sha((folder / f).read_bytes()) for f in files},
        )
    )
    for f in folder.iterdir():
        (stage / "assets" / f.name).write_bytes(f.read_bytes())


if __name__ == "__main__":
    accept(Path(sys.argv[1]), Path(sys.argv[2]))
