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

    def test_nested_installer_and_portable_are_both_preserved(self):
        win = self.platforms / "rc217-windows-x64-unsigned-inno"
        exe = next(win.glob("*.exe"))
        (win / "installers").mkdir()
        exe.rename(win / "installers" / exe.name)
        portable = win / "multi-backup-rust-preview-windows-x64.zip"
        portable.write_bytes(b"fixture" * 4096)
        portable.with_suffix(".zip.sha256").write_text(f"{rc.sha256(portable)}  {portable.name}\n")
        self.assertEqual(len(self.build()), 7)
        self.assertEqual(rc.sha256(self.out / portable.name), rc.sha256(portable))
        self.assertTrue((self.out / exe.name).is_file())

    def test_trial_requires_correct_scope_and_no_production_permissions(self):
        self.report.update(technical_trial=True, run_attempt="1", lifecycle="success", ram_fuse="success")
        self.save()
        proof = dict(source_commit=SHA, channel="technical-rc-unsigned", run_id="test", run_attempt="1",
                     production_qualified=False, release_authorized=False, schema=2, eligible_roles=284,
                     lab_only_roles=118, service_eligible_roles=166, lab_profile="native-versioned-recovery-v1",
                     excluded_preview_roles=0, providers={str(i): {} for i in range(90)},
                     package_recoveries=180)
        path = self.evidence / "TECHNICAL-SCOPE.json"
        with self.assertRaises(ValueError):
            self.build()
        for key, bad in (("run_attempt", "2"), ("production_qualified", True), ("release_authorized", True),
                         ("providers", {}), ("package_recoveries", 179), ("excluded_preview_roles", 1),
                         ("schema", 1), ("service_eligible_roles", 284), ("lab_only_roles", 0)):
            path.write_text(json.dumps({**proof, key: bad}))
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.build()
        path.write_text(json.dumps(proof))
        with self.assertRaisesRegex(ValueError, "portable Windows"):
            self.build()
        portable = (self.platforms / "rc217-windows-x64-unsigned-inno"
                    / "multi-backup-rust-preview-windows-x64.zip")
        portable.write_bytes(b"fixture" * 4096)
        portable.with_suffix(".zip.sha256").write_text(f"{rc.sha256(portable)}  {portable.name}\n")
        self.assertEqual(len(self.build()), 7)
        manifest = json.loads((self.out / "RC-MANIFEST.json").read_bytes())
        self.assertEqual(manifest["channel"], proof["channel"])
        self.assertIs(manifest["release_authorized"], False)
        self.assertEqual(manifest["technical_scope_sha256"], rc.sha256(self.out / path.name))
        self.assertIn("Preview", (self.out / "TECHNICAL_RC.md").read_text())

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
