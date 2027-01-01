"""Verify the two Windows signing exchanges, independently of the signing provider."""
import hashlib
import io
import json
from pathlib import Path
import runpy
import struct
import sys
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
INV = runpy.run_path(str(HERE / "native-payload-inventory.py"))
require, read = INV["require"], INV["read"]
APPS = {"MultiBackupRust.exe", "multi-backup-native.exe", "multi-backup-agent.exe",
        "desktop-uninstall.exe", "agent-uninstall.exe"}
SETUPS = {"desktop-setup.exe", "agent-setup.exe"}
MESA = "35cad2622a8e1e4bcdddf03ef91d87fe6fa35f2c166bb6a8c9c8fc67131629f2"
PIL_LICENSE = "988ffe8ab3480b0f4e9a0ab2702bffd73d9fb6b47198043fb3ba101a62fac236"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def image(raw, signed):
    """Only checksum, certificate directory, zero alignment and certificate may differ."""
    require(len(raw) >= 64 and raw[:2] == b"MZ", "Missing DOS header")
    nt = struct.unpack_from("<I", raw, 60)[0]
    opt = nt + 24
    require(nt >= 64 and opt + 2 <= len(raw) and raw[nt:nt+4] == b"PE\0\0", "Missing PE header")
    fmt = struct.unpack_from("<H", raw, opt)[0]
    base = {0x10b: 96, 0x20b: 112}.get(fmt)
    require(base is not None, "Unsupported PE image")
    sec = opt + base + 32
    size = struct.unpack_from("<H", raw, nt + 20)[0]
    require(size >= base + 40 and opt + size <= len(raw)
            and struct.unpack_from("<I", raw, opt + base - 4)[0] >= 5, "Missing security directory")
    offset, length = struct.unpack_from("<II", raw, sec)
    if signed:
        require(offset >= opt + size and not offset % 8 and 8 < length <= 1024 * 1024
                and offset + length == len(raw), "Invalid certificate bounds")
        actual, revision, kind = struct.unpack_from("<IHH", raw, offset)
        require(8 < actual <= length and length - actual < 8 and not any(raw[offset+actual:])
                and (revision, kind) == (0x200, 2), "Invalid WIN_CERTIFICATE")
        raw = raw[:offset]
    else:
        require(offset == length == 0, "Input already signed")
    return digest(raw[:opt+64] + bytes(4) + raw[opt+68:sec] + bytes(8)
                  + raw[sec+8:] + bytes(-len(raw) % 8))


def compare(before, after, names):
    original = INV["installed"](before, names)
    returned = INV["installed"](after, names)
    for name in sorted(names):
        require(image(original[name], False) == image(returned[name], True), "Changed signing input")


def rust_licenses():
    pins = json.loads((ROOT / "packaging/trial/archive-pins.json").read_bytes())["rust"]
    result = {}
    for folder in ("rust", "rust-desktop"):
        for package in tomllib.loads((ROOT / folder / "Cargo.lock").read_text("utf8"))["package"]:
            if not package.get("source"):
                require(package["name"].startswith("multi-backup-"), "Review local dependency")
                continue
            key = package["name"] + "-" + package["version"]
            row = pins[key]
            require(package["source"] == "registry+https://github.com/rust-lang/crates.io-index"
                    and package["checksum"] == row["sha256"] and row["declaration"].strip(),
                    "Unreviewed Rust dependency")
            result[key] = row["declaration"]
    return result


def inventory(root):
    desktop = INV["installed"](root / "dist-rust-win", INV["WIN_FILES"])
    expected = {"multi-backup-agent.exe", "age.exe", "age-keygen.exe", "AGENT-README.md",
                "Pillow-13.0.0.zip", "LICENSE", "LICENSE.age"}
    agent = INV["installed"](root / "dist-agent-windows", expected)
    rows = INV["describe"](desktop, INV["WIN_NOTICES"])
    INV["windows_pins"](rows)
    require(rows["opengl32.dll"]["sha256"] == MESA, "Unexpected Mesa DLL")
    obs = INV["OBS"]
    observed = obs["inspect"](desktop, "windows-x64", obs["pins"]())
    for name in ("age.exe", "age-keygen.exe", "LICENSE.age", "Pillow-13.0.0.zip"):
        require(agent[name] == desktop["bin/" + name], "Changed agent component")
    require(agent["LICENSE"] == desktop["LICENSE"], "Agent license mismatch")
    pins = json.loads((ROOT / "scripts/early/pillow.json").read_bytes())["windows-x64"]
    payload = agent["Pillow-13.0.0.zip"]
    require(digest(payload) == pins["zip"], "Unexpected wheel container")
    with zipfile.ZipFile(io.BytesIO(payload)) as outer:
        wheel = outer.read(pins["url"].rsplit("/", 1)[-1])
    require(digest(wheel) == pins["wheel"], "Unexpected wheel")
    with zipfile.ZipFile(io.BytesIO(wheel)) as inner:
        require(digest(inner.read("pillow-13.0.0.dist-info/licenses/LICENSE")) == PIL_LICENSE,
                "Unexpected Pillow license")
    return {"scope": "Windows input inventory only", "desktop": rows,
            "agent": INV["describe"](agent, {}), "observed": observed,
            "pillow_license_sha256": PIL_LICENSE, "rust_lock_declarations": rust_licenses()}


def reconcile(expected, packaged):
    for group, paths in (("desktop", ("MultiBackupRust.exe", "bin/multi-backup-native.exe")),
                         ("agent", ("multi-backup-agent.exe",))):
        for name in paths:
            raw = read(ROOT / "input-apps" / Path(name).name)
            require(expected[group][name] == {"sha256": digest(raw), "bytes": len(raw)}, "Input mismatch")
            signed = read(ROOT / "signed-apps" / Path(name).name)
            expected[group][name] = {"sha256": digest(signed), "bytes": len(signed)}
    require(expected == packaged, "Unexpected packaged component")


if __name__ == "__main__":
    operation, *paths = sys.argv[1:]
    if operation in ("inventory", "packaged"):
        current = inventory(ROOT)
        if operation == "packaged":
            reconcile(json.loads(read(ROOT / "evidence/windows-inputs.json")), current)
        with Path(paths[0]).open("x", encoding="utf8") as out:
            json.dump(current, out, sort_keys=True, indent=2)
    else:
        compare(Path(paths[0]), Path(paths[1]), {"apps": APPS, "setup": SETUPS}[operation])
