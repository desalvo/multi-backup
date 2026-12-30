"""Offline r631 inventory tests. No installer is launched."""
import argparse
from copy import deepcopy
import importlib.util
import io
from pathlib import Path
import struct
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile


ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("payload", ROOT / "scripts/ci/native-payload-inventory.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


def pe(name=b"KERNEL32.dll"):
    raw = bytearray(1024)
    raw[:2] = b"MZ"
    struct.pack_into("<I", raw, 60, 64)
    struct.pack_into("<4sHH", raw, 64, b"PE\0\0", 0x8664, 1)
    struct.pack_into("<H", raw, 84, 240)
    struct.pack_into("<H", raw, 88, 0x20B)
    struct.pack_into("<I", raw, 88 + 108, 16)
    struct.pack_into("<II", raw, 88 + 120, 4096, 40)
    struct.pack_into("<III", raw, 88 + 240 + 12, 4096, 512, 512)
    struct.pack_into("<I", raw, 512 + 12, 4096 + 80)
    raw[592:592 + len(name)] = name
    return bytes(raw)


def mac(cpu=0x100000C):
    path = b"/usr/lib/libSystem.B.dylib\0"
    target = struct.pack("<IIIIII", 0x32, 24, 1, 13 << 16, 0, 0)
    library = struct.pack("<IIIIII", 12, 56, 24, 0, 0, 0) + path.ljust(32, b"\0")
    return struct.pack("<8I", 0xFEEDFACF, cpu, 0, 2, 2, 80, 0, 0) + target + library


def portable(files):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as archive:
        for name, value in files.items():
            archive.writestr(name, value)
    return stream.getvalue()


def deb(names):
    stream = io.BytesIO()
    with tarfile.open(fileobj=stream, mode="w") as archive:
        for name in names:
            meta = tarfile.TarInfo("./" + name)
            meta.size = 3
            archive.addfile(meta, io.BytesIO(b"abc"))
    stream.seek(0)
    return stream


class PayloadInventory(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.folder = self.root / "installed"
        # Binary fixtures exercise PE/Mach-O parsers, not the real embedded Go and TTF bytes.
        fake = patch.dict(m.OBS, {"inspect": lambda _files, platform, _pins: m.OBS["expected_observations"](platform)})
        fake.start()
        self.addCleanup(fake.stop)
        self.files = {name: pe() if name.endswith((".dll", ".exe")) else b"text" for name in m.WIN_FILES}
        self.files.update({k: (ROOT / v).read_bytes() for k, v in m.WIN_NOTICES.items()})
        self.files["bin/git-lfs.exe"] += b"\xff Go buildinf: github.com/git-lfs/git-lfs"

        synthetic = {n: (len(self.files["bin/" + n]), m.digest(self.files["bin/" + n]))
                     for n in m.WIN_HELPERS["PROGRAMS"]}
        pins = patch.dict(m.WIN_HELPERS["PROGRAMS"], synthetic, clear=True)
        pins.start()
        self.addCleanup(pins.stop)

    def test_refuse_identical_replacement_in_both_copies(self):
        for name in m.WIN_HELPERS["PROGRAMS"]:
            with self.subTest(name=name):
                changed = dict(self.files)
                changed["bin/" + name] += b"modified"
                self.stage(changed)
                with self.assertRaisesRegex(ValueError, "Changed Windows helper"):
                    m.windows(self.folder, portable(changed))

    def stage(self, files):
        for name, data in files.items():
            path = self.folder / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)

    def test_windows_companion_and_licenses(self):
        self.stage(self.files)
        self.stage({"unins000.dat": b"metadata", "unins000.exe": b"uninstaller"})
        report = m.windows(self.folder, portable(self.files))
        self.assertTrue(report["portable_match"])
        self.assertEqual(len(report["files"]), 16)
        self.assertEqual(report["files"]["opengl32.dll"]["imports"], ["kernel32.dll"])
        for name, source in m.WIN_NOTICES.items():
            row = report["files"][name]
            self.assertEqual(row["sha256"], m.digest(self.files[name]))
            self.assertEqual(row["notice_source"], source)

    def test_rejects_relocated_git_launcher_even_when_zip_matches(self):
        self.files["bin/git-lfs.exe"] = pe()
        self.stage(self.files)
        with self.assertRaisesRegex(ValueError, "Git LFS"):
            m.windows(self.folder, portable(self.files))

    def test_changed_files_extra_and_missing_entries(self):
        self.stage(self.files)
        incomplete = self.files.copy()
        del incomplete["bin/age.exe"]
        with self.assertRaises(ValueError):
            m.windows(self.folder, portable(incomplete))
        for name in ("../data", "bin/AGE.exe", "bin/gh.exe", "bin/unknown.txt"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                m.windows(self.folder, portable({**self.files, name: b"other"}))
        self.stage({"bin/new.dll": b"untracked"})
        with self.assertRaises(ValueError):
            m.windows(self.folder, portable(self.files))

    def test_rejects_edited_notice_in_both_installed_and_zip(self):
        self.files["bin/LICENSE.age"] = b"unreviewed"
        self.stage(self.files)
        with self.assertRaisesRegex(ValueError, "notice"):
            m.windows(self.folder, portable(self.files))

    def test_linked_inputs_are_not_regular_files(self):
        self.stage(self.files)
        target = self.folder / "bin/gh.exe"
        target.unlink()
        try:
            target.symlink_to(self.folder / "bin/age.exe")
        except OSError:
            self.skipTest("Links unavailable on this runner")
        with self.assertRaisesRegex(ValueError, "entry type"):
            m.windows(self.folder, portable(self.files))

    def test_rejects_unexpected_or_truncated_pe(self):
        for data in (b"", pe()[:600], pe(b"../abc.dll"), pe(b"file.exe"),
                     pe().replace(b"\x64\x86", b"\x4c\x01"), pe()[:524] + bytes(500)):
            with self.assertRaises(ValueError):
                m.pe_imports(data)

    def test_macos_import_checks_reuse_bundle_policy(self):
        files = {name: mac() if name in m.MAC_PROGRAMS else b"file" for name in m.MAC_FILES}
        files.update({k: (ROOT / v).read_bytes() for k, v in m.MAC_NOTICES.items()})
        self.stage(files)
        with patch.object(m, "static_xz", return_value={"source": "fixture"}):
            result = m.macos(self.folder, "arm64")
            self.assertEqual(len(result["files"]), 16)
            for program in m.MAC_PROGRAMS:
                self.assertEqual(result["files"][program]["minimum_os"], "13.0.0")
            with self.assertRaises(ValueError):
                m.macos(self.folder, "x86_64")
            (self.folder / "Contents/Resources/licenses/LICENSE").unlink()
            with self.assertRaises(ValueError):
                m.macos(self.folder, "arm64")

    def test_static_source_requires_exact_archive(self):
        with self.assertRaisesRegex(ValueError, "source"):
            m.static_xz(self.root)
        self.stage({"lzma-sys-0.1.20.crate": b"wrong"})
        with self.assertRaisesRegex(ValueError, "lockfile"):
            m.static_xz(self.root)

    def test_deb_payload_is_complete_and_rejects_duplicates_or_escape(self):
        self.assertEqual(set(m.deb_files(deb(m.DEB_FILES))), m.DEB_FILES)
        for group in (m.DEB_FILES - {"usr/bin/multi-backup-agent"}, [*m.DEB_FILES, "../file"],
                      [*m.DEB_FILES, "usr/bin/multi-backup-native"]):
            with self.assertRaises(ValueError):
                m.deb_files(deb(group))

    def test_identity_and_build_inputs(self):
        self.stage(self.files)
        exe = self.root / m.PLATFORMS["windows-x64"]
        exe.write_bytes(b"fixture")
        zip_path = exe.with_suffix(".zip")
        zip_path.write_bytes(portable(self.files))
        args = argparse.Namespace(package=exe, installed=self.folder, portable=zip_path, platform="windows-x64")
        env = {"GITHUB_SHA": "a" * 40, "GITHUB_RUN_ID": "7", "GITHUB_RUN_ATTEMPT": "1"}
        with patch.object(m, "source_inputs", return_value={"LICENSE": "b" * 40}):
            report = m.inventory(args, env)
            self.assertFalse(report["production_qualified"])
            self.assertEqual(report["artifacts"][exe.name], m.digest(b"fixture"))
            self.assertEqual(report["artifacts"][zip_path.name], m.digest(zip_path.read_bytes()))
            with self.assertRaises(ValueError):
                m.inventory(args, {**env, "GITHUB_RUN_ATTEMPT": "0"})
        with patch.object(m.subprocess, "check_output", return_value="b" * 40):
            with self.assertRaisesRegex(ValueError, "Git commit"):
                m.source_inputs("windows-x64", env["GITHUB_SHA"])
        with patch.object(m.subprocess, "check_output",
                          side_effect=[env["GITHUB_SHA"], subprocess.CalledProcessError(1, ["git"])]):
            with self.assertRaises(subprocess.CalledProcessError):
                m.source_inputs("windows-x64", env["GITHUB_SHA"])

    def test_helper_packaging_contract(self):
        ps = (ROOT / "scripts/package-rust-windows-preview.ps1").read_text()
        pin = m.WINDOWS_CONTEXT["git_lfs_source"]
        self.assertNotIn("mingw64/bin/git-lfs.exe", ps)
        self.assertNotIn("Get-Command git-lfs", ps)
        self.assertLess(ps.index("Get-FileHash -InputStream $archiveStream"), ps.index("ZipArchive]::new"))
        self.assertLess(ps.index("$entries.Count -ne 1"), ps.index("ExtractToFile"))
        self.assertLess(ps.index("ExtractToFile"), ps.index("$lfsCopy version"))
        for value in (f"git-lfs-windows-amd64-v{pin['version']}.zip", pin["archive_sha256"],
                      str(pin["archive_bytes"]), str(pin["release_asset_id"]), "$digest -cne $lfsExpected",
                      "$entries[0].Length -lt 1MB", "ExtractToFile($entries[0], $lfsCopy, $false)",
                      "$lfsCopy version", "Get-FileHash -LiteralPath $lfsCopy",
                      "packaging/linux/age-helper/LICENSE.age", "packaging/macos/LICENSE.gh",
                      "packaging/macos/LICENSE.git-lfs"):
            self.assertIn(value, ps)
        self.assertIn("install -m 644 LICENSE ", (ROOT / "scripts/package-rust-macos-preview.sh").read_text())
        workflow = (ROOT / ".github/workflows/native-installers-r217.yml").read_text()
        self.assertIn("(Join-Path $dest 'bin/git-lfs.exe') version", workflow)
        self.assertIn("run: bash scripts/ci/test-native-dmg.sh", workflow)
        workflow += (ROOT / "scripts/ci/test-native-dmg.sh").read_text()
        self.assertEqual(workflow.count("scripts/ci/native-payload-inventory.py --platform "), 3)
        self.assertEqual(workflow.split("  all-platforms:", 1)[0].count(
            "name: try-${{ github.run_attempt }}-native-payload-"), 3)
        self.assertIn("name: try-${{ github.run_attempt }}-native-payload-macos-arm64",
                      workflow.split("  all-platforms:", 1)[1])

    def test_windows_compares_case_insensitively_without_collisions(self):
        self.stage({k.upper(): v for k, v in self.files.items()})
        report = m.windows(self.folder, portable(self.files))
        self.assertEqual(report["files"].keys(), m.WIN_FILES)
        with self.assertRaises(ValueError):
            m.windows(self.folder, portable({**self.files, "bin/GH.exe": self.files["bin/gh.exe"]}))


class NativeReports(unittest.TestCase):
    def setUp(self):
        git = patch.object(m, "source_inputs", return_value={"LICENSE": "e" * 40})
        git.start()
        self.addCleanup(git.stop)
        self.manifest = dict(channel="technical-rc-unsigned", production_qualified=False,
                             release_authorized=False, run_id="98", run_attempt="2", source_sha="a" * 40, assets=[])
        helper = m.runpy.run_path(str(ROOT / "scripts/ci/stage-macos-helpers.py"))
        self.reports = {}
        for platform, name in m.PLATFORMS.items():
            assets = {name: m.digest(name.encode())}
            if platform == "windows-x64":
                assets[Path(name).with_suffix(".zip").name] = "f" * 64
                files, notices = m.WIN_FILES, m.WIN_NOTICES
                extra = m.WINDOWS_CONTEXT
            elif platform.startswith("macos"):
                arch = platform.split("-", 1)[1]
                files, notices = m.MAC_FILES, m.MAC_NOTICES
                pins = {k: v[1] for k, v in helper["PINS"][arch].items()}
                extra = {"upstream_archive_sha256": pins, "static_source": deepcopy(m.XZ_INPUTS)}
            else:
                files, notices, extra = m.DEB_FILES, m.DEB_NOTICES, {"depends": "libc6"}
            self.manifest["assets"].extend({"name": k, "sha256": v} for k, v in assets.items())
            rows = {n: {"sha256": m.digest(b"file"), "bytes": 4} for n in files}
            if platform == "windows-x64":
                for program, (size, digest) in m.WIN_HELPERS["PROGRAMS"].items():
                    rows["bin/" + program].update(bytes=size, sha256=digest)
            for entry, source in notices.items():
                raw = (ROOT / source).read_bytes().replace(b"\r\n", b"\n")
                rows[entry] = dict(sha256=m.digest(raw), bytes=len(raw), notice_source=source)
            for entry, row in rows.items():
                if entry.endswith("/Pillow-13.0.0.zip"):
                    key = "linux-amd64" if platform == "ubuntu-amd64" else platform
                    row["sha256"] = m.json.loads((ROOT / "scripts/early/pillow.json").read_bytes())[key]["zip"]
                if entry in m.MAC_PROGRAMS:
                    row.update(imports=["/usr/lib/libSystem.B.dylib"], minimum_os="13.0.0")
                elif entry.endswith((".dll", ".exe")):
                    row["imports"] = ["kernel32.dll"]
                elif entry.startswith("usr/bin/"):
                    row["imports"] = ["libc.so.6"]
            self.reports[platform] = dict(platform=platform, scope=m.SCOPE, schema=1, files=rows, artifacts=assets,
                                          observed=m.OBS["expected_observations"](platform),
                                          production_qualified=False, run_id="98", run_attempt="2",
                                          source_commit="a" * 40, git_blobs={"LICENSE": "e" * 40}, **extra)

    def test_native_reports_match_manifest_across_checkout_line_endings(self):
        notice = self.reports["windows-x64"]["files"]["LICENSE"]
        raw = (ROOT / "LICENSE").read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
        notice.update(sha256=m.digest(raw), bytes=len(raw))
        self.assertEqual(m.validate_reports(self.reports, self.manifest),
                         dict(platforms=4, assets=5, files=56, native_files=24, notices=18))

    def test_refuse_substituted_windows_program_or_archive(self):
        for name in m.WIN_HELPERS["PROGRAMS"]:
            reports = deepcopy(self.reports)
            reports["windows-x64"]["files"]["bin/" + name]["sha256"] = "0" * 64
            with self.subTest(name=name), self.assertRaises(ValueError):
                m.validate_reports(reports, self.manifest)
        for key in ("age", "gh"):
            reports = deepcopy(self.reports)
            reports["windows-x64"]["upstream_helpers"][key]["id"] = 1
            with self.assertRaises(ValueError):
                m.validate_reports(reports, self.manifest)

    def test_refuse_substituted_git_lfs_release_identity(self):
        for key, changed in (("archive_sha256", "0" * 64), ("release_asset_id", 1),
                             ("version", "latest"), ("archive_bytes", 0)):
            reports = deepcopy(self.reports)
            reports["windows-x64"]["git_lfs_source"][key] = changed
            with self.subTest(key=key), self.assertRaises(ValueError):
                m.validate_reports(reports, self.manifest)

    def test_rejects_mixed_attempts_or_extra_qualification(self):
        for key, value in (("schema", True), ("platform", "windows-x64"), ("production_qualified", True),
                           ("run_id", "1"), ("run_attempt", "1"), ("source_commit", "b" * 40),
                           ("git_blobs", {}), ("artifacts", {}), ("unexpected", True)):
            reports = deepcopy(self.reports)
            reports["macos-arm64"][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                m.validate_reports(reports, self.manifest)
        with self.assertRaises(ValueError):
            m.validate_reports({}, self.manifest)

    def test_rejects_wrong_manifest_or_changed_companion(self):
        for key, value in (("release_authorized", True), ("production_qualified", True),
                           ("run_attempt", "0"), ("channel", "stable"), ("assets", [])):
            with self.subTest(key=key), self.assertRaises(ValueError):
                m.validate_reports(self.reports, {**self.manifest, key: value})
        for asset in self.manifest["assets"]:
            changed = deepcopy(self.manifest)
            changed["assets"][self.manifest["assets"].index(asset)]["sha256"] = "0" * 64
            with self.assertRaises(ValueError):
                m.validate_reports(self.reports, changed)

    def test_rejects_missing_or_inconsistent_runtime_and_notices(self):
        for entry, key, value in (("Contents/MacOS/Multi Backup", "minimum_os", "14.0.0"),
                                  ("Contents/MacOS/Multi Backup", "imports", ["/opt/library.dylib"]),
                                  ("Contents/MacOS/Multi Backup", "imports", []),
                                  ("Contents/Resources/licenses/LICENSE.age", "sha256", "0" * 64),
                                  ("Contents/Info.plist", "bytes", 0)):
            reports = deepcopy(self.reports)
            reports["macos-arm64"]["files"][entry][key] = value
            with self.assertRaises(ValueError):
                m.validate_reports(reports, self.manifest)
        self.reports["macos-x86_64"]["static_source"]["source"] = "unreviewed"
        with self.assertRaises(ValueError):
            m.validate_reports(self.reports, self.manifest)


if __name__ == "__main__":
    unittest.main()
