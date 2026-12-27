"""Matrix evidence validation only. Native execution is mandatory in CI."""
import importlib.util
from pathlib import Path
import unittest


SOURCE = Path(__file__).resolve().parents[1] / "scripts/ci/signed-candidate-packages.py"
SPEC = importlib.util.spec_from_file_location("signed_matrix", SOURCE)
matrix = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(matrix)


class CatalogEvidence(unittest.TestCase):
    def setUp(self):
        self.rows = [{"catalog_sha256": f"{i:064x}", "package_sha256": f"{i+256:064x}"}
                     for i in range(1, 181)]

    def test_exact_target_count_and_distinct_pins(self):
        providers = matrix.inventory()
        self.assertEqual(len(self.rows), len(providers) * 2)
        self.assertEqual(sum(len(x) for x in providers.values()), 284)
        matrix.validate_catalog_pins(self.rows)

    def test_duplicate_envelope_or_catalog_denied(self):
        for key in self.rows[0]:
            with self.subTest(key=key):
                rows = [*self.rows[:-1], {**self.rows[-1], key: self.rows[0][key]}]
                with self.assertRaisesRegex(RuntimeError, "Reused"):
                    matrix.validate_catalog_pins(rows)

    def test_missing_and_malformed_digests_denied(self):
        for key in self.rows[0]:
            for bad in (None, 42, "", "A" * 64, "f" * 63, "a" * 65, "a" * 64 + " "):
                with self.subTest(key=key, bad=bad):
                    rows = [{**self.rows[0], key: bad}, *self.rows[1:]]
                    with self.assertRaisesRegex(RuntimeError, "Missing"):
                        matrix.validate_catalog_pins(rows)
        with self.assertRaises(RuntimeError):
            matrix.validate_catalog_pins([{}])


class LifecycleEvidence(unittest.TestCase):
    def setUp(self):
        self.rows = [{**{k: f"{i + 256*j:064x}" for j,k in enumerate((
            "module_sha256", "catalog_sha256", "advanced_catalog_sha256", "floor_sha256", "update_sha256"))},
            "rollback_sha256": f"{i:064x}", "sequence": 8,
            "history_denials": list(matrix.HISTORY_DENIALS), "change_denials": list(matrix.CHANGE_DENIALS)}
            for i in range(1,181)]

    def test_complete_replacement_and_return(self):
        self.assertEqual(len(matrix.HISTORY_DENIALS),12)
        self.assertEqual(len(matrix.CHANGE_DENIALS),9)
        matrix.validate_lifecycle(self.rows)

    def test_omissions_and_bad_directions(self):
        old = self.rows[0]
        for field, value in [("history_denials", matrix.HISTORY_DENIALS[:-1]),
                             ("change_denials", []), ("sequence", 8.0), ("sequence", 7),
                             ("advanced_catalog_sha256", old["catalog_sha256"]),
                             ("rollback_sha256", old["update_sha256"]),
                             ("update_sha256", old["module_sha256"]), ("floor_sha256", None)]:
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                matrix.validate_lifecycle([{**old, field:value}, *self.rows[1:]])

    def test_reused_receipts(self):
        for key in ("floor_sha256", "advanced_catalog_sha256", "update_sha256"):
            rows = [{**self.rows[0], key:self.rows[1][key]}, *self.rows[1:]]
            with self.subTest(key=key), self.assertRaisesRegex(RuntimeError, "reused"):
                matrix.validate_lifecycle(rows)


class ElfPolicy(unittest.TestCase):
    def test_require_build_protections(self):
        report = """Elf file type is DYN
  GNU_STACK 0 0 0 0 0 RW 0
  GNU_RELRO 0 0 0 1 1 R 1
  LOAD 0 0 0 1 1 R E 1
  LOAD 0 0 0 1 1 RW 1
  0x1e (FLAGS) BIND_NOW
"""
        matrix.verify_elf(report)
        for original, replacement in [("GNU_RELRO", "other"), ("BIND_NOW", "none"),
                                      ("GNU_STACK", "other"), ("R E", "RWE"), ("RW", "RWE")]:
            with self.subTest(original=original), self.assertRaises(RuntimeError):
                matrix.verify_elf(report.replace(original, replacement))
