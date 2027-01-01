"""Reconcile post-recovery operations with the signed module matrix of one attempt."""

import hashlib
import os
from pathlib import Path
import runpy
import sys
import tempfile

HERE = Path(__file__).resolve().parent
E = runpy.run_path(str(HERE / "evidence.py"))
RC = runpy.run_path(str(HERE.parent / "ci/verify-technical-rc.py"))
SIGN = RC["script"]("lab-role-data")
PKG = RC["script"]("signed-candidate-packages")
require, same = RC["require"], RC["same"]
ROLES, MODELS = E["ROLES"], E["ADAPTED"]
TARGETS = {"x86_64": "ubuntu-24.04", "aarch64": "ubuntu-24.04-arm"}
PROGRAMS = {"multi-backup-native", "multi-backup-plugin-host", "multi-backup-server"}
KINDS = {arch: "offline-roles-" + label for arch, label in TARGETS.items()}


# Per-role counts in catalog order. A lost rejection cannot be offset by
# exercising another provider twice. These are counts, not failure causes.
NEGATIVES = {
    name: counts
    for counts, providers in {
        (3, 3): "ad cmis gitlab gworkspace m365 mssql xen",
        (6, 3): "ovirt",
        (5,): "github",
        (3,): "pbs",
        (4, 4, 4, 4): "afs",
        (3, 4, 3, 4): "azure-files icloud oci-object proton-drive storj-native",
        (3, 3, 3, 3): "b2-native mega",
        (3, 4, 3, 3): "beegfs daos gpfs orangefs xrootd",
        (4, 4, 3, 3): "dcache",
        (2, 3, 4, 3): "fc proxmox",
        (4, 5, 5, 5): "box dropbox gcs google-drive kdrive onedrive pcloud seafile sia",
    }.items() for name in providers.split()
}


def seal(report):
    """Ephemeral integrity check. Authenticity still needs independently pinned Actions data."""
    with tempfile.TemporaryDirectory() as work:
        key = Path(work) / "key"
        SIGN["run"](["openssl", "genpkey", "-algorithm", "ED25519", "-out", key])
        public = SIGN["run"](["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"])[-32:]
        report["signer_sha256"] = SIGN["digest"](public)
        SIGN["sign"](report["build"], report, key, public)


def validate_recovery(receipts, stock, models, used):
    expected = stock | {name + ".model": value for name, value in models.items()}
    require(receipts.keys() == expected.keys() and len(expected) == 43, "Missing recovered package")
    require(len({row["restored_manifest_sha256"] for row in receipts.values()}) == len(expected),
            "Duplicate restored manifest")
    for name, digest in expected.items():
        row = receipts[name]
        for field in ("ciphertext_sha256", "restored_manifest_sha256"):
            value = row[field]
            SIGN["binary"](value)
            # Equal manifests for the same module across runs are expected.
            if field == "ciphertext_sha256":
                require(value not in used, "Replayed recovery")
                used.add(value)
        same(row, dict(ciphertext_sha256=row["ciphertext_sha256"], reinstalled_sha256=digest,
                       restored_manifest_sha256=row["restored_manifest_sha256"], wrong_key_rejected=True,
                       truncation_rejected=True, overwrite_rejected=True), "package reinstall")


