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
