#!/usr/bin/env python3
"""Check approved expansion separately from compiled 37-provider RC catalog."""
import argparse
import json
import re
import subprocess
from collections import Counter
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
ROLES=("b-in","b-out","r-in","r-out")
FIELDS=("backup_input","backup_output","restore_input","restore_output")
STATES={"planned","candidate","preview","lab_verified","field_verified","ready_scoped"}
# Current proposals and online reconciliation use the same common inputs.
# Archived records remain historical requirements only.
COMMON_SOURCES = frozenset({
    "rust/Cargo.toml", "rust/Cargo.lock", "rust/src/dynamic_plugins.rs",
    "rust/src/age_format.rs", "rust/src/age_runtime.rs", "rust/src/lib.rs",
    "rust/src/archive.rs", "rust/src/chunk_store.rs", "rust-server/Cargo.toml",
    "rust-server/Cargo.lock", "rust-server/src/main.rs", "rust-server/src/security.rs",
})


def validate_receipt_identity(record, preview):
    """Check identities retained from the online reconciliation, without network access."""
    pins = record["source_blobs"]
    matrix_paths = {".github/workflows/virtual-storage-r423.yml", ".github/workflows/dynamic-plugins-v1.yml"}
    seen_runs = {}
    seen_jobs = {}

    def add(row, prefix="", job_key="job_id"):
        if not isinstance(row, dict):
            raise ValueError("Invalid job receipt")
        run, job = row.get(prefix + "run_id"), row.get(job_key)
        head, attempt = row.get(prefix + "evidence_head_sha"), row.get(prefix + "run_attempt")
        workflow = row.get(prefix + "workflow")
        if (any(type(n) is not int or n <= 0 for n in (run, job, attempt))
                or not isinstance(head, str) or not re.fullmatch(r"[a-f0-9]{40}", head)
                or not isinstance(workflow, str) or not re.fullmatch(r"\.github/workflows/[A-Za-z0-9_.-]+\.yml", workflow)
                or workflow not in pins or (prefix and workflow not in matrix_paths)):
            raise ValueError("Missing or unpinned job identity")
        identity = (head, attempt, workflow)
        if seen_runs.setdefault(run, identity) != identity or seen_jobs.setdefault(job, run) != run:
            raise ValueError("Conflicting job identity")

    if preview:
        add(record)
        add(record, "matrix_", "matrix_linux_job_id")
    else:
        rows = record.get("runs")
        if not isinstance(rows, list) or len(rows) != 2:
            raise ValueError("Missing scoped job receipts")
        for row in rows:
            add(row)


def validate_current_evidence(item, root=ROOT):
    """Enforce the current source set before validating every supplied digest."""
    for field in ("scoped_readiness", "preview_evidence"):
        record = item.get(field)
        if record is None:
            continue
        pins = record.get("source_blobs") if isinstance(record, dict) else None
        if not isinstance(pins, dict) or not COMMON_SOURCES.issubset(pins):
            raise ValueError("Current evidence missing shared source pins")
        validate_receipt_identity(record, field == "preview_evidence")
    validate_scoped_ready(item, root)
    validate_preview(item, root)


