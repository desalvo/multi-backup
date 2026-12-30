"""Generate a CycloneDX component list from a verified internal trial, never a release attestation."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ledger = runpy.run_path(str(HERE / "qualification-ledger.py"))
read, require, same = (ledger[k] for k in ("read", "require", "same"))
components = ledger["native"]["OBS"]
ARCHIVES = ROOT / "packaging/trial/archive-pins.json"


def verify_archives(locks, wheels, reviewed):
    expected = {}
    for graph in locks["components"]:
        for p in graph["packages"]:
            if p["source_kind"] == "workspace-or-path":
                continue
            require(p["source_kind"] == "registry", "New non-registry input requires review")
            key = p["name"] + "-" + p["version"]
            value = p["checksum_or_commit"]
            same(expected.setdefault(key, value), value, "ambiguous crate")
    same({k: p["sha256"] for k, p in reviewed["rust"].items()}, expected, "Rust archive pins")
    same({k: (p["version"], p["sha256"]) for k, p in reviewed["python"].items()},
         {k: (p["version"], p["sha256"]) for k, p in wheels["wheels"].items()}, "wheel pins")
    require(all(p["declaration"].strip() for lang in ("rust", "python")
                for p in reviewed[lang].values()), "Missing license declaration")


def cohort(rows, names, count=6):
    """Each hosted shard generates a fresh key for its assigned providers only."""
    slots = {}
    seen = set()
    order = {n: i % count for i, n in enumerate(sorted(names))}
    for p in rows:
        k = p["arch"], p["id"]
        require(k not in seen and k[1] in order and k[0] in ledger["ARCHES"], "Wrong module target")
        seen.add(k)
        signer = p["signer_sha256"]
        require(ledger["RC"]["DIGEST"].fullmatch(signer), "Missing signer identity")
        same(slots.setdefault((k[0], order[k[1]]), signer), signer, "mixed shard signers")
        same(p["restored_routing"]["signer_sha256"], signer, "restored signer")
    require(seen == {(a, n) for a in ledger["ARCHES"] for n in names}, "Incomplete module coverage")
    require(len(set(slots.values())) == len(slots) == 2 * count, "Reused laboratory key")
    return len(slots)


def module_index(rows, matrix):
    by_id = {r["id"]: r for r in rows}
    require(len(by_id) == len(rows) == 90, "Incomplete provider set")
    targets = matrix["providers"]
    nkeys = cohort(targets, by_id)
    result = []
    for p in targets:
        row = by_id[p["id"]]
        scope = {k: "bounded" for k in row["service_eligible"]}
        require(not set(scope).intersection(row["lab_only"]), "Conflicting role scope")
        scope.update({k: "preview" for k in row["lab_only"]})
        same(sorted(scope), row["lab_qualified"], "laboratory roles")
        same(sorted(scope), sorted(p["roles"]), "module roles")
        same(row["trial_module_sha256"][p["arch"]], p["module_sha256"], "architecture digest")
        for role, status in sorted(scope.items()):
            result.append(dict(provider=p["id"], target=p["arch"], role=role, status="lab_qualified",
                               service=status, versioned_recovery=role in row["lab_only"],
                               module_sha256=p["module_sha256"], package_sha256=p["package_sha256"],
                               signer_sha256=p["signer_sha256"], native_suite=p["native_suite"],
                               missing_production=sorted(row["missing_production_evidence"])))
    require(len(result) == 568, "Incomplete role and architecture matrix")
    return {"signer_count": nkeys, "scope": "lab-only", "production_qualified": False, "roles": result}


def build(meta, reviewed, natives, runtimes, matrix, manifest, pins):
    result = []

    def add(kind, group, name, version=None, digest=None, **details):
        item = {"type": kind, "name": name, "group": group,
                "bom-ref": "mb-" + str(len(result) + 1)}
        if version:
            item["version"] = version
        if digest:
            require(ledger["RC"]["DIGEST"].fullmatch(digest), "Invalid component digest")
            item["hashes"] = [{"alg": "SHA-256", "content": digest}]
        if details:
            item["properties"] = [{"name": "mb:" + k, "value": str(v)} for k, v in sorted(details.items())]
        result.append(item)

    for p in manifest["assets"]:
        add("file", "trial-package", p["name"], digest=p["sha256"])
    for kind in ("rust", "python"):
        for name, p in sorted(reviewed[kind].items()):
            add("library", kind + "-input", name, p.get("version"), p["sha256"],
                declaration=p["declaration"], selected_graphs=",".join(p.get("targets", [])))
    for target, report in sorted(natives.items()):
        for path, p in sorted(report["files"].items()):
            add("file", target, path, digest=p["sha256"], imports=",".join(p.get("imports", [])))
        for name, sha in report["observed"]["fonts"].items():
            add("file", target, name, digest=sha, embedded_in=report["observed"]["gui"])
        for path, obj in pins["helpers"][target].items():
            for kind, name, version in obj["modules"]:
                add("library", target + "-go", name, version, embedded_in=path, record=kind,
                    toolchain=obj["toolchain"], metadata_sha256=obj["metadata_sha256"])
    for image, doc in sorted(runtimes.items()):
        for p in doc["packages"]:
            add("library", image, p["name"], p["version"], architecture=p["architecture"],
                copyright_sha256=p["copyright_file_sha256"])
        for path, p in doc["files"].items():
            add("file", image, path, digest=p["sha256"])
    for row in matrix["providers"]:
        add("library", "linux-" + row["arch"], row["id"], digest=row["module_sha256"],
            signer_sha256=row["signer_sha256"], package_sha256=row["package_sha256"],
            scope="disposable_ci_signer")
    return {"bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
            "metadata": {"component": {"type": "application", "name": "Multi Backup",
                                       "version": meta["source_commit"]},
                         "properties": [{"name": "mb:" + k, "value": v} for k, v in sorted(meta.items())]
                         + [{"name": "mb:scope", "value": "Internal trial. Build inputs are separate from binary observations."}]},
            "components": result}


def collect(bundle, receipts, reports, statuses, output):
    # Re-verify all four receipts, six reports, seven artifacts and the exact reviewed source.
    summary = ledger["ledger"](bundle, receipts, reports, statuses)
    meta = {k: summary[k] for k in ("source_commit", "run_id", "run_attempt")}
    group = receipts / "automated-control-evidence"
    reviewed = read(ARCHIVES)
    verify_archives(read(group / "components.json"), read(group / "python-wheels.json"), reviewed)
    matrix = read(receipts / "signed-candidate-package-matrix/candidate-package-matrix.json")
    index = module_index(summary["providers"], matrix)
    manifest = read(bundle / "RC-MANIFEST.json")

    def report(key):
        path = reports / ("try-" + meta["run_attempt"] + "-" + key)
        name = "native-payload" if key.startswith("native-payload-") else key
        raw = (path / (name + ".json")).read_bytes()
        same(hashlib.sha256(raw).hexdigest(), summary["inventories"]["reports_sha256"][key], "changed inventory")
        return ledger["RC"]["decode"](raw)

    natives = {k: report("native-payload-" + k) for k in components["GUI"]}
    runtimes = {"oci": report("oci-inventory")["oci"], **report("lxc-inventory")["lxc"]}
    sbom = build(meta, reviewed, natives, runtimes, matrix, manifest, components["pins"]())
    result = {}
    for name, content in (("trial.cdx.json", sbom), ("trial-role-matrix.json", {**meta, **index})):
        data = (json.dumps(content, sort_keys=True, separators=(",", ":")) + "\n").encode()
        with (output / name).open("xb") as stream:
            stream.write(data)
        result[name] = hashlib.sha256(data).hexdigest()
    proof = dict(**meta, scope="unsigned_internal_trial", release_authorized=False,
                 production_qualified=False, assets=manifest["assets"], reports=result,
                 inventories=summary["inventories"]["reports_sha256"],
                 receipts=read(bundle / "TECHNICAL-SCOPE.json")["receipt_sha256"],
                 git_inputs=summary["qualification_source_sha256"],
                 source_sha256=read(group / "index.json")["source_sha256"])
    with (output / "trial-provenance.json").open("x", encoding="utf-8") as f:
        json.dump(proof, f, sort_keys=True, indent=2)
    print("Verified", len(result), "reports,", len(sbom["components"]), "component records,",
          len(index["roles"]), "role checks,", index["signer_count"], "disposable keys")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("bundle", "receipts", "reports", "statuses", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    collect(**vars(parser.parse_args()))
