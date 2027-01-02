"""Preserve the complete reviewed module contract when reusing the two Mac hosts."""
from pathlib import Path
import os
import runpy
import shutil
import subprocess
import tempfile
import unittest

import yaml


ROOT = Path(__file__).resolve().parents[1]
WF = ROOT / ".github/workflows"
SCHEDULE = runpy.run_path(str(ROOT / "scripts/ci/check-module-schedule.py"))


def load(name):
    return yaml.safe_load((WF / (name + ".yml")).read_bytes())


class ModuleSchedule(unittest.TestCase):
    def test_partition_keeps_every_job_step_and_target_once(self):
        SCHEDULE["check"]()
        original = load("dynamic-plugins-v1")
        rest = load("module-services")
        self.assertEqual(rest[True], {"workflow_call": None})
        self.assertEqual(rest["permissions"], {"contents": "read"})
        self.assertEqual(rest["concurrency"], original["concurrency"])
        before = original["jobs"].pop("module-contract")
        after = rest["jobs"].pop("module-contract")
        self.assertEqual(original["jobs"], rest["jobs"])
        targets = before["strategy"].pop("matrix")["include"]
        remaining = after["strategy"].pop("matrix")["include"]
        self.assertEqual(after, before)
        native = load("cluster-vault-native")["jobs"]["native"]
        self.assertEqual(native["runs-on"], "${{ matrix.runner }}")
        macs = [x for x in native["strategy"]["matrix"]["include"] if x["host"].endswith("-apple-darwin")]
        self.assertEqual(len(macs), 2)
        self.assertFalse(any(x["runner"].startswith(("macos-", "xcode-")) for x in remaining))
        # The source-qualified legacy template stays byte-identical. Only the
        # active Apple Silicon runner label changes when mapping target jobs.
        self.assertEqual([x for x in targets if x["runner"] == "macos-26"],
                         [{"runner": "macos-26", "arch": "aarch64"}])
        expected = [dict(x, runner="xcode-27") if x["runner"] == "macos-26" else x for x in targets]
        self.assertCountEqual(expected, remaining + [dict(runner=x["runner"], arch=x["arch"]) for x in macs])
        self.assertTrue(all(x["host"] == x["arch"] + "-apple-darwin" for x in macs))
        steps = native["steps"]
        guard = "endsWith(matrix.host, '-apple-darwin')"
        self.assertEqual(steps[:4], [{**s, "if": guard} for s in before["steps"]])
        self.assertEqual(steps[4]["if"], guard)
        self.assertIn('test "$head_sha" = "$GITHUB_SHA"', steps[4]["run"])
        self.assertIn('git diff --quiet HEAD --', steps[4]["run"])
        self.assertEqual(steps[5]["if"], guard)
        self.assertEqual(steps[5]["with"]["name"], "try-${{ github.run_attempt }}-mac-module-${{ matrix.arch }}")
        self.assertEqual(steps[5]["with"]["if-no-files-found"], "error")
        self.assertEqual(steps[6]["if"], "${{ !endsWith(matrix.host, '-apple-darwin') }}")
        self.assertIn("actions/checkout@", steps[6]["uses"])
        self.assertFalse(steps[6]["with"]["persist-credentials"])

    def test_generated_drift_and_unreviewed_template_fail_closed(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for name in ("dynamic-plugins-v1", "module-services", "cluster-vault-native"):
                shutil.copyfile(WF / (name + ".yml"), root / (name + ".yml"))
            for name, old in [("module-services", "server-inventory:"),
                              ("cluster-vault-native", "--test dynamic_plugins"),
                              ("dynamic-plugins-v1", "macos-26")]:
                p = root / (name + ".yml")
                clean = p.read_bytes()
                p.write_bytes(clean.replace(old.encode(), b"removed"))
                with self.assertRaises(ValueError):
                    SCHEDULE["check"](root)
                p.write_bytes(clean)
            SCHEDULE["check"](root, True)
            for p in root.iterdir():
                self.assertEqual(p.read_bytes(), (WF / p.name).read_bytes())

    def test_both_callers_block_on_vault_and_check_pinned_partition(self):
        for workflow, source, vault, modules in (
            ("ci", "production-source", "clustered-vault-contract", "signed-module-contract"),
            ("rc-preflight-r218", "release-security", "clustered-vault-native", "signed-module-native"),
        ):
            jobs = load(workflow)["jobs"]
            self.assertIn("python3 -I scripts/ci/check-module-schedule.py", str(jobs[source]["steps"]))
            self.assertIn(source, jobs[vault]["needs"])
            self.assertIn(f"needs.{source}.result == 'success'", jobs[vault]["if"])
            self.assertIn(vault, jobs[modules]["needs"])
            self.assertIn(f"needs.{vault}.result == 'success'", jobs[modules]["if"])
            self.assertEqual(jobs[modules]["uses"], "./.github/workflows/module-services.yml")
            self.assertEqual(jobs[vault]["uses"], "./.github/workflows/cluster-vault-native.yml")
            self.assertNotIn("secrets", jobs[modules])
            self.assertNotIn("secrets", jobs[vault])

    def test_failures_with_plausible_stdout_cannot_issue_a_mac_receipt(self):
        step = load("cluster-vault-native")["jobs"]["native"]["steps"][4]
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            host, sha = "aarch64-apple-darwin", "a" * 40
            for key, command in (("rustc", 'echo "host: $NATIVE_HOST"; exit "$RUST_EXIT"'),
                                 ("git", 'if [ "$1" = rev-parse ]; then echo "$GITHUB_SHA"; '
                                         'exit "$GIT_EXIT"; fi; exit "$DIFF_EXIT"')):
                p = root / key
                p.write_text("#!/bin/sh\n" + command + "\n")
                p.chmod(0o700)
            dest = root / "mac-module.txt"
            for failure in ("GIT_EXIT", "RUST_EXIT", "DIFF_EXIT", None):
                env = dict(PATH=d + os.pathsep + os.defpath, RUNNER_TEMP=d, NATIVE_HOST=host,
                           GITHUB_SHA=sha, GITHUB_RUN_ID="42", GITHUB_RUN_ATTEMPT="3",
                           RUST_EXIT="0", GIT_EXIT="0", DIFF_EXIT="0")
                if failure:
                    env[failure] = "1"
                result = subprocess.run(["bash", "-c", step["run"]], env=env, cwd=d, capture_output=True)
                if failure:
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(dest.exists())
                else:
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(dest.read_text(), f"{sha}:42:3:{host}\n")

    def test_require_two_unmodified_evidence_files_from_this_attempt(self):
        job = load("cluster-vault-native")["jobs"]["mac-module-receipts"]
        self.assertEqual(job["needs"], "native")
        self.assertNotIn("if", job)
        self.assertNotIn("continue-on-error", job)
        x, y, check = job["steps"]
        self.assertEqual([x["with"]["name"], y["with"]["name"]],
                         ["try-${{ github.run_attempt }}-mac-module-" + a for a in ("x86_64", "aarch64")])
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for step in (x, y):
                (root / step["with"]["path"]).mkdir()
            intel, arm = (root / step["with"]["path"] / "mac-module.txt" for step in (x, y))
            sha = "a" * 40
            def run():
                return subprocess.run(["bash", "-c", check["run"]], cwd=root,
                                      env=dict(GITHUB_SHA=sha, GITHUB_RUN_ID="42", GITHUB_RUN_ATTEMPT="3"),
                                      capture_output=True, check=False).returncode
            good = f"{sha}:42:3:aarch64-apple-darwin\n"
            intel.write_text(good.replace("aarch64", "x86_64"))
            self.assertNotEqual(run(), 0)
            arm.write_text(good)
            self.assertEqual(run(), 0)
            for bad in (intel.read_text(), good.replace(":3:", ":2:"), good.replace(":42:", ":4:"),
                        good.replace(sha, "b" * 40), good + good):
                arm.write_text(bad)
                self.assertNotEqual(run(), 0)
            arm.unlink()
            target = root / "external"
            target.write_text(good)
            arm.symlink_to(target)
            self.assertNotEqual(run(), 0)
