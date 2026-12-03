"""Release documentation cannot be substituted, stale or incomplete."""
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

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
        (self.inputs / "provider-workflows.json").write_text('{"sample":{}}')
        (self.inputs / "architecture.json").write_text('[{}]')
        (self.inputs / "general-guide.json").write_text('[]')
        for name in COLLECTOR.PDF_NAMES:
            (self.src / name).write_bytes(b"%PDF-1.4\nfixture")
        self.manifest = {
            "schema": 1, "sha": SHA, "run_id": "123", "providers": 1, "diagrams": 1,
            "approved_cover_ref": COLLECTOR.APPROVED_REF,
            "approved_covers": {n: {k:"a"*64 for k in ("reference_pdf_sha256","bundle_sha256","render_sha256")} for n in COLLECTOR.PDF_NAMES},
            "visuals": {n:{"photographic_inserts":2,"readiness_charts":1,"screenshots":12,"diagrams":21} for n in COLLECTOR.PDF_NAMES},
            "role_counts": {"ready": 2, "planned": 1, "unsupported": 1},
            "inputs": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in self.inputs.glob("*.json")},
            "pdf_sha256": {n: COLLECTOR.digest(self.src / n) for n in COLLECTOR.PDF_NAMES},
        }
        self.readiness = {
            "source_sha": SHA, "run_id": "123", "plugin_count": 1,
            "plugins": [{"id":"sample","backup_input":"ready","backup_output":"unsupported",
                         "restore_input":"ready","restore_output":"planned"}],
        }
        self.save()

    def save(self):
        (self.src / COLLECTOR.MANIFEST).write_text(json.dumps(self.manifest))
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
                         COLLECTOR.PDF_NAMES | {COLLECTOR.MANIFEST, "PLUGIN_READINESS.json"})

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
