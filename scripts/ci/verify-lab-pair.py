"""Reconcile the original lab and unsigned trial ZIPs offline. No release decisions."""

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import runpy
import stat
import subprocess
import sys
import tempfile
import zipfile
import zlib

LAB = runpy.run_path(str(Path(__file__).with_name("lab-production.py")))
RC = LAB["RC"]
ROOT = RC["ROOT"]
require, same = RC["require"], RC["same"]
MATRIX = "signed-candidate-package-matrix"
BUNDLE = "multi-backup-0.1.0-technical-rc-unsigned.zip"
REPORT = "production-software-lab.json"
PRODUCTION = {MATRIX: {"candidate-package-matrix.json"},
              "production-module-lab": {REPORT}, "production-software-lab": {REPORT}}
OPS = runpy.run_path(str(ROOT / "scripts/qualification/verify-operations.py"))
ROLE_FILES = {name: {"verified.json"} for name in OPS["KINDS"].values()}
PRODUCTION.update(ROLE_FILES)
INTEGRATED = RC["RECEIPTS"] | ROLE_FILES
LIMIT = 4 * RC["MIB"]


def read_regular(path, limit):
    before = path.lstat()
    require(stat.S_ISREG(before.st_mode) and before.st_nlink == 1
            and 0 < before.st_size <= limit, "Unexpected input file")
    with path.open("rb") as stream:
        require(os.path.samestat(before, os.fstat(stream.fileno())), "Replaced input")
        raw = stream.read(limit + 1)
        after = os.fstat(stream.fileno())
        require(len(raw) == before.st_size == after.st_size
                and before.st_mtime_ns == after.st_mtime_ns
                and os.path.samestat(after, path.lstat()), "Changed input")
    return raw


def receipt(path, pin, names):
    raw = read_regular(path, 5 * LIMIT)
    require(hashlib.sha256(raw).hexdigest() == pin, "Wrong Actions artifact digest")
    members = {}
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        require(len(z.infolist()) == len(names), "Unexpected receipt count")
        for item in z.infolist():
            name = item.filename
            require(name == item.orig_filename and name in names and name not in members
                    and stat.S_IFMT(item.external_attr >> 16) in (0, stat.S_IFREG)
                    and not item.flag_bits & 1 and 0 < item.file_size <= LIMIT
                    and item.compress_type in (zipfile.ZIP_DEFLATED, zipfile.ZIP_STORED),
                    "Unexpected receipt member")
            with z.open(item) as f:
                data = f.read(LIMIT + 1)
            require(len(data) == item.file_size, "Incomplete receipt")
            members[name] = data
    return members


def inputs(root, source, production, integrated, pins):
    require(re.fullmatch("[0-9a-f]{40}", source)
            and all(re.fullmatch("[1-9][0-9]*", v) for v in (*production, *integrated))
            and production[0] != integrated[0], "Invalid workflow identities")
    require(root.resolve() == root.absolute() and root.is_dir(), "Unsafe evidence root")
    groups = {"production": (production, PRODUCTION), "integrated": (integrated, INTEGRATED)}
    expected = {"integrated/" + BUNDLE}
    for side, ((_, attempt), types) in groups.items():
        expected.update(f"{side}/try-{attempt}-{kind}.zip" for kind in types)
    require(set(pins) == expected and all(RC["DIGEST"].fullmatch(p) for p in pins.values()),
            "Expected all twelve original Actions digests")
    result = {}
    for side, ((_, attempt), types) in groups.items():
        require((root / side).is_dir() and not (root / side).is_symlink(), "Unsafe group")
        result[side] = {}
        for kind, names in types.items():
            key = f"{side}/try-{attempt}-{kind}.zip"
            result[side][kind] = receipt(root / key, pins[key], names)
    p = result["production"]
    require(p["production-module-lab"][REPORT] == p["production-software-lab"][REPORT],
            "Production jobs reported different measurements")
    return result


