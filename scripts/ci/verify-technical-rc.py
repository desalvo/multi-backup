#!/usr/bin/env python3
"""Check an original Actions ZIP against trusted run metadata without extraction."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import stat
import subprocess
import sys
import zipfile
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ASSETS = frozenset({
    "multi-backup-rust-rc-0.1.0~rc3.r650+ubuntu24.04-amd64.deb",
    "multi-backup-0.1.0-rc3-r650-macos-arm64.dmg",
    "multi-backup-0.1.0-rc3-r650-macos-x86_64.dmg",
    "multi-backup-rust-preview-windows-x64.exe",
    "multi-backup-rust-preview-windows-x64.zip",
    "multi-backup-server_0.1.0-rc3-r650-debian12_amd64.tar.zst",
    "multi-backup-server_0.1.0-rc3-r650-debian13_amd64.tar.zst",
})
METADATA = frozenset({
    "RC-MANIFEST.json", "GATE-EVIDENCE.json", "TECHNICAL-SCOPE.json", "TECHNICAL_RC.md",
    "SERVER_TRIAL_R614.md", "README.txt", "PLUGIN_READINESS.json", "PLUGIN_READINESS.md",
})
MIB = 1024 * 1024
DIGEST = re.compile(r"[0-9a-f]{64}")
RECEIPTS = {
    "automated-control-evidence": {"index.json", "controls.json", "components.json", "python-wheels.json"},
    "signed-candidate-package-matrix": {"candidate-package-matrix.json"},
    "windows-unix-pg16-proof": {"windows-unix.json"},
    "scoped-provider-recovery": {"provider-recovery.json"},
}
FIELD_CHECKS = {
    "physical_tape_library_verified", "ltfs_over_scsi_verified", "physical_three_host_ha_verified",
    "live_cloud_provider_accounts_verified", "provider_atomic_version_fencing_verified",
    "apple_notarization_or_authenticode_verified", "physical_mobile_device_verified",
    "actual_proxmox_lxc_boot_verified",
}
TRIAL = runpy.run_path(str(HERE / "technical-candidate.py"))
require = TRIAL["require"]
same = TRIAL["same"]
script = TRIAL["script"]


def unique(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "Duplicate JSON field")
        result[key] = value
    return result


def decode(raw):
    value = json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
    json.dumps(value, allow_nan=False)
    require(type(value) is dict, "Expected a JSON object")
    return value


def inspect_zip(stream):
    docs, hashes, sizes = {}, {}, {}
    with zipfile.ZipFile(stream) as archive:
        members = archive.infolist()
        names = ASSETS | METADATA | {"SHA256SUMS"}
        require(len(members) == len(names) and {m.filename for m in members} == names,
                "Missing, duplicate or unrecognized file")
        require(sum(m.file_size for m in members) <= 1024 * MIB, "Oversized bundle")
        for member in members:
            name = member.filename
            limit = (512 if name in ASSETS else 2) * MIB
            require(member.orig_filename == name and not member.flag_bits & 1
                    and stat.S_IFMT(member.external_attr >> 16) in (0, stat.S_IFREG)
                    and member.compress_type in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED)
                    and (16384 if name in ASSETS else 1) <= member.file_size <= limit,
                    "Unexpected ZIP member type or size")
            digest = hashlib.sha256()
            count = 0
            with archive.open(member) as item:
                if name in ASSETS:
                    for part in iter(lambda: item.read(MIB), b""):
                        digest.update(part)
                        count += len(part)
                else:
                    docs[name] = item.read(limit + 1)
                    digest.update(docs[name])
                    count = len(docs[name])
            require(count == member.file_size, "Incomplete ZIP member")
            sizes[name], hashes[name] = count, digest.hexdigest()
    lines = docs["SHA256SUMS"].decode("ascii").splitlines()
    expected = {hashes[name] + "  " + name for name in ASSETS | METADATA}
    require(len(lines) == len(expected) and set(lines) == expected, "Invalid checksum inventory")
    return docs, hashes, sizes


def check_roles(readiness, proof, gate):
    catalog = readiness["plugins"]
    native = script("readiness-r240")
    same(readiness["plugin_count"], 37, "compiled provider total")
    same(len(catalog), readiness["plugin_count"], "compiled provider list")
    same(readiness["counts"], native["validate"](catalog), "native counts")
    same(readiness["default_access_counts"], native["validate_access"](catalog), "access classes")
    for key, expected in native["role_summary"](catalog).items():
        same(readiness[key], expected, "compiled roles")
    expansion = script("check-provider-expansion")
    providers = TRIAL["read"](ROOT / "docs/PROVIDER_EXPANSION_BACKLOG.json")["proposals"]
    data = {
        "legacy": {"providers": [
            {"id": p["id"], "roles": {r: p[f] for r, f in zip(
                expansion["ROLES"], expansion["FIELDS"], strict=True)}} for p in catalog]},
        "expansion": {"providers": [
            {"id": p["id"], "roles": p["role_status"], "scoped_readiness": p.get("scoped_readiness")}
            for p in providers]},
    }
    recovery = script("provider-recovery")
    routes = {pid: "disposable_service" if pid in recovery["SERVICES"] else "artifact_only"
              for pid in recovery["plan"]()}
    inventory = script("signed-candidate-packages")["inventory"]()
    rows = TRIAL["partition"](data, inventory, {p["id"]: p["ready_scope"] for p in catalog}, routes)
    TRIAL["check_policy"](rows, gate)
    for key, value in script("lab-generations")["scope"](rows).items():
        same(proof.get(key), value, "lab and service scope " + key)


def check_controls(controls, index, proof):
    """Reconcile the archived plan, test counts and index without granting approvals."""
    required = sorted(script("check-agid-security")["REQUIRED"])
    require(index["scope"] == "review_index_only" and controls["scope"] == "regression_evidence_only"
            and index["source_commit"] == controls["source_commit"] == proof["source_commit"]
            and index["source_sha256"] == controls["source_sha256"] and DIGEST.fullmatch(index["source_sha256"]),
            "Control index identity mismatch")
    same(controls["approvals_issued"], 0, "control approvals")
    pending = proof["pending_formal_reviews"]
    require(type(pending) is list and pending == sorted(set(pending)) and set(pending) <= set(required),
            "Unknown or duplicate control")
    for record in (index, controls):
        same(record["pending"], pending, "pending control reviews")
    if pending != required:
        gate = script("check-agid-security")
        matrix = json.loads((ROOT / gate["MATRIX"]).read_bytes(), object_pairs_hook=gate["unique_pairs"])
        same(index["source_sha256"], gate["tracked_digest"](ROOT), "reviewed checkout")
        same(pending, sorted(gate["validate"](matrix, ROOT)), "review record mismatch")
    same(sorted(controls["controls"]), required, "automated controls")
    # Earlier technical trials used the original field name. Reject mixed or ambiguous formats.
    formats = {"pending_internal_review", "pending_independent_review"}
    used = {key for row in controls["controls"].values() for key in formats if key in row}
    require(len(used) == 1, "Ambiguous review fields")
    field = used.pop()
    require(all(v.get(field) is (cid in pending) for cid, v in controls["controls"].items()),
            "Unexpected control approval")
    checks = {name for row in controls["controls"].values() for name in row["checks"]}
    counts = controls["test_counts"]
    require(counts.keys() == checks and all(type(n) is int and n > 0 for n in counts.values()),
            "Incomplete automated controls")
    same(controls["checks_passed"], len(counts), "individual controls")
    same(controls["individual_tests"], sum(counts.values()), "test totals")
    same(proof["agid_regressions"], controls["individual_tests"], "control test count")


def check_recovery(lab, identity, matrix):
    """Apply the assembler's exact role, route and Git script checks offline too."""
    routes = TRIAL["recovery"](lab, identity)
    return {"recovery_modules_matched": TRIAL["match_recovery_modules"](lab, matrix),
            "recovery_admin_routes": sum(r["admin_route"] for r in lab["completed"]),
            "recovery_service_fixtures": sum(v == "disposable_service" for v in routes.values())}


