import copy
import json
from pathlib import Path
import runpy
import tempfile
import unittest

CI = Path(__file__).resolve().parents[1] / "scripts/ci"
ledger = runpy.run_path(str(CI / "qualification-ledger.py"))
intake = runpy.run_path(str(CI / "review-production-receipts.py"))
gate = ledger["migration"]
SOURCE = "1" * 64


def receipt(name, kind):
    return dict(schema=1, source_sha256=SOURCE, run_attempt=1, run_id=123, job_id=456,
                id=name, roles=["b-in"], kind=kind, scope="production", production_qualified=True,
                modules={"x86_64": "a" * 64, "aarch64": "b" * 64},
                checks={"b-in": dict.fromkeys(gate["RECEIPTS"][kind], True)})


class Intake(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.inv = {"sample": ["b-in"]}
        self.kind = "dynamic_field_evidence"
        self.path = self.root / ("sample-" + self.kind + ".json")

    def check(self):
        return intake["review"](self.root, SOURCE, self.inv)

    def test_partial_and_complete_never_approve(self):
        self.path.write_text(json.dumps(receipt("sample", self.kind)))
        self.assertEqual(self.check()["summaries_missing"], 2)
        for k in gate["RECEIPTS"]:
            (self.root / ("sample-" + k + ".json")).write_text(json.dumps(receipt("sample", k)))
        result = self.check()
        self.assertEqual(result["summaries_missing"], 0)
        self.assertIs(result["production_qualified"], False)
        self.assertEqual(result["approvals_issued"], 0)

    def test_no_unknown_files_links_or_ambiguous_source(self):
        with self.assertRaises(ValueError):
            self.check()
        self.path.write_text('{"id":"sample","id":"other"}')
        with self.assertRaises(ValueError):
            self.check()
        self.path.write_text("x" * 32769)
        with self.assertRaises(ValueError):
            self.check()
        self.path.unlink()
        self.path.symlink_to(CI / "technical-candidate.py")
        with self.assertRaises(ValueError):
            self.check()
        (self.root / "other.json").write_text("{}")
        with self.assertRaises(ValueError):
            self.check()

    def test_wrong_trust_scope_counter_roles_and_partial_checks(self):
        base = receipt("sample", self.kind)
        for key, bad in [("scope", "disposable_ci_signer"), ("job_id", True), ("schema", True),
                         ("roles", ["r-in"]), ("source_sha256", "d" * 64), ("checks", {}),
                         ("production_qualified", 1), ("extra", True)]:
            self.path.write_text(json.dumps({**base, key: bad}))
            with self.subTest(field=key), self.assertRaises(ValueError):
                self.check()

    def test_no_cross_provider_reuse_or_cross_receipt_drift(self):
        self.path.write_text(json.dumps(receipt("sample", self.kind)))
        self.inv["another"] = ["b-in"]
        other = self.root / ("another-" + self.kind + ".json")
        other.write_text(json.dumps(receipt("another", self.kind)))
        with self.assertRaises(ValueError):
            self.check()
        other.unlink()
        row = receipt("sample", "signed_package_evidence")
        row["modules"]["x86_64"] = "e" * 64
        (self.root / "sample-signed_package_evidence.json").write_text(json.dumps(row))
        with self.assertRaises(ValueError):
            self.check()

    def test_claim_alone_cannot_reduce_outstanding_count(self):
        p = dict(id="sample", roles=["b-in"], migration="dynamic_candidate")
        states = {"sample": {"b-in": "preview"}}
        self.assertEqual(gate["qualification_report"]([p], states, SOURCE, self.root)["missing_receipts"], 3)
        p[self.kind] = dict(scope="production", source_sha256=SOURCE, production_qualified=True)
        with self.assertRaises(ValueError):
            gate["qualification_report"]([p], states, SOURCE, self.root)


class Ledger(unittest.TestCase):
    def setUp(self):
        self.q = dict(providers=[dict(id="p", covered=["b-in"], preview=["r-out"],
                                      missing=list(gate["RECEIPTS"]))])
        self.scope = dict(providers={"p": dict(service_eligible=["b-in"], lab_only=["r-out"], lab_qualified=["b-in", "r-out"])})
        self.matrix = dict(providers=[dict(id="p", arch=k, module_sha256=d * 64,
                            restored_routing=dict(tested_roles=["b-in", "r-out"]))
                            for k, d in zip(ledger["ARCHES"], "ab")])
        self.recovery = dict(completed=[dict(id="p", module_sha256="b" * 64)])

    def rows(self):
        return ledger["module_rows"](self.scope, self.matrix, self.recovery, self.q)

    def test_lab_entry_preserves_service_boundary(self):
        row, = self.rows()
        self.assertEqual(row["service_eligible"], ["b-in"])
        self.assertEqual(row["lab_only"], ["r-out"])
        self.assertEqual(row["lab_qualified"], ["b-in", "r-out"])
        self.assertEqual(len(row["missing_production_evidence"]), 3)

    def test_duplicate_roles_and_different_recovery_build(self):
        self.matrix["providers"].append(copy.deepcopy(self.matrix["providers"][0]))
        with self.assertRaises(ValueError):
            self.rows()
        self.matrix["providers"].pop()
        self.recovery["completed"][0]["module_sha256"] = "a" * 64
        with self.assertRaises(ValueError):
            self.rows()

    def test_wrong_attempt_and_classification(self):
        meta = dict(source_commit="c" * 40, run_id="321", run_attempt="2")
        row = dict(meta, schema=1, production_qualified=False)
        ledger["identity"](row, meta)
        for bad in (dict(row, run_attempt="1"), dict(row, schema=True), dict(row, production_qualified=True)):
            with self.assertRaises(ValueError):
                ledger["identity"](bad, meta)
        self.q["providers"][0]["covered"].append("r-out")
        with self.assertRaises(ValueError):
            self.rows()