# Source-bound operational readiness is NOT production qualification, nor
# permission to execute a task. Git blob IDs are traceability, not signatures.
# Exact-head shared broker, package, security and production gates remain.
def validate_scoped_ready(p,root=ROOT):
    ready={r for r,s in p["role_status"].items() if s=="ready_scoped"}
    record=p.get("scoped_readiness")
    if not ready:
        if record is not None: raise ValueError("Stale scoped readiness record")
        return
    if not isinstance(record,dict) or record.get("schema")!=1 or record.get("scope")!="linux_x86_64_local_admin_signed_task":
        raise ValueError("Missing or unsupported scoped readiness")
    roles=record.get("roles",[])
    if not isinstance(roles,list) or len(roles)!=len(set(roles)) or set(roles)!=ready or not ready<=set(p["roles"]):
        raise ValueError("Scoped readiness role mismatch")
    if not re.fullmatch(r"[a-f0-9]{40}",record.get("source_commit","")) or not all(isinstance(record.get(k),str) and record[k].strip() for k in ("scope_it","scope_en")):
        raise ValueError("Missing scoped source or bilingual limitations")
    runs=record.get("runs")
    if not isinstance(runs,list) or len(runs)!=2 or {r.get("kind") for r in runs}!={"native_provider","hardened_server"} or any(
        r.get("conclusion")!="success" or any(type(r.get(k)) is not int or r[k]<=0 for k in ("run_id","job_id")) for r in runs):
        raise ValueError("Missing successful native and hardened server evidence")
    # The native and server stages can share one integration job only if
    # their distinct successful log markers cover every promoted role.
    native=next(r for r in runs if r["kind"]=="native_provider")
    server=next(r for r in runs if r["kind"]=="hardened_server")
    if (native["run_id"],native["job_id"])==(server["run_id"],server["job_id"]):
        marker=native.get("log_marker")
        expected={f"PASS hardened signed server route {p['id']} {r}" for r in ready}
        markers=server.get("log_markers")
        if not isinstance(marker,str) or not marker.startswith("PASS ") or not isinstance(markers,list) or set(markers)!=expected or marker in expected:
            raise ValueError("Missing distinct native and per-role server log evidence")
    blobs=record.get("source_blobs")
    required={f"rust/plugins/{p['id']}/src/lib.rs",f"rust/plugins/{p['id']}/Cargo.toml",
        "rust/src/dynamic_task.rs","rust/src/protected_config.rs","rust/src/https_object.rs",
        "rust/src/cloud_drive.rs","rust/src/execution_policy.rs","rust/src/plugin_diagnostics.rs",
        "rust/src/bin/multi-backup-plugin-host.rs","rust/src/bin/multi-backup-native.rs",
        "rust-server/src/dynamic_inventory.rs","rust-server/src/main.rs","rust-server/public/app.js",
        "scripts/ci/dynamic-server-live.sh","scripts/ci/signed-task-fixture.sh"}
    if p["id"] in {"redis","etcd","ldap","raw-disk","libvirt","mongodb"}:
        required.update({"rust/plugins/database-snapshot-common/linux.rs","scripts/ci/signed-admin-task-fixture.sh"})
    if p["id"]=="mongodb":
        required.update({"scripts/ci/signed-admin-media-fixture.sh","scripts/ci/mongodb-live.sh",".github/workflows/mongodb-live.yml"})
    if p["id"]=="libvirt":
        required.add("rust/src/chunk_store.rs")
    if p["id"] in {"optical-rdx","restic-borg-import"}:
        required.update({"scripts/ci/signed-admin-task-fixture.sh","scripts/ci/signed-admin-media-fixture.sh",
                         "scripts/ci/rdx-restic-live.sh",".github/workflows/rdx-restic-live.yml"})
        required.add("rust/plugins/removable/src/adapter.rs" if p["id"]=="optical-rdx" else "rust/plugins/database-snapshot-common/linux.rs")
    # Network-provider qualification requires exact native adapter, service
    # fixture and hardened API traceability, not only the common broker.
    network={
        "http":("https-object",["rust/plugins/http/src/adapter.rs","scripts/ci/https-object-fixture.py"]),
        "ftp-ftps":("ftps-object",["rust/plugins/ftp-ftps/src/adapter.rs","rust/plugins/ftp-ftps/src/unique.rs","scripts/ci/ftps-object-fixture.py"]),
        "swift":("swift-object",["rust/plugins/swift/src/adapter.rs"]),
        "azure-blob":("azure-object",["rust/plugins/object-cloud-common/adapter.rs","scripts/ci/azure-object-setup.py"]),
        "removable":("media-object",["rust/plugins/removable/src/adapter.rs"]),
        "zfs":("snapshot-send",["rust/plugins/snapshot-common/snapshot_send.rs","rust/plugins/snapshot-common/snapshot_archive.rs","rust/plugins/snapshot-common/snapshot_receive.rs"]),
        "btrfs":("snapshot-send",["rust/plugins/snapshot-common/snapshot_send.rs","rust/plugins/snapshot-common/snapshot_archive.rs","rust/plugins/snapshot-common/snapshot_receive.rs"]),
    }
    if p["id"]=="rados":
        required.update({"rust/plugins/rados/src/adapter.rs","rust/plugins/rados/src/rados_object_helper.py",
                         "scripts/ci/signed-admin-task-fixture.sh","scripts/ci/signed-admin-media-fixture.sh",
                         "scripts/ci/rados-object-client.sh","scripts/ci/rados-object-field.sh","scripts/ci/ceph-rgw-kind-cluster.sh",
                         "scripts/ci/ceph-assert-cluster.py","scripts/ci/ceph-osd-crush-align.py","scripts/ci/ceph-osd-node-align.py",
                         ".github/workflows/ceph-rgw-s3-real-r049.yml"})
    if p["id"] in {"container","registry","bitbucket","openstack"}:
        required.update({"rust/plugins/database-snapshot-common/linux.rs","rust/plugins/forge-archive-common/adapter.rs",
                         "rust/plugins/bounded-artifact-common/format.rs","scripts/ci/signed-admin-media-fixture.sh",
                         "scripts/ci/native-artifact-reimport-r385.sh",".github/workflows/native-artifact-reimport-r385.yml"})
        if native["run_id"]!=server["run_id"] or native["job_id"]!=server["job_id"] or native.get("log_marker")!=f"PASS {p['id']} genuine native artifact export and independent import/content verification; bounded signed handoff only; no remote service qualification":
            raise ValueError("Missing exact independent native reimport evidence")
    if p["id"] in {"opensearch","influxdb","cassandra","gitea"}:
        pid = p["id"]
        workflow = ".github/workflows/provider-native-recovery.yml"
        harness = "scripts/ci/native-provider-recovery.sh"
        required.update({workflow,harness,"scripts/ci/native-recovery-archive.py",
                         "rust/plugins/database-snapshot-common/linux.rs","rust/plugins/forge-archive-common/adapter.rs",
                         "scripts/ci/signed-admin-media-fixture.sh","scripts/ci/signed-admin-task-fixture.sh"})
        if pid != "gitea":
            required.add("rust/plugins/bounded-artifact-common/format.rs")
        proof = record.get("readback", {})
        receipt = proof.get("receipt", {})
        archive = proof.get("archive", {})
        image = receipt.get("image", "")
        if (set(roles) != {"b-in","r-out"} or native.get("workflow") != workflow
                or any(native.get(k) != server.get(k) for k in ("workflow","run_id","job_id","run_attempt","evidence_head_sha"))
                or native.get("log_marker") != f"PASS {pid} native export and independent readback from signed administrator recovery"
                or receipt.get("provider") != pid or receipt.get("schema") != 1
                or receipt.get("run") != str(native["run_id"]) or receipt.get("attempt") != str(native["run_attempt"])
                or receipt.get("source") != native.get("evidence_head_sha")
                or receipt.get("production") is not False or receipt.get("administrator_route") is not True
                or receipt.get("native_readback") is not True or receipt.get("roles") != roles
                or type(receipt.get("bytes")) is not int or not 0 < receipt["bytes"] <= 8 * 1024 * 1024
                or not re.fullmatch(r"[a-z0-9/]+@sha256:[a-f0-9]{64}", image)
                or ("image=" + image) not in (root/harness).read_text()
                or any(not re.fullmatch("[a-f0-9]{64}",receipt.get(k,"")) for k in ("artifact_sha256","module_sha256"))
                or archive.get("name") != f"try-{native['run_attempt']}-native-recovery-{pid}"
                or not re.fullmatch("sha256:[a-f0-9]{64}",archive.get("digest",""))
                or type(archive.get("id")) is not int or archive["id"] <= 0):
            raise ValueError("Missing or mismatched native readback proof")
    if p["id"]=="imap":
        required.update({"rust/plugins/database-snapshot-common/linux.rs","rust/plugins/forge-archive-common/adapter.rs",
                         "rust/plugins/bounded-artifact-common/format.rs","scripts/ci/signed-admin-media-fixture.sh",
                         "scripts/ci/imap-native-reimport-r391.sh",".github/workflows/imap-native-reimport-r391.yml"})
        if native["run_id"]!=server["run_id"] or native["job_id"]!=server["job_id"] or native.get("log_marker")!="PASS imap genuine Dovecot export and independent mailbox import/content verification; bounded signed mbox handoff only; no remote service qualification":
            raise ValueError("Missing exact independent Dovecot native reimport evidence")
    if p["id"]=="hyperv":
        required.update({"rust/plugins/database-snapshot-common/linux.rs","rust/plugins/hyperv/src/adapter.rs",
                         "scripts/ci/signed-admin-media-fixture.sh","scripts/ci/hyperv-reimport-r387.sh",
                         ".github/workflows/hyperv-reimport-r387.yml"})
        if native["run_id"]!=server["run_id"] or native["job_id"]!=server["job_id"] or native.get("log_marker")!="PASS hyperv genuine native artifact export and independent import/content verification; bounded signed handoff only; no remote service qualification":
            raise ValueError("Missing exact independent VHDX native reimport evidence")
    if p["id"]=="clickhouse":
        required.update({"rust/plugins/database-snapshot-common/linux.rs","scripts/ci/signed-admin-task-fixture.sh",
                         "scripts/ci/signed-admin-media-fixture.sh","scripts/ci/native-archive-expansion-live.sh",
                         ".github/workflows/native-archive-expansion-live.yml"})
    if p["id"]=="rsync":
        required.update({"rust/plugins/rsync/src/adapter.rs","scripts/ci/signed-admin-task-fixture.sh","scripts/ci/signed-admin-media-fixture.sh","scripts/ci/ssh-live-bidirectional-r206.sh",".github/workflows/ssh-live-bidirectional-r206.yml"})
    if p["id"]=="ftp-ftps":
        retired="rust/plugins/ftp-ftps/src/ftps_unique_helper.py"
        if (root/retired).exists() or (root/retired).is_symlink() or isinstance(blobs,dict) and retired in blobs:
            raise ValueError("FTPS scoped evidence requires native-only implementation")
    if p["id"] in network:
        fixture,extra=network[p["id"]]
        required.update({"scripts/ci/signed-admin-task-fixture.sh","scripts/ci/signed-admin-media-fixture.sh",
                         f"scripts/ci/{fixture}-live.sh",f".github/workflows/{fixture}-live.yml",*extra})
    if not isinstance(blobs,dict) or not required<=set(blobs) or not any(k.startswith("scripts/ci/") and (k not in required or (p["id"] in {"opensearch","influxdb","cassandra","gitea"} and k=="scripts/ci/native-provider-recovery.sh") or k=="scripts/ci/rdx-restic-live.sh" or (p["id"]=="rsync" and k=="scripts/ci/ssh-live-bidirectional-r206.sh") or (p["id"]=="mongodb" and k=="scripts/ci/mongodb-live.sh") or (p["id"]=="rados" and k=="scripts/ci/rados-object-field.sh") or (p["id"]=="clickhouse" and k=="scripts/ci/native-archive-expansion-live.sh") or (p["id"] in {"container","registry","bitbucket","openstack"} and k=="scripts/ci/native-artifact-reimport-r385.sh") or (p["id"]=="hyperv" and k=="scripts/ci/hyperv-reimport-r387.sh") or (p["id"]=="imap" and k=="scripts/ci/imap-native-reimport-r391.sh") or (p["id"] in network and k==f"scripts/ci/{network[p['id']][0]}-live.sh")) for k in blobs) or not any(k.startswith(".github/workflows/") for k in blobs):
        raise ValueError("Incomplete scoped source traceability")
    for name,expected in blobs.items():
        path=root/name
        if Path(name).is_absolute() or ".." in Path(name).parts or not path.is_file() or path.is_symlink() or path.resolve()!=root.resolve()/name or not re.fullmatch(r"[a-f0-9]{40}",expected):
            raise ValueError("Invalid scoped source pin")
        actual=subprocess.check_output(["git","hash-object","--no-filters","--",str(path)],cwd=root,text=True).strip()
        if actual!=expected:
            raise ValueError("Scoped readiness source changed: "+name+"; requalify or downgrade")
    return True
