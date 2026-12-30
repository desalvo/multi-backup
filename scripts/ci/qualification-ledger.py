"""Reconcile trial checks, runtime inventories and outstanding module receipts."""
import argparse
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
RC = runpy.run_path(str(HERE / "verify-technical-rc.py"))
script = RC["script"]
require = RC["require"]
same = RC["same"]
native = script("native-payload-inventory")
runtime = script("runtime-inventory")
migration = script("check-dynamic-migration")
ARCHES = ("aarch64", "x86_64")


def read(path):
    require(not path.is_symlink() and path.is_file() and path.stat().st_size <= 4 * RC["MIB"],
            "Expected bounded inventory file")
    return RC["decode"](path.read_bytes())


def identity(report, meta):
    require(report.get("production_qualified") is False and type(report.get("schema")) is int
            and report["schema"] == 1 and all(report.get(k) == v for k, v in meta.items()),
            "Unexpected inventory source, run, attempt or trust")


def check_runtime(report, targets):
    files = report["files"]
    require(set(files) == targets and all(RC["DIGEST"].fullmatch(v["sha256"])
            and type(v["bytes"]) is int and v["bytes"] > 0 for v in files.values()),
            "Incomplete runtime file identities")
    packages = report["packages"]
    names = {p["name"] for p in packages}
    require(len(names) == len(packages) and {"age", "libc6", "ca-certificates"} <= names
            and RC["DIGEST"].fullmatch(report["dpkg_sha256"]) and all(
                p["version"] and p["architecture"] in ("amd64", "all")
                and (p["copyright_file_sha256"] is None
                     or RC["DIGEST"].fullmatch(p["copyright_file_sha256"])) for p in packages),
            "Incomplete runtime package identities")
    by_name = {p["name"]: p for p in packages}
    shared = {}
    for p in packages:
        if "copyright_package" in p:
            name = p["copyright_package"]
            require(type(name) is str and name in names and "copyright_package" not in by_name[name]
                    and p["version"] == by_name[name]["version"] and p["copyright_file_sha256"]
                    and p["copyright_file_sha256"] == by_name[name]["copyright_file_sha256"],
                    "Inconsistent shared package documentation")
            shared[p["name"]] = name
    missing = sorted(p["name"] for p in packages if p["copyright_file_sha256"] is None)
    require(not missing, "Unresolved runtime copyright notices")
    return {"package_count": len(names), "files": len(files), "dpkg_sha256": report["dpkg_sha256"],
            "shared_notices": shared, "notice_count": len(packages)}


def runtime_reports(manifest, lxc, oci):
    expected = {p["name"]: p["sha256"] for p in manifest["assets"] if p["name"].endswith(".tar.zst")}
    dockerfile = runtime["checksum"](HERE.parents[1] / "Dockerfile")
    require(lxc["dockerfile_sha256"] == oci["dockerfile_sha256"] == dockerfile,
            "Unexpected image build input")
    require(len(expected) == 2 and set(lxc["lxc"]) == set(expected), "Wrong LXC set")
    result = {}
    for name, report in lxc["lxc"].items():
        require(report["sha256"] == expected[name], "LXC digest mismatch")
        result[name] = check_runtime(report, runtime["LXC"])
    image = oci["oci"]
    require(image["user"] == "10001:10001" and image["platform"] == "linux-amd64"
            and runtime["DIGEST"].fullmatch(image["image_id"]) and image["diff_ids"]
            and all(runtime["DIGEST"].fullmatch(d) for d in image["diff_ids"]), "Missing layer identity")
    return {"lxc": result, "oci": {**check_runtime(image, runtime["OCI"]), "image_id": image["image_id"],
                                   "diff_ids": image["diff_ids"]}}


def check_inventories(folder, meta, manifest):
    expected = {"native-payload-" + platform: "native-payload.json" for platform in native["PLATFORMS"]}
    expected.update({"lxc-inventory": "lxc-inventory.json", "oci-inventory": "oci-inventory.json"})
    prefix = "try-" + meta["run_attempt"] + "-"
    require(not folder.is_symlink() and set(folder.iterdir()) == {folder / (prefix + k) for k in expected},
            "Unexpected or missing inventory directories")
    reports, pins = {}, {}
    for group, name in expected.items():
        d = folder / (prefix + group)
        path = d / name
        require(not d.is_symlink() and set(d.iterdir()) == {path}, "Unexpected inventory files")
        report = read(path)
        identity(report, meta)
        reports[group] = report
        pins[group] = runtime["checksum"](path)
    platforms = {k: reports["native-payload-" + k] for k in native["PLATFORMS"]}
    summary = native["validate_reports"](platforms, manifest)
    return dict(native=summary, reports_sha256=pins,
                **runtime_reports(manifest, reports["lxc-inventory"], reports["oci-inventory"]))


