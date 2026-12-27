#!/usr/bin/env python3
"""Stage four native tools from pinned official release archives in disposable CI."""
import argparse
import hashlib
import io
import os
from pathlib import Path
import platform
import plistlib
import shutil
import stat
import struct
import subprocess
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]
KEY = ROOT / "packaging/linux/age-helper/age-sigsum-key.pub"
KEY_HASH = "ca60c0504ac65cc43ef180a34579ce6ed8f909b9136afef0ca42c88280f42cdc"
MAX_BINARY = 96 * 1024 * 1024
# Official GitHub release IDs 464878894 (age), 468519089 (cli), 420940071 (git-lfs).
PINS = {
    "arm64": {
        "age": (18128277, "4df1e454ac5385da12332df159e74c1c834cd59aac80dc084d0dcac3a9ce4876"),
        "proof": (1996, "c77a6a002b19c3858e1cd92358583823435c6992e2b9c6fe4179ab1edf51e917"),
        "gh": (14264707, "629e8b6ea3d0e915091e65ef6477515c839885eba7c188383dc8773702c746d1"),
        "git-lfs": (5559976, "0ba10e897e0496412cd86eacaed4ed554c97ddc29bc5c709d28faa5eaaa2222c"),
    },
    "x86_64": {
        "age": (19402088, "1e85787809b37cd1917f67029f47f47ee9c9940545beb1f60e08ee5feac3fade"),
        "proof": (1996, "a434142dc9691ae604531e56bb00fb13d6abe86ff08dd69175856077a2d98ff6"),
        "gh": (15877883, "58e9120d5a62718d5e9f467478e58177fe27a5764c421181742bcd10d961a5ba"),
        "git-lfs": (6202683, "4292b3518e717e53c20a6c2c0696e2069a21e97500ad14b80b06bd52de8f3b72"),
    },
}


def sources(arch):
    cpu = {"x86_64": "amd64", "arm64": "arm64"}[arch]
    age = f"FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-darwin-{cpu}.tar.gz"
    cli = f"gh_2.106.1_macOS_{cpu}"
    return {
        "age": (age, None),
        "proof": (age + ".proof", None),
        "gh": (f"cli/cli/releases/download/v2.106.1/{cli}.zip", f"{cli}/bin/gh"),
        "git-lfs": (f"git-lfs/git-lfs/releases/download/v3.8.1/git-lfs-darwin-{cpu}-v3.8.1.zip",
                    "git-lfs-3.8.1/git-lfs"),
    }


def download(asset, pin, dest):
    size, digest = pin
    subprocess.run(["/usr/bin/curl", "--disable", "--fail", "--silent", "--show-error",
                    "--location", "--proto", "=https", "--proto-redir", "=https",
                    "--max-time", "120", "--retry", "2", "--max-filesize", str(size),
                    "--output", str(dest), "https://github.com/" + asset], check=True)
    metadata = dest.lstat()
    if not stat.S_ISREG(metadata.st_mode) or metadata.st_size != size:
        raise ValueError("Unexpected release file type or length")
    data = dest.read_bytes()
    if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("Release asset digest mismatch")
    return data


def verify_age(archive, proof, verifier, work):
    if (not verifier.is_absolute() or verifier.name != "sigsum-verify"
            or not stat.S_ISREG(verifier.lstat().st_mode)):
        raise ValueError("Expected private Sigsum verifier")
    if hashlib.sha256(KEY.read_bytes()).hexdigest() != KEY_HASH:
        raise ValueError("Unexpected upstream age public keys")
    build = subprocess.check_output(["go", "version", "-m", str(verifier)], text=True)
    rows = [line.split() for line in build.splitlines()]
    modules = [r for r in rows if r[:1] == ["mod"]]
    if (len(modules) != 1 or len(modules[0]) != 4
            or modules[0][:3] != ["mod", "sigsum.org/sigsum-go", "v0.13.1"]
            or not modules[0][3].startswith("h1:")
            or [r for r in rows if r[:1] == ["path"]] != [["path", "sigsum.org/sigsum-go/cmd/sigsum-verify"]]
            or any(r[:1] == ["=>"] for r in rows)):
        raise ValueError("Unexpected Sigsum verifier build")
    proof_path = work / "verified-input.proof"
    with proof_path.open("xb") as out:
        out.write(proof)
    subprocess.run([str(verifier), "-k", str(KEY), "-P", "sigsum-generic-2025-1",
                    str(proof_path)], input=archive, check=True)


