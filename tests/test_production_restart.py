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
                {"runner": "macos-15" if name == "macos-smoke" else "macos-26", "arch": "arm64"},
                {"runner": "macos-15-intel", "arch": "x86_64"}])
            queue = job["concurrency"]
            self.assertEqual(queue["queue"], "max")
            self.assertNotIn("cancel-in-progress", queue)
            self.assertIn("matrix.arch == 'arm64' && 'mb-mac-arm-native' || format(", queue["group"])
            self.assertIn("github.run_id, github.run_attempt, matrix.arch", queue["group"])

    def test_receipt_requires_successful_vault_on_both_paths(self):
        for workflow, job, parent in (
            ("ci", "release-notification-contract", "clustered-vault-contract"),
            ("rc-preflight-r218", "release-notices", "clustered-vault-native"),
        ):
            jobs = yaml.safe_load((WORKFLOWS / f"{workflow}.yml").read_text())["jobs"]
            self.assertIn(f"needs.{parent}.result == 'success'", jobs[job]["if"])
            self.assertEqual(jobs[job]["with"], {
                "apple_desktop": "${{ needs." + parent + ".outputs.apple_desktop }}"})
        vault = yaml.safe_load((WORKFLOWS / "cluster-vault-native.yml").read_text())
        self.assertEqual(vault[True]["workflow_call"]["outputs"]["apple_desktop"]["value"],
                         "${{ jobs.native.outputs.apple_desktop }}")
        native = vault["jobs"]["native"]
        self.assertEqual(native["outputs"]["apple_desktop"], "${{ steps.apple_desktop.outputs.receipt }}")
        targets = native["strategy"]["matrix"]["include"]
        self.assertEqual(len(targets), 6)
        self.assertEqual([x["runner"] for x in targets if x["host"] == "aarch64-apple-darwin"], ["macos-26"])
        self.assertFalse(any(step.get("continue-on-error") for step in native["steps"]))

    def test_arm_desktop_result_is_emitted_only_after_clean_native_test(self):
        native = yaml.safe_load((WORKFLOWS / "cluster-vault-native.yml").read_text())["jobs"]["native"]
        step = native["steps"][-1]
        self.assertEqual(step["if"], "matrix.host == 'aarch64-apple-darwin'")
        self.assertIn("removable_store_roundtrip", native["steps"][-2]["run"])
        body = step["run"]
        self.assertIn("cargo test --locked --manifest-path rust-desktop/Cargo.toml", body)
        self.assertEqual(body.count("git diff --quiet HEAD --"), 2)
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder) / "output"
            # Exercise the actual shell guard in isolation, including command failures.
            harness = """
uname() { if [[ $1 == -m ]]; then echo "$ARCH"; else echo Darwin; fi; }
rustc() { echo "host: $HOST"; }
git() { if [[ $1 == rev-parse ]]; then echo "$HEAD_SHA"; else test "$DIRTY" = 0; fi; }
cargo() { return "$CARGO_EXIT"; }
"""
            env = dict(os.environ, GITHUB_SHA="a"*40, GITHUB_RUN_ID="11", GITHUB_RUN_ATTEMPT="2",
                       ARCH="arm64", HOST="aarch64-apple-darwin", HEAD_SHA="a"*40, DIRTY="0",
                       CARGO_EXIT="0", GITHUB_OUTPUT=str(out))
            for bad in ({"ARCH": "x86_64"}, {"HOST": "x86_64-apple-darwin"}, {"HEAD_SHA": "b"*40},
                        {"DIRTY": "1"}, {"CARGO_EXIT": "1"}):
                result = subprocess.run(["bash", "-c", harness + body], env=env | bad, cwd=folder)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(out.exists())
            subprocess.run(["bash", "-c", harness + body], env=env, cwd=folder, check=True)
            self.assertEqual(out.read_text(), "receipt=" + "a"*40 + ":11:2:desktop-arm64\n")

    def test_absent_or_stale_desktop_result_keeps_native_runner(self):
        import json
        import re
        workflow = yaml.safe_load((WORKFLOWS / "release-notices-v1.yml").read_text())
        self.assertEqual(workflow[True]["workflow_call"]["inputs"]["apple_desktop"]["default"], "")
        expr = workflow["jobs"]["desktop"]["strategy"]["matrix"]["runner"]
        self.assertEqual(expr.split("&&")[0].strip(),
                         "${{ fromJSON(inputs.apple_desktop == format('{0}:{1}:{2}:desktop-arm64', "
                         "github.sha, github.run_id, github.run_attempt)")
        fmt, match, fallback = re.findall("'([^']+)'", expr)
        token = fmt.format("a"*40, "11", "2")
        self.assertEqual(json.loads(match), ["ubuntu-24.04", "windows-2025"])
        for wrong in ("", "success", token[:-1], token.replace("11", "10"), token.replace(":2:", ":1:"),
                      token.replace("a"*40, "b"*40)):
            self.assertEqual(json.loads(match if token == wrong else fallback),
                             ["ubuntu-24.04", "macos-26", "windows-2025"])
