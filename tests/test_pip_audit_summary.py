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


RC_ENV = {"GITHUB_REPOSITORY": "desalvo/multi-backup", "GITHUB_REF": audit.RC_REF,
          "GITHUB_EVENT_NAME": "push"}
FINDING = {"id": "CVE-2026-137940", "aliases": ["GHSA-rr9w-vmjp-9cg9"], "fix_versions": []}
PILLOW = {"name": "Pillow", "version": "13.0.0", "vulns": [FINDING]}


class CandidatePolicyTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for ctx in (patch.object(audit, "ROOT", self.root),
                    patch.dict(audit.os.environ, RC_ENV, clear=True)):
            ctx.start()
            self.addCleanup(ctx.stop)
        release = patch.object(audit, "current_release_unchanged", return_value=True)
        self.check_release = release.start()
        self.addCleanup(release.stop)

    def invoke(self, left, right, expected, codes=(1, 1), today=audit.RC_FIRST):
        args = []
        for name, deps, rc in zip(audit.MANIFESTS, (left, right), codes):
            (self.root / name).write_text("Pillow>=13.0.0,<14\n")
            path = self.root / (name + ".json")
            path.write_text(json.dumps({"dependencies": deps, "fixes": []}))
            args.extend([str(path), str(rc)])
        out = io.StringIO()
        with patch.object(audit, "datetime") as clock, contextlib.redirect_stdout(out):
            clock.now.return_value.date.return_value = today
            self.assertEqual(audit.main(args), expected)
            if expected != 2:
                clock.now.assert_called_once_with(audit.UTC)
        for word in ("pillow", "cve-", "ghsa-", self.temp.name):
            self.assertNotIn(word, out.getvalue().lower())
        self.assertEqual("::warning::" in out.getvalue(), expected == 0)
        return out.getvalue()

    def test_only_shared_exact_alert_with_warning(self):
        for day in (audit.date(2026, 12, 23), audit.date(2027, 1, 5)):
            self.assertIn("2027-01-06", self.invoke([PILLOW], [PILLOW], 0, today=day))
        self.assertEqual(self.check_release.call_count, 2)

    def test_expiry_and_early_clock(self):
        for day in (audit.date(2026, 12, 22), audit.date(2027, 1, 6), audit.date(2027, 2, 1)):
            self.invoke([PILLOW], [PILLOW], 1, today=day)
        self.check_release.assert_not_called()

    def test_production_and_unknown_contexts_fail_closed(self):
        for env in ({}, dict(RC_ENV, GITHUB_REPOSITORY="other/repo"),
                    dict(RC_ENV, GITHUB_REF="refs/heads/main"),
                    dict(RC_ENV, GITHUB_REF="refs/tags/v0.1.0"),
                    dict(RC_ENV, GITHUB_EVENT_NAME="pull_request"),
                    dict(RC_ENV, GITHUB_EVENT_NAME="schedule")):
            with patch.dict(audit.os.environ, env, clear=True):
                self.invoke([PILLOW], [PILLOW], 1)
        self.check_release.assert_not_called()

    def test_new_release_exposure_and_metadata_failure(self):
        self.check_release.return_value = False
        self.invoke([PILLOW], [PILLOW], 1)
        self.check_release.side_effect = ValueError()
        self.invoke([PILLOW], [PILLOW], 2)
        self.check_release.reset_mock()
        for name in ("Image" + "Math", "_imaging" + "math"):
            (self.root / "example.py").write_text("from PIL import " + name)
            self.invoke([PILLOW], [PILLOW], 1)
        self.check_release.assert_not_called()

    def test_other_advisory_or_fix_or_version(self):
        for deps in ([dict(PILLOW, version="13.0.1")],
                     [dict(PILLOW, vulns=[dict(FINDING, id="OTHER")])],
                     [dict(PILLOW, vulns=[dict(FINDING, fix_versions=["13.1.0"])])],
                     [dict(PILLOW, vulns=[FINDING, ALERT])],
                     [PILLOW, dict(CLEAN, vulns=[ALERT])]):
            self.invoke(deps, deps, 1)
        self.invoke([PILLOW], [dict(PILLOW, vulns=[])], 1, codes=(1, 0))
        self.check_release.assert_not_called()

    def test_wrong_alias_and_scanner_failure(self):
        for aliases in ([], ["OTHER"], [audit.RC_ALIAS, "OTHER"]):
            self.invoke([dict(PILLOW, vulns=[dict(FINDING, aliases=aliases)])], [PILLOW], 2)
        self.invoke([PILLOW], [PILLOW], 2, codes=(1, 2))
        self.check_release.assert_not_called()


class UpstreamTests(unittest.TestCase):
    def test_latest_release_and_advisory_match(self):
        from unittest.mock import MagicMock
        alert = {"id": audit.RC_ALIAS, "aliases": [audit.RC_KEY[2]], "fixed_in": [], "withdrawn": None}
        info = {"name": "pillow", "version": "13.0.0"}
        client = MagicMock()
        client.RequestException = OSError
        response = client.get.return_value.__enter__.return_value
        response.status_code = 200
        with patch.dict("sys.modules", {"requests": client}):
            for metadata, alerts, expected in (
                (info, [alert], True), (dict(info, version="13.1.0"), [alert], False),
                (info, [dict(alert, fixed_in=["13.1.0"])], False),
                (info, [dict(alert, withdrawn="today")], False),
                (info, [], False), (info, [alert, alert], False),
            ):
                response.iter_content.return_value = [json.dumps(
                    {"info": metadata, "vulnerabilities": alerts}).encode()]
                self.assertEqual(audit.current_release_unchanged(), expected)
            client.get.side_effect = OSError()
            self.assertFalse(audit.current_release_unchanged())