# Preview is a traceable experimental label, never a READY substitute.
# A positive artifact handoff does not imply positive provider API acceptance;
# negative boundary/unit evidence remains explicitly distinguishable.
def validate_preview(p,root=ROOT):
    preview={r for r,s in p["role_status"].items() if s=="preview"}
    record=p.get("preview_evidence")
    if not preview:
        if record is not None: raise ValueError("Stale preview evidence")
        return
    if not isinstance(record,dict) or record.get("schema")!=1 or record.get("scope")!="experimental_bounded_not_production":
        raise ValueError("Missing experimental Preview scope")
    roles=record.get("roles",[])
    if not isinstance(roles,list) or len(roles)!=len(set(roles)) or set(roles)!=preview or not preview<=set(p["roles"]):
        raise ValueError("Preview role mismatch")
    basis=record.get("basis")
    if basis not in {"unit_guard","signed_boundary","signed_artifact_handoff"}:
        raise ValueError("Invalid Preview evidence basis")
    if record.get("conclusion")!="success" or any(type(record.get(k)) is not int or record[k]<=0 for k in ("run_id","job_id","matrix_run_id","matrix_linux_job_id")):
        raise ValueError("Missing successful Preview CI evidence")
    if not re.fullmatch(r"[a-f0-9]{40}",record.get("source_commit","")) or not isinstance(record.get("limitations"),str) or not record["limitations"].strip():
        raise ValueError("Missing Preview source or limitations")
    markers=record.get("markers")
    if not isinstance(markers,list) or not markers or any(not isinstance(m,str) or not m.strip() for m in markers):
        raise ValueError("Missing Preview test evidence markers")
    if basis=="signed_artifact_handoff":
        expected={f"PASS hardened signed server route {p['id']} {r}" for r in preview}
        if not expected<=set(markers) or not any(m.startswith("PASS ") and m not in expected for m in markers):
            raise ValueError("Missing distinct artifact and per-role route evidence")
    blobs=record.get("source_blobs")
    required={f"rust/plugins/{p['id']}/src/lib.rs",f"rust/plugins/{p['id']}/Cargo.toml",
        "rust/src/dynamic_task.rs","rust/src/dynamic_plugins.rs","rust/src/protected_config.rs","rust/src/https_object.rs",
        "rust/src/cloud_drive.rs","rust/src/execution_policy.rs","rust/src/bin/multi-backup-plugin-host.rs",
        "rust/src/bin/multi-backup-native.rs","rust-server/src/dynamic_inventory.rs","rust-server/src/main.rs",
        "scripts/ci/signed-task-fixture.sh",".github/workflows/dynamic-plugins-v1.yml"}
    families={
        "unit_guard": {
            "gcs": {"rust/plugins/object-cloud-common/adapter.rs",".github/workflows/azure-object-live.yml"},
            **{i:{"rust/plugins/native-read-expansion-common/adapter.rs","rust/plugins/database-snapshot-common/linux.rs",".github/workflows/native-cloud-remaining-r382.yml"} for i in ("b2-native","azure-files","oci-object","storj-native","sia","mega","proton-drive")}},
        "signed_boundary": {
            **{i:{"rust/plugins/mounted-file-common/adapter.rs","scripts/ci/mounted-family-live.sh"} for i in ("beegfs","orangefs","daos","xrootd","dcache")},
            "box":{"rust/plugins/native-cloud-common/adapter.rs","rust/plugins/native-cloud-common/api.rs","scripts/ci/signed-native-cloud-boundaries.sh"},
            **{i:{"rust/plugins/cloud-create-common/adapter.rs",f"rust/plugins/{i}/src/provider.rs","scripts/ci/signed-native-cloud-boundaries.sh"} for i in ("seafile","pcloud")},
            "kdrive":{"rust/plugins/remote-file-common/adapter.rs","scripts/ci/signed-kdrive-boundaries.sh"}},
        "signed_artifact_handoff":{
            **{i:{"rust/plugins/forge-archive-common/adapter.rs","rust/plugins/database-snapshot-common/linux.rs","rust/plugins/bounded-artifact-common/format.rs","scripts/ci/bounded-artifact-live.sh","scripts/ci/bounded-artifact-fixture.py",".github/workflows/bounded-artifact-live.yml"} for i in ("opensearch","cassandra","influxdb","openstack","hyperv","xen","container","registry","bitbucket","imap")},
            **{i:{"rust/plugins/forge-archive-common/adapter.rs","rust/plugins/database-snapshot-common/linux.rs","rust/plugins/service-artifact-common/format.rs","scripts/ci/service-artifact-live.sh","scripts/ci/service-artifact-fixture.py",".github/workflows/provider-expansion-r381.yml"} for i in ("mssql","ad","m365","gworkspace","cmis")},
            **{i:{"rust/plugins/forge-archive-common/adapter.rs","rust/plugins/database-snapshot-common/linux.rs","scripts/ci/native-archive-expansion-live.sh",".github/workflows/native-archive-expansion-live.yml"} for i in ("gitea","gitlab")}}}
    if p["id"] not in families[basis]:
        raise ValueError("Preview evidence basis not authorized for provider")
    required.update(families[basis][p["id"]])
    if basis=="signed_artifact_handoff":
        required.add("scripts/ci/signed-admin-media-fixture.sh")
    if not isinstance(blobs,dict) or not required<=set(blobs):
        raise ValueError("Incomplete Preview source traceability")
    for name,expected in blobs.items():
        path=root/name
        if Path(name).is_absolute() or ".." in Path(name).parts or not path.is_file() or path.is_symlink() or path.resolve()!=root.resolve()/name or not re.fullmatch(r"[a-f0-9]{40}",expected):
            raise ValueError("Invalid Preview source pin")
        actual=subprocess.check_output(["git","hash-object","--no-filters","--",str(path)],cwd=root,text=True).strip()
        if actual!=expected:
            raise ValueError("Preview source changed: "+name+"; revalidate or downgrade")
    return True
