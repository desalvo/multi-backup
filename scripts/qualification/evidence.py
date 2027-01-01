"""Reconcile per-role trials with the current catalog. No service grants or release approvals."""
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import runpy
import subprocess
import sys

HERE = Path(__file__).resolve().parent
LAB = runpy.run_path(str(HERE / "laboratory.py"))
require, modeled = LAB["require"], LAB["modeled"]
ROLES, ADAPTED = LAB["ROLES"], LAB["ADAPTED"]
CI = HERE.parent / "ci"


def read(path):
    def unique(items):
        data = dict(items)
        require(len(data) == len(items), "Duplicate proof key")
        return data
    require(not path.is_symlink() and path.is_file() and path.stat().st_size <= 4_194_304, "Invalid evidence file")
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def plan(work):
    inventory = runpy.run_path(str(CI / "signed-candidate-packages.py"))["inventory"]()
    compiled = {p["id"]: p["ready_scope"] for p in read(work / "catalog.json")}
    rows = runpy.run_path(str(CI / "technical-candidate.py"))["partition"](
        read(work / "PROVIDER-STATUS-ALL.json"), inventory, compiled, {})
    LAB["CATALOG"]["scope"](rows)
    require(set(ROLES) == set(LAB["BACKENDS"]) and len(ADAPTED) == 8, "Unexpected trial inventory")
    return {p: inventory[p] for p in sorted(ROLES)}


def digest(path):
    require(not path.is_symlink() and path.is_file(), "Missing or linked module")
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pins(stock, variants):
    binaries = {p: digest(stock / ("libmulti_backup_plugin_" + p.replace("-", "_") + ".so"))
                for p in ROLES}
    models = {p: digest(variants / (p + ".so")) for p in ADAPTED}
    require(len(set(binaries.values()) | set(models.values())) == 43, "Duplicate or relabeled module")
    return binaries, models


def evaluate(records, cycle, binaries, models):
    require(re.fullmatch("[a-f0-9]{32}", cycle) and records.keys() == ROLES.keys(), "Incomplete trial cycle")
    receipt_hashes = set()
    rows = []
    for provider, roles in sorted(ROLES.items()):
        doc = records[provider]
        require(doc.keys() == {"cycle", "rows"} and doc["cycle"] == cycle
                and [item["role"] for item in doc["rows"]] == roles, "Mixed cycle or unexpected roles")
        for item in doc["rows"]:
            fields = item.copy()
            checksum = fields.pop("observation", None)
            require(checksum == LAB["binding"](cycle, fields), "Mismatched observation checksum")
            role = item["role"]
            model = modeled(provider, role)
            expected = models[provider] if model else binaries[provider]
            route = "isolated" if provider in ("afs", "icloud") and role.endswith("-out") else "admin"
            require(fields.keys() == {"provider", "role", "module", "original", "receipt", "route",
                                    "successes", "refusals", "boundary_refusals"}
                    and item["provider"] == provider and item["route"] == route
                    and item["original"] == binaries[provider] and item["module"] == expected
                    and (expected != binaries[provider]) == model
                    and all(type(item[k]) is int for k in ("successes", "refusals", "boundary_refusals"))
                    and item["successes"] == 1 and 1 <= item["refusals"] <= 100
                    and item["boundary_refusals"] == int(model)
                    and re.fullmatch("[a-f0-9]{64}", item["receipt"])
                    and item["receipt"] not in receipt_hashes, "Invalid or replayed role observation")
            receipt_hashes.add(item["receipt"])
            rows.append(dict(item, modeled_module=model, fixture=LAB["BACKENDS"][provider]))
    require(len(rows) == 118 and sum(r["modeled_module"] for r in rows) == 31
            and sum(r["route"] == "admin" for r in rows) == 114, "Incomplete scope")
    return dict(schema=1, cycle=cycle, profile="offline-provider-operations-v1",
                providers=35, roles=rows, admin=114, isolated=4, stock=87, modeled=31,
                refusals=sum(r["refusals"] for r in rows), stock_boundary_refusals=31,
                software_lab_passed=True, service_promotions=0, production_qualified=False,
                release_authorized=False)


def reconcile(work, stock, variants):
    plan(work)
    folder = work / "records"
    require({p.name for p in folder.iterdir()} == {p + ".json" for p in ROLES}, "Extra or missing trial")
    records = {p: read(folder / (p + ".json")) for p in ROLES}
    report = evaluate(records, (work / "nonce").read_text().strip(), *pins(stock, variants))
    report.update(arch=platform.machine(),
                  runtime={p.name: digest(p) for p in (
                      Path("rust/target/debug/multi-backup-native"),
                      Path("rust/target/debug/multi-backup-plugin-host"),
                      Path("rust-server/target/debug/multi-backup-server"))})
    return report


def main():
    command, folder = sys.argv[1:]
    work = Path(folder)
    if command == "plan":
        for name, roles in plan(work).items():
            print(name, json.dumps(roles, separators=(",", ":")), "model" if name in ADAPTED else "stock", sep="\t")
        return
    require(command == "verify" and platform.machine() in {"x86_64", "aarch64"}
            and os.environ["GITHUB_EVENT_NAME"] == "push"
            and os.environ["GITHUB_REF"] == "refs/heads/feature/r423-independent-virtual-storage"
            and os.environ["GITHUB_REPOSITORY"] == "desalvo/multi-backup", "Unexpected CI context")
    meta = runpy.run_path(str(CI / "signed-candidate-packages.py"))["context"]()
    subprocess.run(["git", "diff", "--exit-code", "--quiet", "HEAD", "--"], check=True, timeout=60)
    report = reconcile(work, Path("rust/target/release"), work / "variants")
    operations = runpy.run_path(str(HERE / "verify-operations.py"))
    recovered = {p.stem: read(p) for p in (work / "recovered").iterdir() if p.suffix == ".json"}
    report.update(build=meta, recovered=recovered, schema=2, profile="reinstalled-provider-operations-v2")
    operations["seal"](report)
    originals, _ = pins(Path("rust/target/release"), work / "variants")
    operations["validate_operations"](report, meta, platform.machine(), originals, set(originals.values()))
    LAB["private"](work, "verified.json", report)
    print("PASS 118 offline operations, 114 administrator routes, 4 isolated writes,"
          " 87 stock and 31 modeled positives,", report["refusals"], "negative requests and 31 stock refusals")


if __name__ == "__main__":
    main()
