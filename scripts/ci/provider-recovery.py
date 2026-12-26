#!/usr/bin/env python3
"""Run native signed task acceptance on disposable Linux runners, without live accounts."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
GROUPS = {
    "service-artifact-live": "mssql ad m365 gworkspace cmis",
    "bounded-artifact-live": "opensearch cassandra influxdb openstack hyperv xen container registry bitbucket imap",
    "native-archive-expansion-live": "clickhouse gitea gitlab",
    "sqlite-online-live": "sqlite",
    "redis-rdb-live": "redis",
    "etcd-snapshot-live": "etcd",
}
SERVICES = {"sqlite", "redis", "etcd", "clickhouse"}


def plan():
    by_id = {row["id"]: row for row in json.loads(
        (ROOT / "docs/PLUGIN_DYNAMIC_MIGRATION.json").read_text())["providers"]}
    routes = {}
    for script, names in GROUPS.items():
        for name in names.split():
            if name in routes or not {"b-in", "r-out"} <= set(by_id[name]["roles"]):
                raise ValueError("Invalid acceptance scope")
            routes[name] = script
    if len(routes) != 21:
        raise ValueError("Unexpected provider count")
    return routes


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def main():
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or os.environ.get("GITHUB_ACTIONS") != "true":
        raise RuntimeError("Requires disposable hosted CI")
    commit = git("rev-parse", "HEAD")
    if commit != os.environ["GITHUB_SHA"] or git("status", "--porcelain", "--untracked-files=no"):
        raise ValueError("Checkout mismatch")
    routes = plan()
    command = ["cargo", "build", "--locked", "--manifest-path"]
    for args in (["rust/Cargo.toml", "--bin", "multi-backup-native", "--bin", "multi-backup-plugin-host"],
                 ["rust-server/Cargo.toml", "--bin", "multi-backup-server"],
                 ["rust/Cargo.toml", "--release", *["-pmulti-backup-plugin-" + n for n in routes]]):
        subprocess.run(command + args, cwd=ROOT, check=True, timeout=1200)
    results = []
    failed = []
    for name, script in routes.items():
        print("Testing", name, flush=True)
        path = ROOT / "scripts" / "ci" / (script + ".sh")
        library = ROOT / "rust/target/release" / ("libmulti_backup_plugin_" + name + ".so")
        before = hashlib.sha256(library.read_bytes()).hexdigest()
        cmd = ["bash", str(path), name]
        if name in {"sqlite", "redis", "etcd"}:
            cmd.insert(0, "sudo")
        try:
            result = subprocess.run(cmd, cwd=ROOT, timeout=420, capture_output=True, check=False)
            lines = result.stdout.splitlines()
            if result.returncode or not any(line.startswith(b"PASS ") for line in lines):
                raise ValueError("Missing recovery result")
            if before != hashlib.sha256(library.read_bytes()).hexdigest():
                raise ValueError("Module changed during recovery")
        except (ValueError, subprocess.TimeoutExpired):
            failed.append(name)
            print("::error::Incomplete provider recovery for " + name, flush=True)
            continue
        results.append({"id": name, "scope": "disposable_service" if name in SERVICES else "artifact_only",
                        "module_sha256": before, "script": path.name, "script_blob": git("rev-parse", "HEAD:scripts/ci/" + path.name),
                        "roles": ["b-in", "r-out"], "admin_route": name != "sqlite"})
        print("PASS signed recovery", name, flush=True)
    if git("status", "--porcelain", "--untracked-files=no"):
        raise RuntimeError("Tracked source changed")
    with Path(sys.argv[1]).open("x", encoding="utf-8") as out:
        json.dump({"source_commit": commit, "run_id": os.environ["GITHUB_RUN_ID"],
                   "run_attempt": os.environ["GITHUB_RUN_ATTEMPT"], "qualified_for_production": False,
                   "completed": results, "failed": failed}, out, sort_keys=True, indent=2)
    if failed or len(results) != len(routes):
        raise SystemExit("Required recovery cases failed: " + ", ".join(failed))


if __name__ == "__main__":
    main()
