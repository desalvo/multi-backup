"""Wheel evidence describes downloaded CI dependencies only."""
from pathlib import Path
import runpy
import tempfile
import unittest

wheel = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/ci/python-wheel-inventory.py"))


class PythonWheels(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.folder = root / "wheels"
        self.folder.mkdir()
        self.manifest = root / "requirements.txt"
        self.manifest.write_text("Test_Wheel>=2,<3\n")
        self.paths = [self.manifest]
        self.file = self.folder / "test_wheel-2.0-py3-none-any.whl"
        self.file.write_bytes(b"fixture")

    def test_hash_covers_bytes_without_private_paths(self):
        transitive = self.folder / "other-1.0-py3-none-any.whl"
        transitive.write_bytes(b"indirect")
        rows = wheel["describe"](self.folder, self.paths)
        self.assertEqual(rows["other"]["direct"], [])
        self.assertEqual(rows["test-wheel"]["direct"], ["requirements.txt"])
        self.assertNotIn(str(self.folder), str(rows))
        self.file.write_bytes(b"changed")
        self.assertNotEqual(wheel["digest"](self.file), rows["test-wheel"]["sha256"])

    def test_resolution_rejects_missing_incompatible_and_duplicates(self):
        for req in ("Other", "test-wheel>=3", "test-wheel @ https://example.invalid/a.whl"):
            self.manifest.write_text(req)
            with self.subTest(req=req), self.assertRaises(ValueError):
                wheel["describe"](self.folder, self.paths)
        (self.folder / "test_wheel-2.1-py3-none-any.whl").write_bytes(b"other")
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            wheel["describe"](self.folder, self.paths)

    def test_receipt_rechecks_direct_versions_without_installer(self):
        for version in ("1.9", "2.0rc1", "3", "3.1"):
            with self.subTest(version=version), self.assertRaises(ValueError):
                wheel["check_range"]("Demo>=2,<3", {"demo": {"version": version}})
        self.assertEqual(wheel["check_range"]("Demo>=2.0.0,<3", {"demo": {"version": "2"}}), "demo")
