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

    def test_retry_parent_and_staggered_native_checks(self):
        caller = yaml.safe_load((WF / "rc-qualification.yml").read_text())["jobs"]
        self.assertEqual(caller["verify"]["needs"], "source")
        self.assertEqual(caller["source"]["if"], caller["verify"]["if"])
        self.assertIn("historical_pins_match", str(caller["source"]["steps"]))
        for flow, gate, order in (
            ("rc-preflight-r218", "exact-source-gate", {
                "clustered-vault-native": "release-security",
                "signed-module-native": "mandatory-security-scan",
                "release-notices": "clustered-vault-native"}),
            ("ci", "production-gate", {
                "clustered-vault-contract": "mandatory-security-scan",
                "signed-module-contract": "san-volume-contract",
                "release-notification-contract": "clustered-vault-contract"}),
        ):
            jobs = yaml.safe_load((WF / (flow + ".yml")).read_text())["jobs"]
            for job, parent in order.items():
                if flow == "ci":
                    expected = ["production-source", parent]
                    if job == "signed-module-contract":
                        expected.append("clustered-vault-contract")
                    self.assertEqual(jobs[job]["needs"], expected)
                    self.assertIn("needs.production-source.result == 'success'", jobs[job]["if"])
                else:
                    expected = [parent, "clustered-vault-native"] if job == "signed-module-native" else parent
                    self.assertEqual(jobs[job]["needs"], expected)
                self.assertIn("!cancelled()", jobs[job]["if"])
                self.assertIn(job, jobs[gate]["needs"])
                self.assertIn(parent, jobs[gate]["needs"])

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

    def test_real_kubernetes_roles_and_independent_readback(self):
        lab = (ROOT / "scripts/ci/cluster-service-live-r251.sh").read_text()
        workflow = (WF / "cluster-service-live-r251.yml").read_text()
        self.assertIn("--bin multi-backup-plugin-host", workflow)
        self.assertIn("-p multi-backup-plugin-kubernetes", workflow)
        for required in ("mb_sign_fixture kubernetes", "mb_task b-in", "mb_task r-out",
                         ".independent_readback", ".services_created==1", "refuse read-only",
                         "refuse denied", "--resource-name=internal", "UID_BEFORE"):
            self.assertIn(required, lab)
        self.assertNotIn('"$CLI" plugins cluster-', lab)

    def test_rgw_and_minio_build_both_signed_providers(self):
        for workflow, job in [("cephfs-kind-real-r182.yml", "real-cephfs"),
                              ("ci.yml", "s3-vault-minio-real"),
                              ("s3-minio-live-r048.yml", "minio-real")]:
            steps = yaml.safe_load((WF / workflow).read_text())["jobs"][job]["steps"]
            commands = "\n".join(step.get("run", "") for step in steps)
            self.assertIn("nginx", commands)
            self.assertIn("--bin multi-backup-plugin-host", commands)
            for provider in ("s3", "anti-ransomware-vault"):
                self.assertTrue(any("cargo build" in line and "--locked" in line
                                    and "--release" in line and "-p multi-backup-plugin-" + provider in line
                                    for line in commands.splitlines()), (workflow, provider))

    def test_signed_labs_install_the_bounded_release_library(self):
        for workflow, script, provider in [
            ("github-real-source-r207", "github-real-repo-source-r207", "github"),
            ("cluster-service-live-r251", "cluster-service-live-r251", "kubernetes"),
        ]:
            with self.subTest(provider=provider):
                build = (WF / (workflow + ".yml")).read_text()
                lab = (ROOT / "scripts/ci" / (script + ".sh")).read_text()
                self.assertIn("cargo build --release --locked --manifest-path rust/Cargo.toml -p "
                              "multi-backup-plugin-" + provider, build)
                self.assertIn("library=rust/target/release/libmulti_backup_plugin_" + provider + ".so", lab)
                self.assertLess(lab.index("-gt 16777216"), lab.index("mb_sign_fixture " + provider))
                self.assertNotIn("target/debug/libmulti_backup_plugin_", lab)
