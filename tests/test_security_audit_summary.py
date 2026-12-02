#!/usr/bin/env python3
"""Regression tests for the allowlisted RustSec summary."""
import importlib.util
import pathlib
import unittest

path = pathlib.Path(__file__).resolve().parents[1] / "scripts/ci/summarize-rust-audit.py"
spec = importlib.util.spec_from_file_location("audit_summary", path)
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class AuditSummaryTests(unittest.TestCase):
    def test_only_public_metadata(self):
        entry = {"package": {"name": "example", "version": "1.2.3"},
                 "advisory": {"id": "RUSTSEC-2026-1234", "description": "DO_NOT_PRINT"}}
        report = {"vulnerabilities": {"count": 1, "list": [entry]}, "warnings": {}}
        self.assertEqual(audit.summarize("rust", report),
                         ["rust: vulnerability RUSTSEC-2026-1234 example 1.2.3"])

    def test_warns_on_yanked_without_advisory(self):
        report = {"vulnerabilities": {"count": 0, "list": []},
                  "warnings": {"yanked": [{"package": {"name": "example", "version": "1.2.3"}}]}}
        self.assertEqual(audit.summarize("rust", report),
                         ["rust: yanked NO-ADVISORY-ID example 1.2.3"])

    def test_rejects_malformed_and_injection(self):
        for report in [
            {"vulnerabilities": {"count": 1, "list": []}, "warnings": {}},
            {"vulnerabilities": {"count": 0, "list": []}, "warnings": {"x\n::error::": []}},
        ]:
            with self.assertRaises(ValueError):
                audit.summarize("rust", report)

    def test_clean_report(self):
        self.assertEqual(audit.summarize("rust", {"vulnerabilities": {"count": 0, "list": []},
                                                  "warnings": {}}), [])


if __name__ == "__main__":
    unittest.main()