def check_receipts(proof, root):
    expected = proof["receipt_sha256"]
    keys = {group + "/" + name for group, files in RECEIPTS.items() for name in files}
    require(type(expected) is dict and expected.keys() == keys
            and all(DIGEST.fullmatch(v) for v in expected.values()), "Invalid receipt inventory")
    if root is None:
        return {}
    data = {}
    require(not root.is_symlink() and {p.name for p in root.iterdir()} == RECEIPTS.keys(),
            "Unexpected receipt directories")
    for group, names in RECEIPTS.items():
        folder = root / group
        require(not folder.is_symlink() and {p.name for p in folder.iterdir()} == names,
                "Unexpected receipt files")
        for name in names:
            path = folder / name
            require(not path.is_symlink() and path.is_file() and path.stat().st_size <= 4 * MIB,
                    "Invalid receipt path")
            raw = path.read_bytes()
            require(hashlib.sha256(raw).hexdigest() == expected[group + "/" + name],
                    "Receipt digest mismatch")
            data[name] = decode(raw)
    matrix = data["candidate-package-matrix.json"]
    lab = data["provider-recovery.json"]
    identity = {k: proof[k] for k in ("source_commit", "run_id", "run_attempt")}
    TRIAL["windows"](data["windows-unix.json"], identity)
    same(data["components.json"], script("locked-component-inventory")["inventory"](ROOT), "Rust inputs")
    script("python-wheel-inventory")["validate"](data["python-wheels.json"], identity)
    same(proof["linux_ci_wheels"], len(data["python-wheels.json"]["wheels"]), "Linux CI wheels")
    check_controls(data["controls.json"], data["index.json"], proof)
    require(lab["qualified_for_production"] is False and lab["failed"] == [], "Invalid recovery outcome")
    for key, value in identity.items():
        require(lab[key] == data["controls.json"][key] == data["python-wheels.json"][key]
                == value, "Receipt identity mismatch")
    meta = dict(source_sha=identity["source_commit"], run_id=identity["run_id"],
                run_attempt=identity["run_attempt"], scope=proof["package_test_signer"])
    packages = script("signed-candidate-packages")
    inventory = packages["inventory"]()
    TRIAL["matrix"](matrix, packages, inventory, meta)
    script("trial-sbom")["cohort"](matrix["providers"], inventory)
    script("lab-generations")["check"](meta, matrix["providers"])
    same(proof["package_tests"], matrix["native_tests"], "native test count")
    details = check_recovery(lab, identity, matrix)
    details["package_tests_ignored"] = matrix["native_ignored"]
    for key in details.keys() & proof.keys():
        same(proof[key], details[key], key)
    return details


