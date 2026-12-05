import importlib.util
from pathlib import Path
import tempfile
import unittest
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("locked_inventory",ROOT/"scripts/ci/locked-component-inventory.py")
inventory=importlib.util.module_from_spec(spec)
spec.loader.exec_module(inventory)
class LockedInventoryTests(unittest.TestCase):
    def test_actual_lockfiles_are_deterministic(self):
        a=inventory.inventory(ROOT)
        self.assertEqual(a,inventory.inventory(ROOT))
        self.assertEqual(len(a["components"]),3)
        self.assertTrue(all(c["packages"] for c in a["components"]))
    def test_missing_registry_checksum_is_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            for c in inventory.COMPONENTS:
                (root/c).mkdir()
                (root/c/"Cargo.lock").write_text('version=4\n[[package]]\nname="fixture"\nversion="1.0.0"\nsource="registry+https://example.invalid"\n',encoding="utf-8")
            with self.assertRaises(ValueError):
                inventory.inventory(root)
