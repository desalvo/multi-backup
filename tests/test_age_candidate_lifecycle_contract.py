"""Local regressions for CI-only cleanup and private RPM boundary."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
CLEAN = ROOT / "scripts/ci/cleanup-age-candidate-work.sh"
FLOW = ROOT / ".github/workflows/linux-age-helper-candidate.yml"
SPEC = ROOT / "packaging/linux/age-helper/multi-backup-age-helper.spec"
RPM_ACCEPT = ROOT / "packaging/linux/age-helper/rpm-candidate-acceptance.sh"


@unittest.skipUnless(sys.platform == "linux", "Linux-only candidate lifecycle")
class AgeCandidateLifecycle(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.runner = Path(self.temp.name)
        self.work = self.runner / "mb-age-candidate.fixture"
        self.work.mkdir()
        self.keep = self.runner / "unrelated"
        self.keep.mkdir()
        (self.keep / "sentinel").write_text("do not remove")
        self.tools = self.runner / "tools"
        self.tools.mkdir()
        # The local environment does not necessarily have a Go toolchain;
        # mock its supported clean command and verify the exact scoped env.
        self.go = self.tools / "go"
        self.go.write_text("""#!/bin/bash
set -euo pipefail
test "$*" = "clean -modcache"
test "$GOMODCACHE" = "$EXPECTED_CACHE"
test "$GOPROXY" = off
test "$GOTOOLCHAIN" = local
test "$GOENV" = off
chmod -R u+w -- "$GOMODCACHE"
rm -rf -- "$GOMODCACHE"
""")
        self.go.chmod(0o755)
        self.env = {**os.environ, "PATH": str(self.tools) + os.pathsep + os.environ["PATH"],
                    "EXPECTED_CACHE": str(self.work / "gomodcache")}

    def clean(self, directory):
        return subprocess.run(["bash", str(CLEAN), str(directory), str(self.runner)],
                              env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

    def test_scoped_cleanup_of_read_only_cache(self):
        cache = self.work / "gomodcache" / "module@version"
        cache.mkdir(parents=True)
        (cache / "source").write_text("read-only downloaded source")
        (cache / "source").chmod(0o444)
        cache.chmod(0o555)
        out = self.clean(self.work)
        self.assertEqual(out.returncode, 0, out.stderr.decode())
        self.assertFalse(self.work.exists())
        self.assertTrue((self.keep / "sentinel").is_file())

    def test_refuse_unrelated_path_and_symlink(self):
        self.assertNotEqual(self.clean(self.keep).returncode, 0)
        link = self.runner / "mb-age-candidate.link"
        link.symlink_to(self.keep, target_is_directory=True)
        self.assertNotEqual(self.clean(link).returncode, 0)
        (self.work / "gomodcache").symlink_to(self.keep, target_is_directory=True)
        self.assertNotEqual(self.clean(self.work).returncode, 0)
        self.assertTrue((self.keep / "sentinel").is_file())

    def test_cleanup_failure_does_not_remove_other_paths(self):
        (self.work / "gomodcache").mkdir()
        self.go.write_text("#!/bin/sh\nexit 9\n")
        self.assertEqual(self.clean(self.work).returncode, 9)
        self.assertTrue(self.work.exists())
        self.assertTrue((self.keep / "sentinel").is_file())

    def test_workflow_native_digest_pins_and_offline_acceptance(self):
        flow = yaml.safe_load(FLOW.read_text())
        self.assertEqual(flow["permissions"], {"contents": "read"})
        job = flow["jobs"]["qualify"]
        matrix = job["strategy"]["matrix"]["include"]
        self.assertEqual({x["arch"] for x in matrix}, {"amd64", "arm64"})
        for x in matrix:
            self.assertRegex(x["rocky_digest"], r"^sha256:[a-f0-9]{64}$")
        steps = "\n".join(s.get("run", "") for s in job["steps"])
        self.assertIn("cleanup-age-candidate-work.sh", steps)
        self.assertIn('if test "$result" != 0; then exit "$result"; fi', steps)
        self.assertIn('exit "$cleanup_status"', steps)
        self.assertIn('docker run --rm --platform "linux/$MB_ARCH" --network none', steps)
        self.assertIn('dst=/verified,readonly', steps)
        self.assertNotIn("--privileged", steps)
        self.assertFalse(any("upload-artifact" in s.get("uses", "") for s in job["steps"]))

    def test_rocky_preserves_existing_coreutils_provider(self):
        dockerfile = (ROOT / "packaging/linux/age-helper/Dockerfile.rocky10-candidate").read_text()
        install = next(line for line in dockerfile.splitlines() if "dnf -y install" in line)
        self.assertNotIn("coreutils", install.split())
        self.assertEqual(dockerfile.count("rpm -q coreutils-single"), 2)
        for bypass in ("--allowerasing", "--skip-broken", "--nogpgcheck", "--nodeps"):
            self.assertNotIn(bypass, dockerfile)

    def test_strict_native_selection_contract(self):
        resolver = (ROOT / "rust/src/age_runtime.rs").read_text()
        self.assertIn('mode == "private-linux"', resolver)
        self.assertIn('/usr/lib/multi-backup/age/1.4.0/bin', resolver)
        self.assertIn('const RECEIPT: &str = "/usr/lib/multi-backup/age/1.4.0/provenance.json"', resolver)
        self.assertNotIn('/usr/share/doc/', resolver)
        self.assertIn('O_NOFOLLOW | libc::O_NONBLOCK', resolver)
        self.assertIn('validate_receipt(&r)?', resolver)
        self.assertIn('verify_bytes(&paths[i]', resolver)
        self.assertLess(resolver.index('verify_bytes(&paths[i]'), resolver.index('Command::new(path).arg("--version")'))
        self.assertIn('stamp(&ordinary(&paths[2]', resolver)
        for name, calls in (("archive", 3), ("chunk_store", 2), ("vault", 2)):
            core = (ROOT / f"rust/src/{name}.rs").read_text()
            self.assertEqual(core.count("crate::age_runtime::command("), calls)
            self.assertNotIn('Command::new("age', core)
        # Exact upstream archive/proof pins must stay synchronized with builder.
        import re
        for path in ("scripts/ci/stage-age-hybrid-test.py", "scripts/ci/build-age-helper-deb-candidate.py"):
            pins = re.findall(r'\(\d+, "([a-f0-9]{64})"\)', (ROOT / path).read_text())
            self.assertEqual(len(pins), 2)
            for pin in pins:
                self.assertIn(pin, resolver)
        broker = (ROOT / "rust/src/dynamic_plugins.rs").read_text()
        gate = broker.index('let private_age=crate::age_runtime::private_required()?')
        self.assertLess(gate, broker.index('let _task_lease', gate))
        self.assertIn("Private age mode is not yet qualified for signed module tasks", broker)
        self.assertIn("parse_signed_manifest(&raw)?", broker)
        self.assertIn("policy.authorize_private_age(&module)?", broker)
        self.assertIn("current.authorize_private_age(&module)?", broker)
        self.assertIn('if private_age { command.env("MULTI_BACKUP_AGE_MODE","private-linux"); }', broker)
        self.assertIn('envelope["operation"]!="afs-agent-dump-v1"', broker)
        self.assertIn('!service_pinned||expected_digest.is_none()', broker)
        self.assertIn('age_runtime::command(AgeTool::Encrypt)?', (ROOT / "rust/plugins/afs/src/lib.rs").read_text())
        workflow = FLOW.read_text()
        for state in ("installed", "unsafe-mode", "tampered-binary", "tampered-receipt", "unsafe-receipt", "missing-receipt", "invalid-policy", "missing"):
            self.assertIn("MULTI_BACKUP_TEST_PRIVATE_AGE=" + state, workflow)
        self.assertIn('test ! -e "$MB_AGE_PATH_TRAP"', workflow)
        self.assertIn('dst=/native-cli,readonly', workflow)
        self.assertIn('helper-only; then', workflow)
        self.assertIn('test "$rpm_baseline" = 0', workflow)
        self.assertIn('--test private_age_signed_worker', workflow)
        self.assertIn('MULTI_BACKUP_TEST_REAL_AFS_LIB="$afs_lib"', workflow)
        self.assertIn('--release -p multi-backup-plugin-afs', workflow)
        installer = (ROOT / ".github/workflows/native-adopted-installer-qualification.yml").read_text()
        for path in ("rust/src/age_runtime.rs", "rust/src/dynamic_plugins.rs"):
            self.assertIn("- '" + path + "'", installer)
        self.assertIn('agent_helper_selection_contract', workflow)
        rpm = RPM_ACCEPT.read_text()
        for verb in ("create", "verify", "extract"):
            self.assertIn("/native-cli archive " + verb, rpm)
        self.assertIn('MULTI_BACKUP_AGE_MODE=private-linux', rpm)
        self.assertIn('test ! -e "$MB_AGE_PATH_TRAP"', rpm)

    def test_rpm_no_global_path_or_install_scriptlets(self):
        spec = SPEC.read_text()
        self.assertIn("%global _build_id_links none", spec)
        self.assertIn("%global __os_install_post %{nil}", spec)
        for line in spec.splitlines():
            self.assertFalse(line.startswith(("%pre", "%post", "%trigger")) and
                             line not in ("%prep",), line)
            self.assertNotIn("/usr/bin/", line)
        receipt = "/usr/lib/multi-backup/age/1.4.0/provenance.json"
        self.assertIn(receipt, spec)
        self.assertNotIn("/usr/share/doc/multi-backup-age-helper/provenance.json", spec)
        self.assertIn(receipt, RPM_ACCEPT.read_text())
        self.assertIn("0.2.candidate", spec)
        self.assertIn("rpm -Uvh --replacepkgs", RPM_ACCEPT.read_text())
        self.assertIn("rpm -e multi-backup-age-helper", RPM_ACCEPT.read_text())
        self.assertIn('test ! -s "$work/wrong"', RPM_ACCEPT.read_text())
        self.assertNotIn("--nodeps", RPM_ACCEPT.read_text())


if __name__ == "__main__":
    unittest.main()
