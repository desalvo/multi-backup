#!/usr/bin/env python3
"""Bind specific regressions to the AgID control inventory. Never approve a review."""
import argparse
import hashlib
import importlib.util
import json
import os
import runpy
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("agid_index", Path(__file__).with_name("agid-review-index.py"))
index = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(index)
PLAN = "docs/AGID_AUTOMATION.json"
# Each test creates its own temporary keys and files. Never turn on the entire
# ignored suite, which also contains tests requiring real isolated services.
SAN = ("fc", "iscsi", "lvm", "nvmeof")
AGE_FIXTURES = frozenset({
    "core:dropbox_client::recovery_tests::pinned_ciphertext_recovery_rejects_bad_revision_hash_and_overwrite",
    "fc:offline_roundtrip::fc_offline_image_recovery_is_create_only_and_key_bound",
    *(p + ":fc_snapshot::raw_restore_tests::raw_writer_refuses_nonblank_and_roundtrips_authenticated_chunks"
      for p in SAN),
})


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def validate(plan):
    controls = plan["controls"]
    require(plan["schema"] == 1 and sorted(controls) == sorted(index.gate.REQUIRED), "Incomplete control plan")
    require(sorted(plan["sources"]) == list("ABCD"), "Expected four reference documents")
    for doc in plan["sources"].values():
        require(re.fullmatch(r"https://www\.agid\.gov\.it/sites/agid/files/2024-06/[A-Za-z0-9_-]+\.pdf", doc["url"])
                and re.fullmatch("[a-f0-9]{64}", doc["sha256"]), "Invalid reference")
    require(len({doc["sha256"] for doc in plan["sources"].values()}) == 4, "Reused reference")
    for name, row in controls.items():
        require(row["sections"] and row["review_it"].strip(), "Missing review scope " + name)
        for section, page in row["sections"].items():
            require(re.fullmatch(r"[1-9]\d*(?:\.[0-9]+)+", section)
                    and type(page) is int and page > 0, "Invalid source section")
        checks = row["checks"]
        require(type(checks) is list and len(set(checks)) == len(checks) >= 2, "Insufficient checks " + name)
        for check in checks:
            require(check in AGE_FIXTURES or re.fullmatch(
                    r"(?:py:[a-z0-9_]+|(?:core|server|agent|github):[a-z0-9_]+(?:::[a-z0-9_]+)+)", check),
                    "Invalid check identifier")
    require(AGE_FIXTURES <= set(controls["B-08"]["checks"]), "Missing offline recovery tests")


    sections = runpy.run_path(str(Path(__file__).with_name("agid-sections.py")))
    require(sections["section_index"](plan) == json.loads(sections["INDEX"].read_bytes()),
            "Control references differ from the verified PDF section index")


def invoke(args, timeout=180):
    # Keep raw output inside the process. A failed test can contain fixture data.
    result = subprocess.run(args, cwd=ROOT, timeout=timeout, capture_output=True, check=False)
    require(result.returncode == 0, "Test process failed")
    return result.stdout, result.stderr


def build(component):
    directory, target, flag = {
        "core": ("rust", "multi_backup_core", ["--lib"]),
        "server": ("rust-server", "multi-backup-server", ["--bin", "multi-backup-server"]),
        "agent": ("rust", "multi-backup-agent", ["--bin", "multi-backup-agent"]),
        "github": ("rust", "multi_backup_plugin_github", ["-p", "multi-backup-plugin-github", "--lib"]),
        **{p: ("rust", "multi_backup_plugin_" + p, ["-p", "multi-backup-plugin-" + p, "--lib"]) for p in SAN},
    }[component]
    data, _ = invoke(["cargo", "test", "--locked", "--manifest-path", directory + "/Cargo.toml",
                      *flag, "--no-run", "--message-format=json"], timeout=1200)
    executables = [item["executable"] for item in map(json.loads, data.splitlines())
                   if item["reason"] == "compiler-artifact" and item["target"]["name"] == target
                   and item["profile"]["test"] and item["executable"]]
    require(len(executables) == 1 and Path(executables[0]).is_file(), "Missing native test binary")
    return executables[0]


def count_passed(kind, name, stdout, stderr):
    if kind == "py":
        report = stderr.decode("utf8", errors="replace")
        result = re.search(r"^Ran ([1-9][0-9]*) tests? in [0-9.]+s\s+OK\s*\Z", report, re.M)
        require(result, "Missing, skipped or incomplete Python tests")
        return int(result.group(1))
    report = stdout.decode("utf8", errors="replace")
    require(f"test {name} ... ok" in report and
            "test result: ok. 1 passed; 0 failed; 0 ignored;" in report, "Missing or skipped Rust test")
    return 1


def test_command(check, bins):
    kind, name = check.split(":", 1)
    if kind == "py":
        return [sys.executable, "-m", "unittest", "discover", "-s", "tests", "-p", "test_" + name + ".py"]
    return [bins[kind], "--exact", name, "--test-threads=1"] + (["--ignored"] if check in AGE_FIXTURES else [])


def exercise(plan):
    validate(plan)
    bins = {key: build(key) for key in ["core", "server", "agent", "github", *SAN]}
    counts = {}
    for control, row in plan["controls"].items():
        for check in row["checks"]:
            if check in counts:
                continue
            kind, name = check.split(":", 1)
            cmd = test_command(check, bins)
            print(control, check, flush=True)
            counts[check] = count_passed(kind, name, *invoke(cmd))
    return counts


def report(commit):
    before = index.review_index(ROOT, commit)
    plan = json.loads((ROOT / PLAN).read_text(encoding="utf-8"))
    counts = exercise(plan)
    return assemble_report(commit, before, plan, counts, os.getenv("GITHUB_RUN_ID"), os.getenv("GITHUB_RUN_ATTEMPT"))


def assemble_report(commit, before, plan, counts, run_id, attempt):
    validate(plan)
    expected = {key for row in plan["controls"].values() for key in row["checks"]}
    require(set(counts) == expected and all(type(n) is int and n > 0 for n in counts.values()),
            "Missing or unexpected control test")
    after = index.review_index(ROOT, commit)
    require(before == after, "Tracked source changed during execution")
    refs = {row["id"]: row for row in before["controls"]}
    for name, row in plan["controls"].items():
        row["pending_internal_review"] = refs[name]["pending"]
        row["tracked_inputs"] = len(refs[name]["candidate_paths"])
    return {**plan, "run_id": run_id, "run_attempt": attempt, "scope": "regression_evidence_only", "approvals_issued": 0, "source_commit": commit,
            "source_sha256": before["source_sha256"], "pending": before["pending"],
            "plan_sha256": hashlib.sha256((ROOT / PLAN).read_bytes()).hexdigest(),
            "checks_passed": len(counts), "individual_tests": sum(counts.values()), "test_counts": counts}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    evidence = report(args.commit)
    with args.output.open("x", encoding="utf-8") as stream:
        json.dump(evidence, stream, sort_keys=True, indent=2, ensure_ascii=False)
        stream.write("\n")
    print("AgID evidence only", len(evidence["controls"]), "control families,",
          evidence["individual_tests"], "checks passed. Internal controls awaiting approval", len(evidence["pending"]))


if __name__ == "__main__":
    main()