def main():
    if not __debug__:
        raise SystemExit("Expansion checks require Python assertions")
    parser=argparse.ArgumentParser()
    parser.add_argument("--catalog",type=Path,required=True)
    parser.add_argument("--out",type=Path,required=True)
    a=parser.parse_args()
    backlog=json.loads((ROOT/"docs/PROVIDER_EXPANSION_BACKLOG.json").read_text())
    original=json.loads(a.catalog.read_text())
    original_ids={p["id"] for p in original}
    items=backlog["proposals"]
    assert backlog["status"]=="approved_implementation_backlog"
    assert len(items)==53 and len({p["id"] for p in items})==53
    assert len(original_ids)==len(original)==37
    assert not original_ids.intersection(p["id"] for p in items)
    assert sum(len(p["roles"]) for p in items)==156
    work=json.loads((ROOT/"docs/operations/expansion-workflows.json").read_text(encoding="utf-8"))
    implemented={p["id"] for p in items if any(s!="planned" for s in p["role_status"].values())}
    if set(work)!=implemented:
        raise SystemExit("Expansion workflow coverage mismatch: "+",".join(sorted(set(work)^implemented)))
    for pid,w in work.items():
        if not w.get("commands") or any(not w.get(lang,{}).get(k,"").strip() for lang in ("it","en") for k in ("source","backup","restore","retention")):
            raise SystemExit("Incomplete bilingual expansion workflow: "+pid)
    all_counts=Counter()
    tranches={}
    for t,expected in [(1,(10,38)),(2,(12,32)),(3,(31,86))]:
        rows=[p for p in items if p["tranche"]==t]
        assert (len(rows),sum(len(p["roles"]) for p in rows))==expected
        counts=Counter()
        for p in rows:
            assert len(p["roles"])==len(set(p["roles"]))
            assert set(p["roles"])<=set(ROLES) and set(p["role_status"])==set(p["roles"])
            assert set(p["role_status"].values())<=STATES
            if any(s in {"lab_verified","field_verified","ready_scoped"} for s in p["role_status"].values()):
                assert p.get("evidence"),f"Missing test evidence: {p['id']}"
            validate_current_evidence(p)
            counts.update(p["role_status"].values())
        all_counts.update(counts)
        tranches[str(t)]={"plugins":len(rows),"applicable_roles":expected[1],"role_counts":dict(counts)}
    compiled_counts=Counter(p[f] for p in original for f in FIELDS)
    assert sum(compiled_counts.values())==148
    report={"schema":1,"scope":"Compiled legacy roles separate from approved expansion; lab_verified is not READY; ready_scoped is local Linux administrator task readiness only, not production release",
            "legacy":{"plugins":37,"applicable_roles":148-compiled_counts["unsupported"],"role_counts":dict(compiled_counts),
                      "providers":[{"id":p["id"],"roles":dict(zip(ROLES,[p[f] for f in FIELDS]))} for p in original]},
            "expansion":{"plugins":53,"applicable_roles":156,"role_counts":dict(all_counts),"tranches":tranches,
                         "providers":[{"id":p["id"],"title":p["title"],"tranche":p["tranche"],"roles":p["role_status"],
                                       "evidence":p.get("evidence"),"scope":p.get("implementation_scope",p["qualification"]),"scoped_readiness":p.get("scoped_readiness"),"preview_evidence":p.get("preview_evidence")} for p in items]}}
    a.out.mkdir(parents=True,exist_ok=True)
    (a.out/"PROVIDER-STATUS-ALL.json").write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
    lines=["# Multi Backup — role status","",
           "Legacy compiled catalog and expansion roadmap are distinct. Preview = experimental evidence only; positive provider field tests may be absent. Lab verified ≠ READY. ready_scoped = Linux x86_64 local admin signed task only; not production qualification.","",
           "| Scope | Plugins | Applicable roles | Status |","|---|---:|---:|---|",
           f"| Legacy | 37 | {report['legacy']['applicable_roles']} | "+", ".join(f"{k}: {v}" for k,v in sorted(compiled_counts.items()))+" |",
           "| Expansion | 53 | 156 | "+", ".join(f"{k}: {v}" for k,v in sorted(all_counts.items()))+" |"]
    for title,rows in [("Legacy catalog",report["legacy"]["providers"])]+[(f"Expansion tranche {t}",[p for p in report["expansion"]["providers"] if p["tranche"]==t]) for t in (1,2,3)]:
        lines.extend(["",f"## {title}","","| Plugin | B-In | B-Out | R-In | R-Out |","|---|---|---|---|---|"])
        for p in rows:
            lines.append("| "+p.get("title",p["id"])+" | "+" | ".join(p["roles"].get(r,"—") for r in ROLES)+" |")
    (a.out/"PROVIDER-STATUS-ALL.md").write_text("\n".join(lines)+"\n")
    print("PASS 90 unique provider IDs, 284 applicable roles across legacy and expansion",dict(compiled_counts),dict(all_counts))
if __name__=="__main__":main()
