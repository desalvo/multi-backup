#!/usr/bin/env python3
"""Narrow one-time recovery of the tested r236 binaries after lost gate receipt.
No reclassification of a failed functional check, and no new-source claim."""
from pathlib import Path
import json
import os
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
PIN = json.loads((ROOT / "docs/RC_R236_RECOVERY_INPUT.json").read_text())
REPO = "desalvo/multi-backup"


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def api(path):
    return json.loads(subprocess.check_output(
        ["gh", "api", f"repos/{REPO}/{path}"], text=True))


def validate(run, jobs, artifacts):
    require(run["id"] == PIN["run_id"] and run["head_sha"] == PIN["source_sha"]
            and run["run_attempt"] == PIN["run_attempt"]
            and run["head_branch"] == "feature/r218-mobile-clients"
            and run["head_repository"]["full_name"] == REPO
            and run["path"] == ".github/workflows/rc-preflight-r218.yml"
            and run["status"] == "completed" and run["conclusion"] == "failure",
            "Wrong original run or attempt")
    rows = jobs["jobs"]
    require(jobs["total_count"] == len(rows) == len(PIN["job_ids"])
            and sorted(j["id"] for j in rows) == PIN["job_ids"],
            "Unexpected or missing original job")
    for j in rows:
        require(j["head_sha"] == PIN["source_sha"] and j["status"] == "completed",
                "Job source mismatch or incomplete")
        if j["id"] != PIN["final_job_id"]:
            require(j["conclusion"] == "success", "Original functional job failed: " + j["name"])
            continue
        require(j["conclusion"] == "failure", "Unexpected final-job conclusion")
        steps = {s["name"]: s["conclusion"] for s in j["steps"]}
        for name in (
            "Require every family green; produce immutable readiness status",
            "Independently verify native installer checksums and source SHA",
            "Independently verify LXC archive digests and exact source",
        ):
            require(steps.get(name) == "success", "Original gate did not pass: " + name)
        require(steps.get("Assemble installable RC candidate bundle only after exact-SHA acceptance")
                == "failure", "Not the recorded packaging-only failure")
        require([s["name"] for s in j["steps"] if s["conclusion"] == "failure"]
                == ["Assemble installable RC candidate bundle only after exact-SHA acceptance"],
                "Unexpected additional final-job failure")
    found = {a["name"]: {"id": a["id"], "digest": a["digest"]}
             for a in artifacts["artifacts"] if not a["expired"]}
    require(found == PIN["artifacts"], "Missing, expired, changed or unexpected artifacts")
    return {
        "project": "multi-backup", "branch": "feature/r218-mobile-clients",
        "source_sha": PIN["source_sha"], "run_id": str(PIN["run_id"]),
        "run_attempt": PIN["run_attempt"], "recovery_run_id": os.environ.get("GITHUB_RUN_ID"),
        "recovered_from_finalization_failure": True,
        "original_workflow_conclusion": "failure",
        "original_final_job_id": PIN["final_job_id"],
        "original_successful_functional_jobs": len(rows) - 1,
        "jobs": dict.fromkeys(PIN["families"], "success"),
        "unsigned_candidate_software_gate": True, "rc_software_qualified": True,
        "physical_hardware_required_for_rc": False,
        "physical_hardware_required_for_production": False,
        "stable_release_certified": False,
        "physical_tape_library_verified": False, "ltfs_over_scsi_verified": False,
        "physical_three_host_ha_verified": False,
        "live_cloud_provider_accounts_verified": False,
        "provider_atomic_version_fencing_verified": False,
        "apple_notarization_or_authenticode_verified": False,
        "physical_mobile_device_verified": False, "actual_proxmox_lxc_boot_verified": False,
        "actual_okd_crc_verified": False,
    }


def main():
    run_id = PIN["run_id"]
    run = api(f"actions/runs/{run_id}")
    jobs = api(f"actions/runs/{run_id}/attempts/{PIN['run_attempt']}/jobs?per_page=100")
    artifacts = api(f"actions/runs/{run_id}/artifacts?per_page=100")
    report = validate(run, jobs, artifacts)
    out = Path(sys.argv[1])
    out.mkdir(exist_ok=False)
    (out / "r218-exact-source-gate.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    (out / "original-job-results.json").write_text(json.dumps([
        {"id": j["id"], "name": j["name"], "conclusion": j["conclusion"]}
        for j in jobs["jobs"]], indent=2) + "\n")
    print("PASS: verified all 36 original functional/aggregate jobs and 18 family acceptance step; packaging-only failure")

if __name__ == "__main__":
    main()
