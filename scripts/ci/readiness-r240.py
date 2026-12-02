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
    "tape-library": (("unsupported","ready","ready","unsupported"), "reference_ltfs_fuse_single_and_multicartridge_age_roundtrip"),
    "mail-server": (("ready","unsupported","unsupported","planned"), "dovecot_dsync_cyrus_cold_export_pinned_ssh_age_import"),
    "vmware": (("ready","unsupported","unsupported","ready"), "vmware_govc_vcsim_offline_ovf_vmdk_new_poweredoff_vm"),
})
STAGES = {"ready","preview","planned","unsupported","experimental"}
CLOUD = {"google-drive","onedrive","owncloud","nextcloud","hdfs","alfresco"}

def validate(catalog):
    if len(catalog)!=36 or len({p["id"] for p in catalog})!=36:
        raise ValueError("Unexpected provider catalog")
    observed={}
    counts=dict.fromkeys(("ready","preview","planned","experimental","unsupported"),0)
    for p in catalog:
        role=tuple(p[f] for f in FIELDS)
        if not set(role)<=STAGES:
            raise ValueError("Invalid role")
        counts[next(k for k in counts if k in role)]+=1
        if p["id"] in CLOUD and role!=("preview","preview","preview","planned"):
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

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--catalog",type=Path,required=True)
    parser.add_argument("--out",type=Path,required=True)
    args=parser.parse_args()
    catalog=json.loads(args.catalog.read_text())
    counts=validate(catalog)
    args.out.mkdir(parents=True,exist_ok=True)
    data={"source_sha":os.environ["GITHUB_SHA"],"run_id":os.environ["GITHUB_RUN_ID"],
          "counts":counts,"plugin_count":len(catalog),"plugins":catalog,
          "qualification":"bounded role declarations; complete gate result separately required",
          "physical_hardware_required":False}
    (args.out/"PLUGIN_READINESS.json").write_text(json.dumps(data,indent=2)+"\n")
    lines=["# Current native plugin readiness", "", f"Source: {data['source_sha']}; CI: {data['run_id']}.",
        "", str(counts), "", "| Plugin | B-In | B-Out | R-In | R-Out |", "|---|---|---|---|---|"]
    for p in catalog:
        lines.append("| "+p["id"]+" | "+" | ".join(p[f] for f in FIELDS)+" |")
    (args.out/"PLUGIN_READINESS.md").write_text("\n".join(lines)+"\n")
    print("PASS compiled catalog and all role boundaries:",counts)

if __name__=="__main__":
    main()
