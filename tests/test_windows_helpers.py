"""Offline Windows upstream identity and native trial regression tests."""
import hashlib
import io
from pathlib import Path
import runpy
import stat
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import yaml


ROOT = Path(__file__).resolve().parents[1]
TOOLS = runpy.run_path(str(ROOT / "scripts/ci/windows-helpers.py"))
WORKFLOWS = ROOT / ".github/workflows"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def archive(files):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as z:
        for path, data in files:
            z.writestr(path, data)
    return stream.getvalue()


class WindowsHelpers(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.folder = Path(work.name)
        programs = {n: (len(n), digest(n.encode())) for n in TOOLS["PROGRAMS"]}
        pins = patch.dict(TOOLS["PROGRAMS"], programs, clear=True)
        pins.start()
        self.addCleanup(pins.stop)

    def decode(self, files, change=None):
        data = archive(files)
        pin = dict(members=["bin/gh.exe"], bytes=len(data), sha256=digest(data))
        return TOOLS["unpack"](data, dict(pin, **(change or {})))

    def test_selects_only_named_verified_program(self):
        good = ("bin/gh.exe", b"gh.exe")
        self.assertEqual(self.decode([good, ("../ignored", b"extra")]), {"gh.exe": b"gh.exe"})
        for change in (dict(sha256="0" * 64), dict(bytes=10)):
            with self.assertRaisesRegex(ValueError, "identity"):
                self.decode([good], change)

    def test_ambiguous_moved_linked_and_modified_programs_refused(self):
        link = zipfile.ZipInfo("bin/gh.exe")
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        for files in [[("else/gh.exe", b"gh.exe")], [(link, b"gh.exe")],
                      [("bin/gh.exe", b"gh.exe"), ("bin/GH.exe", b"gh.exe")],
                      [("bin/gh.exe", b"gh.bad")], [("bin/gh.exe", b"gh.exeX")]]:
            with self.subTest(files=files), self.assertRaises(ValueError):
                self.decode(files)

    def test_fresh_stage_verify_and_refuse_overwrite(self):
        archives, responses = {}, {}
        for key, source in TOOLS["ARCHIVES"].items():
            data = archive([(f, Path(f).name.encode()) for f in source["members"]])
            responses["https://github.com/" + source["asset"]] = data
            archives[key] = dict(source, bytes=len(data), sha256=digest(data))

        def download(cmd, **kwargs):
            self.assertEqual(cmd[cmd.index("--proto-redir") + 1], "=https")
            self.assertTrue(kwargs["check"])
            Path(cmd[cmd.index("--output") + 1]).write_bytes(responses[cmd[-1]])

        with patch.dict(TOOLS["ARCHIVES"], archives), patch.object(TOOLS["subprocess"], "run", download):
            TOOLS["stage"](self.folder)
            with self.assertRaises(FileExistsError):
                TOOLS["stage"](self.folder)
        (self.folder / "git-lfs.exe").write_bytes(b"git-lfs.exe")
        TOOLS["verify"](self.folder)
        (self.folder / "age.exe").write_bytes(b"age.bad")
        with self.assertRaises(ValueError):
            TOOLS["verify"](self.folder)

    def test_real_qualification_steps_remain_mandatory(self):
        windows = (ROOT / "scripts/package-rust-windows-preview.ps1").read_text()
        self.assertNotIn("choco install age.portable", windows)
        self.assertNotIn("Get-Command gh.exe", windows)
        self.assertLess(windows.index("windows-helpers.py verify"), windows.index("$lfsCopy version"))
        flow = yaml.safe_load((WORKFLOWS / "native-installers-r217.yml").read_text())
        step, = [v for v in flow["jobs"]["win-inno"]["steps"] if "MBR217Portable" in v.get("run", "")]
        body = step["run"]
        self.assertNotIn("continue-on-error", step)
        self.assertLess(body.index("native-payload-inventory.py"), body.index("ExtractToDirectory"))
        self.assertEqual(body.count("python scripts/ci/run-installed-cli-qualification.py"), 2)
        for word in ("vcruntime140.dll", "windows-helpers.py verify $bin", "Portable Windows hybrid recovery failed",
                     "Standalone portable GUI self-test failed", "Git prerequisite failed"):
            self.assertIn(word, body)

    def test_windows_multiple_git_installations_cannot_change_portable_launcher(self):
        flow = yaml.safe_load((WORKFLOWS / "native-installers-r217.yml").read_text())
        step, = [v for v in flow["jobs"]["win-inno"]["steps"] if "MBR217Portable" in v.get("run", "")]
        body = step["run"]
        self.assertNotIn("Get-Command git", body)
        self.assertNotIn("$git.Source", body)
        sequence = [r"$gitCmd = Join-Path $env:ProgramFiles 'Git\cmd'",
                    "$gitExe = Join-Path $gitCmd 'git.exe'",
                    "Test-Path -LiteralPath $gitExe -PathType Leaf",
                    "& $gitExe --version", "throw 'Git prerequisite failed'",
                    r'$env:PATH = "$bin;$gitCmd;$env:SystemRoot\System32;$env:SystemRoot"',
                    "Start-Process -FilePath (Join-Path $fresh", "finally { $env:PATH = $oldPath }"]
        positions = [body.index(line) for line in sequence]
        self.assertEqual(positions, sorted(positions))
        self.assertEqual(body.count("$gitCmd ="), 1)
        self.assertEqual(body.count("$gitExe ="), 1)

    def test_apple_arm_contention_keeps_both_architectures_and_all_checks(self):
        for workflow, job, group in (("native-installers-r217", "mac-dmg", "contract"),
                                     ("cluster-vault-native", "native", "vault"),
                                     ("release-notices-v1", "desktop", "desktop")):
            row = yaml.safe_load((WORKFLOWS / (workflow + ".yml")).read_text())["jobs"][job]
            label = "macos-26"
            self.assertIn(label, str(row["strategy"]["matrix"]))
            if group in ("contract", "vault"):
                self.assertIn("macos-15-intel", str(row["strategy"]["matrix"]))
            self.assertEqual(row["concurrency"]["queue"], "max")
            self.assertNotIn("cancel-in-progress", row["concurrency"])
            self.assertIn(f"matrix.runner == '{label}' && 'mb-mac-arm-native'", row["concurrency"]["group"])
            self.assertFalse(row.get("continue-on-error", False))

        for flow, task in (("ci", "signed-module-contract"), ("rc-preflight-r218", "signed-module-native")):
            job = yaml.safe_load((WORKFLOWS / (flow + ".yml")).read_text())["jobs"][task]
            self.assertNotIn("concurrency", job)  # Only the vault now requests a Mac for module tests.
            self.assertIn("clustered-vault-", job["if"])
            self.assertEqual(job["uses"], "./.github/workflows/module-services.yml")