def check_evidence(docs, hashes, sizes, sha, run, attempt, receipts=None):
    manifest = decode(docs["RC-MANIFEST.json"])
    gate = decode(docs["GATE-EVIDENCE.json"])
    proof = decode(docs["TECHNICAL-SCOPE.json"])
    readiness = decode(docs["PLUGIN_READINESS.json"])
    for record in (manifest, gate, proof):
        require((record["run_id"], record["run_attempt"]) == (run, attempt), "Wrong run or attempt")
    require(manifest["source_sha"] == gate["source_sha"] == proof["source_commit"]
            == readiness["source_sha"] == sha and readiness["run_id"] == run, "Wrong source or catalog")
    require(manifest["version"] == "0.1.0" and gate["project"] == "multi-backup"
            and gate["branch"] == TRIAL["BRANCH"] and gate["technical_trial"] is True
            and gate["lifecycle"] == gate["ram_fuse"] == "success"
            and gate["unsigned_candidate_software_gate"] is True
            and manifest["rc_software_qualified"] is gate["rc_software_qualified"] is True,
            "Incomplete trial")
    same(gate["jobs"], dict.fromkeys(script("assemble-rc-r236")["REQUIRED_FAMILIES"], "success"),
         "mandatory software families")
    for record in (proof, manifest):
        require(record["channel"] == "technical-rc-unsigned" and record["production_qualified"] is False
                and record["release_authorized"] is False, "Unexpected release claim")
    field = {k: v for k, v in gate.items() if k.endswith("_verified")}
    require(manifest["stable_release_certified"] is gate["stable_release_certified"] is False
            and readiness["personal_and_delegated_server_execution_qualified"] is False
            and field.keys() == FIELD_CHECKS and all(v is False for v in field.values()), "Unexpected field claim")
    same(manifest["field_evidence"], field, "field evidence")
    same(manifest["technical_scope_sha256"], hashes["TECHNICAL-SCOPE.json"], "scope hash")
    assets = manifest["assets"]
    require(type(assets) is list and len(assets) == len(ASSETS), "Incomplete manifest")
    same(sorted(assets, key=lambda a: a["name"]),
         [dict(name=n, sha256=hashes[n], bytes=sizes[n]) for n in sorted(ASSETS)], "package inventory")
    same(proof["approvals_issued"], 0, "approval count")
    reviews = script("check-agid-security")
    if proof["pending_formal_reviews"] != sorted(reviews["REQUIRED"]):
        matrix = json.loads((ROOT / reviews["MATRIX"]).read_bytes(), object_pairs_hook=reviews["unique_pairs"])
        same(proof["pending_formal_reviews"], sorted(reviews["validate"](matrix, ROOT)), "reviews")
    same(proof["package_recoveries"], 180, "package recoveries")
    same(proof["windows_cases"], 34, "Windows cases")
    same(proof["schema"], 2, "scope schema")
    # Reject extra claims even when all role counts and file hashes still match.
    common = {"channel", "eligible_roles", "lab_only_roles", "lab_profile", "service_eligible_roles",
              "production_qualified", "release_authorized", "run_attempt", "run_id"}
    require(proof.keys() == common | {
        "agid_regressions", "approvals_issued", "excluded_preview_roles", "linux_ci_wheels",
        "migration", "package_recoveries", "package_test_signer", "package_tests",
        "package_tests_ignored", "pending_formal_reviews", "providers", "receipt_sha256",
        "recovery_modules_matched", "schema", "source_commit", "windows_cases",
    } and manifest.keys() == common | {
        "assets", "field_evidence", "physical_hardware_required", "rc_software_qualified",
        "source_sha", "stable_release_certified", "technical_scope_sha256", "version",
    } and manifest["physical_hardware_required"] is False, "Unexpected trial fields")
    for key in ("lab_profile", "lab_only_roles", "service_eligible_roles", "eligible_roles"):
        same(manifest.get(key), proof[key], "manifest " + key)
    same(proof["recovery_modules_matched"], 21, "recovery module count")
    require(type(proof["package_tests_ignored"]) is int
            and proof["package_tests_ignored"] >= 0, "Invalid ignored test count")
    require(proof["package_test_signer"] == "disposable_ci_signer"
            and type(proof["package_tests"]) is int and proof["package_tests"] >= 180
            and type(proof["agid_regressions"]) is int and proof["agid_regressions"] > 0,
            "Incomplete test evidence")
    check_roles(readiness, proof, gate)
    same(proof["migration"], dict(providers=90, roles=284, static_removed_providers=90,
         static_removed_roles=284, fully_migrated=0, migration_role_counts={"dynamic_candidate": 284}),
         "dynamic inventory")
    result = {k: proof[k] for k in ("source_commit", "run_id", "run_attempt", "eligible_roles",
                                    "lab_profile", "lab_only_roles", "service_eligible_roles",
                                    "excluded_preview_roles", "agid_regressions", "package_tests")}
    result.update(check_receipts(proof, receipts))
    result["external_receipts_checked"] = receipts is not None
    return result


