"""Current unsigned candidate must use the existing protected release checks."""
from pathlib import Path
import runpy
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
WF = ROOT / ".github/workflows"


class CandidateCycle(unittest.TestCase):
    def test_only_explicit_development_push(self):
        workflow = yaml.safe_load((WF / "rc-qualification.yml").read_text())
        self.assertEqual(workflow.get("on", workflow.get(True)), {
            "push": {"branches": ["feature/r423-independent-virtual-storage"]}
        })
        self.assertEqual(set(workflow["permissions"].values()), {"read"})
        job = workflow["jobs"]["verify"]
        self.assertEqual(job["uses"], "./.github/workflows/rc-preflight-r218.yml")
        self.assertIn("github.repository == 'desalvo/multi-backup'", job["if"])
        self.assertIn("contains(github.event.head_commit.message, '[full-ci]')", job["if"])
        self.assertNotIn("secrets", job)

    def test_signed_execution_and_no_historical_ready(self):
        check = runpy.run_path(str(ROOT / "scripts/ci/readiness-r240.py"))
        self.assertNotIn("afs", check["READY_ROLES"])
        data = (WF / "scoped-ready-r218.yml").read_text()
        job = yaml.safe_load(data)["jobs"]["scoped-ready"]
        for key in ["signed-posix", "signed-afs"]:
            self.assertIn(key, job["needs"])
            self.assertIn(f"needs.{key}.result", data)
        self.assertIn('test "$AFS" = success && test "$POSIX" = success', data)
        self.assertIn('assert not p["executable"] and not p["preview_executable"]', data)

    def test_native_receipts_are_independent_but_mandatory(self):
        raw = (WF / "rc-preflight-r218.yml").read_text()
        jobs = yaml.safe_load(raw)["jobs"]
        self.assertEqual(jobs["verify-installers"]["needs"], "native-installers")
        self.assertIn("verify-installers", jobs["exact-source-gate"]["needs"])
        self.assertIn("os.environ['RECEIPTS_RESULT']!='success'", raw)
        self.assertIn("'branch':os.environ['GITHUB_REF_NAME']", raw)
        self.assertIn("bash scripts/ci/audit-python.sh", raw)
        self.assertIn("python3 -m pip_audit --strict -r requirements.txt", raw)
        self.assertLess(raw.index("check-dynamic-migration.py --require-complete"),
                        raw.index("assemble-rc-r236.py"))
        self.assertNotIn("secrets: inherit", raw)
        self.assertNotIn("contents: write", raw)
