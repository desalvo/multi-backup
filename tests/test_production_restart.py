"""All production evidence producers must be reachable from the retry root."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

import yaml


WORKFLOWS = Path(__file__).resolve().parents[1] / ".github/workflows"


class ProductionRestart(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.jobs = yaml.safe_load((WORKFLOWS / "ci.yml").read_text())["jobs"]
        cls.source = cls.jobs["production-source"]

    def test_one_root_for_both_lab_and_build(self):
        self.assertEqual({name for name, job in self.jobs.items() if not job.get("needs")},
                         {"production-source"})
        reached = {"production-source"}
        for _ in self.jobs:
            for name, job in self.jobs.items():
                parents = job.get("needs", [])
                if set([parents] if isinstance(parents, str) else parents) <= reached:
                    reached.add(name)
        self.assertEqual(reached, set(self.jobs))
        for name in ("mandatory-security-scan", "signed-candidate-lifecycle",
                     "san-volume-contract", "operational-documentation", "cloud-ram-fuse-contract"):
            self.assertEqual(self.jobs[name]["needs"], "production-source")
            self.assertEqual(self.jobs[name]["if"], self.source["if"])
        self.assertFalse(self.source["steps"][0]["with"]["persist-credentials"])
        self.assertNotIn("secrets", self.source)
        self.assertNotIn("continue-on-error", self.source)

    def test_reject_another_commit_and_changes_in_index_or_worktree(self):
        script = self.source["steps"][1]["run"]
        with tempfile.TemporaryDirectory() as folder:
            def git(*args):
                return subprocess.check_output(["git", *args], cwd=folder, text=True).strip()

            def run(sha):
                return subprocess.run(["bash", "-c", script], cwd=folder,
                                      env=dict(os.environ, GITHUB_SHA=sha), check=False).returncode

            git("init", "-q")
            path = Path(folder, "input")
            path.write_text("clean\n")
            git("add", "input")
            git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                "-c", "commit.gpgsign=false", "commit", "-qm", "Fixture")
            sha = git("rev-parse", "HEAD")
            self.assertEqual(run(sha), 0)
            self.assertNotEqual(run("0" * 40), 0)
            path.write_text("changed\n")
            self.assertNotEqual(run(sha), 0)
            git("add", "input")
            path.write_text("clean\n")
            self.assertNotEqual(run(sha), 0)

    def test_post_gate_mac_arm_builds_queue_without_replacing_pending_jobs(self):
        for name in ("rust-macos-native-preview", "rust-agent-macos", "macos-smoke"):
            job = self.jobs[name]
            self.assertEqual(job["needs"], ["production-gate"])
            self.assertEqual(job["strategy"]["matrix"]["include"], [
                {"runner": "macos-15", "arch": "arm64"},
                {"runner": "macos-15-intel", "arch": "x86_64"}])
            queue = job["concurrency"]
            self.assertEqual(queue["queue"], "max")
            self.assertNotIn("cancel-in-progress", queue)
            self.assertIn("matrix.arch == 'arm64' && 'mb-mac-arm-native' || format(", queue["group"])
            self.assertIn("github.run_id, github.run_attempt, matrix.arch", queue["group"])