def module_rows(scope, matrix, recovery, qualification):
    """Use only the already verified per-attempt inputs. No positive default for a missing test."""
    positions = {(row["id"], row["arch"]): row for row in matrix["providers"]}
    routes = {row["id"]: row for row in recovery["completed"]}
    q = {p["id"]: p for p in qualification["providers"]}
    require(len(positions) == len(matrix["providers"]) == len(q) * 2 and
            len(q) == len(qualification["providers"]) and q.keys() == scope["providers"].keys()
            and len(routes) == len(recovery["completed"]) and routes.keys() <= q.keys(),
            "Ambiguous scope or targets")
    results = []
    for name, status in sorted(q.items()):
        role_status = scope["providers"][name]
        same(status["covered"], role_status["service_eligible"], "bounded service roles")
        same(status["preview"], role_status["lab_only"], "lab-only roles")
        roles = sorted(status["covered"] + status["preview"])
        same(roles, role_status["lab_qualified"], "qualified lab roles")
        modules = {}
        for arch in ARCHES:
            target = positions[name, arch]
            same(target["restored_routing"]["tested_roles"], roles, "recovered package role binding")
            modules[arch] = target["module_sha256"]
        require(modules["x86_64"] != modules["aarch64"], "Reused architecture")
        route = routes.get(name)
        if route:
            same(route["module_sha256"], modules["x86_64"], "targeted recovery module")
        results.append({"id": name, "service_eligible": status["covered"], "lab_only": status["preview"],
                        "lab_qualified": roles,
                        "restored_package_roles": roles, "trial_module_sha256": modules,
                        "targeted_recovery_x86_64": route,
                        "missing_production_evidence": {k: list(migration["RECEIPTS"][k])
                                                        for k in status["missing"]}})
    return results


def ledger(bundle, receipts, reports, statuses):
    meta = script("signed-candidate-packages")["context"]()
    expect = dict(source_commit=meta["source_sha"], run_id=meta["run_id"], run_attempt=meta["run_attempt"])
    assets = RC["ASSETS"] | RC["METADATA"]
    require(not bundle.is_symlink() and set(bundle.iterdir()) == {bundle / k for k in assets | {"SHA256SUMS"}}
            and all(p.is_file() and not p.is_symlink() for p in bundle.iterdir()), "Incomplete trial files")
    docs = {k: (bundle / k).read_bytes() for k in RC["METADATA"]}
    hashes = {k: runtime["checksum"](bundle / k) for k in assets}
    sizes = {k: (bundle / k).stat().st_size for k in assets}
    result = RC["check_evidence"](docs, hashes, sizes, expect["source_commit"], expect["run_id"], expect["run_attempt"], receipts)
    scope = RC["decode"](docs["TECHNICAL-SCOPE.json"])
    manifest = RC["decode"](docs["RC-MANIFEST.json"])
    inventories = check_inventories(reports, expect, manifest)
    q = read(statuses)
    require(q["source_sha256"] == migration["qualification_source"](), "Stale qualification inputs")
    matrix = read(receipts / "signed-candidate-package-matrix/candidate-package-matrix.json")
    recovery = read(receipts / "scoped-provider-recovery/provider-recovery.json")
    providers = module_rows(scope, matrix, recovery, q)
    return dict(expect, schema=1, scope="trial_only", production_qualified=False, approvals_issued=0,
                qualification_source_sha256=q["source_sha256"], inventories=inventories, trial=result,
                restored_role_checks=matrix["restored_role_checks"],
                restored_pre_worker_denials=matrix["restored_pre_worker_denials"],
                missing_receipts=sum(len(p["missing_production_evidence"]) for p in providers),
                providers=providers)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("bundle", "receipts", "reports", "statuses", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    args = parser.parse_args()
    summary = ledger(args.bundle, args.receipts, args.reports, args.statuses)
    with args.output.open("x", encoding="utf-8") as out:
        json.dump(summary, out, sort_keys=True, indent=2)
        out.write("\n")
    print("PASS trial ledger", len(summary["providers"]), "providers,",
          summary["restored_role_checks"], "role checks,", summary["missing_receipts"],
          "outstanding production receipts. No approvals issued.")


if __name__ == "__main__":
    main()