def compare(first, second):
    """Both row sets must already have passed signed lifecycle and generation checks."""
    def measure(rows):
        hashes, keys, versions = {}, set(), []
        for row in rows:
            k = row["id"], row["arch"]
            require(k not in hashes, "Repeated module")
            hashes[k] = row["module_sha256"]
            keys.add(row["signer_sha256"])
            if "versioned_lab" in row:
                versions.append(row["versioned_lab"])
        totals = dict(modules=len(hashes), keys=len(keys),
                      archives=sum(len(row["role_archives"]) for row in rows),
                      archive_denials=sum(len(d["denied"]) for row in rows
                                          for d in row["role_archives"].values()),
                      pairs=len(versions), version_denials=sum(len(v["denied"]) for v in versions),
                      media_restores=sum("offline_r_out_sha256" in v for v in versions))
        same(totals, dict(modules=180, keys=12, archives=568, archive_denials=1704,
                          pairs=70, version_denials=286, media_restores=6), "laboratory totals")
        return hashes, keys, totals

    a, left, totals = measure(first)
    b, right, _ = measure(second)
    require(a == b and left.isdisjoint(right), "Different binaries or shared lab keys")
    return totals


def verify(root, source, production, integrated, pins):
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    require(head == source, "Use the matching source")
    RC["script"]("agid-review-index")["clean_source"](ROOT, source)
    data = inputs(root, source, production, integrated, pins)
    trial, prod = data["integrated"], data["production"]
    index = RC["decode"](trial["automated-control-evidence"]["index.json"])
    same(index["pending"], [], "unresolved internal controls")
    controls = RC["decode"](trial["automated-control-evidence"]["controls.json"])
    automation = RC["script"]("agid-automation")
    plan = RC["decode"]((ROOT / automation["PLAN"]).read_bytes())
    same(controls, automation["assemble_report"](source, index, plan, controls["test_counts"],
                                                 *integrated), "tracked controls and review index")
    # Use only the verifier's own closed list. Never extract paths from a ZIP.
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        for group, names in RC["RECEIPTS"].items():
            (folder / group).mkdir(mode=0o700)
            for name in names:
                with (folder / group / name).open("xb") as f:
                    f.write(trial[group][name])
        bundle = "integrated/" + BUNDLE
        result, scope = RC["verify_with_scope"](root / bundle, pins[bundle], source, *integrated, folder)

    migration = RC["script"]("check-dynamic-migration")
    providers = RC["decode"]((ROOT / "docs/PLUGIN_DYNAMIC_MIGRATION.json").read_bytes())["providers"]
    statuses = {}
    for name, row in scope["providers"].items():
        bounded = "ready_scoped" if row["family"] == "expansion" else "ready"
        statuses[name] = {**dict.fromkeys(row["service_eligible"], bounded),
                          **dict.fromkeys(row["lab_only"], "preview")}
    service = migration["qualification_report"](providers, statuses, migration["qualification_source"]())
    meta = dict(source_sha=source, run_id=production[0], run_attempt=production[1],
                scope="disposable_ci_signer")
    raw = prod[MATRIX]["candidate-package-matrix.json"]
    matrix = RC["decode"](raw)
    rebuilt = LAB["summarize"](matrix, service, meta, hashlib.sha256(raw).hexdigest())
    same(RC["decode"](prod["production-module-lab"][REPORT]), rebuilt, "production report")
    other = RC["decode"](trial[MATRIX]["candidate-package-matrix.json"])
    measured = compare(matrix["providers"], other["providers"])
    used = {p["signer_sha256"] for m in (matrix, other) for p in m["providers"]}
    operations = {}
    for side, inputs_by_name, group, identity in (
            ("production", prod, matrix, production), ("integrated", trial, other, integrated)):
        reports = {a: RC["decode"](inputs_by_name[k]["verified.json"]) for a, k in OPS["KINDS"].items()}
        operations[side] = OPS["join"](group, reports, dict(meta, run_id=identity[0],
                                                           run_attempt=identity[1]), used)
    return dict(integrated=result, operations=operations, production_run=production[0], production_attempt=production[1],
                per_workflow=measured, module_hashes_matched=measured["modules"],
                approvals_issued=0, release_authorized=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--source", required=True)
    parser.add_argument("--pins", type=Path, required=True, help="Trusted Actions digest map")
    for side in ("production", "integrated"):
        parser.add_argument("--" + side, nargs=2, required=True, metavar=("RUN", "EVIDENCE_ATTEMPT"))
    args = parser.parse_args()
    try:
        result = verify(args.root, args.source, args.production, args.integrated,
                        RC["decode"](read_regular(args.pins, 16384)))
    except (OSError, ValueError, TypeError, KeyError, AttributeError, IndexError, RuntimeError, OverflowError,
            EOFError, subprocess.SubprocessError, zipfile.BadZipFile, zlib.error):
        print("DENIED: check the checkout, original archives and trusted Actions metadata.", file=sys.stderr)
        return 1
    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
