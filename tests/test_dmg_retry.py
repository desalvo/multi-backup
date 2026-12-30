"""Mac installer network failures and the policy guard for isolated retries."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

import yaml


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/ci/build-native-dmg.sh"


class DmgRetry(unittest.TestCase):
    def exercise(self, errors, expected, success, partial=False, failing=""):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for i, message in enumerate(errors, 1):
                (root / f"fail-{i}").write_text(message)
            # Use shell functions so no tool, network or real installer is needed.
            harness = r"""
git() { echo "$GITHUB_SHA"; test "$FAILING" != git; }
uname() { echo "$MAC_ARCH"; test "$FAILING" != uname; }
sleep() { echo "$1" >> delays; }
go() {
  if [[ "$1" == env ]]; then echo go1.27.4; test "$FAILING" != go; return; fi
  echo "$* $GOPROXY $GOSUMDB ${GOINSECURE:-empty} $GOTOOLCHAIN" >> calls
  local index=$(wc -l < calls | tr -d ' ')
  if [[ -f "fail-$index" ]]; then
    cat "fail-$index" >&2
    if [[ "$PARTIAL" == yes ]]; then touch "$GOBIN/sigsum-verify"; fi
    return 17
  fi
  touch "$GOBIN/sigsum-verify"
}
python3() { test -f "$work/gobin/sigsum-verify" && echo "$1" >> stages; }
bash() { echo "$1" >> stages; }
"""
            env = dict(os.environ, GITHUB_SHA="a"*40, MAC_ARCH="x86_64", RUNNER_TEMP=tmp,
                       FAILING=failing, PARTIAL="yes" if partial else "no", GOINSECURE="*", GOPROXY="direct")
            cmd = subprocess.run(["bash", "-c", harness + SCRIPT.read_text()], env=env,
                                 capture_output=True, text=True, cwd=tmp)
            if failing:
                self.assertNotEqual(cmd.returncode, 0)
                self.assertFalse((root / "calls").exists())
                self.assertFalse((root / "stages").exists())
                return
            self.assertNotIn("checksum mismatch", cmd.stderr)
            self.assertEqual(cmd.returncode, 0 if success else 17, cmd.stderr)
            self.assertEqual((root / "calls").read_text().splitlines(), [
                "install sigsum.org/sigsum-go/cmd/sigsum-verify@v0.13.1 "
                "https://proxy.golang.org sum.golang.org empty local"] * expected)
            self.assertFalse(list(root.glob("mb-mac-helpers.*")))
            if expected > 1:
                self.assertEqual((root / "delays").read_text().splitlines(), ["10", "20"][:expected-1])
            else:
                self.assertFalse((root / "delays").exists())
            if success:
                self.assertEqual((root / "stages").read_text().splitlines(),
                                 ["scripts/ci/stage-macos-helpers.py", "scripts/package-rust-macos-preview.sh"])
            else:
                self.assertFalse((root / "stages").exists())

    dns = ('go: sigsum.org/sigsum-go/cmd/sigsum-verify@v0.13.1: '
           'Get "https://proxy.golang.org/sigsum.org/sigsum-go/@v/v0.13.1.info": '
           'dial tcp: lookup proxy.golang.org: i/o timeout')

    def test_untrusted_probe_output_with_failure_status(self):
        for command in ["git", "uname", "go"]:
            with self.subTest(command=command):
                self.exercise([], 0, False, failing=command)

    def test_only_transient_lookups_back_off_and_recover(self):
        self.exercise([], 1, True)
        prefix = "sigsum.org/sigsum-go/cmd/sigsum-verify@v0.13.1: "
        actual = self.dns.replace(prefix, prefix * 2).replace("sigsum-go/@v/", "sigsum-go/cmd/sigsum-verify/@v/")
        self.exercise([actual], 2, True)
        self.exercise([self.dns, "go: downloading example v1.0.0\n" +
                       self.dns.replace("proxy.golang.org", "sum.golang.org")], 3, True)

    def test_exhaustion_preserves_failure_and_partial_file_stops_retry(self):
        self.exercise([self.dns]*3, 3, False)
        self.exercise([self.dns], 1, False, partial=True)

    def test_never_retry_unrelated_or_trust_failures(self):
        for diagnostic in ["", "go: checksum mismatch", "go: x509: expired", "go: 403 Forbidden",
                           "go: checksum mismatch: dial tcp: lookup proxy.golang.org: i/o timeout",
                           "go: downloading checksum mismatch\n" + self.dns,
                           self.dns.replace("lookup proxy.", "lookup sum."), self.dns + "\nSECURITY ERROR", self.dns.replace("proxy.", "unknown.")]:
            with self.subTest(diagnostic=diagnostic):
                self.exercise([diagnostic], 1, False)

    def test_rc_policy_requires_exact_current_apple_receipt(self):
        flow = yaml.safe_load((ROOT / ".github/workflows/release-notices-v1.yml").read_text())
        self.assertIs(flow[True]["workflow_call"]["inputs"]["require_vault_desktop"]["default"], False)
        check, = [s for s in flow["jobs"]["release-policy"]["steps"] if "VAULT_DESKTOP" in s.get("env", {})]
        self.assertEqual(check["if"], "inputs.require_vault_desktop")
        self.assertEqual(check["env"]["VAULT_DESKTOP"], "${{ inputs.apple_desktop }}")
        self.assertNotIn("continue-on-error", check)
        sha = "a"*40
        valid = f"{sha}:123:4:desktop-arm64"
        for value in [valid, "", valid+"\n", valid.upper(), valid.replace(":4:", ":3:"),
                      valid.replace(":123:", ":122:"), valid.replace("arm64", "x86_64")]:
            env = dict(os.environ, VAULT_DESKTOP=value, GITHUB_SHA=sha, GITHUB_RUN_ID="123",
                       GITHUB_RUN_ATTEMPT="4")
            result = subprocess.run(["bash", "-c", check["run"]], env=env, check=False)
            self.assertEqual(result.returncode == 0, value == valid)
