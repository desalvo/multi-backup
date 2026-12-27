import copy
import importlib.util
import json
import subprocess
from pathlib import Path
import unittest
from unittest.mock import patch
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("expansion_gate",ROOT/"scripts/ci/check-provider-expansion.py")
gate=importlib.util.module_from_spec(spec);spec.loader.exec_module(gate)
def current_items():
    return json.loads((ROOT/"docs/PROVIDER_EXPANSION_BACKLOG.json").read_text())["proposals"]

def historical_items():
    # Historical records are fixtures, not current qualification. Preserve
    # every original role, marker and source pin when testing the validator.
    old={x["id"]:x for x in json.loads((ROOT/"docs/PROVIDER_EXPANSION_HISTORICAL_R488.json").read_text())["providers"]}
    items=current_items()
    for item in items:
        evidence=old.get(item["id"])
        if evidence:
            item["role_status"]=copy.deepcopy(evidence["role_status"])
            for key in ("scoped_readiness","preview_evidence"):
                item.pop(key,None)
                if key in evidence:
                    item[key]=copy.deepcopy(evidence[key])
    return items

def historical_validate(p,validator,key):
    original=next(x for x in historical_items() if x["id"]==p["id"])
    pins=original.get(key,{}).get("source_blobs",{})
    # Only the historical unit test substitutes the independently archived
    # blob map for git hash-object. Structural checks and missing/changed
    # pin regressions still run through the production validator.
    def archived_hash(args,*,cwd,text):
        if args[:4]!=["git","hash-object","--no-filters","--"] or cwd!=ROOT or text is not True:
            raise AssertionError("Unexpected historical hash invocation")
        name=Path(args[4]).relative_to(ROOT).as_posix()
        if name not in pins:
            raise ValueError("Unexpected historical source pin: "+name)
        return pins[name]+"\n"
    with patch.object(gate.subprocess,"check_output",side_effect=archived_hash):
        return validator(p,ROOT)

def scoped(p,root=ROOT):
    assert root==ROOT
    return historical_validate(p,gate.validate_scoped_ready,"scoped_readiness")

def preview(p,root=ROOT):
    assert root==ROOT
    return historical_validate(p,gate.validate_preview,"preview_evidence")