def read_exact(stream, size):
    if not 0 < size <= MAX_BINARY:
        raise ValueError("Unexpected executable size")
    data = stream.read(size + 1)
    if len(data) != size:
        raise ValueError("Truncated or oversized executable")
    return data


def zip_tool(data, member):
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        matches = [z for z in archive.infolist() if z.filename == member]
        if len(matches) != 1:
            raise ValueError("Expected exactly one pinned ZIP member")
        z = matches[0]
        if z.is_dir() or stat.S_IFMT(z.external_attr >> 16) not in (0, stat.S_IFREG):
            raise ValueError("Refusing special ZIP member")
        with archive.open(z) as stream:
            return read_exact(stream, z.file_size)


def age_tools(data):
    tools = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for member in archive:
            if member.name not in ("age/age", "age/age-keygen"):
                continue
            name = member.name.split("/")[1]
            if not member.isfile() or name in tools:
                raise ValueError("Ambiguous age archive member")
            with archive.extractfile(member) as stream:
                tools[name] = read_exact(stream, member.size)
    if set(tools) != {"age", "age-keygen"}:
        raise ValueError("Incomplete age archive")
    return tools


def probe(folder, arch):
    for name in ("age", "age-keygen", "gh", "git-lfs"):
        binary = folder / name
        if not stat.S_ISREG(binary.lstat().st_mode):
            raise ValueError("Invalid helper type")
        actual = subprocess.check_output(["/usr/bin/lipo", "-archs", str(binary)], text=True).split()
        if actual != [arch]:
            raise ValueError("Unexpected native architecture for " + name)
        with tempfile.TemporaryDirectory() as home:
            version = subprocess.check_output(
                [str(binary), "--version"], text=True, timeout=20,
                env={"PATH": "/usr/bin:/bin", "HOME": home, "GH_NO_UPDATE_NOTIFIER": "1",
                     "GIT_CONFIG_NOSYSTEM": "1"}).strip().split()
        if name.startswith("age"):
            ok = version == ["v1.4.0"]
        elif name == "gh":
            ok = version[:3] == ["gh", "version", "2.106.1"]
        else:
            ok = version[:1] == ["git-lfs/3.8.1"]
        if not ok:
            raise ValueError("Unexpected helper version for " + name)
        print("PASS native helper", name, arch, hashlib.sha256(binary.read_bytes()).hexdigest())


def stage(work, arch, verifier):
    assets = sources(arch)
    raw = {name: download(asset, PINS[arch][name], work / (name + ".download"))
           for name, (asset, _) in assets.items()}
    verify_age(raw["age"], raw["proof"], verifier, work)
    tools = age_tools(raw["age"])
    for name in ("gh", "git-lfs"):
        tools[name] = zip_tool(raw[name], assets[name][1])
    target = work / "bin"
    target.mkdir(mode=0o700)
    try:
        # Only constant output names, never archive-supplied paths.
        for name, data in tools.items():
            path = target / name
            with path.open("xb") as out:
                out.write(data)
            path.chmod(0o700)
        probe(target, arch)
    except Exception:
        shutil.rmtree(target)
        raise


