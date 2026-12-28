"""Reconcile local crate and wheel archives with locked inputs, without installing them."""
import argparse
import hashlib
import io
import json
import re
import runpy
import subprocess
import tarfile
import zipfile
from email.parser import BytesParser
from pathlib import Path

import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MIB = 1024 * 1024
NOTICE = re.compile(r"(?:LICENSE|LICENCE|COPYING|COPYRIGHT|NOTICE|UNLICENSE)(?:[._ -].*)?", re.I)


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read(path, size=128 * MIB):
    require(not path.is_symlink() and path.is_file() and 0 < path.stat().st_size <= size,
            "Missing or unbounded component")
    with path.open("rb") as stream:
        data = stream.read(size + 1)
    require(0 < len(data) <= size, "Changed component size")
    return data


def record(files, name, size, stream):
    require(name not in files and 0 < size <= 4 * MIB and name.isprintable()
            and len(name) <= 512 and "\\" not in name
            and not {"", ".", ".."}.intersection(name.split("/")), "Unexpected notice or manifest")
    data = stream.read(size + 1)
    require(len(data) == size, "Truncated component")
    files[name] = data


def summary(license_text, files):
    require(license_text is None or (isinstance(license_text, str) and license_text.isprintable()
                                    and 0 < len(license_text) <= 512), "Unexpected license metadata")
    return {"declaration": license_text, "notices": {k: digest(v) for k, v in sorted(files.items())}}


def crate(data, name, version, expected):
    require(digest(data) == expected, "Crate checksum mismatch")
    prefix = f"{name}-{version}/"
    files = {}
    total = 0
    with tarfile.open(fileobj=io.BytesIO(data), mode="r|gz") as archive:
        for i, member in enumerate(archive):
            total += member.size
            require(i < 100000 and 0 <= member.size and total <= 512 * MIB
                    and member.name.startswith(prefix), "Unexpected crate layout")
            rel = member.name[len(prefix):]
            if rel == "Cargo.toml" or NOTICE.fullmatch(rel.split("/")[-1]):
                if member.isdir():
                    continue
                require(member.isfile(), "Linked component metadata")
                with archive.extractfile(member) as stream:
                    record(files, rel, member.size, stream)
    require("Cargo.toml" in files, "Missing manifest")
    meta = tomllib.loads(files.pop("Cargo.toml").decode("utf-8"))["package"]
    require((meta["name"], meta["version"]) == (name, version), "Wrong crate")
    return summary(meta.get("license"), files)


def wheel(data, name, version, expected):
    require(digest(data) == expected, "Wheel checksum mismatch")
    files = {}
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        require(len(archive.infolist()) <= 50000, "Unbounded wheel")
        for item in archive.infolist():
            path = item.orig_filename
            if re.fullmatch(r"[^/]+\.dist-info/METADATA", path) or NOTICE.fullmatch(path.split("/")[-1]):
                require(item.filename == path and not item.is_dir(), "Bad wheel metadata")
                with archive.open(item) as stream:
                    record(files, path, item.file_size, stream)
    headers = [k for k in files if k.endswith(".dist-info/METADATA")]
    require(len(headers) == 1, "Ambiguous wheel metadata")
    meta = BytesParser().parsebytes(files.pop(headers[0]), headersonly=True)
    require(len(meta.get_all("Name", [])) == 1 and len(meta.get_all("Version", [])) == 1
            and re.sub(r"[-_.]+", "-", meta["Name"]).lower() == name
            and meta["Version"] == version, "Wrong Python distribution")
    declaration = meta.get("License-Expression")
    if not declaration:
        # Legacy fields often contain full text. Preserve only a short label.
        labels = [v for v in meta.get_all("Classifier", []) if v.startswith("License ::")]
        legacy = str(meta.get("License", ""))
        declaration = " | ".join(labels) or (legacy if len(legacy) <= 64 and legacy.isprintable() else None)
    return summary(declaration, files)


def inventory(cache, wheels, identity):
    require(cache.is_dir() and not cache.is_symlink(), "Invalid cache")
    tools = runpy.run_path(str(HERE / "python-wheel-inventory.py"))
    tools["validate"](wheels, identity)
    commit = identity["source_commit"]
    require(re.fullmatch(r"[a-f0-9]{40}", commit), "Unexpected source revision")
    paths = [*tools["MANIFESTS"], "rust/Cargo.lock", "rust-desktop/Cargo.lock", "rust-server/Cargo.lock"]
    for path in paths:
        original = subprocess.check_output(["git", "show", commit + ":" + path], cwd=ROOT, timeout=15)
        require(original == read(ROOT / path), "Changed dependency input")
    locks = runpy.run_path(str(HERE / "locked-component-inventory.py"))["inventory"](ROOT)
    rust, python = {}, {}
    for component in locks["components"]:
        for row in component["packages"]:
            if row["source_kind"] == "workspace-or-path":
                continue
            require(row["source_kind"] == "registry", "Unexpected non-registry package")
            name, version, pin = row["name"], row["version"], row["checksum_or_commit"]
            key = name + "-" + version
            if key not in rust:
                raw = read(cache / (key + ".crate"))
                rust[key] = dict(crate(raw, name, version, pin), sha256=pin, users=[])
            require(rust[key]["sha256"] == pin, "Conflicting lockfile pin")
            rust[key]["users"].append(component["component"])
    expected = {p["sha256"]: n for n, p in wheels["wheels"].items()}
    require(len(expected) == len(wheels["wheels"]), "Reused wheel")
    for path in sorted(cache.glob("*.whl")):
        raw = read(path)
        pin = digest(raw)
        require(pin in expected, "Unmatched or duplicate wheel")
        name = expected.pop(pin)
        version = wheels["wheels"][name]["version"]
        python[name] = dict(wheel(raw, name, version, pin), version=version, sha256=pin)
    require(not expected, "Missing wheel")
    return dict(identity, scope="locked_sources_and_resolved_linux_wheels", schema=1,
                release_authorized=False, rust=rust, python=python,
                missing_notices={k: sorted(n for n, v in group.items() if not v["notices"])
                                 for k, group in (("rust", rust), ("python", python))})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("cache", "wheels", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    for key in ("source-commit", "run-id", "run-attempt"):
        parser.add_argument("--" + key, required=True)
    args = parser.parse_args()
    require(re.fullmatch(r"[a-f0-9]{40}", args.source_commit) and
            all(re.fullmatch(r"[1-9][0-9]*", v) for v in (args.run_id, args.run_attempt)), "Bad identity")
    identity = dict(source_commit=args.source_commit, run_id=args.run_id, run_attempt=args.run_attempt)
    decode = runpy.run_path(str(HERE / "verify-technical-rc.py"))["decode"]
    report = inventory(args.cache, decode(read(args.wheels, 4 * MIB)), identity)
    with args.output.open("x", encoding="utf-8") as out:
        json.dump(report, out, sort_keys=True, indent=2)
        out.write("\n")
    print("Inspected", len(report["rust"]), "crates and", len(report["python"]), "wheels",
          "without notice files", sum(map(len, report["missing_notices"].values())))
