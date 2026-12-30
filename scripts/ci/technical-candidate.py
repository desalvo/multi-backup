"""Reconcile trial receipts in a read-only Actions run. Never grant production trust."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BRANCH = "feature/r423-independent-virtual-storage"
CONTEXT = {"GITHUB_REPOSITORY": "desalvo/multi-backup", "GITHUB_EVENT_NAME": "push",
           "GITHUB_REF": "refs/heads/" + BRANCH, "FULL_CI": "yes",
           "GITHUB_WORKFLOW": "Integrated candidate verification (no publication)",
           "LIFECYCLE_RESULT": "success", "RAM_RESULT": "success"}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def require_context(env):
    for key, value in CONTEXT.items():
        require(env.get(key) == value, "Invalid trial context or failed prerequisite " + key)


def script(name):
    return runpy.run_path(str(HERE / (name + ".py")))


def read(path):
    require(path.is_file() and not path.is_symlink() and not path.parent.is_symlink(),
            "Invalid evidence path")
    return json.loads(path.read_bytes())


def same(actual, expected, label):
    require(json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True),
            "Inconsistent receipt for " + label)


def windows(proof, identity):
    driver = script("windows-unix-driver")
    digest = proof["agent_sha256"]
    require(re.fullmatch("[a-f0-9]{64}", digest) and len(driver["CASES"]) == 34 and
            len(driver["COMPARE"]) == 21, "Unexpected Windows scope")
    same(proof, dict(identity, cases=sorted(driver["CASES"]), comparisons=sorted(driver["COMPARE"]),
                     local_denials=sorted(driver["LOCAL"]), matches=sorted(driver["MATCH"]),
                     platform="windows-native-linux-pg16", agent_sha256=digest), "Windows/Unix")


def recovery(doc, identity):
    lab = script("provider-recovery")
    completed = []
    for (name, script_name), row in zip(lab["plan"]().items(), doc["completed"], strict=True):
        file = script_name + ".sh"
        require(re.fullmatch("[a-f0-9]{64}", row["module_sha256"]), "Missing module hash")
        completed.append(dict(id=name, roles=["b-in", "r-out"], admin_route=name != "sqlite",
                              module_sha256=row["module_sha256"], script=file,
                              script_blob=lab["git"]("rev-parse", "HEAD:scripts/ci/" + file),
                              scope="disposable_service" if name in lab["SERVICES"] else "artifact_only"))
    same(doc, dict(identity, qualified_for_production=False, failed=[], completed=completed),
         "signed recovery")
    return {row["id"]: row["scope"] for row in completed}


def match_recovery_modules(doc, proof):
    """The recovery lab runs the same x86-64 release modules as the package tests."""
    expected = set(script("provider-recovery")["plan"]())
    tested = [p for p in proof["providers"] if p["arch"] == "x86_64" and p["id"] in expected]
    restored = {r["id"]: r["module_sha256"] for r in doc["completed"]}
    require(len(tested) == len(doc["completed"]) == len(expected) and restored.keys() == expected
            and all(re.fullmatch(r"[a-f0-9]{64}", digest) for digest in restored.values()),
            "Incomplete recovery modules")
    same(restored, {p["id"]: p["module_sha256"] for p in tested}, "recovery module binaries")
    return len(restored)


def matrix(doc, packages, inventory, meta):
    seen = set()
    for row in doc["providers"]:
        packages["check_row"](row, row["arch"], inventory, seen)
    require(seen == {(a, p) for a in ("x86_64", "aarch64") for p in inventory},
            "Incomplete two-architecture package evidence")
    same(doc, packages["package_matrix"](doc["providers"], inventory, meta), "package lifecycle")


def partition(data, inventory, catalog, recovery_routes):
    result = {}
    for family, status in (("legacy", "ready"), ("expansion", "ready_scoped")):
        for row in data[family]["providers"]:
            name = row["id"]
            roles = {k: v for k, v in row["roles"].items() if v != "unsupported"}
            require(name not in result and sorted(roles) == inventory[name] and
                    set(roles.values()) <= {status, "preview"}, "Unknown or duplicate role or provider")
            eligible = sorted(k for k in roles if roles[k] == status)
            preview = sorted(k for k in roles if roles[k] == "preview")
            scope = catalog.get(name)
            if eligible and family == "expansion":
                pin = row["scoped_readiness"]
                require(sorted(pin["roles"]) == eligible, "Role and evidence mismatch")
                scope = {k: pin[k] for k in ("scope_it", "scope_en", "source_commit")}
            require(not eligible or scope, "Missing technical limits")
            result[name] = dict(family=family, eligible=eligible, excluded_preview=preview,
                                scope=scope if eligible else None,
                                recovery_fixture=recovery_routes.get(name))
    require(result.keys() == inventory.keys(), "Missing providers")
    return result


def check_policy(rows, gate):
    policy = read(ROOT / "docs/RELEASE_QUALIFICATION_POLICY.json")["technical_trial"]
    counts = {key: sum(len(p["eligible"]) for p in rows.values() if p["family"] == key)
              for key in ("legacy", "expansion")}
    same(policy, dict(channel="technical-rc-unsigned", branch=BRANCH, mandatory_software_families=len(gate["jobs"]),
                      linux_package_targets=["aarch64", "x86_64"], scoped_roles=counts,
                      lab_profile=script("lab-generations")["PROFILE"],
                      lab_only_roles=sum(len(x["excluded_preview"]) for x in rows.values()),
                      excluded_preview_roles=0,
                      production_qualified=False, release_authorized=False, formal_agid_approvals_issued=0),
         "technical scope policy")


def verify(receipts, evidence):
    packages = script("signed-candidate-packages")
    meta = packages["context"]()
    identity = dict(source_commit=meta["source_sha"], run_id=meta["run_id"], run_attempt=meta["run_attempt"])
    gate = read(evidence / "r218-exact-source-gate.json")
    require(gate["technical_trial"] is True and gate["branch"] == BRANCH and
            gate["ram_fuse"] == gate["lifecycle"] == "success" and
            all(gate[k] == meta[k] for k in ("source_sha", "run_id", "run_attempt")), "Wrong gate identity")
    files = {}

    def receipt(group, name):
        path = receipts / group / name
        files[group + "/" + name] = hashlib.sha256(path.read_bytes()).hexdigest()
        return read(path)

    inventory = packages["inventory"]()
    proof = receipt("signed-candidate-package-matrix", "candidate-package-matrix.json")
    matrix(proof, packages, inventory, meta)
    generations = script("lab-generations")
    generations["check"](meta, proof["providers"])
    script("trial-sbom")["cohort"](proof["providers"], inventory)
    windows(receipt("windows-unix-pg16-proof", "windows-unix.json"), identity)
    recovered = receipt("scoped-provider-recovery", "provider-recovery.json")
    routes = recovery(recovered, identity)
    matched = match_recovery_modules(recovered, proof)
    agid = script("agid-automation")
    group = "automated-control-evidence"
    same(receipt(group, "components.json"), script("locked-component-inventory")["inventory"](ROOT),
         "locked components")
    wheels = receipt(group, "python-wheels.json")
    script("python-wheel-inventory")["validate"](wheels, identity)
    index = receipt(group, "index.json")
    tests = receipt(group, "controls.json")
    same(tests, agid["assemble_report"](meta["source_sha"], index, read(ROOT / agid["PLAN"]),
                                       tests["test_counts"], meta["run_id"], meta["run_attempt"]),
         "AgID automation")
    migration = read(evidence / "dynamic-migration.json")
    require(migration["providers"] == migration["static_removed_providers"] == 90 and
            migration["roles"] == migration["static_removed_roles"] == 284, "Incomplete static removal")
    catalog = {p["id"]: p["ready_scope"] for p in read(evidence / "catalog.json")}
    rows = partition(read(evidence / "PROVIDER-STATUS-ALL.json"), inventory, catalog, routes)
    check_policy(rows, gate)
    return dict(identity, **generations["scope"](rows), channel="technical-rc-unsigned", production_qualified=False,
                release_authorized=False, approvals_issued=0,
                receipt_sha256=files, linux_ci_wheels=len(wheels["wheels"]),
                agid_regressions=tests["individual_tests"],
                pending_formal_reviews=index["pending"], package_tests=proof["native_tests"],
                package_tests_ignored=proof["native_ignored"], recovery_modules_matched=matched,
                package_recoveries=proof["package_recoveries"], windows_cases=34,
                package_test_signer=meta["scope"], migration=migration)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--receipts", required=True, type=Path)
    parser.add_argument("--evidence", required=True, type=Path)
    args = parser.parse_args()
    report = verify(args.receipts, args.evidence)
    with (args.evidence / "TECHNICAL-SCOPE.json").open("x", encoding="utf-8") as dest:
        json.dump(report, dest, sort_keys=True, indent=2)
        dest.write("\n")
    print("PASS technical trial only", report["eligible_roles"], "laboratory roles,",
          report["lab_only_roles"], "limited to synthetic data")


if __name__ == "__main__":
    main()
