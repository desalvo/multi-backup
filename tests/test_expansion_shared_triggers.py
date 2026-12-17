"""Regression: selected integration families must rerun on shared source changes."""
import importlib.util
from pathlib import Path
import unittest
import yaml

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("requalification", ROOT / "scripts/ci/requalify-expansion.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

# Real missing evidence families from r565, plus GCS and cloud guard
# whose preview admission also pins the virtual-storage caller.
WORKFLOWS = [
  ".github/workflows/bounded-artifact-live.yml",
  ".github/workflows/database-snapshots-live.yml",
  ".github/workflows/ftps-object-live.yml",
  ".github/workflows/hyperv-reimport-r387.yml",
  ".github/workflows/imap-native-reimport-r391.yml",
  ".github/workflows/ldap-mdb-live.yml",
  ".github/workflows/mongodb-live.yml",
  ".github/workflows/native-archive-expansion-live.yml",
  ".github/workflows/native-artifact-reimport-r385.yml",
  ".github/workflows/provider-expansion-r381.yml",
  ".github/workflows/sqlite-online-live.yml",
  ".github/workflows/ssh-live-bidirectional-r206.yml",
  ".github/workflows/swift-object-live.yml",
  ".github/workflows/virtual-storage-r423.yml",
  ".github/workflows/native-cloud-remaining-r382.yml",
  ".github/workflows/azure-object-live.yml"
]

class SharedTriggerContract(unittest.TestCase):
    def test_exact_common_pins_and_self_trigger(self):
        for path in WORKFLOWS:
            with self.subTest(path=path):
                data = yaml.safe_load((ROOT / path).read_text())
                push = data.get("on", data.get(True))["push"]
                changes = set(push["paths"])
                self.assertTrue(m.COMMON <= changes, m.COMMON - changes)
                self.assertIn(path, changes)
                self.assertTrue(set(push["branches"]) &
                                {"feature/**", "feature/r423-independent-virtual-storage"})
                self.assertNotIn("**", changes)
                self.assertEqual(data["permissions"]["contents"], "read")

    def test_reusable_matrix_preserved_and_no_installer_upload(self):
        caller = yaml.safe_load((ROOT / m.CALLER).read_text())
        self.assertEqual(caller["jobs"]["exact-module-contract"]["uses"], "./" + m.DYNAMIC)
        wrapper = yaml.safe_load((ROOT / ".github/workflows/native-adopted-installer-qualification.yml").read_text())
        self.assertIs(wrapper["jobs"]["qualification"]["with"]["retain_artifacts"], False)

if __name__ == "__main__":
    unittest.main()
