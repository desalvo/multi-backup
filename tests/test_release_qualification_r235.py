"""Hardware field evidence is informative; real software checks are mandatory."""
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


class ReleaseQualification(unittest.TestCase):
    def test_explicit_hardware_optional_both_channels(self):
        policy = json.loads((ROOT / "docs/RELEASE_QUALIFICATION_POLICY.json").read_text())
        self.assertEqual(policy["physical_hardware_required"], {"rc": False, "production": False})
        self.assertEqual(set(policy["required_software_families"]), {
            "functional_regression", "security_and_data_integrity", "backup_verify_restore",
            "available_virtual_or_emulated_acceptance", "native_installation_ci",
        })

    def test_rc_keeps_software_fail_closed_and_discloses_hardware(self):
        gate = (ROOT / ".github/workflows/rc-preflight-r218.yml").read_text()
        self.assertIn("complete=all(value=='success' for value in names.values())", gate)
        self.assertIn("'rc_software_qualified':complete", gate)
        self.assertIn("'physical_hardware_required_for_rc':False", gate)
        self.assertIn("'physical_hardware_required_for_production':False", gate)
        self.assertIn("'physical_tape_library_verified':False", gate)
        self.assertIn("'physical_three_host_ha_verified':False", gate)
        self.assertIn("'stable_release_certified':False", gate)
        self.assertIn("if not complete:", gate)
        self.assertIn("uses: ./.github/workflows/tape-vtl-live-r231.yml", gate)
        self.assertIn("uses: ./.github/workflows/patroni-db-real-r209.yml", gate)
        self.assertIn("uses: ./.github/workflows/rdx-restic-live.yml", gate)
        self.assertIn("check-dynamic-migration.py --require-complete", gate)
        self.assertNotIn("uses: ./.github/workflows/ha-three-physical-redfish-r204.yml", gate)

    def test_checkout_cannot_erase_gate_receipt(self):
        gate = (ROOT / ".github/workflows/rc-preflight-r218.yml").read_text()
        job = gate.split("  exact-source-gate:\n", 1)[1]
        checkout = "uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683"
        report = "Require every family green; produce immutable readiness status"
        self.assertEqual(job.count(checkout), 1)
        self.assertLess(job.index(checkout), job.index(report))
        self.assertLess(job.index(report), job.index("Assemble installable RC candidate bundle"))

    def test_production_publish_requires_virtual_not_physical_lab(self):
        gate = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertIn("  virtual-tape-acceptance:", gate)
        for job in ("publish-container", "native-release"):
            section = gate.split(f"  {job}:\n", 1)[1]
            needs = next(line for line in section.splitlines() if line.startswith("    needs:"))
            self.assertIn("production-gate", needs)
            self.assertIn("virtual-tape-acceptance", needs)
            self.assertNotIn("physical", needs)
        self.assertNotIn("uses: ./.github/workflows/ha-three-physical-redfish-r204.yml", gate)


if __name__ == "__main__":
    unittest.main()
