#!/usr/bin/env python3
"""Check exact migration scope; --require-complete blocks a production RC."""
import argparse
import collections
import runpy
import hashlib
import re
import subprocess
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ROLES = ("b-in", "b-out", "r-in", "r-out")
FIELDS = ("backup_input", "backup_output", "restore_input", "restore_output")

def load(path):
    return json.loads(path.read_text(encoding="utf-8"))

def independent(provider):
    """Retirement is architectural. Promotion requires full role evidence below."""
    return provider["migration"] in {"dynamic_candidate", "dynamic_qualified"}


def qualification_source():
    """Bind the attestation to committed runtime, test and workflow inputs."""
    paths = ["rust", "rust-server", "rust-desktop", "scripts", "tests", ".github/workflows"]
    manifest = subprocess.check_output(["git", "ls-tree", "-r", "-z", "HEAD", "--", *paths], cwd=ROOT)
    if not manifest or subprocess.run(["git", "diff", "--quiet", "HEAD", "--", *paths], cwd=ROOT).returncode:
        raise ValueError("Missing or modified qualification source")
    return hashlib.sha256(manifest).hexdigest()


RECEIPTS = {
    "dynamic_field_evidence": ("backup", "integrity", "fresh_restore", "readback", "fault_recovery"),
    "signed_package_evidence": ("authorized_signature", "installation", "revocation", "upgrade", "rollback"),
    "runtime_routing_evidence": ("dispatch", "least_privilege", "denied_unauthorized", "no_static_fallback"),
}


def unique(items):
    result = dict(items)
    if len(result) != len(items):
        raise ValueError("Duplicate receipt field")
    return result


def read_receipt(proof, root):
    """Only public, bounded, tracked summaries. Real signature verification remains mandatory separately."""
    if not re.fullmatch(r"[a-z0-9][a-z0-9_-]*", proof["id"]):
        raise ValueError("Invalid provider id")
    name = f"docs/production-evidence/{proof['id']}-{proof['kind']}.json"
    path = root / name
    if (path.resolve() != root.resolve() / name or not path.is_file()
            or path.stat().st_size > 32768):
        raise ValueError("Missing or unsafe receipt " + name)
    committed = subprocess.check_output(["git", "show", "HEAD:" + name], cwd=root,
                                        stderr=subprocess.DEVNULL)
    if path.read_bytes() != committed or hashlib.sha256(committed).hexdigest() != proof["receipt_sha256"]:
        raise ValueError("Receipt digest or revision mismatch")
    return json.loads(committed, object_pairs_hook=unique)


def require_production_evidence(provider, statuses, source, root=ROOT):
    """Require three different receipts for the same provider, roles, build and module bytes."""
    roles = set(provider["roles"])
    if (provider.get("static_execution_removed") is not True or not roles
            or set(provider.get("dynamic_roles", roles)) != roles
            or any(statuses.get(role) not in {"ready", "ready_scoped"} for role in roles)):
        raise ValueError("Incomplete operational coverage: " + provider["id"])
    verified, _ = observed_receipts(provider, source, root)
    if set(verified) != set(RECEIPTS):
        raise ValueError("Missing evidence: " + provider["id"])