def verify_with_scope(path, sha256, sha, run, attempt, receipts=None):
    require(re.fullmatch(r"[a-f0-9]{40}", sha) and DIGEST.fullmatch(sha256)
            and all(re.fullmatch(r"[1-9][0-9]*", v) for v in (run, attempt)), "Invalid expected identity")
    before = path.lstat()
    require(stat.S_ISREG(before.st_mode) and before.st_size <= 1024 * MIB, "Expected an original ZIP file")
    with path.open("rb") as stream:
        require(os.path.samestat(before, os.fstat(stream.fileno())), "Changed file")
        require(hashlib.file_digest(stream, "sha256").hexdigest() == sha256, "Actions ZIP digest mismatch")
        stream.seek(0)
        docs, hashes, sizes = inspect_zip(stream)
        result = check_evidence(docs, hashes, sizes, sha, run, attempt, receipts)
        after = os.fstat(stream.fileno())
        require(before.st_mtime_ns == after.st_mtime_ns and before.st_size == after.st_size
                and os.path.samestat(after, path.lstat()), "File changed during verification")
        return result, decode(docs["TECHNICAL-SCOPE.json"])


def verify(path, sha256, sha, run, attempt, receipts=None):
    return verify_with_scope(path, sha256, sha, run, attempt, receipts)[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("zip", type=Path)
    parser.add_argument("--receipts", type=Path, help="Four normalized same-attempt evidence directories")
    for name in ("sha256", "source", "run", "attempt"):
        parser.add_argument("--" + name, required=True)
    args = parser.parse_args()
    try:
        result = verify(args.zip, args.sha256, args.source, args.run, args.attempt, args.receipts)
    except (OSError, ValueError, TypeError, KeyError, AttributeError, RuntimeError, EOFError,
            subprocess.CalledProcessError,
            zipfile.BadZipFile, zlib.error):
        print("DENIED: check the original ZIP, trusted Actions digest, run and trial scope.", file=sys.stderr)
        return 1
    print("PASS: seven assets, unsigned lab trial only", json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
