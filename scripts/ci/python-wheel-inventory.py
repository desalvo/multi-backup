"""Record Linux CI wheel bytes for both manifests. No private locations or install step."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import runpy
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
MANIFESTS = ("requirements.txt", "requirements-docs.txt")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def describe(folder, manifests):
    from packaging.requirements import Requirement
    from packaging.utils import canonicalize_name, parse_wheel_filename

    wheels = {}
    for path in sorted(folder.iterdir()):
        if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
            raise ValueError("Invalid wheel file")
        name, version, _, _ = parse_wheel_filename(path.name)
        if name in wheels:
            raise ValueError("Duplicate distribution")
        wheels[name] = dict(version=str(version), sha256=digest(path), direct=[])
    for manifest in manifests:
        for raw in manifest.read_text(encoding="utf-8").splitlines():
            line = raw.partition("#")[0].strip()
            if not line:
                continue
            req = Requirement(line)
            if req.url or req.marker:
                raise ValueError("New requirement syntax needs review")
            wheel = wheels.get(canonicalize_name(req.name))
            if not wheel or wheel["version"] not in req.specifier:
                raise ValueError("Missing or incompatible direct dependency")
            wheel["direct"].append(manifest.name)
    return wheels


def check_range(line, wheels):
    match = re.fullmatch(r"([a-zA-Z0-9._-]+)>=([0-9]+(?:[.][0-9]+){0,2})(?:,<([0-9]+))?", line)
    if not match:
        raise ValueError("Review new Python requirement syntax")
    name = re.sub(r"[._-]+", "-", match[1]).lower()
    raw = wheels.get(name, {}).get("version", "")
    if not re.fullmatch(r"[0-9]+(?:[.][0-9]+){0,2}", raw):
        raise ValueError("Expected stable wheel release")

    def parts(value):
        return tuple(map(int, (value.split(".") + ["0", "0"])[:3]))

    if parts(raw) < parts(match[2]) or (match[3] and parts(raw) >= parts(match[3])):
        raise ValueError("Version outside manifest range")
    return name


def validate(doc, identity):
    for key, value in identity.items():
        if doc[key] != value:
            raise ValueError("Wheel run mismatch")
    if (doc["scope"] != "linux_ci_resolution" or doc["schema"] != 1
            or not re.fullmatch(r"3\.\d+\.\d+", doc["python"]) or doc["architecture"] != "x86_64"
            or doc["manifests"] != {name: digest(ROOT / name) for name in MANIFESTS}):
        raise ValueError("Wheel provenance mismatch")
    direct = {m: set() for m in MANIFESTS}
    for name, row in doc["wheels"].items():
        if (not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", name)
                or not re.fullmatch(r"[a-z0-9.+!_-]{1,128}", row["version"])
                or not re.fullmatch("[a-f0-9]{64}", row["sha256"])
                or set(row) != {"version", "sha256", "direct"}
                or sorted(set(row["direct"])) != sorted(row["direct"])):
            raise ValueError("Invalid distribution evidence")
        for manifest in row["direct"]:
            direct[manifest].add(name)
    for manifest, names in direct.items():
        # The receipt verifier runs on a separate machine with only stdlib.
        # Admit only the numeric ranges currently used by these two manifests.
        expected = set()
        for line in (ROOT / manifest).read_text().splitlines():
            line = line.partition("#")[0].strip()
            if line:
                expected.add(check_range(line, doc["wheels"]))
        if not expected or expected != names:
            raise ValueError("Direct dependency inventory mismatch")


def verify_downloads(folder, manifests, reviewed):
    """Fail in the producing job before emitting any unreviewed archive receipt."""
    from packaging.utils import parse_wheel_filename

    observed = describe(folder, manifests)
    if not observed or observed.keys() != reviewed.keys():
        raise ValueError("Unexpected Linux trial distribution set")
    # Only inspect archived metadata after matching the full wheel byte digest.
    tools = runpy.run_path(str(ROOT / "scripts/ci/component-notices.py"))
    seen = set()
    for path in sorted(folder.iterdir()):
        name, _, _, _ = parse_wheel_filename(path.name)
        row = observed[name]
        pin = reviewed[name]
        if (name in seen or row["version"] != pin["version"]
                or row["sha256"] != pin["sha256"]):
            raise ValueError(f"Unreviewed Linux trial wheel for {name}")
        seen.add(name)
        metadata = tools["wheel"](tools["read"](path), name, pin["version"], pin["sha256"])
        if dict(metadata, version=pin["version"], sha256=pin["sha256"]) != pin:
            raise ValueError(f"Unexpected license or notice for {name}")
    if seen != reviewed.keys():
        raise ValueError("Incomplete Linux trial archive inspection")
    return observed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    identity = dict(source_commit=os.environ["GITHUB_SHA"], run_id=os.environ["GITHUB_RUN_ID"],
                    run_attempt=os.environ["GITHUB_RUN_ATTEMPT"])
    manifests = [ROOT / name for name in MANIFESTS]
    if sys.platform != "linux" or sys.prefix == sys.base_prefix:
        raise SystemExit("Use an isolated Linux virtual environment")
    with tempfile.TemporaryDirectory() as work:
        cmd = [sys.executable, "-I", "-m", "pip", "--require-virtualenv", "download",
               "--only-binary=:all:", "--dest", work]
        for path in manifests:
            cmd += ["-r", str(path)]
        if subprocess.run(cmd, capture_output=True, timeout=300, check=False).returncode:
            raise SystemExit("Wheel resolution failed")
        reviewed = json.loads((ROOT / "packaging/trial/archive-pins.json").read_bytes())["python"]
        report = dict(identity, scope="linux_ci_resolution", schema=1, python=platform.python_version(),
                      architecture=platform.machine(), manifests={m.name: digest(m) for m in manifests},
                      wheels=verify_downloads(Path(work), manifests, reviewed))
    validate(report, identity)
    with args.out.open("x", encoding="utf-8") as dest:
        json.dump(report, dest, sort_keys=True, indent=2)
        dest.write("\n")
    print("Verified Python wheels for both Linux CI manifests", len(report["wheels"]))


if __name__ == "__main__":
    main()
