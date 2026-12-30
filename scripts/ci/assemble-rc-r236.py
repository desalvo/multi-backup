#!/usr/bin/env python3
"""Collect only already verified, same-run installable software RC artifacts."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import importlib.util

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("platform_verify", HERE / "verify-platform-artifacts-r217.py")
platform = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(platform)

REQUIRED_FAMILIES = {
    "bounded_ready",
    "san_volume_contract",
    "software_pg_agent_gui_k8s",
    "cloud_age_xz_zip64",
    "four_native_installers",
    "lxc_templates",
    "release_security",
    "mandatory_exact_source_security_scan",
    "nvme_tcp_readonly_offline_recovery",
    "clustered_vault_native_contract",
    "signed_module_native_contract",
    "release_notification_contract",
    "real_database",
    "galera_quorum_encrypted_pitr",
    "mysql84",
    "signed_patroni_logical",
    "signed_rdx_restic",
    "ceph_rbd_cephfs",
    "iscsi_tgt",
    "oracle_free",
    "minio_worm_iam",
    "minio_s3_object",
    "openssh_sshfs",
    "webdav_https",
    "lustre_qemu",
    "nfs_smb_gluster",
    "virtual_tape_scsi_and_ltfs",
}


def sha256(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def assemble(platforms, lxc, evidence, sha, out):
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError("Invalid source SHA")
    report = json.loads((evidence / "r218-exact-source-gate.json").read_text())
    jobs = report["jobs"]
    if (report["source_sha"] != sha or report["rc_software_qualified"] is not True
            or report["unsigned_candidate_software_gate"] is not True
            or not isinstance(jobs, dict) or set(jobs) != REQUIRED_FAMILIES
            or jobs.get("virtual_tape_scsi_and_ltfs") != "success"
            or any(value != "success" for value in jobs.values())):
        raise ValueError("No complete same-SHA software gate")
    trial = report.get("technical_trial", False)
    if type(trial) is not bool:
        raise ValueError("Invalid trial flag")
    if trial:
        scope = evidence / "TECHNICAL-SCOPE.json"
        if scope.is_symlink() or not scope.is_file():
            raise ValueError("Missing trial scope")
        scope_bytes = scope.read_bytes()
        proof = json.loads(scope_bytes)
        if (proof["source_commit"] != sha or proof["channel"] != "technical-rc-unsigned"
                or proof["production_qualified"] is not False or proof["release_authorized"] is not False
                or proof["run_id"] != report["run_id"] or proof["run_attempt"] != report["run_attempt"]
                or report["lifecycle"] != "success" or report["ram_fuse"] != "success"
                or len(proof["providers"]) != 90 or proof["package_recoveries"] != 180
                or proof.get("schema") != 2 or proof["eligible_roles"] != 284
                or proof["lab_only_roles"] != 118 or proof["service_eligible_roles"] != 166
                or proof["lab_profile"] != "native-versioned-recovery-v1"
                or type(proof["excluded_preview_roles"]) is not int or proof["excluded_preview_roles"] != 0):
            raise ValueError("Unverified trial")
    records = platform.verify(platforms, sha)
    if (lxc / "SOURCE_SHA").read_text().strip() != sha:
        raise ValueError("Wrong LXC source")
    if lxc.is_symlink() or any(p.is_symlink() or not p.is_file() for p in lxc.iterdir()):
        raise ValueError("Unexpected LXC path")
    images = sorted(lxc.glob("*.tar.zst"))
    if len(images) != 2:
        raise ValueError("Missing LXC templates")
    checks = {}
    for line in (lxc / "SHA256SUMS").read_text().splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  ([A-Za-z0-9._-]+)", line)
        if not match or match[2] in checks:
            raise ValueError("Malformed LXC checksum")
        checks[match[2]] = match[1]
    if set(checks) != {p.name for p in images} | {"SOURCE_SHA"}:
        raise ValueError("LXC checksum inventory mismatch")
    if sha256(lxc / "SOURCE_SHA") != checks["SOURCE_SHA"]:
        raise ValueError("LXC source receipt hash mismatch")
    sources = []
    for r in records:
        source = platforms / r["artifact"] / r["filename"]
        sources.append((source, r["sha256"]))
        if "portable" in r:
            portable = r["portable"]
            sources.append((platforms / r["artifact"] / portable["filename"], portable["sha256"]))
    for p in images:
        sources.append((p, checks[p.name]))
    if trial and len(sources) != 7:
        raise ValueError("Technical trial requires the verified portable Windows archive")
    if len({p.name for p, _ in sources}) != len(sources):
        raise ValueError("Duplicate package filename")
    out.mkdir(parents=False, exist_ok=False)
    assets = []
    for p, digest in sources:
        target = out / p.name
        if p.is_symlink() or not p.is_file():
            raise ValueError("Unsafe package path")
        shutil.copyfile(p, target)
        if sha256(target) != digest:
            raise ValueError("Artifact bytes changed during copy")
        assets.append({"name": p.name, "sha256": digest, "bytes": target.stat().st_size})
    (out / "RC-MANIFEST.json").write_text(json.dumps({
        "version": "0.1.0", "channel": "technical-rc-unsigned" if trial else "rc", "source_sha": sha,
        "run_attempt": report.get("run_attempt"), "production_qualified": False,
        "release_authorized": False, "technical_scope_sha256": hashlib.sha256(scope_bytes).hexdigest() if trial else None,
        **({k: proof[k] for k in ("lab_profile", "lab_only_roles", "service_eligible_roles",
                                 "eligible_roles")} if trial else {}),
        "run_id": report["run_id"], "rc_software_qualified": True,
        "stable_release_certified": False, "physical_hardware_required": False,
        "assets": assets, "field_evidence": {k: v for k, v in report.items()
          if k.endswith("_verified")},
    }, indent=2, sort_keys=True) + "\n")
    shutil.copyfile(evidence / "r218-exact-source-gate.json", out / "GATE-EVIDENCE.json")
    if trial:
        (out / scope.name).write_bytes(scope_bytes)
        shutil.copyfile(HERE.parents[1] / "docs/TECHNICAL_RC.md", out / "TECHNICAL_RC.md")
        shutil.copyfile(HERE.parents[1] / "docs/SERVER_TRIAL_R614.md", out / "SERVER_TRIAL_R614.md")
    (out / "README.txt").write_text(
        ("UNSIGNED TECHNICAL TRIAL. 284 lab roles. 118 restricted to synthetic data. Read TECHNICAL_RC.md and TECHNICAL-SCOPE.json.\n"
         "RC TECNICA NON FIRMATA. 284 ruoli di laboratorio, 118 solo su dati sintetici. Uso di laboratorio, nessun rilascio o uso in produzione.\n"
         if trial else "") +
        "Multi Backup 0.1.0 software-qualified RC candidate\n"
        "Native installers and LXC archives built and tested at the recorded SHA.\n"
        "Physical hardware testing is optional and not implied.\n"
        "macOS ad-hoc signed, Windows unsigned; not a signed stable distribution.\n"
        "Verify SHA256SUMS before use. Preserve existing independent backups.\n"
        "The original package filenames identify the installer recipe, not source revision.\n"
        "See RC-MANIFEST.json and GATE-EVIDENCE.json.\n"
    )
    files = sorted(out.iterdir())
    (out / "SHA256SUMS").write_text("".join(f"{sha256(p)}  {p.name}\n" for p in files))
    return assets


def main():
    parser = argparse.ArgumentParser()
    for flag in ("platforms", "lxc", "evidence", "out"):
        parser.add_argument("--" + flag, type=Path, required=True)
    parser.add_argument("--sha", required=True)
    args = parser.parse_args()
    assets = assemble(args.platforms, args.lxc, args.evidence, args.sha, args.out)
    print(f"PASS: {len(assets)} same-SHA RC software packages; stable certification not claimed")


if __name__ == "__main__":
    main()