class ScopedReady(unittest.TestCase):
    def setUp(self):
        self.p=next(p for p in historical_items() if p["id"]=="sqlite")
    def test_exact_scoped_evidence(self):
        proposals=current_items()
        for p in proposals:
            if "ready_scoped" in p["role_status"].values():
                with self.subTest(provider=p["id"]):
                    self.assertTrue(gate.validate_scoped_ready(p,ROOT))
    def test_quarantined_historical_evidence_cannot_qualify_current_source(self):
        p=copy.deepcopy(self.p)
        with self.assertRaisesRegex(ValueError,"source changed"):
            gate.validate_scoped_ready(p,ROOT)
    def test_combined_job_requires_distinct_role_log_markers(self):
        p=next(p for p in historical_items() if p["id"]=="redis")
        p["scoped_readiness"]["runs"][1]["log_markers"]=["PASS hardened signed server route redis b-in"]
        with self.assertRaises(ValueError):scoped(p,ROOT)
    def test_shared_provider_source_pin_required(self):
        p=next(p for p in historical_items() if p["id"]=="etcd")
        p["scoped_readiness"]["source_blobs"].pop("rust/plugins/database-snapshot-common/linux.rs")
        with self.assertRaises(ValueError):scoped(p,ROOT)
    def test_libvirt_chunk_store_pin_required(self):
        p=next(p for p in historical_items() if p["id"]=="libvirt")
        p["scoped_readiness"]["source_blobs"].pop("rust/src/chunk_store.rs")
        with self.assertRaises(ValueError):scoped(p,ROOT)
    def test_media_shared_source_and_fixture_pins_required(self):
        items=historical_items()
        for pid,shared in (("optical-rdx","rust/plugins/removable/src/adapter.rs"),("restic-borg-import","rust/plugins/database-snapshot-common/linux.rs")):
            for path in (shared,"scripts/ci/signed-admin-media-fixture.sh","scripts/ci/rdx-restic-live.sh"):
                p=copy.deepcopy(next(x for x in items if x["id"]==pid))
                p["scoped_readiness"]["source_blobs"].pop(path)
                with self.subTest(provider=pid,path=path),self.assertRaises(ValueError):scoped(p,ROOT)
    def test_network_adapter_and_hardened_fixture_pins_required(self):
        items=historical_items()
        for pid,path in (("http","rust/plugins/http/src/adapter.rs"),("swift","rust/plugins/swift/src/adapter.rs"),("azure-blob","rust/plugins/object-cloud-common/adapter.rs")):
            for removed in (path,"scripts/ci/signed-admin-media-fixture.sh"):
                p=copy.deepcopy(next(x for x in items if x["id"]==pid))
                p["scoped_readiness"]["source_blobs"].pop(removed)
                with self.subTest(provider=pid,path=removed),self.assertRaises(ValueError):scoped(p,ROOT)
    def test_network_primary_fixture_is_required_and_sufficient(self):
        items=historical_items()
        for pid,fixture in (("http","https-object"),("swift","swift-object"),("azure-blob","azure-object")):
            p=copy.deepcopy(next(x for x in items if x["id"]==pid))
            with self.subTest(provider=pid):
                self.assertTrue(scoped(p,ROOT))
                p["scoped_readiness"]["source_blobs"].pop(f"scripts/ci/{fixture}-live.sh")
                with self.assertRaises(ValueError):scoped(p,ROOT)
    def test_retired_ftps_archive_is_not_current_qualification(self):
        p=next(x for x in historical_items() if x["id"]=="ftp-ftps")
        with self.assertRaisesRegex(ValueError,"native-only"):
            gate.validate_scoped_ready(p,ROOT)

    def test_native_ftps_structural_fixture_requires_all_current_pins(self):
        # A local unit-test fixture only. Archived run IDs are copied for
        # structural validation, never claimed as new operational evidence.
        # The online reconciler, not this test, verifies actual run receipts.
        archived=next(x for x in historical_items() if x["id"]=="ftp-ftps")
        p=copy.deepcopy(archived)
        retired="rust/plugins/ftp-ftps/src/ftps_unique_helper.py"
        native="rust/plugins/ftp-ftps/src/unique.rs"
        pins=set(p["scoped_readiness"]["source_blobs"])-{retired}|{native}
        p["scoped_readiness"]["source_blobs"]={
            path:subprocess.check_output(
                ["git","hash-object","--no-filters","--",str(ROOT/path)],
                cwd=ROOT,text=True).strip() for path in sorted(pins)}
        self.assertIn(retired,archived["scoped_readiness"]["source_blobs"])
        self.assertNotIn(retired,p["scoped_readiness"]["source_blobs"])
        self.assertTrue(gate.validate_scoped_ready(p,ROOT))
        for path in (native,"rust/plugins/ftp-ftps/src/adapter.rs",
                     "scripts/ci/ftps-object-live.sh","scripts/ci/ftps-object-fixture.py",
                     ".github/workflows/ftps-object-live.yml",
                     "scripts/ci/signed-admin-media-fixture.sh"):
            item=copy.deepcopy(p)
            item["scoped_readiness"]["source_blobs"].pop(path)
            with self.subTest(path=path),self.assertRaises(ValueError):
                gate.validate_scoped_ready(item,ROOT)
        item=copy.deepcopy(p)
        item["scoped_readiness"]["source_blobs"][native]="0"*40
        with self.assertRaisesRegex(ValueError,"source changed"):
            gate.validate_scoped_ready(item,ROOT)
        item=copy.deepcopy(p)
        item["scoped_readiness"]["source_blobs"][retired]="a"*40
        with self.assertRaisesRegex(ValueError,"native-only"):
            gate.validate_scoped_ready(item,ROOT)
        item=copy.deepcopy(p)
        item["scoped_readiness"]["runs"][1]["log_markers"].pop()
        with self.assertRaises(ValueError):
            gate.validate_scoped_ready(item,ROOT)

    def test_mongodb_native_archive_fixture_and_common_adapter_required(self):
        items=historical_items()
        for path in ("scripts/ci/mongodb-live.sh",".github/workflows/mongodb-live.yml","rust/plugins/database-snapshot-common/linux.rs","scripts/ci/signed-admin-media-fixture.sh"):
            p=copy.deepcopy(next(x for x in items if x["id"]=="mongodb"))
            self.assertTrue(scoped(p,ROOT))
            p["scoped_readiness"]["source_blobs"].pop(path)
            with self.subTest(path=path),self.assertRaises(ValueError):scoped(p,ROOT)
    def test_full_snapshot_and_media_adapter_pins_required(self):
        items=historical_items()
        for pid,fixture,extra in (("removable","media-object",["rust/plugins/removable/src/adapter.rs"]),("zfs","snapshot-send",["rust/plugins/snapshot-common/snapshot_send.rs","rust/plugins/snapshot-common/snapshot_archive.rs","rust/plugins/snapshot-common/snapshot_receive.rs"]),("btrfs","snapshot-send",["rust/plugins/snapshot-common/snapshot_send.rs","rust/plugins/snapshot-common/snapshot_archive.rs","rust/plugins/snapshot-common/snapshot_receive.rs"])):
            for path in [f"scripts/ci/{fixture}-live.sh",f".github/workflows/{fixture}-live.yml","scripts/ci/signed-admin-media-fixture.sh",*extra]:
                p=copy.deepcopy(next(x for x in items if x["id"]==pid))
                self.assertTrue(scoped(p,ROOT))
                p["scoped_readiness"]["source_blobs"].pop(path)
                with self.subTest(provider=pid,path=path),self.assertRaises(ValueError):scoped(p,ROOT)
    def test_rsync_exact_native_and_hardened_pins_required(self):
        items=historical_items()
        for path in ("rust/plugins/rsync/src/adapter.rs","scripts/ci/ssh-live-bidirectional-r206.sh",".github/workflows/ssh-live-bidirectional-r206.yml","scripts/ci/signed-admin-media-fixture.sh"):
            p=copy.deepcopy(next(x for x in items if x["id"]=="rsync"))
            self.assertTrue(scoped(p,ROOT))
            p["scoped_readiness"]["source_blobs"].pop(path)
            with self.subTest(path=path),self.assertRaises(ValueError):scoped(p,ROOT)
    def test_rados_clickhouse_exact_native_and_hardened_pins_required(self):
        items=historical_items()
        for pid,paths in (("rados",("rust/plugins/rados/src/rados_object_helper.py","scripts/ci/rados-object-field.sh","scripts/ci/rados-object-client.sh","scripts/ci/ceph-rgw-kind-cluster.sh",".github/workflows/ceph-rgw-s3-real-r049.yml")),("clickhouse",("rust/plugins/database-snapshot-common/linux.rs","scripts/ci/native-archive-expansion-live.sh",".github/workflows/native-archive-expansion-live.yml"))):
            for path in (*paths,"scripts/ci/signed-admin-media-fixture.sh"):
                p=copy.deepcopy(next(x for x in items if x["id"]==pid))
                self.assertTrue(scoped(p,ROOT))
                p["scoped_readiness"]["source_blobs"].pop(path)
                with self.subTest(provider=pid,path=path),self.assertRaises(ValueError):scoped(p,ROOT)
    def test_native_reimport_requires_exact_marker_and_pins(self):
        items=historical_items()
        for pid in ("container","registry","bitbucket","openstack"):
            p=copy.deepcopy(next(x for x in items if x["id"]==pid))
            self.assertTrue(scoped(p,ROOT))
            p["scoped_readiness"]["runs"][0]["log_marker"]="PASS synthetic fixture"
            with self.subTest(provider=pid),self.assertRaises(ValueError):scoped(p,ROOT)
            p=copy.deepcopy(next(x for x in items if x["id"]==pid))
            p["scoped_readiness"]["source_blobs"].pop("scripts/ci/native-artifact-reimport-r385.sh")
            with self.subTest(provider=pid),self.assertRaises(ValueError):scoped(p,ROOT)
    def test_vhdx_dedicated_native_sources_and_marker_required(self):
        items=historical_items()
        p=next(x for x in items if x["id"]=="hyperv")
        self.assertTrue(scoped(p,ROOT))
        for path in ("rust/plugins/hyperv/src/adapter.rs","scripts/ci/hyperv-reimport-r387.sh",".github/workflows/hyperv-reimport-r387.yml"):
            item=copy.deepcopy(p)
            item["scoped_readiness"]["source_blobs"].pop(path)
            with self.subTest(path=path),self.assertRaises(ValueError):scoped(item,ROOT)
        item=copy.deepcopy(p)
        item["scoped_readiness"]["runs"][0]["log_marker"]="PASS synthetic fixture"
        with self.assertRaises(ValueError):scoped(item,ROOT)
    def test_no_promotion_without_both_real_labs(self):
        for kind in ("native_provider","hardened_server"):
            p=copy.deepcopy(self.p)
            p["scoped_readiness"]["runs"]=[r for r in p["scoped_readiness"]["runs"] if r["kind"]!=kind]
            with self.assertRaises(ValueError):scoped(p,ROOT)
    def test_no_unsupported_role_or_platform(self):
        for field,value in (("roles",["b-in","b-out"]),("scope","all_platforms_production"),("source_commit","unverified")):
            p=copy.deepcopy(self.p);p["scoped_readiness"][field]=value
            with self.assertRaises(ValueError):scoped(p,ROOT)
    def test_changed_source_blocks_stale_status(self):
        p=copy.deepcopy(self.p);p["scoped_readiness"]["source_blobs"]["rust/plugins/sqlite/src/lib.rs"]="0"*40
        with self.assertRaises(ValueError):scoped(p,ROOT)
    def test_no_record_no_ready_and_no_stale_record(self):
        p=copy.deepcopy(self.p);p.pop("scoped_readiness")
        with self.assertRaises(ValueError):scoped(p,ROOT)
        p=copy.deepcopy(self.p);p["role_status"]={r:"lab_verified" for r in p["roles"]}
        with self.assertRaises(ValueError):scoped(p,ROOT)
