"""Current bounded native catalog, separate from historical r217 audit."""
import argparse
import json
from pathlib import Path
import runpy
import os

ROOT = Path(__file__).resolve().parents[2]
old = runpy.run_path(str(ROOT / "scripts/ci/rc-preflight-r217.py"))
FIELDS = old["FIELDS"]
READY_ROLES = dict(old["READY_ROLES"])
READY_ROLES.update({
    "rbd": (("ready","ready","ready","ready"), "ceph_rbd_pinned_snapshot_full_image_new_image_readback_ciphertext_image_bout_rin"),
    "kubernetes": (("ready","unsupported","unsupported","ready"), "kubernetes_kind_https_scoped_service_manifest_age_create_only_clusterip_rbac"),
    "alfresco": (("ready","ready","ready","ready"), "alfresco_community_rest_uuid_pinned_age_sha256_all_four_roles"),
    "cephfs": (("ready","ready","ready","ready"), "cephfs_snapshot_attested_mounted_regular_file_content_create_only_ciphertext_bout_rin"),
    "s3": (("ready","ready","ready","ready"), "minio_version_pinned_single_object_sha256_age_import_object_lock_archive_bout_rin_ceph_rgw_conditional_new_version_rout"),
    "iscsi": (("ready","ready","ready","ready"), "linux_tgt_loopback_readonly_pinned_snapshot_new_lun_readback_ext4_ciphertext_bout_rin"),
    "github": (("ready","unsupported","unsupported","preview"), "github_public_scoped_git_mirror_metadata_age_offline_fsck"),
    "lvm": (("ready","ready","ready","ready"), "linux_lvm2_local_classic_snapshot_age_new_lv_readback_ext4_ciphertext_bout_rin"),
    "webdav": (("ready","ready","ready","ready"), "webdav_authenticated_ro_davfs2_bytes_create_only_https_ciphertext_put_get_exclusive_lock_single_file_rout"),
    "ssh": (("ready","ready","ready","ready"), "openssh_known_hosts_one_pinned_remote_file_sha256_age_import_ciphertext_ssh_sftp_bout_rin_exclusive_sftp_single_file_rout"),
    "owncloud": (("ready","ready","ready","ready"), "owncloud_native_product_status_https_conditional_create_age_ciphertext_put_get_pinned_single_file_bin_bounded_8mib_rout"),
    "nextcloud": (("ready","ready","ready","ready"), "nextcloud_native_product_status_https_conditional_create_age_ciphertext_put_get_pinned_single_file_bin_bounded_8mib_rout"),
    "nvmeof": (("ready","ready","ready","ready"), "linux_nvme_tcp_pinned_single_controller_readonly_namespace_age_import_blank_target_readback_ext4_ciphertext_bout_rin"),
    "hdfs": (("ready","ready","ready","ready"), "hdfs_kerberos_privacy_pinned_single_file_age_import_ciphertext_upload_retrieval_native_create_false_rout"),
    "tape-library": (("unsupported","ready","ready","unsupported"), "reference_ltfs_fuse_single_and_multicartridge_age_roundtrip"),
    "mail-server": (("ready","unsupported","unsupported","ready"), "dovecot_dsync_cyrus_cold_export_pinned_ssh_age_import_sftp_stage_and_native_isolated_mail_rout"),
    "pbs": (("ready","ready","ready","preview"), "pbs_4_2_distinct_nonadmin_host_ciphertext_archive_bout_rin_pinned_receipt_vm_disk_bin_pinned_tls_offline_readback"),
    "vmware": (("ready","unsupported","unsupported","ready"), "vmware_govc_vcsim_offline_ovf_vmdk_new_poweredoff_vm"),
})
READY_ROLES.pop("afs", None)  # historical cell run predates signed dispatch
STAGES = {"ready","preview","planned","unsupported","experimental"}
CLOUD = {"google-drive","onedrive"}

