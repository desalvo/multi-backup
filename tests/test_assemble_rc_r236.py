"""Exercise package collection with test bytes; never claim installation from these fixtures."""
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("assemble_rc", ROOT / "scripts/ci/assemble-rc-r236.py")
rc = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(rc)
SHA = "a" * 40


class CandidateBundle(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        self.platforms, self.lxc, self.evidence, self.out = (
            root / x for x in ("platforms", "lxc", "evidence", "rc"))
        for folder in (self.platforms, self.lxc, self.evidence):
            folder.mkdir()
        for index, (name, (identity, suffix, checksum)) in enumerate(rc.platform.SOURCES.items()):
            folder = self.platforms / name
            folder.mkdir()
            (folder / identity).write_text(SHA)
            package = folder / (f"fixture-{index}" + suffix)
            package.write_bytes(bytes([index + 1]) * 32768)
            (folder / (f"fixture-{index}" + checksum)).write_text(
                f"{rc.sha256(package)}  {package.name}\n")
        (self.lxc / "SOURCE_SHA").write_text(SHA)
        for name in ("debian12.tar.zst", "debian13.tar.zst"):
            (self.lxc / name).write_bytes(name.encode() * 100)
        (self.lxc / "SHA256SUMS").write_text("".join(
            f"{rc.sha256(p)}  {p.name}\n" for p in sorted([*self.lxc.glob("*.tar.zst"), self.lxc / "SOURCE_SHA"])))
        self.report = {"source_sha": SHA, "run_id": "test", "rc_software_qualified": True,
                       "unsigned_candidate_software_gate": True,
                       "jobs": dict.fromkeys(rc.REQUIRED_FAMILIES, "success"),
                       "physical_tape_library_verified": False}
        self.save()

    def save(self):
        (self.evidence / "r218-exact-source-gate.json").write_text(json.dumps(self.report))

    def build(self):
        return rc.assemble(self.platforms, self.lxc, self.evidence, SHA, self.out)

    def test_candidate_includes_verified_installers_and_templates(self):
        self.assertEqual(len(self.build()), 6)
        manifest = json.loads((self.out / "RC-MANIFEST.json").read_text())
        self.assertTrue(manifest["rc_software_qualified"])
        self.assertFalse(manifest["physical_hardware_required"])
        self.assertFalse(manifest["stable_release_certified"])
        self.assertEqual(len(manifest["assets"]), 6)
        for line in (self.out / "SHA256SUMS").read_text().splitlines():
            digest, name = line.split("  ", 1)
            self.assertEqual(digest, rc.sha256(self.out / name))

    def test_failed_mandatory_lab_blocks(self):
        self.report["jobs"]["virtual_tape_scsi_and_ltfs"] = "failure"
        self.save()
        with self.assertRaises(ValueError):
            self.build()
        self.assertFalse(self.out.exists())

    def test_security_scan_mandatory_even_if_software_passes(self):
        for result in ("failure", "skipped", "cancelled"):
            with self.subTest(result=result):
                self.report["jobs"]["mandatory_exact_source_security_scan"] = result
                self.save()
                with self.assertRaises(ValueError):
                    self.build()
                self.assertFalse(self.out.exists())
        self.report["jobs"].pop("mandatory_exact_source_security_scan")
        self.save()
        with self.assertRaises(ValueError):
            self.build()

    def test_new_native_contracts_cannot_be_missing_or_skipped(self):
        for family in ("clustered_vault_native_contract", "signed_module_native_contract",
                       "release_notification_contract"):
            for state in ("failure", "cancelled", "skipped", None):
                with self.subTest(family=family, state=state):
                    self.report["jobs"] = dict.fromkeys(rc.REQUIRED_FAMILIES, "success")
                    if state is None:
                        del self.report["jobs"][family]
                    else:
                        self.report["jobs"][family] = state
                    self.save()
                    with self.assertRaises(ValueError):
                        self.build()
                    self.assertFalse(self.out.exists())

    def test_missing_family_blocks(self):
        self.report["jobs"].pop("bounded_ready")
        self.save()
        with self.assertRaises(ValueError):
            self.build()

    def test_substitute_family_blocks(self):
        self.report["jobs"].pop("bounded_ready")
        self.report["jobs"]["unrelated"] = "success"
        self.save()
        with self.assertRaises(ValueError):
            self.build()

    def test_wrong_lxc_bytes_block(self):
        (self.lxc / "debian12.tar.zst").write_bytes(b"corrupt")
        with self.assertRaises(ValueError):
            self.build()

    def test_wrong_source_blocks(self):
        self.report["source_sha"] = "b" * 40
        self.save()
        with self.assertRaises(ValueError):
            self.build()


if __name__ == "__main__":
    unittest.main()
