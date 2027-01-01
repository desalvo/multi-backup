"""Verify the disposable Rocky build bootstrap without invoking a package manager."""

import configparser
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/ci/rocky10-build-deps.sh"


@unittest.skipUnless(
    sys.platform == "linux" and shutil.which("bash"), "Linux shell fixture"
)
class RockyBuild(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = root = Path(tmp.name)
        self.key = root / "RPM-GPG-KEY-Rocky-10"
        self.key.write_text("test-only\n")
        (root / "container").touch()
        (root / "release").write_text("ID=rocky\nVERSION_ID=10.3\n")
        self.source = SCRIPT.read_text()
        self.assertIn("key=/etc/pki/rpm-gpg/RPM-GPG-KEY-Rocky-10\n", self.source)
        self.fixture = (
            self.source.replace("/.dockerenv", '"$LAB/container"')
            .replace("/etc/os-release", '"$LAB/release"')
            .replace("/etc/pki/rpm-gpg/", '"$LAB"/')
            .replace("/tmp/mb-rocky10.", '"$LAB"/mb-rocky10.')
        )
        for command, body in {
            "id": 'echo "${UID_TEST:-0}"',
            "uname": 'echo "${CPU_TEST:-x86_64}"',
            "rpm": r'''[ "$1" = -q ] && [ "$2" = --qf ] && [ "$3" = '%{NAME}\n' ] &&
[ "$4" = -f ] && [ "$5" = "$LAB/RPM-GPG-KEY-Rocky-10" ] || exit 7
echo "${KEY_OWNER:-rocky-gpg-keys}"
exit "${RPM_RC:-0}"''',
            "dnf": r'''printf '%s\n' "$@" >> "$LAB/args"
repos=${1#--setopt=reposdir=}
cp "$repos/rocky.repo" "$LAB/record"
exit "${DNF_RC:-0}"''',
        }.items():
            f = root / command
            f.write_text("#!/bin/sh\nset -eu\n" + body + "\n")
            f.chmod(0o700)

    def invoke(self, target, **overrides):
        env = {
            "PATH": f"{self.root}:/usr/bin:/bin",
            "LAB": str(self.root),
            "GITHUB_ACTIONS": "true",
            "RUNNER_ENVIRONMENT": "github-hosted",
        }
        env.update(overrides)
        result = subprocess.run(
            ["bash", "-c", self.fixture, "test-run", target],
            check=False,
            cwd=self.root,
            env=env,
            capture_output=True,
            timeout=15,
        )
        self.assertEqual(list(self.root.glob("mb-rocky10.*")), [])
        return result.returncode

    def check_repos(self):
        conf = configparser.ConfigParser(interpolation=None)
        conf.read(self.root / "record")
        channels = ["BaseOS", "AppStream", "CRB", "extras"]
        self.assertEqual(conf.sections(), [s.lower() for s in channels])
        for channel in channels:
            self.assertEqual(
                dict(conf[channel.lower()]),
                {
                    "name": f"Rocky Linux 10 {channel}",
                    "baseurl": f"https://dl.rockylinux.org/pub/rocky/10/{channel}/x86_64/os/",
                    "enabled": "1",
                    "gpgkey": f"file://{self.key}",
                    "gpgcheck": "1",
                    "sslverify": "1",
                    "skip_if_unavailable": "0",
                },
            )
        args = (self.root / "args").read_text().splitlines()
        self.assertTrue(
            args[0].startswith(f"--setopt=reposdir={self.root}/mb-rocky10.")
        )
        self.assertEqual(args[1:4], ["--refresh", "-y", "install"])
        self.assertFalse(any(v.startswith("-") for v in args[4:]))
        self.assertIn("rpm-build", args)
        return args

    def test_agent(self):
        self.assertEqual(self.invoke("agent"), 0)
        args = self.check_repos()
        self.assertIn("systemd-rpm-macros", args)
        self.assertNotIn("libX11-devel", args)

    def test_desktop(self):
        self.assertEqual(self.invoke("desktop"), 0)
        args = self.check_repos()
        self.assertIn("libX11-devel", args)
        self.assertIn("fuse3-devel", args)

    def test_missing_curl(self):
        for command in ("bash", "cp", "cat", "rm", "mktemp"):
            (self.root / command).symlink_to(shutil.which(command))
        self.assertEqual(self.invoke("desktop", PATH=str(self.root)), 0)
        self.assertIn("curl", self.check_repos())

    def test_abort_and_clean_on_install_error(self):
        self.assertEqual(self.invoke("agent", DNF_RC="22"), 22)
        self.check_repos()

    def test_reject_other_contexts_before_install(self):
        for changed in (
            {"UID_TEST": "1000"},
            {"CPU_TEST": "aarch64"},
            {"RUNNER_ENVIRONMENT": "self-hosted"},
            {"GITHUB_ACTIONS": "false"},
            {"KEY_OWNER": "unknown"},
            {"RPM_RC": "42"},
        ):
            self.assertNotEqual(self.invoke("agent", **changed), 0)
        self.assertNotEqual(self.invoke("agent --nogpgcheck"), 0)
        self.key.write_text("")
        self.assertNotEqual(self.invoke("desktop"), 0)
        self.key.unlink()
        self.assertNotEqual(self.invoke("agent"), 0)
        self.assertFalse((self.root / "args").exists())

    def test_wrong_image(self):
        for os_release in ("ID=rocky\nVERSION_ID=9", "ID=almalinux\nVERSION_ID=10"):
            (self.root / "release").write_text(os_release + "\n")
            self.assertNotEqual(self.invoke("agent"), 0)
        (self.root / "release").write_text("ID=rocky\nVERSION_ID=10\n")
        (self.root / "container").unlink()
        self.assertNotEqual(self.invoke("agent"), 0)
        self.assertFalse((self.root / "args").exists())

    def test_packaging_scope(self):
        for path, target in [
            (".github/workflows/ci.yml", "agent"),
            ("scripts/package-rust-rpm-preview.sh", "desktop"),
        ]:
            source = (ROOT / path).read_text()
            self.assertEqual(
                source.count(f"bash scripts/ci/rocky10-build-deps.sh {target}\n"), 1
            )
            self.assertIn("== rocky:10", source)
            self.assertIn("dnf install -y dnf-plugins-core", source)
