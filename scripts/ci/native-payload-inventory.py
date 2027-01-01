#!/usr/bin/env python3
"""Read the actual native trial payload. Never execute programs being inventoried."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import runpy
import stat
import struct
import subprocess
import sys
import tarfile
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[2]
MIB = 1024 * 1024
LIMIT = 128 * MIB
SCOPE = "Native trial files, notices and direct imports only"
OBS = runpy.run_path(str(ROOT / "scripts/ci/trial-components.py"))
WIN_HELPERS = runpy.run_path(str(ROOT / "scripts/ci/windows-helpers.py"))
WINDOWS_CONTEXT = {
    "upstream_helpers": WIN_HELPERS["ARCHIVES"],
    "git_lfs_source": {"version": "3.8.1", "release_asset_id": 666389255,
                       "archive_bytes": 5870805,
                       "archive_sha256": "5bb771c12b3dacc535e912d0270a010c209d4da2e63819c5918e3547c2defed9"},
    "portable_match": True, "excluded": ["Inno-generated uninstaller"],
    "external_prerequisites": ["Git for Git LFS", "host DLLs including the Visual C++ runtime"],
}
# The receipt collector runs without Cargo and checks the archive-derived
# values against these independently recorded hashes from lzma-sys 0.1.20.
XZ_INPUTS = {
    "crate": "lzma-sys-0.1.20",
    "crate_sha256": "5fda04ab3764e6cde78b9974eec4f779acaba7c4e84b36eca3cf77c581b85d27",
    "source": "XZ Utils 5.2.5",
    "input_sha256": {
        "build.rs": "052d600babd2f95d9549f2b846e6dcf1e39b1c15d4fa6a293797ce1c85199e24",
        "xz-5.2/COPYING": "bcb02973ef6e87ea73d331b3a80df7748407f17efdb784b61b47e0e610d3bb5c",
        "xz-5.2/src/liblzma/api/lzma/version.h": "a334c2e4d0f31e023f78e8582823166e342dfe3f661e28e0c549277aa2843592",
        "LICENSE-APACHE": "a60eea817514531668d7e00765731449fe14d059d3249e0bc93b36de45f759f2",
        "LICENSE-MIT": "69036b033e4bb951821964dbc3d9b1efe6913a6e36d9c1f206de4035a1a85cc4",
    },
}
PLATFORMS = {
    "ubuntu-amd64": "multi-backup-rust-rc-0.1.0~rc3.r654+ubuntu24.04-amd64.deb",
    "macos-arm64": "multi-backup-0.1.0-rc3-r654-macos-arm64.dmg",
    "macos-x86_64": "multi-backup-0.1.0-rc3-r654-macos-x86_64.dmg",
    "windows-x64": "multi-backup-rust-preview-windows-x64.exe",
}
NOTICES = {
    "LICENSE": "LICENSE",
    "THIRD-PARTY-NOTICES.txt": OBS["NOTICE"],
    "LICENSE.age": "packaging/linux/age-helper/LICENSE.age",
    "LICENSE.gh": "packaging/macos/LICENSE.gh",
    "LICENSE.git-lfs": "packaging/macos/LICENSE.git-lfs",
}
WIN_NOTICES = {("bin/" if name != "LICENSE" else "") + name: path for name, path in NOTICES.items()}
WIN_NOTICES["Mesa-LLVMpipe-NOTICE.txt"] = "packaging/windows/mesa-llvmpipe-notice.txt"

WIN_FILES = {"bin/Pillow-13.0.0.zip"} | set(WIN_NOTICES) | {
    "MultiBackupRust.exe", "opengl32.dll", "README.md", "README.IT.md",
    "bin/age.exe", "bin/age-keygen.exe", "bin/gh.exe", "bin/git-lfs.exe",
    "bin/multi-backup-native.exe",
}
MAC_NOTICES = {"Contents/Resources/licenses/" + k: v for k, v in NOTICES.items()}
MAC_BIN = "Contents/Resources/bin/"
MAC_PROGRAMS = {"Contents/MacOS/Multi Backup"} | {
    MAC_BIN + f for f in ("multi-backup-native", "multi-backup-biometric", "age", "age-keygen", "gh", "git-lfs")
}

MAC_FILES = {"Contents/Resources/Pillow-13.0.0.zip"} | set(MAC_NOTICES) | MAC_PROGRAMS | {
    "Contents/Info.plist", "Contents/_CodeSignature/CodeResources", "Contents/Resources/MultiBackup.icns",
}
DEB_NOTICES = {"usr/share/doc/multi-backup-rust-rc/copyright": "LICENSE",
               "usr/share/doc/multi-backup-rust-rc/THIRD-PARTY-NOTICES.txt": OBS["NOTICE"]}

DEB_FILES = {"usr/share/multi-backup-rust-rc/offline/Pillow-13.0.0.zip"} | set(DEB_NOTICES) | {
    "usr/bin/multi-backup-agent", "usr/bin/multi-backup-native", "usr/bin/multi-backup-rust",
    "usr/share/applications/multi-backup-rust.desktop", "usr/share/icons/hicolor/256x256/apps/multi-backup-rust.png",
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def ordinary(path, directory=False):
    info = path.lstat()
    require((stat.S_ISDIR if directory else stat.S_ISREG)(info.st_mode)
            and not getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT,
            "Unexpected entry type")
    return info


def read(path, limit=LIMIT):
    before = ordinary(path)
    require(0 < before.st_size <= limit, "Unexpected file size")
    with path.open("rb") as stream:
        require(os.path.samestat(before, os.fstat(stream.fileno())), "File replaced")
        data = stream.read(before.st_size + 1)
        after = os.fstat(stream.fileno())
    require(len(data) == before.st_size == after.st_size and before.st_mtime_ns == after.st_mtime_ns,
            "File changed during inventory")
    return data


def installed(folder, expected, allow_uninstaller=False):
    files = {}
    generated = {"unins000.dat", "unins000.exe"} if allow_uninstaller else set()
    canonical = {key.lower(): key for key in expected | generated | {"bin"}} if allow_uninstaller else {}
    seen = set()

    def visit(path, prefix):
        ordinary(path, directory=True)
        for child in path.iterdir():
            name = prefix + child.name
            key = canonical.get(name.lower(), name)
            require(key not in seen, "Duplicate installed path")
            seen.add(key)
            if key in generated:
                ordinary(child)
            elif key in expected:
                files[key] = read(child)
            else:
                require(any(f.startswith(key + "/") for f in expected), "Unexpected installed path")
                visit(child, key + "/")

    visit(folder, "")
    require(files.keys() == expected, "Incomplete installed payload")
    return files


def describe(files, notices):
    results = {}
    for name, data in sorted(files.items()):
        row = {"bytes": len(data), "sha256": digest(data)}
        if name in notices:
            source = notices[name]
            require(data == read(ROOT / source), "License or notice differs from the checkout")
            row["notice_source"] = source
        results[name] = row
    return results


def pe_imports(data):
    """Collect normal PE32+ imports, including the Go import table missed by some objdump versions."""
    def field(offset, fmt="I"):
        require(0 <= offset <= len(data) - struct.calcsize("<" + fmt), "Truncated PE")
        return struct.unpack_from("<" + fmt, data, offset)[0]

    base = field(60)
    opt = base + 24
    require(data[:2] == b"MZ" and data[base:base + 4] == b"PE\0\0" and field(base + 4, "H") == 0x8664
            and field(opt, "H") == 0x20B and field(opt + 108) >= 2, "Expected x64 PE")
    count, size = field(base + 6, "H"), field(base + 20, "H")
    start = opt + size
    require(1 <= count <= 96 and size >= 128 and start + 40 * count <= len(data), "Invalid PE sections")
    sections = [struct.unpack_from("<III", data, start + 40 * i + 12) for i in range(count)]

    def locate(addr, length):
        matches = [(p + addr - a, p + r) for a, r, p in sections
                   if a <= addr and addr + length <= a + r and p + r <= len(data)]
        require(len(matches) == 1, "Unmapped or ambiguous PE offset")
        return matches[0]

    table, length = field(opt + 120), field(opt + 124)
    require(table and 20 <= length <= MIB, "Missing or excessive PE import directory")
    names = set()
    for i in range(min(length // 20, 4096)):
        pos, _ = locate(table + 20 * i, 20)
        if data[pos:pos + 20] == bytes(20):
            require(names, "Empty PE imports")
            return sorted(names)
        off, end = locate(field(pos + 12), 1)
        name = data[off:data.index(b"\0", off, min(end, off + 256))].decode("ascii").lower()
        require(re.fullmatch(r"[a-z0-9._+-]+\.dll", name), "Unexpected DLL name")
        names.add(name)
    raise ValueError("Unterminated PE imports")


def windows_pins(rows):
    for name, (size, sha) in WIN_HELPERS["PROGRAMS"].items():
        item = rows["bin/" + name]
        require(item["bytes"] == size and item["sha256"] == sha, "Changed Windows helper")


def windows(folder, portable):
    files = installed(folder, WIN_FILES, allow_uninstaller=True)
    canonical = {key.lower(): key for key in WIN_FILES | {"bin/"}}
    with zipfile.ZipFile(io.BytesIO(portable)) as z:
        seen = set()
        for item in z.infolist():
            name = canonical.get(item.filename.lower())
            require(name and name not in seen and item.filename == item.orig_filename, "Ambiguous Windows entry")
            seen.add(name)
            if name == "bin/" and item.is_dir() and not item.file_size:
                continue
            require(name in files and item.file_size == len(files[name])
                    and stat.S_IFMT(item.external_attr >> 16) in (0, stat.S_IFREG),
                    "Unexpected ZIP entry")
            require(z.read(item) == files[name], "Installed payload differs from portable ZIP")
        require(seen - {"bin/"} == WIN_FILES, "Incomplete Windows companion")
    rows = describe(files, WIN_NOTICES)
    for name, data in files.items():
        if name.endswith((".dll", ".exe")):
            rows[name]["imports"] = pe_imports(data)
    lfs = files["bin/git-lfs.exe"]
    require(b"\xff Go buildinf:" in lfs and b"github.com/git-lfs/git-lfs" in lfs,
            "Expected the Git LFS Go binary")
    windows_pins(rows)
    return {"files": rows, "observed": OBS["inspect"](files, "windows-x64", OBS["pins"]()), **WINDOWS_CONTEXT}


def static_xz(cache):
    # Identify the exact source archive selected by the macOS static build.
    version, pin = XZ_INPUTS["crate"], XZ_INPUTS["crate_sha256"]
    for project in ("rust", "rust-desktop"):
        lock = read(ROOT / project / "Cargo.lock").decode()
        matches = [p for p in lock.split("[[package]]") if 'name = "lzma-sys"' in p]
        require(len(matches) == 1 and 'version = "0.1.20"' in matches[0]
                and 'checksum = "' + pin + '"' in matches[0], "Review the new XZ inputs")
    archives = sorted(cache.glob("*/" + version + ".crate"))
    require(len(archives) == 1, "Missing or ambiguous lzma-sys source")
    raw = read(archives[0], 16 * MIB)
    require(digest(raw) == pin, "XZ archive differs from the lockfile")
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tar:
        inputs = {n: digest(tar.extractfile(version + "/" + n).read()) for n in XZ_INPUTS["input_sha256"]}
    require(inputs == XZ_INPUTS["input_sha256"], "Unexpected liblzma inputs")
    return {**XZ_INPUTS, "input_sha256": inputs}


def macos(folder, arch):
    helper = runpy.run_path(str(ROOT / "scripts/ci/stage-macos-helpers.py"))
    files = installed(folder, MAC_FILES)
    rows = describe(files, MAC_NOTICES)
    for name in MAC_PROGRAMS:
        minimum, names = helper["native_imports"](io.BytesIO(files[name]), arch)
        rows[name]["imports"] = sorted(names)
        rows[name]["minimum_os"] = f"{minimum >> 16}.{minimum >> 8 & 255}.{minimum & 255}"
    cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")).expanduser() / "registry/cache"
    return {"files": rows, "observed": OBS["inspect"](files, "macos-" + arch, OBS["pins"]()),
            "static_source": static_xz(cache),
            "upstream_archive_sha256": {k: v[1] for k, v in helper["PINS"][arch].items()}}


def deb_files(stream):
    files = {}
    with tarfile.open(fileobj=stream, mode="r|") as archive:
        for member in archive:
            name = member.name.removeprefix("./")
            if member.isdir() and (name in {"", "."} or any(p.startswith(name + "/") for p in DEB_FILES)):
                continue
            require(name in DEB_FILES and name not in files and member.isfile()
                    and 0 < member.size <= LIMIT, "Unexpected DEB member")
            files[name] = archive.extractfile(member).read()
            require(len(files[name]) == member.size, "Truncated DEB member")
    require(files.keys() == DEB_FILES, "Missing DEB payload")
    return files


def ubuntu(package):
    with subprocess.Popen(["/usr/bin/dpkg-deb", "--fsys-tarfile", str(package.absolute())],
                          stdout=subprocess.PIPE) as process:
        files = deb_files(process.stdout)
        # Consume the end-of-tar padding before waiting for the producer.
        require(not process.stdout.read(MIB).strip(b"\0"), "Trailing DEB data")
        require(process.wait(timeout=30) == 0, "Failed to decode DEB")
    rows = describe(files, DEB_NOTICES)
    for name, data in files.items():
        if not name.startswith("usr/bin/"):
            continue
        require(data.startswith(b"\x7fELF\x02\x01") and data[18:20] == b"\x3e\0", "Expected amd64 ELF")
        with tempfile.NamedTemporaryFile() as f:
            f.write(data)
            f.flush()
            dynamic = subprocess.check_output(["/usr/bin/readelf", "-dW", f.name],
                                              text=True, env={"LC_ALL": "C"}, timeout=30)
        names = re.findall(r"\(NEEDED\).*?\[([^\]]+)\]", dynamic)
        require(names and all(re.fullmatch(r"[a-zA-Z0-9_.+-]+", n) for n in names), "Unexpected shared library")
        rows[name]["imports"] = sorted(names)
    depends = subprocess.check_output(["/usr/bin/dpkg-deb", "--field", str(package.absolute()), "Depends"],
                                      text=True, timeout=30).strip()
    require(depends and len(depends) <= 4096 and depends.isprintable(), "Invalid DEB requirements")
    return {"files": rows, "observed": OBS["inspect"](files, "ubuntu-amd64", OBS["pins"]()), "depends": depends}


def source_inputs(platform, commit):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, timeout=20, text=True).strip()

    require(re.fullmatch("[0-9a-f]{40}", commit) and git("rev-parse", "HEAD") == commit, "Wrong Git commit")
    inputs = {"scripts/ci/native-payload-inventory.py", ".github/workflows/native-installers-r217.yml",
              "rust/Cargo.lock", "rust-desktop/Cargo.lock", "LICENSE", OBS["TABLE"], OBS["NOTICE"],
              "scripts/ci/trial-components.py"}
    if platform.startswith("macos"):
        inputs.update(NOTICES.values())
        inputs.update(["scripts/ci/stage-macos-helpers.py", "scripts/package-rust-macos-preview.sh",
                       "scripts/ci/build-native-dmg.sh", "scripts/ci/test-native-dmg.sh",
                       ".github/workflows/cluster-vault-native.yml", ".github/workflows/rc-preflight-r218.yml"])
    elif platform == "windows-x64":
        inputs.update(WIN_NOTICES.values())
        inputs.update(["packaging/windows/product.rc", "packaging/windows/privacy.txt",
                       "scripts/ci/windows-version.ps1", "packaging/windows/rust-native-preview.iss", "scripts/package-rust-windows-preview.ps1",
                       "scripts/ci/windows-helpers.py", "scripts/ci/run-installed-cli-qualification.py"])
    else:
        inputs.add("scripts/ci/package-ubuntu24-r217.sh")
    git("diff", "--exit-code", "--name-only", "HEAD", "--", *sorted(inputs))
    blobs = git("rev-parse", *(commit + ":" + path for path in sorted(inputs))).splitlines()
    require(len(blobs) == len(inputs) and all(re.fullmatch("[0-9a-f]{40}", b) for b in blobs),
            "Missing build inputs")
    return dict(zip(sorted(inputs), blobs))


def inventory(args, env):
    run, attempt, commit = env["GITHUB_RUN_ID"], env["GITHUB_RUN_ATTEMPT"], env["GITHUB_SHA"]
    require(all(re.fullmatch("[1-9][0-9]*", v) for v in (run, attempt)), "Unexpected run identity")
    platform = args.platform
    require(args.package.name == PLATFORMS[platform], "Wrong package name")
    require(bool(args.portable) == (platform == "windows-x64")
            and bool(args.installed) == (platform != "ubuntu-amd64"), "Wrong inventory arguments")
    inputs = source_inputs(platform, commit)
    hashes = {args.package.name: digest(read(args.package))}
    if platform.startswith("macos"):
        payload = macos(args.installed, platform.split("-", 1)[1])
    elif platform == "windows-x64":
        require(args.portable.name == args.package.with_suffix(".zip").name, "Wrong ZIP name")
        portable = read(args.portable)
        hashes[args.portable.name] = digest(portable)
        payload = windows(args.installed, portable)
        require(hashes[args.portable.name] == digest(read(args.portable)), "ZIP changed")
    else:
        payload = ubuntu(args.package)
    require(hashes[args.package.name] == digest(read(args.package)), "Package changed")
    return {"schema": 1, "scope": SCOPE,
            "production_qualified": False, "source_commit": commit, "run_id": run, "run_attempt": attempt,
            "platform": platform, "git_blobs": inputs, "artifacts": hashes, **payload}


def validate_files(files, platform):
    mac = platform.startswith("macos")
    windows_host = platform == "windows-x64"
    if mac:
        expected, notices, programs = MAC_FILES, MAC_NOTICES, MAC_PROGRAMS
    elif windows_host:
        expected, notices = WIN_FILES, WIN_NOTICES
        programs = {name for name in expected if name.endswith((".dll", ".exe"))}
    else:
        expected, notices = DEB_FILES, DEB_NOTICES
        programs = {name for name in expected if name.startswith("usr/bin/")}
    require(type(files) is dict and files.keys() == expected, "Wrong payload file set")
    for name, row in files.items():
        keys = {"sha256", "bytes"}
        require(type(row) is dict and type(row.get("bytes")) is int and 0 < row["bytes"] <= LIMIT
                and re.fullmatch("[0-9a-f]{64}", row["sha256"]), "Invalid file metadata")
        if name.endswith("/Pillow-13.0.0.zip"):
            pins = json.loads((ROOT / "scripts/early/pillow.json").read_bytes())
            key = "linux-amd64" if platform == "ubuntu-amd64" else platform
            require(row["sha256"] == pins[key]["zip"], "Incorrect offline Pillow wheel")
        if name in notices:
            keys.add("notice_source")
            # Windows checkout may use CRLF. Compare exact byte counts and
            # SHA-256 for the two possible checkout encodings of these texts.
            raw = read(ROOT / notices[name]).replace(b"\r\n", b"\n")
            variants = [raw, raw.replace(b"\n", b"\r\n")] if windows_host else [raw]
            require(row["notice_source"] == notices[name] and
                    any(len(v) == row["bytes"] and digest(v) == row["sha256"] for v in variants),
                    "Unmatched notice content")
        if name in programs:
            keys.add("imports")
            imports = row["imports"]
            require(type(imports) is list and 0 < len(imports) <= 4096 and imports == sorted(imports)
                    and all(type(n) is str and n.isprintable() for n in imports), "Missing native imports")
            if mac:
                keys.add("minimum_os")
                version = row["minimum_os"]
                require(re.fullmatch(r"[1-9][0-9]?\.[0-9]{1,3}\.[0-9]{1,3}", version)
                        and tuple(map(int, version.split("."))) <= (13, 0, 0)
                        and all(n.startswith(("/usr/lib/", "/System/Library/")) and
                                all(p not in ("", ".", "..") for p in n.split("/")[1:]) for n in imports),
                        "Unexpected macOS runtime")
            else:
                pattern = r"[a-z0-9._+-]+\.dll" if windows_host else r"[a-zA-Z0-9_.+-]+"
                require(all(re.fullmatch(pattern, n) for n in imports), "Unexpected native dependency")
        require(row.keys() == keys, "Unexpected file metadata")
    return len(programs), len(notices)


def validate_reports(reports, manifest):
    """Reconcile the four job receipts with the independently verified trial manifest."""
    try:
        commit, run, attempt = (manifest[k] for k in ("source_sha", "run_id", "run_attempt"))
        require(manifest["channel"] == "technical-rc-unsigned" and manifest["production_qualified"] is False
                and manifest["release_authorized"] is False and re.fullmatch("[0-9a-f]{40}", commit)
                and all(re.fullmatch("[1-9][0-9]*", v) for v in (run, attempt)), "Invalid trial identity")
        artifacts = {a["name"]: a["sha256"] for a in manifest["assets"]}
        require(len(artifacts) == len(manifest["assets"]) and
                all(re.fullmatch("[0-9a-f]{64}", h) for h in artifacts.values()), "Invalid asset inventory")
        require(type(reports) is dict and reports.keys() == PLATFORMS.keys(), "Incomplete platform evidence")
        counts = dict(platforms=len(reports), assets=0, files=0, native_files=0, notices=0)
        helper = runpy.run_path(str(ROOT / "scripts/ci/stage-macos-helpers.py"))
        for platform, filename in PLATFORMS.items():
            report = reports[platform]
            assets = {filename: artifacts[filename]}
            if platform == "windows-x64":
                companion = Path(filename).with_suffix(".zip").name
                assets[companion] = artifacts[companion]
                extra = WINDOWS_CONTEXT
                windows_pins(report["files"])
            elif platform.startswith("macos"):
                arch = platform.split("-", 1)[1]
                pins = {k: v[1] for k, v in helper["PINS"][arch].items()}
                extra = {"static_source": XZ_INPUTS, "upstream_archive_sha256": pins}
            else:
                depends = report["depends"]
                require(type(depends) is str and 0 < len(depends) <= 4096 and depends.isprintable(),
                        "Invalid DEB requirements")
                extra = {"depends": depends}
            metadata = dict(schema=1, scope=SCOPE, production_qualified=False, source_commit=commit,
                            run_id=run, run_attempt=attempt, platform=platform, artifacts=assets,
                            git_blobs=source_inputs(platform, commit),
                            observed=OBS["expected_observations"](platform), **extra)
            require(type(report) is dict and report.keys() == metadata.keys() | {"files"}
                    and type(report["schema"]) is int and report["production_qualified"] is False
                    and (platform != "windows-x64" or report["portable_match"] is True)
                    and all(report[key] == value for key, value in metadata.items()), "Mismatched installer receipt")
            native, notices = validate_files(report["files"], platform)
            counts["assets"] += len(assets)
            counts["files"] += len(report["files"])
            counts["native_files"] += native
            counts["notices"] += notices
        return counts
    except (KeyError, TypeError, OSError, subprocess.SubprocessError) as exc:
        raise ValueError("Missing or malformed native evidence") from exc


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--platform", required=True, choices=sorted(PLATFORMS))
    for arg in ("package", "out", "portable", "installed"):
        parser.add_argument("--" + arg, type=Path, required=arg in {"package", "out"})
    args = parser.parse_args()
    try:
        report = inventory(args, os.environ)
        with args.out.open("x", encoding="utf-8") as target:
            json.dump(report, target, indent=2, sort_keys=True)
            target.write("\n")
    except (OSError, KeyError, ValueError, struct.error, subprocess.SubprocessError,
            tarfile.TarError, zipfile.BadZipFile):
        print("DENIED native trial payload inventory", file=sys.stderr)
        return 1
    print("PASS native trial inventory", args.platform, len(report["files"]), "files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