def native_imports(stream, arch):
    """Check thin macOS MH_EXECUTE load commands without running the binary."""
    header = stream.read(32)
    if len(header) != 32:
        raise ValueError("Missing Mach-O header")
    magic, cpu, _, kind, count, size, _, _ = struct.unpack("<8I", header)
    if (magic != 0xFEEDFACF or cpu != {"arm64": 0x100000C, "x86_64": 0x1000007}[arch]
            or kind != 2 or not 1 <= count <= 4096 or not 8 * count <= size <= 4 * 1024 * 1024):
        raise ValueError("Unexpected native executable or architecture")
    commands = stream.read(size)
    if len(commands) != size:
        raise ValueError("Truncated load commands")
    offset = 0
    targets, imports = [], []
    for _ in range(count):
        if offset + 8 > size:
            raise ValueError("Missing load command")
        cmd, length = struct.unpack_from("<II", commands, offset)
        if length < 8 or length % 8 or offset + length > size:
            raise ValueError("Invalid load command size")
        entry = commands[offset:offset + length]
        offset += length
        if cmd == 0x32:  # LC_BUILD_VERSION
            if length < 24 or struct.unpack_from("<I", entry, 8)[0] != 1:
                raise ValueError("Expected macOS build")
            targets.append(struct.unpack_from("<I", entry, 12)[0])
        elif cmd == 0x24 and length == 16:  # LC_VERSION_MIN_MACOSX
            targets.append(struct.unpack_from("<I", entry, 8)[0])
        elif cmd in (0x24, 0x25, 0x2F, 0x30):
            raise ValueError("Invalid or foreign deployment target")
        elif cmd in (0xC, 0x80000018, 0x8000001F, 0x20, 0x80000023):
            # Direct, weak, re-exported, lazy and upward dylib imports.
            if length < 24:
                raise ValueError("Incomplete library command")
            start = struct.unpack_from("<I", entry, 8)[0]
            if not 24 <= start < length or b"\0" not in entry[start:]:
                raise ValueError("Missing library name")
            name = entry[start:].split(b"\0", 1)[0].decode("utf-8")
            if (not name.startswith(("/usr/lib/", "/System/Library/"))
                    or any(p in ("", ".", "..") for p in name.split("/")[1:])):
                raise ValueError("Non-system macOS dependency")
            imports.append(name)
    if offset != size or len(targets) != 1 or not 0 < targets[0] <= (13 << 16) or not imports:
        raise ValueError("Missing imports or unsupported macOS minimum")
    return targets[0], imports


def verify_bundle(app, arch):
    contents = app / "Contents"
    helpers = contents / "Resources/bin"
    for folder in (app, contents, contents / "MacOS", contents / "Resources", helpers):
        if not stat.S_ISDIR(folder.lstat().st_mode):
            raise ValueError("Invalid application directory")
    info = contents / "Info.plist"
    if not stat.S_ISREG(info.lstat().st_mode) or info.stat().st_size > 65536:
        raise ValueError("Invalid application metadata")
    metadata = plistlib.loads(info.read_bytes())
    if metadata.get("LSMinimumSystemVersion") != "13.0" or metadata.get("CFBundleExecutable") != "Multi Backup":
        raise ValueError("Unexpected macOS metadata")
    expected = {"age", "age-keygen", "gh", "git-lfs", "multi-backup-biometric", "multi-backup-native"}
    gui = contents / "MacOS/Multi Backup"
    if set(gui.parent.iterdir()) != {gui} or {p.name for p in helpers.iterdir()} != expected:
        raise ValueError("Unexpected executable set")
    for binary in [gui, *(helpers / name for name in sorted(expected))]:
        mode = binary.lstat().st_mode
        if not stat.S_ISREG(mode) or not mode & 0o111:
            raise ValueError("Expected native executable")
        with binary.open("rb") as stream:
            version, imports = native_imports(stream, arch)
        print("PASS macOS imports", arch, binary.name, "minimum", version >> 16,
              (version >> 8) & 255, version & 255, "system libraries", len(imports))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", choices=sorted(PINS), required=True)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--work", type=Path)
    mode.add_argument("--installed", type=Path)
    mode.add_argument("--bundle", type=Path)
    args = parser.parse_args()
    if platform.system() != "Darwin" or platform.machine() != args.arch:
        raise ValueError("Native macOS runner required")
    if args.bundle:
        verify_bundle(args.bundle, args.arch)
        return
    if args.installed:
        verify_bundle(args.installed.parents[2], args.arch)
        probe(args.installed, args.arch)
        return
    work = args.work
    metadata = work.lstat()
    if not stat.S_ISDIR(metadata.st_mode) or metadata.st_uid != os.getuid() or metadata.st_mode & 0o077:
        raise ValueError("Private staging directory required")
    stage(work, args.arch, work / "gobin/sigsum-verify")


if __name__ == "__main__":
    main()
