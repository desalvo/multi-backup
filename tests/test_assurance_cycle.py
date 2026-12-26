import copy
import importlib.util
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


def script(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts/ci" / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


agid = script("agid-automation")
packages = script("signed-candidate-packages")
providers = script("provider-recovery")


class SecurityAutomation(unittest.TestCase):
    def test_exact_plan_and_invalid_evidence(self):
        plan = json.loads((ROOT / agid.PLAN).read_text())
        agid.validate(plan)
        self.assertEqual(len(plan["controls"]), 18)
        for fault in ("unmapped", "source", "duplicate", "page", "argument"):
            data = copy.deepcopy(plan)
            row = data["controls"]["A-01"]
            if fault == "unmapped":
                del data["controls"]["D-01"]
            elif fault == "source":
                data["sources"]["C"]["url"] = "https://example.invalid"
            elif fault == "duplicate":
                row["checks"] = ["py:agid_security"] * 2
            elif fault == "page":
                row["sections"] = {"5.1": True}
            else:
                row["checks"].append("py:../other")
            with self.subTest(fault=fault), self.assertRaises(ValueError):
                agid.validate(data)

    def test_no_empty_skipped_or_substituted_result(self):
        for result in (b"Ran 0 tests in 0.01s\n\nOK\n", b"Ran 2 tests in 0.01s\n\nOK (skipped=1)\n"):
            with self.assertRaises(ValueError):
                agid.count_passed("py", "suite", b"", result)
        with self.assertRaises(ValueError):
            agid.count_passed("server", "a::test", b"test b::test ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;", b"")

    def test_native_lab_scope(self):
        routes = providers.plan()
        self.assertEqual(len(routes), 21)
        self.assertTrue(set(routes) <= packages.inventory().keys())
        for script_name in routes.values():
            self.assertTrue((ROOT / "scripts/ci" / (script_name + ".sh")).is_file())

    def test_reject_reused_restore_mismatched_hash_and_empty_suite(self):
        row = dict(module_sha256="a"*64, manifest_sha256="b"*64,
                   native_suite=dict(passed=1, ignored=0),
                   recovery=dict(ciphertext_sha256="c"*64, reinstalled_sha256="a"*64,
                                 restored_manifest_sha256="b"*64, wrong_key_rejected=True, overwrite_rejected=True))
        packages.validate_recovery([row])
        with self.assertRaises(RuntimeError):
            packages.validate_recovery([row, row])
        for field in row["recovery"]:
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                packages.validate_recovery([{**row, "recovery": {**row["recovery"], field: False}}])
        for value in (0, True, -1):
            with self.assertRaises(RuntimeError):
                packages.validate_recovery([{**row, "native_suite": dict(passed=value, ignored=0)}])


class Qualification(unittest.TestCase):
    def test_candidate_retirement_does_not_confer_approval(self):
        migration = script("check-dynamic-migration")
        provider = dict(id="fixture", roles=["b-in"], static_execution_removed=True, migration="dynamic_candidate")
        self.assertTrue(migration.independent(provider))
        provider["migration"] = "dynamic_qualified"
        self.assertTrue(migration.independent(provider))
        for key in ("dynamic_field_evidence", "signed_package_evidence", "runtime_routing_evidence"):
            provider[key] = dict(id="fixture", kind=key, production_qualified=True, roles=["b-in"],
                                 run_id=1, job_id=2, receipt_sha256="b"*64, source_sha256="a"*64)
        verify = migration.require_production_evidence
        verify(provider, {"b-in":"ready"}, "a"*64)
        with self.assertRaises(ValueError):
            verify(provider, {"b-in":"preview"}, "a"*64)
        with self.assertRaises(ValueError):
            verify(provider, {"b-in":"ready"}, "c"*64)
        base = provider["signed_package_evidence"]
        for invalid in [True, "historical", None, dict(base, scope="disposable_ci_signer"),
                        dict(base, roles=[]), dict(base, production_qualified=False), dict(base, job_id=True)]:
            with self.assertRaises(ValueError):
                verify(dict(provider, signed_package_evidence=invalid), {"b-in":"ready"}, "a"*64)
