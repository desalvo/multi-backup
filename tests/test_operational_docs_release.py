"""Release documentation cannot be substituted, stale or incomplete."""
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location(
    "collector", Path(__file__).resolve().parents[1] / "scripts/ci/collect-operational-docs.py")
COLLECTOR = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(COLLECTOR)
SHA = "a" * 40


class ReleaseDocsTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.src = self.root / "source"
        self.dst = self.root / "release"
        self.repo = self.root / "repo"
        self.inputs = self.repo / "docs" / "operations"
        self.inputs.mkdir(parents=True)
        self.src.mkdir()
        self.dst.mkdir()
        (self.src / "readiness").mkdir()
        (self.src / "brochures").mkdir()
        plan=self.repo/"docs"/"POST_RC_EXPANSION_ROADMAP.json"
        plan.write_text(json.dumps({"proposals":[{"id":"future","roles":["b-in","r-out"]}]}))
        self.info={"core_version":"0.1.0","revision":"r445","build":"0.1.0-r445",
                   "source_sha":SHA,"build_source_date_utc":"2026-12-06","document_date_utc":"2026-12-06",
                   "scope":"native development source, not a release certification"}
        # Metadata fixtures use a synthetic repository and minimal PDF bytes.
        # The real release invocation verifies actual rendered PDF pages with
        # PyMuPDF; the shared footer tests cover that verifier independently.
        p=patch.object(COLLECTOR,"expected_build_identity",return_value=self.info)
        p.start();self.addCleanup(p.stop)
        p=patch.object(COLLECTOR,"verify_rendered")
        self.render=p.start();self.addCleanup(p.stop)
        for name in COLLECTOR.BROCHURE_NAMES:
            (self.src/"brochures"/name).write_bytes(b"%PDF-1.4\nbrochure fixture")
        (self.inputs / "provider-workflows.json").write_text('{"sample":{}}')
        (self.inputs / "architecture.json").write_text('[{}]')
        (self.inputs / "general-guide.json").write_text('[]')
        for name in COLLECTOR.PDF_NAMES:
            (self.src / name).write_bytes(b"%PDF-1.4\nfixture")
        self.manifest = {
            "schema": 1, "sha": SHA, "run_id": "123", "providers": 1, "diagrams": 1,
            "core":"0.1.0","build_identity":dict(self.info),"expansion_providers":0,"expansion_role_counts":{},
            "planned_post_rc_providers":1,"planned_post_rc_roles":2,"planned_catalogue_total":2,
            "post_rc_roadmap_sha256":COLLECTOR.digest(plan),
            "approved_cover_ref": COLLECTOR.APPROVED_REF,
            "approved_covers": {n: {k:"a"*64 for k in ("reference_pdf_sha256","bundle_sha256","render_sha256","stamped_render_sha256")} for n in COLLECTOR.PDF_NAMES},
            "visuals": {n:{"photographic_inserts":2,"readiness_charts":1,"screenshots":12,"diagrams":21} for n in COLLECTOR.PDF_NAMES},
            "role_counts": {"ready": 2, "planned": 1, "unsupported": 1},
            "inputs": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in self.inputs.glob("*.json")},
            "pdf_sha256": {n: COLLECTOR.digest(self.src / n) for n in COLLECTOR.PDF_NAMES},
        }
        self.brochure={
            "schema":1,"sha":SHA,"run_id":"123","providers":1,"roles":3,
            "planned_post_rc_providers":1,"planned_post_rc_roles":2,"planned_catalogue_total":2,
            "build_identity":dict(self.info),
            "pdf_sha256":{n:COLLECTOR.digest(self.src/"brochures"/n) for n in COLLECTOR.BROCHURE_NAMES}}
        self.audit={n:{"cover_build_identity":dict(self.info),"current_catalogue_ids":1,"planned_catalogue_ids":1}
                    for n in COLLECTOR.PDF_NAMES}
        self.readiness = {
            "source_sha": SHA, "run_id": "123", "plugin_count": 1,
            "plugins": [{"id":"sample","backup_input":"ready","backup_output":"unsupported",
                         "restore_input":"ready","restore_output":"planned"}],
        }
        self.save()

    def save(self):
        (self.src / COLLECTOR.MANIFEST).write_text(json.dumps(self.manifest))
        (self.src/"brochures"/COLLECTOR.BROCHURE_MANIFEST).write_text(json.dumps(self.brochure))
        (self.src/"LAYOUT-AUDIT.json").write_text(json.dumps(self.audit))
        (self.src / "readiness" / "PLUGIN_READINESS.json").write_text(json.dumps(self.readiness))

    def collect(self):
        COLLECTOR.collect(self.src, self.dst, SHA, "123", self.repo)

    def rejected(self):
        with self.assertRaises((ValueError, KeyError)):
            self.collect()
        self.assertEqual(list(self.dst.iterdir()), [])

    def test_complete_matching_artifact(self):
        self.collect()
        self.assertEqual({p.name for p in self.dst.iterdir()},
                         COLLECTOR.PDF_NAMES|COLLECTOR.BROCHURE_NAMES|{COLLECTOR.MANIFEST,COLLECTOR.BROCHURE_MANIFEST,"LAYOUT-AUDIT.json","PLUGIN_READINESS.json"})
        self.assertEqual(self.render.call_count,8)

    def test_stale_build(self):
        self.manifest["build_identity"]["build"]="0.1.0-r1"
        self.save();self.rejected()

    def test_brochure_mismatched_build(self):
        self.brochure["build_identity"]["document_date_utc"]="2026-12-05"
        self.save();self.rejected()

    def test_missing_brochure(self):
        (self.src/"brochures"/next(iter(COLLECTOR.BROCHURE_NAMES))).unlink()
        self.rejected()

    def test_missing_footer_audit(self):
        self.audit.pop(next(iter(COLLECTOR.PDF_NAMES)))
        self.save();self.rejected()

    def test_invalid_rendered_footer(self):
        self.render.side_effect=ValueError("Invalid visible footer")
        self.rejected()

    def test_roadmap_mismatch(self):
        self.brochure["planned_catalogue_total"]=999
        self.save();self.rejected()

    def test_stale_source(self):
        self.manifest["sha"] = "b" * 40
        self.save()
        self.rejected()

    def test_stale_run(self):
        self.manifest["run_id"] = "124"
        self.save()
        self.rejected()

    def test_changed_editorial_source(self):
        (self.inputs / "general-guide.json").write_text('[{"changed":true}]')
        self.rejected()

    def test_missing_pdf(self):
        (self.src / next(iter(COLLECTOR.PDF_NAMES))).unlink()
        self.rejected()

    def test_tampered_pdf(self):
        (self.src / next(iter(COLLECTOR.PDF_NAMES))).write_bytes(b"%PDF-1.4\nchanged")
        self.rejected()

    def test_role_drift(self):
        self.readiness["plugins"][0]["restore_output"] = "ready"
        self.save()
        self.rejected()

    def test_incomplete_manifest(self):
        self.manifest["pdf_sha256"].pop(next(iter(COLLECTOR.PDF_NAMES)))
        self.save()
        self.rejected()

    def test_missing_approved_cover(self):
        self.manifest['approved_covers'].pop(next(iter(COLLECTOR.PDF_NAMES)))
        self.save()
        self.rejected()

    def test_incomplete_visual_inventory(self):
        self.manifest['visuals'][next(iter(COLLECTOR.PDF_NAMES))]['photographic_inserts']=0
        self.save()
        self.rejected()

    def test_existing_asset_not_overwritten(self):
        name = next(iter(COLLECTOR.PDF_NAMES))
        (self.dst / name).write_text("previous")
        with self.assertRaises(ValueError):
            self.collect()
        self.assertEqual((self.dst / name).read_text(), "previous")
        self.assertEqual(len(list(self.dst.iterdir())), 1)


if __name__ == "__main__":
    unittest.main()
