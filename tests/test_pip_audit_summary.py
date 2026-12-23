import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("pip_summary", ROOT / "scripts/ci/summarize-pip-audit.py")
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)
CLEAN = {"name": "sample_dep", "version": "2.0", "vulns": []}
ALERT = {"id": "PRIVATE-ID", "fix_versions": [], "description": "PRIVATE-DESCRIPTION"}


class AuditTests(unittest.TestCase):
    def invoke(self, left, right, expected, codes=(1, 1)):
        with tempfile.TemporaryDirectory() as td, patch.object(audit, "ROOT", Path(td)):
            args = []
            for name, dep, rc in zip(audit.MANIFESTS, (left, right), codes):
                (Path(td) / name).write_text("# Test\nsample-dep>=2,<4\n", encoding="utf-8")
                file = Path(td) / (name + ".json")
                if dep is not None:
                    file.write_text(dep if isinstance(dep, str) else json.dumps(
                        {"dependencies": [dep], "fixes": []}), encoding="utf-8")
                args.extend([str(file), str(rc)])
            out = io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
                self.assertEqual(audit.main(args), expected)
            result = out.getvalue()
            for word in ("PRIVATE", "sample", td, "Traceback"):
                self.assertNotIn(word, result)
            return result

    def test_clean(self):
        self.invoke(CLEAN, CLEAN, 0, (0, 0))

    def test_shared_still_fails(self):
        dep = dict(CLEAN, vulns=[ALERT])
        result = self.invoke(dep, dict(dep, name="Sample-Dep"), 1)
        self.assertIn("matches: 1", result)
        self.assertIn("findings: 1", result)
        self.assertIn("fix version: 1", result)

    def test_different_version_or_id_is_distinct(self):
        dep = dict(CLEAN, vulns=[ALERT])
        for other in (dict(dep, version="3"), dict(dep, vulns=[dict(ALERT, id="OTHER")])):
            self.assertIn("findings: 2", self.invoke(dep, other, 1))

    def test_fix_does_not_exempt(self):
        dep = dict(CLEAN, vulns=[dict(ALERT, fix_versions=["2.1"])])
        self.assertIn("fix version: 0", self.invoke(CLEAN, dep, 1, (0, 1)))
        self.invoke(dict(CLEAN, vulns=[ALERT]), dep, 2)

    def test_reports_must_cover_both_manifests(self):
        for bad in (None, "", "{", '{"dependencies":[],"fixes":[]}', '{"fixes":[],"fixes":[]}',
                    dict(CLEAN, skip_reason="PRIVATE"), dict(CLEAN, version="1"),
                    dict(CLEAN, name="other"), dict(CLEAN, vulns={}),
                    dict(CLEAN, vulns=[ALERT, ALERT]), dict(CLEAN, vulns=[dict(ALERT, fix_versions=None)])):
            with self.subTest(bad=type(bad)):
                self.invoke(CLEAN, bad, 2, (0, 0))

    def test_exit_mismatch(self):
        self.invoke(CLEAN, CLEAN, 2, (1, 0))
        self.invoke(CLEAN, CLEAN, 2, (0, 2))
        self.invoke(CLEAN, dict(CLEAN, vulns=[ALERT]), 2, (0, 0))

    def test_duplicate_json_keys(self):
        with self.assertRaises(ValueError):
            json.loads('{"dependencies":[], "dependencies":[]}', object_pairs_hook=audit.unique_keys)
