"""Regression coverage for signed SAN raw-operation scope."""
import importlib.util
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("migration_gate", ROOT / "scripts/ci/check-dynamic-migration.py")
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

class SanRawScope(unittest.TestCase):
    def test_exact_repository_sources(self):
        for unit in ("iscsi_snapshot", "fc_snapshot", "lvm_snapshot", "nvmeof_snapshot", "block_archive"):
            with self.subTest(unit=unit):
                gate.validate_san_raw_declarations(unit, (ROOT / "rust/plugins/san-common" / (unit + ".rs")).read_text())

    def test_generic_and_visibility(self):
        gate.validate_san_raw_declarations("fc_snapshot",
            "pub fn restore_blank_lun() {}\npub(crate) fn write_blank<F: FnMut(&File) -> Res<()>>() {}")

    def test_missing_and_wrong_module_denied(self):
        with self.assertRaises(ValueError):
            gate.validate_san_raw_declarations("fc_snapshot", "pub fn restore_blank_lun() {}")
        with self.assertRaises(ValueError):
            gate.validate_san_raw_declarations("iscsi_snapshot", "pub(crate) fn write_blank<F>() {}")

    def test_call_does_not_count_as_declaration(self):
        gate.validate_san_raw_declarations("iscsi_snapshot", "let x = crate::fc_snapshot::write_blank(&mut output);")

    def test_extra_raw_operation_denied(self):
        with self.assertRaises(ValueError):
            gate.validate_san_raw_declarations("lvm_snapshot",
                "pub fn restore_new_lv() {}\nfn restore_blank_lun() {}")
