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
            required = ("production-source" if name == "mandatory-security-scan"
                        else ["production-source", "clustered-vault-contract"])
            self.assertEqual(self.jobs[name]["needs"], required)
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
            expected = {"apple_desktop": "${{ needs." + parent + ".outputs.apple_desktop }}"}
            if workflow == "ci":
                expected["require_vault_desktop"] = (
                    "${{ github.event_name == 'push' && "
                    "github.ref == 'refs/heads/feature/r423-independent-virtual-storage' }}")
            self.assertEqual(jobs[job]["with"], expected)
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
        step, = [s for s in native["steps"] if s.get("id") == "apple_desktop"]
        self.assertEqual(step["if"], "matrix.host == 'aarch64-apple-darwin'")
        self.assertIn("removable_store_roundtrip", native["steps"][native["steps"].index(step) - 1]["run"])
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
                         "${{ fromJSON((inputs.require_vault_desktop || inputs.apple_desktop == format('{0}:{1}:{2}:desktop-arm64', "
                         "github.sha, github.run_id, github.run_attempt))")
        fmt, match, fallback = re.findall("'([^']+)'", expr)
        token = fmt.format("a"*40, "11", "2")
        self.assertEqual(json.loads(match), ["ubuntu-24.04", "windows-2025"])
        for wrong in ("", "success", token[:-1], token.replace("11", "10"), token.replace(":2:", ":1:"),
                      token.replace("a"*40, "b"*40)):
            self.assertEqual(json.loads(match if token == wrong else fallback),
                             ["ubuntu-24.04", "macos-26", "windows-2025"])

    def test_trial_runs_real_apple_checks_before_expensive_labs(self):
        flow = yaml.safe_load((WORKFLOWS / "rc-preflight-r218.yml").read_text())["jobs"]
        vault = flow["clustered-vault-native"]
        self.assertEqual(vault["with"], {"build_arm_dmg": "${{ inputs.technical_trial == true }}"})
        self.assertIn("needs.clustered-vault-native.result == 'success'", flow["signed-module-native"]["if"])
        self.assertIn("needs.clustered-vault-native.outputs.apple_dmg == format('{0}:{1}:{2}:installed-dmg-arm64', "
                      "github.sha, github.run_id, github.run_attempt)", flow["signed-module-native"]["if"])
        installer = flow["native-installers"]
        self.assertEqual(installer["needs"], ["clustered-vault-native", "signed-module-native"])
        self.assertEqual(installer["with"]["apple_dmg"], "${{ needs.clustered-vault-native.outputs.apple_dmg }}")
        early = {"mandatory-security-scan", "release-security", "clustered-vault-native",
                 "release-notices", "signed-module-native", "native-installers", "verify-installers"}
        for job in set(flow) - early - {"exact-source-gate"}:
            self.assertEqual(flow[job]["needs"], "verify-installers", job)
            self.assertNotIn("always()", flow[job].get("if", ""))
        self.assertIn("verify-installers", flow["exact-source-gate"]["needs"])
        self.assertIn("verify-platform-artifacts-r217.py", str(flow["verify-installers"]))
        v = yaml.safe_load((WORKFLOWS / "cluster-vault-native.yml").read_text())
        self.assertIs(v[True]["workflow_call"]["inputs"]["build_arm_dmg"]["default"], False)
        steps = v["jobs"]["native"]["steps"]
        start = next(i for i, s in enumerate(steps) if s.get("id") == "apple_desktop")
        new = steps[start + 1:]
        self.assertEqual([s.get("run") for s in new[1:3]], [
            "bash scripts/ci/build-native-dmg.sh", "bash scripts/ci/test-native-dmg.sh"])
        for s in new:
            self.assertEqual(s["if"], "inputs.build_arm_dmg && matrix.host == 'aarch64-apple-darwin'")
        self.assertEqual([s["with"]["name"] for s in new if "upload-artifact" in s.get("uses", "")], [
            "try-${{ github.run_attempt }}-rc217-macos-arm64-adhoc-dmg",
            "try-${{ github.run_attempt }}-native-payload-macos-arm64"])
        self.assertEqual(new[-1]["id"], "installed_dmg")
        self.assertIn('"$GITHUB_SHA" "$GITHUB_RUN_ID" "$GITHUB_RUN_ATTEMPT"', new[-1]["run"])

    def test_missing_stale_or_wrong_platform_installation_cannot_pass(self):
        import json
        import re
        import sys
        workflow = yaml.safe_load((WORKFLOWS / "native-installers-r217.yml").read_text())["jobs"]
        expr = workflow["mac-dmg"]["strategy"]["matrix"]["include"]
        self.assertIn("inputs.isolate_attempt && inputs.retain_artifacts &&", expr)
        self.assertIn("inputs.apple_dmg == format('{0}:{1}:{2}:installed-dmg-arm64', "
                      "github.sha, github.run_id, github.run_attempt)", expr)
        matched, fallback = [json.loads(v) for v in re.findall(r"'(\[.*?\])'", expr)]
        self.assertEqual(matched, [{"runner": "macos-15-intel", "arch": "x86_64"}])
        self.assertEqual(fallback, [{"runner": "macos-26", "arch": "arm64"}] + matched)
        step, = [s for s in workflow["all-platforms"]["steps"] if "native-payload.json" in s.get("run", "")]
        code = step["run"].split("<<'PYTHON'\n", 1)[1].split("\nPYTHON")[0]
        scope = dict(os.environ, GITHUB_SHA="a"*40, GITHUB_RUN_ID="11", GITHUB_RUN_ATTEMPT="2")
        report = dict(source_commit="a"*40, run_id="11", run_attempt="2", platform="macos-arm64",
                      artifacts={"multi-backup-r217-rc-preview-macos-arm64.dmg": "e"*64})
        with tempfile.TemporaryDirectory() as folder:
            p = Path(folder) / "apple-inventory/native-payload.json"
            p.parent.mkdir()
            for bad in ({"source_commit": "b"*40}, {"run_id": "10"}, {"run_attempt": "1"},
                        {"artifacts": {}}, {"platform": "macos-x86_64"}, {}):
                p.write_text(json.dumps(report | bad))
                r = subprocess.run([sys.executable, "-c", code], env=scope, cwd=folder, capture_output=True)
                self.assertEqual(r.returncode, int(bool(bad)), r.stderr)

    def test_mac_install_rejects_stale_missing_or_linked_media_before_mount(self):
        body = (WORKFLOWS.parents[1] / "scripts/ci/test-native-dmg.sh").read_text()
        guard = body.split('work="$(mktemp -d)"', 1)[0]
        self.assertNotIn("hdiutil", guard)
        for state in ("missing", "empty", "linked", "stale", "dangling", "fresh"):
            with self.subTest(state=state), tempfile.TemporaryDirectory() as folder:
                old = Path(folder) / "multi-backup-rust-preview-macos-arm64.dmg"
                new = Path(folder) / "multi-backup-r217-rc-preview-macos-arm64.dmg"
                original = Path(folder) / "original"
                original.write_bytes(b"untouched")
                if state == "linked":
                    old.symlink_to(original)
                elif state != "missing":
                    old.write_bytes(b"" if state == "empty" else b"current")
                if state == "stale":
                    new.write_bytes(b"previous")
                if state == "dangling":
                    new.symlink_to("missing-target")
                result = subprocess.run(["bash", "-c", guard], cwd=folder, env=dict(os.environ, MAC_ARCH="arm64"))
                self.assertEqual(result.returncode == 0, state == "fresh")
                self.assertEqual(original.read_bytes(), b"untouched")
                if state in ("stale", "fresh"):
                    self.assertEqual(new.read_bytes(), b"previous" if state == "stale" else b"current")
                elif state == "dangling":
                    self.assertTrue(new.is_symlink())
                else:
                    self.assertFalse(new.exists())
