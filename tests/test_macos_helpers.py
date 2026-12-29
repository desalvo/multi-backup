"""Offline release fixture tests. No network or execution of fixture bytes."""
import hashlib
import importlib.util
import io
from pathlib import Path
import plistlib
import stat
import struct
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import warnings
import zipfile

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("mac_stage", ROOT / "scripts/ci/stage-macos-helpers.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


def zip_data(name, mode=stat.S_IFREG | 0o755, count=1):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as archive, warnings.catch_warnings():
        warnings.simplefilter("ignore", UserWarning)
        for _ in range(count):
            info = zipfile.ZipInfo(name)
            info.external_attr = mode << 16
            archive.writestr(info, b"fixture")
        archive.writestr("../../outside", b"unrelated")
    return stream.getvalue()


def age_data(extra=None):
    stream = io.BytesIO()
    with tarfile.open(fileobj=stream, mode="w:gz") as archive:
        for name in ("age/age", "age/age-keygen", "../outside"):
            member = tarfile.TarInfo(name)
            member.size = 7
            archive.addfile(member, io.BytesIO(b"fixture"))
        if extra:
            archive.addfile(extra)
    return stream.getvalue()


def macho(arch="arm64", minimum=13 << 16, dylib="/usr/lib/libSystem.B.dylib", command=12):
    name = dylib.encode() + b"\x00"
    name += bytes(-len(name) % 8)
    dep = struct.pack("<6I", command, 24 + len(name), 24, 0, 0, 0) + name
    version = struct.pack("<6I", 0x32, 24, 1, minimum, 0, 0)
    cpu = 0x100000C if arch == "arm64" else 0x1000007
    return struct.pack("<8I", 0xFEEDFACF, cpu, 0, 2, 2, len(dep + version), 0, 0) + dep + version + b"code"


class MacHelperTests(unittest.TestCase):
    def test_platform_imports_and_deployment_floor(self):
        for arch in ("x86_64", "arm64"):
            minimum, deps = m.native_imports(io.BytesIO(macho(arch)), arch)
            self.assertEqual((minimum, deps), (13 << 16, ["/usr/lib/libSystem.B.dylib"]))
        for path in ("/usr/local/opt/xz/lib/liblzma.5.dylib", "/opt/homebrew/opt/xz/lib/liblzma.5.dylib",
                     "/usr/lib/../local/lib/x.dylib", "@rpath/lib.dylib", "lib.dylib"):
            for command in (12, 0x80000018, 0x8000001F, 0x20, 0x80000023):
                with self.subTest(path=path, command=command), self.assertRaises(ValueError):
                    m.native_imports(io.BytesIO(macho(dylib=path, command=command)), "arm64")
        for blob in (b"", macho()[:-5], macho("x86_64"), macho(minimum=15 << 16),
                     macho(minimum=26 << 16), macho(minimum=(13 << 16) + 1),
                     macho()[:36] + bytes(4) + macho()[40:]):
            with self.assertRaises(ValueError):
                m.native_imports(io.BytesIO(blob), "arm64")

    def test_all_seven_binaries_and_bundle_metadata(self):
        app = self.work / "Multi Backup Rust Preview.app"
        contents = app / "Contents"
        helpers = contents / "Resources/bin"
        helpers.mkdir(parents=True)
        gui = contents / "MacOS/Multi Backup"
        gui.parent.mkdir()
        info = contents / "Info.plist"
        info.write_bytes(plistlib.dumps(dict(LSMinimumSystemVersion="13.0", CFBundleExecutable=gui.name)))
        for binary in [gui] + [helpers / name for name in (
                "age", "age-keygen", "gh", "git-lfs", "multi-backup-biometric", "multi-backup-native")]:
            binary.write_bytes(macho())
            binary.chmod(0o755)
        m.verify_bundle(app, "arm64")
        swift = helpers / "multi-backup-biometric"
        swift.write_bytes(macho(minimum=26 << 16))
        with self.assertRaises(ValueError):
            m.verify_bundle(app, "arm64")
        swift.unlink()
        swift.symlink_to(gui)
        with self.assertRaises(ValueError):
            m.verify_bundle(app, "arm64")

    def test_macos_package_uses_locked_lzma_and_checks_mounted_copy(self):
        source = (ROOT / "scripts/package-rust-macos-preview.sh").read_text()
        for flag in ("export MACOSX_DEPLOYMENT_TARGET=13.0", "export LZMA_API_STATIC=1"):
            self.assertLess(source.index(flag), source.index("cargo build"))
        self.assertIn('swiftc -O -target "${ARCH}-apple-macosx${MACOSX_DEPLOYMENT_TARGET}"', source)
        self.assertLess(source.index('--bundle "$MOUNT/'), source.index("Running installed app self-test"))

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.work = Path(temp.name)

    def test_exact_native_assets_and_keys(self):
        self.assertEqual(hashlib.sha256(m.KEY.read_bytes()).hexdigest(), m.KEY_HASH)
        for arch, cpu in (("x86_64", "amd64"), ("arm64", "arm64")):
            assets = m.sources(arch)
            self.assertEqual(set(assets), {"age", "proof", "gh", "git-lfs"})
            for name, (url, _) in assets.items():
                self.assertIn(cpu, url)
                self.assertIn("/releases/download/v", url)
                size, digest = m.PINS[arch][name]
                self.assertGreater(size, 0)
                self.assertRegex(digest, r"^[0-9a-f]{64}$")
        with self.assertRaises(KeyError):
            m.sources("universal")

    def test_download_size_hash_and_symlink(self):
        path = self.work / "download"
        body = b"fixture"
        pin = (len(body), hashlib.sha256(body).hexdigest())
        with patch.object(m.subprocess, "run") as run:
            path.write_bytes(body)
            self.assertEqual(m.download("fixture", pin, path), body)
            self.assertIn("=https", run.call_args.args[0])
            self.assertIn("--disable", run.call_args.args[0])
            for bad in ((1, pin[1]), (pin[0], "0" * 64)):
                with self.assertRaises(ValueError):
                    m.download("fixture", bad, path)
            other = self.work / "link"
            other.symlink_to(path)
            with self.assertRaises(ValueError):
                m.download("fixture", pin, other)

    def test_unsafe_duplicate_or_absent_member(self):
        for payload in (zip_data("bin/gh", stat.S_IFLNK | 0o777),
                        zip_data("bin/gh", count=2), zip_data("../gh")):
            with self.assertRaises(ValueError):
                m.zip_tool(payload, "bin/gh")
        bad = tarfile.TarInfo("age/age")
        bad.type = tarfile.SYMTYPE
        bad.linkname = "outside"
        with self.assertRaises(ValueError):
            m.age_tools(age_data(bad))
        with self.assertRaises(ValueError):
            m.read_exact(io.BytesIO(b"x"), m.MAX_BINARY + 1)

    def test_bad_proof_never_extracts_or_executes(self):
        with patch.object(m, "download", return_value=b"fixture"), \
                patch.object(m, "verify_age", side_effect=subprocess.CalledProcessError(1, "sigsum")), \
                patch.object(m, "age_tools") as unpack, patch.object(m, "probe") as probe:
            with self.assertRaises(subprocess.CalledProcessError):
                m.stage(self.work, "arm64", self.work / "sigsum-verify")
            unpack.assert_not_called()
            probe.assert_not_called()
            self.assertFalse((self.work / "bin").exists())

    def test_verifier_provenance_and_exact_input(self):
        verifier = self.work / "sigsum-verify"
        verifier.write_bytes(b"fixture")
        meta = "path sigsum.org/sigsum-go/cmd/sigsum-verify\nmod sigsum.org/sigsum-go v0.13.1 h1:fixture"
        with patch.object(m.subprocess, "run") as run:
            for bad in (meta.replace("v0.13.1", "v0.13.0"), meta + "\n=> local"):
                with patch.object(m.subprocess, "check_output", return_value=bad), self.assertRaises(ValueError):
                    m.verify_age(b"archive", b"proof", verifier, self.work)
            run.assert_not_called()
            with patch.object(m.subprocess, "check_output", return_value=meta):
                m.verify_age(b"archive", b"proof", verifier, self.work)
            self.assertEqual(run.call_args.kwargs["input"], b"archive")
            self.assertIn("sigsum-generic-2025-1", run.call_args.args[0])
            self.assertEqual(Path(run.call_args.args[0][-1]).read_bytes(), b"proof")

    def test_stages_only_allowlisted_tools_and_cleans_failed_probe(self):
        assets = m.sources("x86_64")
        inputs = [age_data(), b"proof", zip_data(assets["gh"][1]), zip_data(assets["git-lfs"][1])]
        with patch.object(m, "download", side_effect=inputs * 2), patch.object(m, "verify_age"), \
                patch.object(m, "probe", side_effect=[ValueError("wrong architecture"), None]):
            with self.assertRaises(ValueError):
                m.stage(self.work, "x86_64", Path("unused"))
            self.assertFalse((self.work / "bin").exists())
            m.stage(self.work, "x86_64", Path("unused"))
            paths = list((self.work / "bin").iterdir())
            self.assertEqual({p.name for p in paths}, {"age", "age-keygen", "gh", "git-lfs"})
            self.assertTrue(all(p.read_bytes() == b"fixture" and stat.S_IMODE(p.stat().st_mode) == 0o700
                                for p in paths))
            self.assertFalse((self.work / "outside").exists())

    def test_wrong_cpu_or_wrong_release_rejected(self):
        (self.work / "age").write_bytes(b"fixture")
        for answers in (["arm64"], ["x86_64", "v1.3.0"]):
            with patch.object(m.subprocess, "check_output", side_effect=answers), self.assertRaises(ValueError):
                m.probe(self.work, "x86_64")

    def test_workflow_requires_installed_probes_and_real_restore(self):
        workflow = (ROOT / ".github/workflows/native-installers-r217.yml").read_text()
        for phase in ("build", "test"):
            path = f"scripts/ci/{phase}-native-dmg.sh"
            self.assertIn("run: bash " + path, workflow)
            workflow += (ROOT / path).read_text()
        self.assertNotIn("brew install", workflow)
        for check in ('--installed "$helper"', '--work "$work"', 'MULTI_BACKUP_TEST_INSTALLED_CLI=',
                      'macos-15-intel', 'codesign --verify --deep --strict', 'if: inputs.retain_artifacts'):
            self.assertIn(check, workflow)
        for path in ("packaging/linux/age-helper/LICENSE.age", "packaging/macos/LICENSE.gh",
                     "packaging/macos/LICENSE.git-lfs"):
            self.assertGreater((ROOT / path).stat().st_size, 500)


if __name__ == "__main__":
    unittest.main()
