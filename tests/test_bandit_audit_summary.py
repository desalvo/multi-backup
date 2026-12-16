import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location(
    "bandit_summary", Path(__file__).resolve().parents[1] / "scripts/ci/summarize-bandit-audit.py"
)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


class BanditSummaryTests(unittest.TestCase):
    def report(self, results=None):
        return {"errors": [], "results": results or [],
                "metrics": {"_totals": {"loc": 100}, "/private/path": {"loc": 100}}}

    def test_clean_report(self):
        self.assertEqual(m.summarize(self.report(), 0), [])

    def test_only_rule_severity_and_count(self):
        item = {"test_id": "B602", "issue_severity": "HIGH",
                "filename": "/private/path", "code": "private text",
                "issue_text": "private message"}
        self.assertEqual(m.summarize(self.report([item, item]), 1), [(("B602", "HIGH"), 2)])

    def test_bad_report_never_passes(self):
        for report, rc in [
            (self.report(), 1), (self.report(), 2),
            ({**self.report(), "errors": [{"reason": "parse error"}]}, 0),
            ({**self.report(), "metrics": {"_totals": {"loc": 0}}}, 0),
            (self.report([{"test_id": "B602", "issue_severity": "HIGH"}]), 0),
            (self.report([{"test_id": "B602\ninjection", "issue_severity": "HIGH"}]), 1),
            (self.report([{"test_id": "B602", "issue_severity": "LOW"}]), 1),
        ]:
            with self.subTest(rc=rc):
                with self.assertRaises(ValueError):
                    m.summarize(report, rc)


if __name__ == "__main__":
    unittest.main()