class ExperimentalPreview(unittest.TestCase):
    def setUp(self):
        self.items=historical_items()
    def test_exact_preview_evidence(self):
        count=0
        items=current_items()
        for p in items:
            if "preview" in p["role_status"].values():
                with self.subTest(provider=p["id"]):
                    self.assertTrue(gate.validate_preview(p,ROOT))
                    self.assertIsNone(p.get("scoped_readiness"))
                    count+=sum(s=="preview" for s in p["role_status"].values())
        self.assertEqual(count,sum(s=="preview" for p in items for s in p["role_status"].values()))
    def test_preview_requires_distinct_role_evidence(self):
        p=copy.deepcopy(next(x for x in self.items if x["id"]=="gitea"))
        p["preview_evidence"]["markers"]=["PASS hardened signed server route gitea b-in"]
        with self.assertRaises(ValueError):preview(p,ROOT)
    def test_guard_does_not_claim_handoff(self):
        p=copy.deepcopy(next(x for x in self.items if x["id"]=="mega"))
        p["preview_evidence"]["basis"]="signed_artifact_handoff"
        with self.assertRaises(ValueError):preview(p,ROOT)
    def test_source_pins_and_role_scope_required(self):
        p=copy.deepcopy(next(x for x in self.items if x["id"]=="sia"))
        p["preview_evidence"]["source_blobs"].pop("rust/plugins/native-read-expansion-common/adapter.rs")
        with self.assertRaises(ValueError):preview(p,ROOT)
        p=copy.deepcopy(next(x for x in self.items if x["id"]=="sia"))
        p["preview_evidence"]["roles"].pop()
        with self.assertRaises(ValueError):preview(p,ROOT)
    def test_preview_is_not_ready(self):
        p=copy.deepcopy(next(x for x in self.items if x["id"]=="gcs"))
        p["role_status"]["b-in"]="ready_scoped"
        with self.assertRaises(ValueError):scoped(p,ROOT)




class NativeReadback(unittest.TestCase):
    def test_require_matched_hosted_native_and_admin_readback(self):
        items = [p for p in current_items() if p["id"] in {"influxdb", "gitea", "cassandra", "opensearch"}]
        self.assertEqual(len(items), 4)
        for p in items:
            for key, value in (("native_readback", False), ("production", True),
                               ("provider", "different"), ("source", "0"*40), ("attempt", "0"),
                               ("image", "untested"), ("bytes", 8388609), ("administrator_route", False)):
                item = copy.deepcopy(p)
                item["scoped_readiness"]["readback"]["receipt"][key] = value
                with self.subTest(provider=p["id"], key=key), self.assertRaises(ValueError):
                    gate.validate_scoped_ready(item)
            item = copy.deepcopy(p)
            item["scoped_readiness"]["source_blobs"].pop("scripts/ci/native-recovery-archive.py")
            with self.assertRaises(ValueError):
                gate.validate_scoped_ready(item)

if __name__=="__main__":unittest.main()