def validate(catalog):
    if len(catalog)!=37 or len({p["id"] for p in catalog})!=37:
        raise ValueError("Unexpected provider catalog")
    observed={}
    counts=dict.fromkeys(("ready","preview","planned","experimental","unsupported"),0)
    for p in catalog:
        role=tuple(p[f] for f in FIELDS)
        if not set(role)<=STAGES:
            raise ValueError("Invalid role")
        counts[next(k for k in counts if k in role)]+=1
        if p["id"] == "afs" and role != ("preview",)*4:
            raise ValueError("Current signed AFS module needs fresh cell evidence")
        if p["id"] == "fc" and role != ("preview","preview","preview","preview"):
            raise ValueError("Block volume preview must not imply unqualified raw write or hardware readiness")
        if p["id"] == "hdfs" and role != ("ready","ready","ready","ready"):
            raise ValueError("Unexpected scoped HDFS native recovery role")
        if p["id"] in CLOUD and role!=("preview","preview","preview","preview"):
            raise ValueError("Cloud role cannot imply native plaintext restore")
        if "ready" in role:
            expected=READY_ROLES.get(p["id"])
            if expected is None or role!=expected[0] or expected[1] not in p["ready_scope"] or ";" not in p["ready_scope"]:
                raise ValueError("Unexpected READY scope: "+p["id"])
            observed[p["id"]]=p["ready_scope"]
        elif p["ready_scope"] is not None:
            raise ValueError("False READY scope")
    if set(observed)!=set(READY_ROLES):
        raise ValueError("Missing or unexpected READY scope")
    return counts

PERSONAL = {"github","dropbox","icloud","google-drive","onedrive","owncloud","nextcloud","webdav","alfresco","s3"}
ADMINISTRATIVE = {"rbd","iscsi","fc","lvm","nvmeof","proxmox","pbs","vmware","ovirt","tape-library","anti-ransomware-vault"}

def validate_access(catalog):
    counts = dict.fromkeys(("personal", "hybrid", "administrative"), 0)
    for plugin in catalog:
        pid = plugin["id"]
        expected = "personal" if pid in PERSONAL else "administrative" if pid in ADMINISTRATIVE else "hybrid"
        if plugin.get("access_scope") != expected:
            raise ValueError("Unexpected default access scope: " + pid)
        counts[expected] += 1
    if counts != {"personal": 10, "hybrid": 16, "administrative": 11}:
        raise ValueError("Unexpected access class counts")
    return counts

def role_summary(catalog):
    counts=dict.fromkeys(("ready","preview","planned","experimental","unsupported"),0)
    backlog=[]
    for p in catalog:
        for field in FIELDS:
            stage=p[field]
            counts[stage]+=1
            if stage in ("preview","planned","experimental"):
                backlog.append({"plugin":p["id"],"role":field,"stage":stage})
    applicable=sum(counts.values())-counts["unsupported"]
    return {"role_counts":counts,"applicable_roles":applicable,
            "ready_percent":round(100*counts["ready"]/applicable,2) if applicable else 0,
            "non_ready_roles":backlog}

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--catalog",type=Path,required=True)
    parser.add_argument("--out",type=Path,required=True)
    args=parser.parse_args()
    catalog=json.loads(args.catalog.read_text())
    counts=validate(catalog)
    access_counts=validate_access(catalog)
    args.out.mkdir(parents=True,exist_ok=True)
    data={"source_sha":os.environ["GITHUB_SHA"],"run_id":os.environ["GITHUB_RUN_ID"],
          "counts":counts,"plugin_count":len(catalog),"plugins":catalog,
          "default_access_counts":access_counts,
          "access_classification":"default provisioning only; not resource or archive authorization",
          "personal_and_delegated_server_execution_qualified":False,
          "qualification":"bounded role declarations; complete gate result separately required",
          "physical_hardware_required":False}
    data.update(role_summary(catalog))
    (args.out/"PLUGIN_READINESS.json").write_text(json.dumps(data,indent=2)+"\n")
    lines=["# Current native plugin readiness", "", f"Source: {data['source_sha']}; CI: {data['run_id']}.",
        "", str(counts), "", "Role totals: "+str(data["role_counts"]), "", f"Applicable READY: {data['ready_percent']}%; outstanding: {len(data['non_ready_roles'])}.", "", str(access_counts), "", "Default access class is not a permission grant.", "", "| Plugin | Access class | B-In | B-Out | R-In | R-Out |", "|---|---|---|---|---|---|"]
    for p in catalog:
        lines.append("| "+p["id"]+" | "+p["access_scope"]+" | "+" | ".join(p[f] for f in FIELDS)+" |")
    (args.out/"PLUGIN_READINESS.md").write_text("\n".join(lines)+"\n")
    print("PASS compiled catalog and all role boundaries:",counts)

if __name__=="__main__":
    main()
