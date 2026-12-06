"""Fast exact-source cross-manifest regression; no network or renderer."""
import copy
import importlib.util
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("migration_gate", ROOT / "scripts/ci/check-dynamic-migration.py")
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

class PreviewEvidence(unittest.TestCase):
    def setUp(self):
        self.actual = json.loads((ROOT / "docs/PLUGIN_DYNAMIC_MIGRATION.json").read_text())["providers"]
        self.expansion = json.loads((ROOT / "docs/PROVIDER_EXPANSION_BACKLOG.json").read_text())["proposals"]
        self.preview = next(p for p in self.actual if p.get("experimental_preview"))

    def check(self):
        gate.validate_preview_labels(self.actual, self.expansion)

    def test_exact_repository_manifests(self):
        self.check()

    def test_every_stale_field_denied(self):
        for key in ("basis", "source_commit", "run_id", "job_id"):
            with self.subTest(key=key):
                original = self.preview["experimental_preview"][key]
                self.preview["experimental_preview"][key] = "stale"
                with self.assertRaisesRegex(ValueError, key):
                    self.check()
                self.preview["experimental_preview"][key] = original

    def test_missing_label(self):
        self.preview.pop("experimental_preview")
        with self.assertRaises(ValueError): self.check()

    def test_wrong_role(self):
        self.preview["experimental_preview"]["roles"] = ["admin"]
        with self.assertRaises(ValueError): self.check()

    def test_duplicate_role(self):
        roles = self.preview["experimental_preview"]["roles"]
        roles.append(roles[0])
        with self.assertRaises(ValueError): self.check()

    def test_no_production_upgrade(self):
        self.preview["experimental_preview"]["production_qualified"] = True
        with self.assertRaises(ValueError): self.check()

    def test_missing_provider(self):
        self.actual.remove(self.preview)
        with self.assertRaises(ValueError): self.check()

    def test_duplicate_provider(self):
        self.actual.append(copy.deepcopy(self.preview))
        with self.assertRaises(ValueError): self.check()

    def test_legacy_label_forbidden(self):
        legacy = next(p for p in self.actual if p["origin"] == "legacy")
        legacy["experimental_preview"] = copy.deepcopy(self.preview["experimental_preview"])
        with self.assertRaises(ValueError): self.check()

    def test_expansion_origin_cannot_be_hidden(self):
        self.preview["origin"] = "legacy"
        self.preview.pop("experimental_preview")
        with self.assertRaises(ValueError): self.check()