def validate_operations(report, meta, arch, stock, used, binaries=None):
    if binaries is None:
        binaries = set(stock.values())
    same(report["build"], meta, "role source and attempt")
    SIGN["verify"](meta, report)
    cycle = report["cycle"]
    require(cycle not in used and report["signer_sha256"] not in used, "Reused role signer or cycle")
    used.update((cycle, report["signer_sha256"]))
    runtime = report["runtime"]
    require(runtime.keys() == PROGRAMS, "Incomplete runtime")
    for value in runtime.values():
        SIGN["binary"](value)
        require(value not in binaries, "Repeated runtime")
        binaries.add(value)
    records = {name: dict(cycle=cycle, rows=[]) for name in ROLES}
    models = {}
    require(len(report["roles"]) == 118, "Wrong role count")
    for item in report["roles"]:
        raw = dict(item)
        name = raw["provider"]
        raw.pop("fixture")
        raw.pop("modeled_module")
        if E["modeled"](name, raw["role"]):
            digest = raw["module"]
            SIGN["binary"](digest)
            if name not in models:
                require(digest not in binaries, "Relabeled module")
                binaries.add(digest)
                models[name] = digest
        require(raw["observation"] not in used, "Repeated observation")
        used.add(raw["observation"])
        records[name]["rows"].append(raw)
    require(models.keys() == MODELS, "Unexpected test builds")
    validate_recovery(report["recovered"], stock, models, used)
    rebuilt = E["evaluate"](records, cycle, stock, models)
    same(report, dict(rebuilt, schema=2, profile="reinstalled-provider-operations-v2",
                      arch=arch, runtime=runtime, build=meta, recovered=report["recovered"],
                      signer_sha256=report["signer_sha256"], lab_signature=report["lab_signature"]),
         "operations and service limits")
    same({p: tuple(row["refusals"] for row in data["rows"]) for p, data in records.items()},
         NEGATIVES, "per-role negative cases")
    return {k: rebuilt[k] for k in ("admin", "isolated", "stock", "modeled", "refusals",
                                    "stock_boundary_refusals")}


def join(matrix, reports, meta, used):
    """Require the already validated signed package matrix of this caller."""
    require(reports.keys() == TARGETS.keys(), "Both native role reports required")
    modules = {(p["arch"], p["id"]): p["module_sha256"] for p in matrix["providers"]}
    require(len(matrix["providers"]) == len(modules) == len(set(modules.values())) == 180,
            "Incomplete module cohort")
    # Identical builds across different runs are expected. Signing keys,
    # observation IDs and recovery ciphertexts must instead be fresh.
    binaries = set(modules.values())
    used.update(p["signer_sha256"] for p in matrix["providers"])
    for row in matrix["providers"]:
        ciphertext = row["recovery"]["ciphertext_sha256"]
        SIGN["binary"](ciphertext)
        require(ciphertext not in used, "Replayed package archive")
        used.add(ciphertext)
    results = {}
    for arch in TARGETS:
        stock = {p: modules[arch, p] for p in ROLES}
        results[arch] = validate_operations(reports[arch], meta, arch, stock, used, binaries)
    return dict(targets=results, original_modules_matched=70, reinstalled_packages=86,
                operations=236, service_promotions=0, production_qualified=False, release_authorized=False)


def checked(path, pin):
    require(path.resolve() == path.absolute() and path.is_file() and path.stat().st_nlink == 1
            and 0 < path.stat().st_size <= 512 * 1024, "Unexpected operation report")
    with path.open("rb") as stream:
        raw = stream.read(512 * 1024 + 1)
    require(len(raw) <= 512 * 1024 and hashlib.sha256(raw).hexdigest() == pin, "Wrong role digest")
    return RC["decode"](raw)


def main():
    meta = PKG["context"]()
    require(os.environ["GITHUB_REPOSITORY"] == "desalvo/multi-backup"
            and os.environ["GITHUB_REF"] == "refs/heads/feature/r423-independent-virtual-storage"
            and os.environ["GITHUB_EVENT_NAME"] == "push"
            and os.environ["GITHUB_WORKFLOW_SHA"] == meta["source_sha"]
            and os.environ["GITHUB_WORKFLOW"] in {"Multi Backup - Production CI",
                                                "Integrated candidate verification (no publication)"},
            "Unexpected caller")
    RC["script"]("agid-review-index")["clean_source"](RC["ROOT"], meta["source_sha"])
    folder = Path("role-reports")
    reports = {a: checked(folder / ("try-" + meta["run_attempt"] + "-" + k) / "verified.json",
                          os.environ["PIN_" + a.upper()]) for a, k in KINDS.items()}
    matrix = RC["decode"](Path("candidate-matrix/candidate-package-matrix.json").read_bytes())
    RC["TRIAL"]["matrix"](matrix, PKG, PKG["inventory"](), meta)
    RC["script"]("lab-generations")["check"](meta, matrix["providers"])
    result = join(matrix, reports, meta, set())
    print("PASS signed post-recovery operations", result)


if __name__ == "__main__":
    try:
        main()
    except Exception:
        sys.exit("DENIED: verify both operation reports, signatures and original package matrix")