def validate_summary(row, name, roles, key, source, prior=None):
    """Check a sanitized summary without granting trust to the file or its issuer."""
    if (not isinstance(row, dict) or row.get("production_qualified") is not True
            or row.get("scope") != "production" or row.get("source_sha256") != source
            or row.get("kind") != key or row.get("id") != name
            or any(type(row.get(k)) is not int or row[k] < 1 for k in ("run_id", "job_id", "run_attempt"))
            or not isinstance(row.get("roles"), list) or not all(isinstance(v, str) for v in row["roles"])
            or sorted(row["roles"]) != sorted(roles)):
        raise ValueError("Invalid production scope: " + key)
    modules = row.get("modules")
    if (not isinstance(modules, dict) or set(modules) != {"x86_64", "aarch64"}
            or any(not isinstance(v, str) or not re.fullmatch("[0-9a-f]{64}", v) for v in modules.values())
            or len(set(modules.values())) != 2 or (prior is not None and modules != prior)):
        raise ValueError("Module identity mismatch")
    identity = {k: row[k] for k in ("id", "kind", "roles", "run_id", "job_id", "run_attempt",
                                     "source_sha256", "production_qualified", "scope")}
    expected = dict(identity, schema=1, modules=modules,
                    checks={role: dict.fromkeys(RECEIPTS[key], True) for role in roles})
    if json.dumps(row, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise ValueError("Incomplete or mismatched operational receipt " + key)
    return identity, modules


def observed_receipts(provider, source, root):
    """A claim alone cannot remove a pending receipt, even before a promotion."""
    verified = []
    modules = None
    for key in RECEIPTS:
        proof = provider.get(key)
        if not isinstance(proof, dict):
            continue  # Historical text and lab references are not production receipts.
        if (proof.get("kind") != key or proof.get("id") != provider["id"]
                or not isinstance(proof.get("receipt_sha256"), str)
                or not re.fullmatch("[0-9a-f]{64}", proof["receipt_sha256"])):
            raise ValueError("Invalid evidence reference: " + key)
        row = read_receipt(proof, root)
        identity, modules = validate_summary(row, provider["id"], provider["roles"], key, source, modules)
        if json.dumps(proof, sort_keys=True) != json.dumps(
                dict(identity, receipt_sha256=proof["receipt_sha256"]), sort_keys=True):
            raise ValueError("Evidence reference mismatch: " + key)
        verified.append(key)
    return verified, modules


def qualification_report(actual, statuses, source, root=ROOT):
    rows = []
    binaries = set()
    for provider in sorted(actual, key=lambda x: x["id"]):
        name = provider["id"]
        ready = sorted(k for k in provider["roles"] if statuses[name][k] in {"ready", "ready_scoped"})
        verified, modules = observed_receipts(provider, source, root)
        if modules:
            if binaries.intersection(modules.values()):
                raise ValueError("Module reused across providers")
            binaries.update(modules.values())
        if provider["migration"] == "dynamic_qualified":
            require_production_evidence(provider, statuses[name], source, root)
        rows.append(dict(id=name, covered=ready, preview=sorted(set(provider["roles"]) - set(ready)),
                         missing=[k for k in RECEIPTS if k not in verified],
                         qualified=provider["migration"] == "dynamic_qualified"))
    return dict(schema=1, source_sha256=source, providers=rows,
                covered=sum(len(r["covered"]) for r in rows), preview=sum(len(r["preview"]) for r in rows),
                qualified_providers=sum(r["qualified"] for r in rows),
                qualified_roles=sum(len(r["covered"]) for r in rows if r["qualified"]),
                missing_receipts=sum(len(r["missing"]) for r in rows))


def validate_preview_labels(actual, expansion):
    """Fail closed on stale, missing, duplicate or out-of-scope Preview labels."""
    expansion_by_id = {p["id"]: p for p in expansion}
    if len(expansion_by_id) != len(expansion):
        raise ValueError("Duplicate expansion provider")
    seen = set()
    for p in actual:
        pid = p["id"]
        if pid in seen:
            raise ValueError(f"{pid}: duplicate migration provider")
        seen.add(pid)
        label = p.get("experimental_preview")
        if p["origin"] != "expansion":
            if label is not None or pid in expansion_by_id:
                raise ValueError(f"{pid}: invalid non-expansion Preview label or origin")
            continue
        if pid not in expansion_by_id:
            raise ValueError(f"{pid}: unknown expansion provider")
        e = expansion_by_id[pid]
        roles = {r for r, status in e["role_status"].items() if status == "preview"}
        if not roles:
            if label is not None:
                raise ValueError(f"{pid}: unexpected Preview label")
            continue
        if p["migration"] != "dynamic_candidate" or not isinstance(label, dict):
            raise ValueError(f"{pid}: missing or invalid Preview label")
        if label.get("production_qualified") is not False or set(label.get("roles", [])) != roles or len(label.get("roles", [])) != len(roles):
            raise ValueError(f"{pid}: Preview role or production scope mismatch")
        evidence = e["preview_evidence"]
        for key in ("basis", "source_commit", "run_id", "job_id"):
            if key not in label or key not in evidence or label[key] != evidence[key]:
                raise ValueError(f"{pid}: stale Preview evidence field {key}")
    if not set(expansion_by_id).issubset(seen):
        raise ValueError("Missing expansion providers in migration manifest")

def validate_san_raw_declarations(unit, source):
    """Recognize ordinary and generic Rust declarations, not call sites."""
    import re
    expected = {
        "fc_snapshot": {"restore_blank_lun", "write_blank"},
        "nvmeof_snapshot": {"restore_blank_namespace"},
        "lvm_snapshot": {"restore_new_lv"},
    }
    names = ("restore_blank_lun", "restore_blank_namespace", "restore_new_lv", "write_blank")
    # Match the declaration name and either the parameter list or the generic
    # list. Do not parse generic bounds (which may contain nested angle brackets).
    found = {name for name in names if re.search(
        r"(?m)^\s*(?:pub(?:\([^\n]*?\))?\s+)?fn\s+" + name + r"\s*(?:<|\()", source)}
    if found != expected.get(unit, set()):
        raise ValueError(f"{unit}: raw declarations expected {sorted(expected.get(unit, set()))}, found {sorted(found)}")

def main():
    # This gate uses assertions as mandatory security checks. Never allow -O
    # or PYTHONOPTIMIZE to silently remove them.
    if not __debug__:
        raise SystemExit("PRODUCTION RC BLOCKED: migration checks require Python assertions")
    parser = argparse.ArgumentParser()
    parser.add_argument("--catalog", type=Path, required=True)
    parser.add_argument("--require-complete", action="store_true")
    parser.add_argument("--qualification-report", type=Path)
    parser.add_argument("--production-lab", type=Path)
    args = parser.parse_args()
    if args.production_lab and not (args.require_complete and args.qualification_report):
        parser.error("Production software lab requires a complete check and a separate report")
    inventory = load(ROOT / "docs/PLUGIN_DYNAMIC_MIGRATION.json")
    catalog = load(args.catalog)
    expansion = load(ROOT / "docs/PROVIDER_EXPANSION_BACKLOG.json")["proposals"]
    expected = {p["id"]: ("legacy", {r for r, f in zip(ROLES, FIELDS) if p[f] != "unsupported"}) for p in catalog}
    for p in expansion:
        assert p["id"] not in expected, p["id"]
        expected[p["id"]] = ("expansion", set(p["roles"]))
    actual = inventory["providers"]
    assert inventory["required_for_production_rc"] is True
    assert len(actual) == len({p["id"] for p in actual}) == len(expected) == 90
    assert sum(len(p["roles"]) for p in actual) == 284
    complete = []
    validate_preview_labels(actual, expansion)
    core=(ROOT/"rust/src/lib.rs").read_text()
    cli=(ROOT/"rust/src/bin/multi-backup-native.rs").read_text()
    cargo=(ROOT/"rust/Cargo.toml").read_text()
    removed={"swift":("swift_object","legacy-swift"),"http":("https_object::Profile","legacy-http"),"ftp-ftps":("ftps_object","legacy-ftps"),"rsync":("rsync_object","legacy-rsync"),"rados":("rados_object","legacy-rados")}
    for provider,(symbol,feature) in removed.items():
        entry=next(p for p in actual if p["id"]==provider)
        assert entry["static_execution_removed"] is True,entry
        assert feature not in cargo and feature not in core and symbol+"::" not in cli and symbol not in cli,(provider,"static dispatch")
    assert "mod swift_object" not in core and "mod ftps_object" not in core
    assert not (ROOT/"rust/src/ftps_object.rs").exists()
    for module in ("native_object_cloud","media_object","snapshot_send","snapshot_archive","snapshot_receive"):
        assert "mod "+module not in core and not (ROOT/("rust/src/"+module+".rs")).exists(), module
    for provider in ("azure-blob","gcs","removable","zfs","btrfs","sqlite","redis","etcd","ldap","libvirt","raw-disk","optical-rdx","restic-borg-import"):
        entry=next(p for p in actual if p["id"]==provider)
        assert entry["static_execution_removed"] is True,entry
        assert (ROOT/entry["module"]/"Cargo.toml").is_file(),entry
    for module in ("rsync_object","rados_object"):
        assert "mod "+module not in core and not (ROOT/("rust/src/"+module+".rs")).exists()
    assert not (ROOT/"rust/src/swift_object.rs").exists()
    assert "mod adapter" not in (ROOT/"rust/src/https_object.rs").read_text()
    for name in ("media_plugins","tape_robotics"):
        assert "mod "+name not in core and not (ROOT/("rust/src/"+name+".rs")).exists()
        assert name+"::" not in cli
    assert "plugins tape-" not in cli
    tape=next(p for p in actual if p["id"]=="tape-library")
    assert tape["static_execution_removed"] and (ROOT/tape["module"]/"Cargo.toml").is_file()
    assert "plugins mail-server-backup" not in cli and "plugins mail-server-stage-restore" not in cli
    mail=next(p for p in actual if p["id"]=="mail-server")
    assert mail["static_execution_removed"] and (ROOT/mail["module"]/"Cargo.toml").is_file()
    assert "mod database;" not in core and not (ROOT/"rust/src/database.rs").exists()
    assert "database::" not in cli and "plugins database-backup" not in cli and "plugins database-restore-new" not in cli
    for provider in ("postgresql","mysql"):
        entry=next(p for p in actual if p["id"]==provider)
        assert entry["static_execution_removed"] and (ROOT/entry["module"]/"Cargo.toml").is_file()
    assert "mod oracle_rman;" not in core and not (ROOT/"rust/src/oracle_rman.rs").exists()
    assert "oracle_rman::" not in cli and "plugins oracle-rman-media-" not in cli
    oracle=next(p for p in actual if p["id"]=="oracle")
    assert oracle["static_execution_removed"] and (ROOT/oracle["module"]/"Cargo.toml").is_file()
    # Retired mounted provider paths are signed-only in every dispatcher.
    mounted_retired={"gpfs","nfs","smb","glusterfs","sshfs","cephfs","lustre","webdav","posix"}
    for p in actual:
        if p["id"] in mounted_retired:
            assert p["static_execution_removed"] and independent(p), p
    assert 'SIGNED_ONLY_MOUNTED_IDS:&[&str]=&["gpfs","nfs","smb","glusterfs","sshfs","cephfs","lustre","webdav","posix"]' in (ROOT/"rust/src/dynamic_plugins.rs").read_text()
    assert 'signed_only_mounted(input)||crate::dynamic_plugins::signed_only_mounted(output)' in (ROOT/"rust/src/plugin_executor.rs").read_text()
    assert 'signed_only_mounted(plugin)' in (ROOT/"rust/src/mounted_output.rs").read_text()
    assert (ROOT/"rust/src/fs_metadata_archive.rs").read_text().count('signed_only_mounted(provider)')==2
    assert 'signed_only_mounted(&lease.plugin_id)||lease.spec.get("signed").is_some()' in (ROOT/"rust-server/src/cluster_worker.rs").read_text()
    assert 'Static mounted schedule retired' in (ROOT/"rust/src/scheduler.rs").read_text()
    executor=(ROOT/"rust/src/plugin_executor.rs").read_text()
    assert "Store::open" not in executor and "mount_probe::probe" not in executor
    for caller in ("rust/src/bin/multi-backup-native.rs","rust/src/scheduler.rs","rust-server/src/cluster_worker.rs","rust-desktop/src/main.rs"):
        assert "plugin_executor::" not in (ROOT/caller).read_text(), caller
    assert "let preview_executable=false;" in (ROOT/"rust/src/plugins.rs").read_text()
    assert "backup_local_sources" in (ROOT/"rust/src/chunk_store.rs").read_text()
    assert "migration_plan" in (ROOT/"rust/src/scheduler.rs").read_text()
    # The retired vendor DAV CLI and rclone fallback are terminal; portable
    # recovery is independently available through explicit signed HTTPS.
    for provider in ("owncloud","nextcloud"):
        entry=next(p for p in actual if p["id"]==provider)
        assert entry["static_execution_removed"] and independent(entry)
    assert 'Static cloud DAV execution retired' in cli
    assert 'Static cloud DAV execution retired' in (ROOT/"rust/src/cloud_drive.rs").read_text()
    assert 'dav-portable-restore-v1' in (ROOT/"rust/plugins/remote-file-common/adapter.rs").read_text()
    assert 'MULTI_BACKUP_WEBDAV_PASSWORD' not in (ROOT/"rust/src/webdav_output.rs").read_text()
    # Catalog collision exceptions must exactly match independently extracted
    # legacy providers; no metadata-only or partially migrated exception.
    import re
    broker=(ROOT/"rust/src/dynamic_plugins.rs").read_text()
    allow=re.search(r'MIGRATED_CATALOG_IDS:&\[&str\]=&\[(.*?)\];',broker)
    assert allow is not None
    ids=set(re.findall(r'"([a-z0-9-]+)"',allow.group(1)))
    retired_aliases={p["id"] for p in actual if p.get("retired_legacy_admission_alias") is True}
    assert retired_aliases=={"ovirt","vmware","kubernetes","ssh","rbd","nvmeof","lvm","iscsi"}
    ovirt=next(p for p in actual if p["id"]=="ovirt")
    assert ovirt["static_execution_removed"] is True and independent(ovirt)
    # Exact terminal compatibility tombstone, no operational implementation.
    tombstone=(ROOT/"rust/src/ovirt_imageio.rs").read_text()
    assert "pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}" in tombstone
    assert "pub fn backup(_: &Config,_:&Path,_:&Path,_:&str)->Result<LogicalBackup>{Err(RETIRED.into())}" in tombstone
    assert all(x not in tombstone for x in ("engine_get","http_tls","Store::","Command::","fs::"))
    assert "ovirt_imageio" not in (ROOT/"rust/plugins/virtual-storage-common/adapter.rs").read_text()
    assert 'mod imageio;' in (ROOT/"rust/plugins/ovirt/src/lib.rs").read_text()
    assert "multi_backup_core::ovirt_imageio" not in (ROOT/"rust/plugins/ovirt/src/adapter.rs").read_text()
    assert "pub fn backup(config:&Config" in (ROOT/"rust/plugins/ovirt/src/imageio.rs").read_text()
    vmware=next(p for p in actual if p["id"]=="vmware")
    assert vmware["static_execution_removed"] and independent(vmware)
    vt=(ROOT/"rust/src/vmware_ovf.rs").read_text()
    assert "pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}" in vt
    assert "pub fn backup(_: &Profile,_:&Path,_:&Path,_:&str,_:&Path)->Result<Receipt>{Err(RETIRED.into())}" in vt
    assert "pub fn backup_package(_: &Path,_:&Path,_:&Path,_:&Path,_:&str,_:&str,_:&str)->Result<Receipt>{Err(RETIRED.into())}" in vt
    assert "pub fn restore_new(_: &Profile,_:&Path,_:&Path,_:&str,_:&Path,_:&str,_:&str)->Result<Receipt>{Err(RETIRED.into())}" in vt
    assert all(x not in vt for x in ("Store::","Command::","fs::","tar::","fn pinned_source"))
    assert "vmware_ovf" not in (ROOT/"rust/plugins/virtual-storage-common/adapter.rs").read_text()
    assert "mod ovf;" in (ROOT/"rust/plugins/vmware/src/lib.rs").read_text()
    assert "multi_backup_core::vmware_ovf" not in (ROOT/"rust/plugins/vmware/src/adapter.rs").read_text()
    assert "pub fn backup_package(" in (ROOT/"rust/plugins/vmware/src/ovf.rs").read_text()
    kube=next(p for p in actual if p["id"]=="kubernetes")
    assert kube["static_execution_removed"] and independent(kube)
    kt=(ROOT/"rust/src/cluster_resources.rs").read_text()
    assert "pub fn backup(_: &Config,_:&Path,_:&Path,_:&str)->Result<LogicalBackup>{Err(RETIRED.into())}" in kt
    assert "pub fn restore_services(_: &RestoreConfig,_:&Path,_:&Path,_:&str,_:&str)->Result<Value>{Err(RETIRED.into())}" in kt
    assert all(x not in kt for x in ("Store::","http_tls","Command::","fs::","fn validate_list"))
    assert "cluster_resources" not in (ROOT/"rust/plugins/service-bridge-common/adapter.rs").read_text()
    assert "mod resources;" in (ROOT/"rust/plugins/kubernetes/src/lib.rs").read_text()
    assert "multi_backup_core::cluster_resources" not in (ROOT/"rust/plugins/kubernetes/src/adapter.rs").read_text()
    assert "pub fn restore_services_scoped(" in (ROOT/"rust/plugins/kubernetes/src/resources.rs").read_text()
    rbd=next(p for p in actual if p["id"]=="rbd")
    assert rbd["static_execution_removed"] and independent(rbd)
    rt=(ROOT/"rust/src/rbd_native.rs").read_text()
    assert "Static RBD execution retired" in rt
    assert all(x not in rt for x in ("Store::","Command::","fs::","fn ceph_command","archive::","fn output"))
    assert rt.count("Err(RETIRED.into())")==11
    assert "max_transfer_bps" in (ROOT/"rust/plugins/rbd/src/adapter.rs").read_text()
    pbs_core=(ROOT/"rust/src/pbs_native.rs").read_text()
    assert "Static PBS data execution retired" in pbs_core
    assert all(x not in pbs_core for x in ("Store::","Command::","fs::","archive::","fn download_archive"))
    assert pbs_core.count("Err(RETIRED.into())")==8
    assert "max_transfer_bps" in (ROOT/"rust/plugins/pbs/src/adapter.rs").read_text()
    assert "max_transfer_bps" in (ROOT/"rust/plugins/san-common/adapter.rs").read_text()
    # FC uses an independently signed module, not a compiled fallback.
    fc=next(p for p in actual if p["id"]=="fc")
    assert fc["static_execution_removed"] and independent(fc)
    fc_core=(ROOT/"rust/src/fc_snapshot.rs").read_text()
    assert "Static FC execution retired" in fc_core and fc_core.count("Err(RETIRED.into())")==6
    assert all(x not in fc_core for x in ("Store::","OpenOptions","fs::","fn write_blank","fn topology"))
    assert "fc_snapshot::" not in cli and "Static FC execution retired" in cli
    # Guest creation and vzdump launch are module-local with independent
    # explicit local approvals. Compatibility CLI only translates requests.
    assert "r-out-guest" in broker and "guest-restore-v1" in broker
    for pid in ("pbs","proxmox"):
        module=ROOT/"rust/plugins"/pid/"src"
        assert "mod guest_restore;" in (module/"lib.rs").read_text()
        assert "guest-restore-v1" in (module/"adapter.rs").read_text()
        assert "operation_timeout::capture" in (module/"guest_restore.rs").read_text()
    for pid in ("pbs","proxmox"):
        row=next(p for p in actual if p["id"]==pid)
        assert row["static_execution_removed"] and independent(row)
    for unit,count in (("pve_media",2),("pve_archive",3),("pve_guest_restore",1),("pbs_pve_guest_restore",1)):
        source=(ROOT/"rust/src"/(unit+".rs")).read_text()
        assert source.count("Err(RETIRED.into())")==count
        assert all(x not in source for x in ("Command::","Store::","fs::","http_tls","OpenOptions"))
        assert unit+"::" not in cli
    inv_core=(ROOT/"rust/src/virtualization_inventory.rs").read_text()
    assert "Static PVE control retired" in inv_core and 'client.post(' not in inv_core
    assert "virtualization_inventory::start_pve_backup" not in cli
    assert "virtual_signed_alias(command,&flags,json,password_stdin)" in cli
    assert 'vzdump-start-v1' in broker and 'b-in-vzdump' in broker
    assert "mod vzdump_start;" in (ROOT/"rust/plugins/proxmox/src/lib.rs").read_text()
    assert 'client.post(' in (ROOT/"rust/plugins/proxmox/src/vzdump_start.rs").read_text()
    # Module-local provider execution is a prerequisite, not proof of bridge retirement.
    shared_virtual=(ROOT/"rust/plugins/virtual-storage-common/adapter.rs").read_text()
    assert all(x not in shared_virtual for x in ("rbd_native","pve_media","pve_archive","pbs_native","virtualization_inventory"))
    for pid,modules in (("rbd",("rbd_native",)),("pbs",("pbs_native",)),("proxmox",("pve_media","pve_archive","cipher_transfer"))):
        root=ROOT/"rust/plugins"/pid/"src"
        lib=(root/"lib.rs").read_text()
        adapter=(root/"adapter.rs").read_text()
        for module in modules:
            assert f"mod {module};" in lib and (root/(module+".rs")).is_file()
            assert "multi_backup_core::"+module not in adapter
        assert 'mod adapter;' in lib and 'publish_new(' in adapter
    assert 'no ambient fallback' in (ROOT/"rust/plugins/rbd/src/rbd_native.rs").read_text()
    assert 'with_read_lease' in (ROOT/"rust/plugins/rbd/src/rbd_native.rs").read_text()
    assert 'libc::RENAME_NOREPLACE' in shared_virtual
    assert ids=={p["id"] for p in actual if p["origin"]=="legacy" and p["static_execution_removed"]}-retired_aliases
    bridge=re.search(r'BRIDGE_CATALOG_IDS:&\[&str\]=&\[(.*?)\];',broker)
    assert bridge is not None
    bridge_ids=set(re.findall(r'"([a-z0-9-]+)"',bridge.group(1)))
    assert not ids.intersection(bridge_ids)
    assert bridge_ids=={p["id"] for p in actual if p["origin"]=="legacy" and p["migration"]=="dynamic_candidate_with_legacy_bridge"}|retired_aliases
    s3=next(p for p in actual if p["id"]=="s3")
    assert s3["static_execution_removed"] and "s3" in ids and "s3" not in bridge_ids
    transport=(ROOT/"rust/src/s3_vault.rs").read_text()
    assert "fn new_for(" not in transport and "env::var" not in transport
    assert "static_worm_compatibility_symbols_are_fail_closed" in transport
    assert "s3_vault::backup(" not in (ROOT/"rust-desktop/src/main.rs").read_text()
    assert "s3_vault::backup(" not in (ROOT/"rust-server/src/main.rs").read_text()
    assert "s3_vault::backup(" not in (ROOT/"rust-server/src/internal_db_backup.rs").read_text()
    vault=next(p for p in actual if p["id"]=="anti-ransomware-vault")
    assert vault["static_execution_removed"] and independent(vault)
    assert "anti-ransomware-vault" in ids and "anti-ransomware-vault" not in bridge_ids
    assert '"anti-ransomware-vault"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-out"|"r-in"))' in broker
    for name in ("immutable_vault","worm_vault"):
        body=(ROOT/"rust/src"/(name+".rs")).read_text()
        assert "retired" in body.lower() and "Err(RETIRED.into())" in body
        assert "Command::new" not in body and "fs::" not in body
    assert (ROOT/"rust/plugins/anti-ransomware-vault/src/local_store.rs").is_file()
    assert 'mod local_store;' in (ROOT/"rust/plugins/anti-ransomware-vault/src/lib.rs").read_text()
    assert "LocalVault::require" in cli
    for path in ("rust-desktop/src/main.rs","rust-server/src/main.rs","rust-server/src/internal_db_backup.rs"):
        body=(ROOT/path).read_text()
        assert "immutable_vault::backup(" not in body and "worm_vault::backup(" not in body
        assert "ScopedWormClient::new(" not in body
    assert "old_local_vault_symbols_and_cli_fail_closed" in (ROOT/"rust/tests/immutable_vault_roundtrip.rs").read_text()

    expansion_roles=re.search(r'EXPANSION_CATALOG_ROLES:&\[\(&str,&\[&str\]\)\]=&\[(.*?)\];',broker,re.S)
    assert expansion_roles is not None
    reserved={pid:set(re.findall(r'"([a-z-]+)"', roles))
              for pid,roles in re.findall(r'\("([a-z0-9-]+)",&\[([^\]]*)\]\)',expansion_roles.group(1))}
    assert reserved=={p["id"]:set() if p["migration"]=="planned_dynamic_only" else set(p.get("dynamic_roles",p["roles"]))
                     for p in actual if p["origin"]=="expansion"}
    alfresco=next(p for p in actual if p["id"]=="alfresco")
    assert alfresco["static_execution_removed"] and (ROOT/alfresco["module"]/"src/api.rs").is_file()
    assert "mod alfresco_restore;" not in core and not (ROOT/"rust/src/alfresco_restore.rs").exists()
    assert "alfresco_restore::" not in cli
    assert "MULTI_BACKUP_ALFRESCO_PASSWORD" not in (ROOT/alfresco["module"]/"src/api.rs").read_text()
    assert '"alfresco"=>return Err(error("Alfresco backup tasks require an authorized signed native plugin"))' in (ROOT/"rust/src/cloud_drive.rs").read_text()
    for name in ("seafile","pcloud"):
        entry=next(p for p in actual if p["id"]==name)
        assert entry["static_execution_removed"] and (ROOT/entry["module"]/"src/provider.rs").is_file()
        wrapper=(ROOT/entry["module"]/"src/lib.rs").read_text()
        assert f'const PROVIDER:&str="{name}";' in wrapper
        assert 'cloud-create-common/adapter.rs' in wrapper
    kdrive=next(p for p in actual if p["id"]=="kdrive")
    assert kdrive["static_execution_removed"] and (ROOT/kdrive["module"]/"src/lib.rs").is_file()
    assert 'const PROVIDER:&str="kdrive";' in (ROOT/kdrive["module"]/"src/lib.rs").read_text()
    assert "plugins dynamic-execute" in cli
    cloud_core=(ROOT/"rust/src/cloud_drive.rs").read_text()
    assert '"google-drive"|"onedrive"|"dropbox"|"box"|"icloud"=>return Err(error("Static cloud exact-file execution retired; authorized signed native plugin required"))' in cloud_core
    assert "signed_cloud_exact_file_core_denies_before_any_path_access" in cloud_core
    assert "legacy_execution_denied_before_paths_or_credentials" in (ROOT/"rust/src/icloud_drive.rs").read_text()
    assert 'Command::new("rclone")' not in cloud_core
    assert "retired_explorer_never_opens_credentials_or_destination" in cloud_core
    for name in ("google-drive","onedrive","dropbox"):
        entry=next(p for p in actual if p["id"]==name)
        assert entry["static_execution_removed"] and independent(entry) and name in ids and name not in bridge_ids
    assert "static_cloud_gateway_retired_use_signed_task" in (ROOT/"rust-server/src/cloud_api.rs").read_text()
    assert "cloud-portable-restore-v1" in (ROOT/"rust/plugins/native-cloud-common/adapter.rs").read_text()
    assert "mod native_cloud_restore;" not in core and not (ROOT/"rust/src/native_cloud_restore.rs").exists()
    assert "native_cloud_restore::" not in cli
    native=(ROOT/"rust/plugins/native-cloud-common/api.rs").read_text()
    assert "self.provider!=crate::PROVIDER" in native
    assert "pub fn restore(c:Config" not in native
    adapter=(ROOT/"rust/plugins/native-cloud-common/adapter.rs").read_text()
    assert "signed_restore" in adapter and "reservation_allowed" in adapter
    for name in ("google-drive","onedrive","dropbox","box"):
        wrapper=(ROOT/"rust/plugins"/name/"src/lib.rs").read_text()
        assert f'const PROVIDER:&str="{name}";' in wrapper
        assert 'native-cloud-common/adapter.rs' in wrapper
    # Service task routing must be fixed to the provider, not a shared bridge dispatcher.
    service=(ROOT/"rust/plugins/service-bridge-common/adapter.rs").read_text()
    assert "fn execute(" not in service and "github_client" not in service and "s3_vault" not in service
    github=ROOT/"rust/plugins/github/src"
    assert "mod github_native;" in (github/"lib.rs").read_text()
    native=(github/"github_native.rs").read_text()
    assert "Explicit scoped GitHub authority required" in native and "Command::new(program)" not in native
    assert "github_client" not in (github/"adapter.rs").read_text() and "publish_new(" in (github/"adapter.rs").read_text()
    git=next(p for p in actual if p["id"]=="github")
    assert git["static_execution_removed"] and "github" in ids and "github" not in bridge_ids
    git_core=(ROOT/"rust/src/github_client.rs").read_text()
    assert "MULTI_BACKUP_GITHUB_ACCOUNT_SIGNED_CONFIG" in git_core and 'Command::new("gh")' not in git_core
    assert "Only local Git verification is allowed in core" in git_core
    remote=(ROOT/"rust/src/remote_restore.rs").read_text()
    assert "MULTI_BACKUP_GITHUB_RESTORE_SIGNED_CONFIG" in remote and "dynamic_plugins::execute_local_pinned" in remote
    assert 'Command::new("gh")' not in remote and "archive_sha256" in (github/"adapter.rs").read_text()
    assert "MULTI_BACKUP_DROPBOX_PAYLOAD_RESTORE_SIGNED_CONFIG" in remote
    assert "MULTI_BACKUP_DROPBOX_WRITE_TOKEN" not in remote and "DropboxWriter" not in remote and "https://content.dropboxapi.com" not in remote
    assert "dropbox-payload-restore-v1" in (ROOT/"rust/plugins/dropbox/src/archive_transfer.rs").read_text()
    assert "afs-volume-dump-v1" in (ROOT/"rust/plugins/afs/src/lib.rs").read_text()
    assert "MULTI_BACKUP_AFS_VOLUME_SIGNED_CONFIG" in (ROOT/"rust/src/afs_volume.rs").read_text()
    afs=(ROOT/"rust/plugins/afs/src/lib.rs").read_text()
    assert "afs-agent-dump-v1" in afs and "afs-archive-recover-v1" in afs
    agent=(ROOT/"rust/src/bin/multi-backup-agent.rs").read_text()
    assert "MULTI_BACKUP_AFS_AGENT_SIGNED_CONFIG" in agent and "afs_volume::stream_dump_limited" not in agent
    old_archive=(ROOT/"rust/src/afs_archive.rs").read_text()
    assert "Static AFS archive execution retired" in old_archive and "Command::new" not in old_archive
    afs_core=(ROOT/"rust/src/afs_volume.rs").read_text()
    assert "MULTI_BACKUP_AFS_RESTORE_SIGNED_CONFIG" in afs_core and "Command::new" not in afs_core
    assert "afs-volume-restore-v1" in afs and "ssh_worker_attested" in afs and "GlobalKnownHostsFile=/dev/null" in afs
    row=next(p for p in actual if p["id"]=="afs")
    assert row["static_execution_removed"] and "afs" in ids and "afs" not in bridge_ids
    assert "dynamic_roles" not in row and set(row["roles"])==set(ROLES)
    for name in ("afs","icloud"):
        entry=next(p for p in actual if p["id"]==name)
        assert "dynamic_roles" not in entry and set(entry["roles"])==set(ROLES)
        assert independent(entry) and entry["static_execution_removed"]
    assert '"icloud"|"afs"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out"))' in broker
    assert "b-out-isolated" in broker and "r-out-isolated" in broker
    assert "Isolated candidate write role requires separate explicit local approval" in broker
    assert "scheduled/pinned writes denied" in broker
    assert "publish_new(" in (ROOT/"rust/plugins/anti-ransomware-vault/src/adapter.rs").read_text()
    # Signed SAN libraries must not call legacy provider implementations.
    # Raw writes are explicitly approved separately and local only.
    san_core=(ROOT/"rust/src/block_archive.rs").read_text()
    assert "Static SAN archive execution retired" in san_core and san_core.count("Err(RETIRED.into())")==3
    assert all(x not in san_core for x in ("fs::","Command::","archive::","fn mount_record","fn copy("))
    # iSCSI and NVMe signed image routes passed real interoperability labs;
    # the static image functions must remain terminal, raw creation separate.
    for provider,reason,count in (("iscsi","Static iSCSI image execution retired",3),("nvmeof","Static NVMe image execution retired",4)):
        legacy=(ROOT/("rust/src/"+provider+"_snapshot.rs")).read_text()
        assert reason in legacy and legacy.count("Err(RETIRED.into())")==count
        assert "backup_stream(" not in legacy and "store.restore(" not in legacy
        assert provider+"_snapshot::backup" not in cli and provider+"_snapshot::restore_new_local" not in cli
        assert reason in cli
    assert "iscsi_new_lun::create_and_restore" not in cli and "nvmeof_snapshot::restore_blank_namespace" not in cli
    iscsi=next(p for p in actual if p["id"]=="iscsi")
    assert iscsi["static_execution_removed"] and independent(iscsi)
    iscsi_core=(ROOT/"rust/src/iscsi_new_lun.rs").read_text()
    assert "Static iSCSI TGT recovery retired" in cli and iscsi_core.count("Err(RETIRED.into())")==1
    assert all(x not in iscsi_core for x in ("Store::","Command::","OpenOptions","fs::"))
    assert all(x not in (ROOT/"rust/src/iscsi_snapshot.rs").read_text() for x in ("Command::","OpenOptions","fs::"))
    assert "super::iscsi_new_lun::create_and_restore" in (ROOT/"rust/plugins/san-common/adapter.rs").read_text()
    nvme=next(p for p in actual if p["id"]=="nvmeof")
    assert nvme["static_execution_removed"] and independent(nvme)
    nvme_core=(ROOT/"rust/src/nvmeof_snapshot.rs").read_text()
    assert "Static NVMe raw recovery retired" in cli and nvme_core.count("Err(RAW_RETIRED.into())")==3
    assert all(x not in nvme_core for x in ("Store::","OpenOptions","fs::","write_blank(","attest_mode("))
    lvm=next(p for p in actual if p["id"]=="lvm")
    assert lvm["static_execution_removed"] and independent(lvm)
    lvm_core=(ROOT/"rust/src/lvm_snapshot.rs").read_text()
    assert "Static LVM execution retired" in cli and lvm_core.count("Err(RETIRED.into())")==8
    assert all(x not in lvm_core for x in ("Store::","OpenOptions","fs::","Command::","backup_stream("))
    assert all("lvm_snapshot::"+x not in cli for x in ("backup","restore_image","restore_new_lv"))
    san=ROOT/"rust/plugins/san-common"
    units=("iscsi_snapshot","fc_snapshot","lvm_snapshot","nvmeof_snapshot","block_archive")
    signed=(san/"adapter.rs").read_text()
    assert "use crate::{block_archive,fc_snapshot,iscsi_snapshot,lvm_snapshot,nvmeof_snapshot};" in signed
    assert 'use super::publication::publish_new;' in signed and 'virtual-storage-common/adapter.rs' in signed
    assert "fn publish_new" not in signed and "libc::RENAME_NOREPLACE" in shared_virtual
    assert "fn sync_tree(" in shared_virtual and "fn mount_id(" in shared_virtual and "stage.keep()" in shared_virtual
    for unit in units:
        src=(san/(unit+".rs")).read_text()
        assert "multi_backup_core::"+unit not in signed
        validate_san_raw_declarations(unit, src)
    assert 'raw-restore-v1' in signed and 'r-out-raw' in (ROOT/"rust/src/dynamic_plugins.rs").read_text()
    broker=(ROOT/"rust/src/dynamic_plugins.rs").read_text()
    # Digest pinning and service admission are independent: only the narrow
    # local B-In Range entrypoint can use a digest without service authority.
    assert broker.count('authorize_operation(plugin,role,request,service_pinned)')==2
    assert 'execute_local_inner(root,policy_path,plugin,role,host,request,timeout,Some(expected_digest),None,true)' in broker
    assert 'Some(expected_digest),Some((checkpoint_seconds,authority)),true)' in broker
    narrow=broker.split('pub fn execute_local_cloud_range(',1)[1].split('/// Local interactive tree backup',1)[0]
    assert 'body["operation"]!="cloud-file-ram-range-v1"' in narrow
    assert 'crate::dynamic_task::Role::BackupInput' in narrow
    assert 'Some(expected_digest),None,false)' in narrow
    assert 'if expected_digest.is_some_and(|expected|expected!=module.installed.manifest.sha256.as_str())' in broker
    for provider in ("iscsi","fc","lvm","nvmeof"):
        wrapper=(ROOT/"rust/plugins"/provider/"src/lib.rs").read_text()
        assert f'const PROVIDER:&str="{provider}";' in wrapper
        assert all(f'san-common/{unit}.rs' in wrapper for unit in units)
    # Shared storage API is provider neutral; SSH signed code is module-local.
    ssh=ROOT/"rust/plugins/ssh/src"
    wrapper=(ssh/"lib.rs").read_text()
    assert "mod ssh_input;" in wrapper and "mod ssh_output;" in wrapper
    assert "use crate::{ssh_input,ssh_output};" in wrapper
    assert "multi_backup_core::{ssh_input,ssh_output" not in wrapper
    assert "multi_backup_core::plugin_storage::with_verified_single_reader" in (ssh/"ssh_output.rs").read_text()
    assert "store.with_verified_single_reader" in (ROOT/"rust/src/plugin_storage.rs").read_text()
    ssh_entry=next(p for p in actual if p["id"]=="ssh")
    assert ssh_entry["static_execution_removed"] and independent(ssh_entry)
    for filename in ("ssh_input.rs","ssh_output.rs"):
        tombstone=(ROOT/"rust/src"/filename).read_text()
        assert "pub fn load(_: &Path)->Result<Self>{Err(RETIRED.into())}" in tombstone
        assert all(x not in tombstone for x in ("Store::","Command::","fs::","SftpSession","archive::"))
    mail=(ROOT/"rust/plugins/mail-server/src/lib.rs").read_text()
    assert '../../ssh/src/ssh_input.rs' in mail and '../../ssh/src/ssh_output.rs' in mail
    assert "ssh_input,ssh_output,protected_config" not in (ROOT/"rust/plugins/mail-server/src/adapter.rs").read_text()
    statuses_by_id = {p["id"]: dict(zip(ROLES, (p[k] for k in FIELDS))) for p in catalog}
    statuses_by_id.update({p["id"]: p["role_status"] for p in expansion})
    counts = collections.Counter()
    for p in actual:
        assert (p["origin"], set(p["roles"])) == expected[p["id"]], p
        assert len(p["roles"]) == len(set(p["roles"])), p
        state = p["migration"]
        assert state in {"static_pending", "planned_dynamic_only", "dynamic_candidate_with_legacy_bridge",
                         "dynamic_candidate", "dynamic_qualified"}, p
        if state=="dynamic_candidate_with_legacy_bridge":
            assert p["origin"]=="legacy" and not p["static_execution_removed"], p
        if p["static_execution_removed"] or state=="dynamic_candidate_with_legacy_bridge":
            module = p.get("module", "")
            assert module == "rust/plugins/" + p["id"], (p["id"], "invalid independent module path")
            assert (ROOT/module/"Cargo.toml").is_file(), (p["id"], "missing module manifest")
            if p["id"] in {"posix","nfs","smb","cephfs","glusterfs","lustre","sshfs","gpfs","beegfs","orangefs","daos","xrootd"}:
                wrapper=(ROOT/module/"src/lib.rs").read_text()
                assert f'const PROVIDER:&str="{p["id"]}";' in wrapper, (p["id"],"wrong wrapper provider")
                assert re.search(r'const FS_TYPES:&\[&str\]=&\["[a-z0-9._-]+"(?:,"[a-z0-9._-]+")*\];',wrapper), (p["id"],"invalid filesystem type list")
                assert "[TYPES]" not in wrapper and '"ID"' not in wrapper, p["id"]
        scoped_roles = p.get("dynamic_roles", p["roles"])
        if "dynamic_roles" in p:
            assert scoped_roles and len(scoped_roles) == len(set(scoped_roles)), p
            assert set(scoped_roles) < set(p["roles"]), p
            assert set(scoped_roles) == {"b-in","r-in"}, p
            assert p["origin"]=="expansion" and state=="dynamic_candidate" and p["id"] in {"mega","sia"},p
            statuses=next(x["role_status"] for x in expansion if x["id"]==p["id"])
            assert {r for r,status in statuses.items() if status!="planned"}==set(scoped_roles),p
        counts[state] += len(scoped_roles)
        if "dynamic_roles" in p:
            counts["static_pending" if p["origin"]=="legacy" and not p["static_execution_removed"] else "planned_dynamic_only"] += len(p["roles"]) - len(scoped_roles)
        if state == "dynamic_qualified":
            require_production_evidence(p, statuses_by_id[p["id"]], qualification_source())
            complete.append(p["id"])
        else:
            assert p["static_execution_removed"] is False or state == "dynamic_candidate", p
    hdfs=next(p for p in actual if p["id"]=="hdfs")
    assert "dynamic_roles" not in hdfs and set(hdfs["roles"])==set(ROLES),hdfs
    assert hdfs["static_execution_removed"] and independent(hdfs) and "hdfs" in ids and "hdfs" not in bridge_ids
    assert "retired_hdfs_core_denies_before_any_path_access" in cloud_core
    assert "Static HDFS execution retired" in cli
    assert 'Command::new("hadoop")' not in cloud_core
    assert '"hdfs"=>m.roles.iter().all(|r|matches!(r.as_str(),"b-in"|"b-out"|"r-in"|"r-out"))' in broker
    assert sum(counts.values()) == 284
    print(json.dumps({"providers": len(actual), "roles": 284,
                      "migration_role_counts": dict(counts), "fully_migrated": len(complete), "static_removed_providers": sum(p["static_execution_removed"] for p in actual), "static_removed_roles": sum(len(p.get("dynamic_roles",p["roles"])) for p in actual if p["static_execution_removed"])}, indent=2))
    if args.qualification_report or args.require_complete:
        report = qualification_report(actual, statuses_by_id, qualification_source())
    if args.production_lab:
        lab = runpy.run_path(str(ROOT / "scripts/ci/lab-production.py"))
        report = lab["qualify"](args.production_lab, report, actual)
    if args.qualification_report:
        with args.qualification_report.open("x", encoding="utf-8") as output:
            json.dump(report, output, indent=2)
            output.write("\n")
    if args.require_complete and not args.production_lab and len(complete) != len(actual):
        raise SystemExit("PRODUCTION RC BLOCKED: signed dynamic migration is incomplete")
    # Inventory consistency is not sufficient release evidence: actual task,
    # package signature, negative authorization, routing, and native lab gates
    # are separately mandatory on the exact release SHA.
if __name__ == "__main__":
    main()
