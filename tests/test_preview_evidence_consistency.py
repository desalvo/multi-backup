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
        self.current_actual = copy.deepcopy(self.actual)
        self.current_expansion = copy.deepcopy(self.expansion)
        # Negative regression fixtures reconstruct the historical, internally
        # consistent manifest pair. They are never used as current evidence.
        archive = json.loads((ROOT / "docs/PROVIDER_EXPANSION_HISTORICAL_R488.json").read_text())
        self.historical = {p["id"]: p for p in archive["providers"]}
        self.assertEqual(len(self.historical), 53)
        by_id = {p["id"]: p for p in self.actual}
        for e in self.expansion:
            prior = self.historical[e["id"]]
            if "preview_evidence" not in prior:
                continue
            evidence = copy.deepcopy(prior["preview_evidence"])
            e["role_status"] = copy.deepcopy(prior["role_status"])
            e["preview_evidence"] = evidence
            by_id[e["id"]]["experimental_preview"] = {
                **{k: evidence[k] for k in ("basis", "source_commit", "run_id", "job_id")},
                "roles": [r for r,s in e["role_status"].items() if s == "preview"],
                "production_qualified": False,
            }
        self.preview = next(p for p in self.actual if p.get("experimental_preview"))

    def check(self):
        gate.validate_preview_labels(self.actual, self.expansion)

    def test_exact_repository_manifests(self):
        gate.validate_preview_labels(self.current_actual, self.current_expansion)

    def test_historical_pair_still_consistent(self):
        self.check()

    def test_historical_label_cannot_leak_into_current_candidate(self):
        current = next(p for p in self.current_actual if p["id"] == self.preview["id"])
        current["experimental_preview"] = copy.deepcopy(self.preview["experimental_preview"])
        with self.assertRaisesRegex(ValueError, "unexpected Preview label"):
            gate.validate_preview_labels(self.current_actual, self.current_expansion)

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
