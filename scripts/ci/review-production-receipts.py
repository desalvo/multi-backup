"""Read-only preflight of sanitized field summaries before maintainer review.

Never edits the provider manifest or issues acceptance. Only committed summaries
and independently authenticated source jobs can be used for a promotion.
"""
import argparse
import hashlib
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
gate = runpy.run_path(str(HERE / "check-dynamic-migration.py"))
providers = runpy.run_path(str(HERE / "signed-candidate-packages.py"))["inventory"]


def review(directory, source, inventory):
    if directory.is_symlink() or not directory.is_dir():
        raise ValueError("Missing or linked receipt directory")
    expected = {f"{name}-{kind}.json" for name in inventory for kind in gate["RECEIPTS"]}
    found = {p.name for p in directory.iterdir()}
    if not found or found - expected:
        raise ValueError("Empty directory or unexpected files")
    reports = []
    used = set()
    for name, roles in sorted(inventory.items()):
        modules = None
        observed = {}
        for kind in gate["RECEIPTS"]:
            filename = f"{name}-{kind}.json"
            if filename not in found:
                continue
            path = directory / filename
            if (path.is_symlink() or not path.is_file() or path.stat().st_nlink != 1
                    or path.stat().st_size > 32768):
                raise ValueError("Unacceptable receipt file " + filename)
            with path.open("rb") as stream:
                raw = stream.read(32769)
            if len(raw) > 32768:
                raise ValueError("Receipt size exceeded")
            row = json.loads(raw.decode("utf-8"), object_pairs_hook=gate["unique"])
            identity, modules = gate["validate_summary"](row, name, roles, kind, source, modules)
            observed[kind] = {"sha256": hashlib.sha256(raw).hexdigest(),
                              "job_id": identity["job_id"], "run_id": identity["run_id"],
                              "run_attempt": identity["run_attempt"]}
        if modules:
            if used.intersection(modules.values()):
                raise ValueError("Module bytes reused by other providers")
            used.update(modules.values())
        reports.append(dict(id=name, modules=modules, present=observed,
                            missing=sorted(set(gate["RECEIPTS"]) - set(observed))))
    return dict(schema=1, scope="structure_only", source_sha256=source, production_qualified=False,
                approvals_issued=0, summaries_checked=len(found), summaries_missing=len(expected - found),
                providers=reports)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--require-all", action="store_true")
    args = parser.parse_args()
    source = gate["qualification_source"]()
    result = review(args.directory, source, providers())
    if source != gate["qualification_source"]():
        raise ValueError("Tracked source changed")
    with args.output.open("x", encoding="utf-8") as out:
        json.dump(result, out, sort_keys=True, indent=2)
        out.write("\n")
    print("Structure only.", result["summaries_checked"], "checked,",
          result["summaries_missing"], "missing. No approvals issued.")
    if args.require_all and result["summaries_missing"]:
        raise SystemExit("Incomplete evidence set")


if __name__ == "__main__":
    main()
