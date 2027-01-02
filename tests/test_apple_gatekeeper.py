"""Offline Gatekeeper fixtures. Never execute a payload or access a real credential."""
import contextlib
import io
import json
import os
from pathlib import Path
import plistlib
import runpy
import shutil
import stat
import subprocess
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch, Mock

ROOT = Path(__file__).resolve().parents[1]
P = runpy.run_path(str(ROOT / "scripts/ci/apple-package.py"))
G = P["release"].__globals__
MARK = "credential-or-runner-path"
OK = b": accepted\nsource=Notarized Developer ID\n"


class Gatekeeper(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name).resolve()
        self.app = self.root / P["PRODUCT"]
        for name in P["FILES"]["desktop"]:
            file = self.app / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(b"fixture")
        P["public_modes"](self.app)

    def test_bundle_metadata(self):
        script = (ROOT / "scripts/package-rust-macos-preview.sh").read_text()
        xml = script.split("<<'PLIST'\n", 1)[1].split("\nPLIST", 1)[0].encode()
        info = plistlib.loads(xml)
        self.assertEqual(info["CFBundlePackageType"], "APPL")
        self.assertEqual(info["CFBundleExecutable"], "Multi Backup")
        self.assertEqual(info["CFBundleIdentifier"], P["APP_ID"])
        files = {f: b"content" for f in P["FILES"]["desktop"]}
        with patch.dict(P["MACH"], native_imports=Mock()), patch.dict(P["INV"], describe=Mock()), \
                patch.dict(P["INV"]["OBS"], inspect=Mock(), pins=Mock()):
            for kind in ["APPL", "BNDL", "FMWK"]:
                data = dict(info, CFBundleVersion="667", CFBundlePackageType=kind)
                files["Contents/Info.plist"] = plistlib.dumps(data)
                with (contextlib.nullcontext() if kind == "APPL" else self.assertRaises(ValueError)):
                    P["validate"](files, "desktop", "arm64")

    def test_public_payload_permissions_exclude_links_and_keys(self):
        secret = self.root / "private"
        secret.write_bytes(b"private")
        secret.chmod(0o600)
        for link in ("symlink", "hardlink"):
            path = self.app / "unexpected"
            if link == "symlink":
                path.symlink_to(secret)
            else:
                os.link(secret, path)
            for check in ["public_modes", "payload_digest"]:
                with self.assertRaises(ValueError):
                    P[check](self.app)
            self.assertEqual(stat.S_IMODE(secret.stat().st_mode), 0o600)
            path.unlink()
        (self.app / P["MAIN"]).chmod(0o600)
        with self.assertRaises(ValueError):
            P["payload_digest"](self.app)
        P["public_modes"](self.app)
        records = P["payload_digest"](self.app)
        self.assertEqual(records[P["MAIN"]][0], 0o755)
        self.assertEqual(records["Contents/Info.plist"][0], 0o644)
        self.assertEqual(records["Contents"][0], 0o755)

    def check_policy(self, kind, output, rc=0, second=0, error=None):
        def run(argv, **kwargs):
            self.assertEqual(kwargs["stdin"], subprocess.DEVNULL)
            self.assertEqual(set(kwargs["env"]), {"HOME", "PATH", "LC_ALL"})
            self.assertNotIn(MARK, repr(kwargs))
            if error:
                raise error
            return subprocess.CompletedProcess(argv, rc if argv[0].endswith("spctl") else second, b"", output)

        stream = io.StringIO()
        with patch.dict(os.environ, MB_APPLE_IDENTITIES=MARK), patch("subprocess.run", side_effect=run) as cmd, \
                patch.dict(G, policy_tool=lambda: "/usr/bin/syspolicy_check"), contextlib.redirect_stdout(stream):
            try:
                P["assess"](kind, self.app)
            finally:
                self.assertNotIn(MARK, stream.getvalue())
                self.assertNotIn(str(self.root), stream.getvalue())
                self.logs = stream.getvalue()
                self.calls = [c.args[0] for c in cmd.call_args_list]

    def test_exact_fresh_verdict_for_each_product(self):
        for kind, mode in (("app", "execute"), ("mounted-app", "execute"), ("dmg", "open"), ("pkg", "install")):
            self.check_policy(kind, os.fsencode(self.app) + OK + b"origin=" + MARK.encode())
            args = self.calls[0]
            self.assertEqual(args[:4], ["/usr/sbin/spctl", "--assess", "--ignore-cache", "--no-cache"])
            self.assertEqual(args[args.index("--type")+1], mode)
            self.assertEqual("context:primary-signature" in args, kind == "dmg")
            self.assertEqual(args[-1], self.app)
            self.assertEqual(len(self.calls), 2 if mode == "execute" else 1)
            if mode == "execute":
                self.assertEqual(self.calls[1], ["/usr/bin/syspolicy_check", "distribution", self.app])

    def test_errors_deny_without_replay_or_raw_logging(self):
        good = os.fsencode(self.app) + OK
        for bad in [b"", b"other" + OK, good + good, good + b"source=local", good + b"rejected",
                    good + b"assessments disabled", good + b"override=security disabled",
                    good + b"override=local rule", good + b"no usable signature", good.replace(b"Notarized ", b"")]:
            with self.assertRaises(ValueError):
                self.check_policy("app", bad)
            self.assertEqual(len(self.calls), 1)
        for code in (1, 2, 3, -9):
            with self.assertRaises(ValueError):
                self.check_policy("app", good + b"permission denied " + MARK.encode(), code)
            self.assertIn("reason=permissions", self.logs)
            self.assertEqual(len(self.calls), 1)
        with self.assertRaises(ValueError):
            self.check_policy("app", good, second=1)
        self.assertIn("distribution exit=1", self.logs)
        for exc in (FileNotFoundError(MARK), subprocess.TimeoutExpired(MARK, 180)):
            with self.assertRaises(type(exc)):
                self.check_policy("app", good, error=exc)
        with patch("os.access", return_value=False), self.assertRaises(FileNotFoundError):
            P["policy_tool"]()

    def mount_case(self, fault=None, signed=True):
        calls = []
        active = False
        def execute(tool, action, *argv):
            nonlocal active
            calls.append(action)
            if action == "attach":
                self.assertTrue({"-readonly", "-nobrowse", "-noautoopen", "-owners"} <= set(argv))
                mount = argv[argv.index("-mountpoint") + 1]
                self.assertFalse(any(mount.iterdir()))
                self.assertEqual(stat.S_IMODE(mount.stat().st_mode), 0o700)
                active = True
                (mount / "Applications").symlink_to("/tmp" if fault == "link" else "/Applications")
                dest = shutil.copytree(self.app, mount / P["PRODUCT"])
                if fault == "attach":
                    raise subprocess.TimeoutExpired("hdiutil", 180)
                if fault == "mode":
                    (dest / P["MAIN"]).chmod(0o644)
                if fault == "bytes":
                    (dest / P["MAIN"]).write_bytes(b"changed")
                if fault == "directory":
                    (dest / "unexpected").mkdir()
            elif action == "detach":
                active = False
                (argv[0] / "Applications").unlink()
                shutil.rmtree(argv[0] / P["PRODUCT"])
                if fault == "detach":
                    raise ValueError("detach")
            else:
                self.assertEqual((tool, action, argv[0]), ("/usr/bin/xcrun", "stapler", "validate"))
                if fault == "ticket":
                    raise ValueError("ticket")

        def assess(kind, path):
            self.assertEqual(kind, "mounted-app")
            self.assertNotEqual(path, self.app)
            calls.append(kind)
            if fault == "policy":
                raise ValueError("denied")

        with patch.dict(G, execute=execute, assess=assess, verify=Mock()), \
                patch("os.path.ismount", side_effect=lambda path: active), \
                patch("os.statvfs", return_value=SimpleNamespace(f_flag=0 if fault == "writable" else os.ST_RDONLY)):
            try:
                P["verify_image"](self.root / "fake.dmg", self.app, {"test": 1} if signed else None)
            finally:
                self.assertEqual(calls.count("detach"), 1)
                self.assertEqual(calls[-1], "detach")
        return calls

    def test_readonly_dmg_and_detach(self):
        self.assertEqual(self.mount_case(), ["attach", "stapler", "mounted-app", "detach"])
        self.assertEqual(self.mount_case(signed=False), ["attach", "detach"])
        for fault in ("link", "bytes", "mode", "directory", "ticket", "policy", "detach", "writable", "attach"):
            with self.subTest(fault=fault), self.assertRaises((ValueError, subprocess.TimeoutExpired)):
                self.mount_case(fault)

    def test_receipt_requires_complete_assessment(self):
        env = dict(APPLE_TEAM_ID="A"*10, APPLE_NOTARY_API_KEY_ID="B"*10,
                   APPLE_NOTARY_API_ISSUER_ID="12345678-9999-9999-9999-123456789abc",
                   APPLE_NOTARY_API_KEY_BASE64=MARK, MB_APPLE_IDENTITIES=MARK,
                   GITHUB_SHA="a"*40, GITHUB_RUN_ID="11", GITHUB_RUN_ATTEMPT="2")
        identities = {kind: {"fingerprint": kind} for kind in ["Installer", "Application"]}
        key = b"-----BEGIN PRIVATE KEY-----\ntest\n-----END PRIVATE KEY-----"
        (self.root / "ci.json").write_text("[123,456]")
        for deny in ["app", "dmg", "mounted-app", "pkg", None]:
            calls = []
            def assess(kind, path):
                calls.append(kind)
                if kind == deny:
                    raise ValueError("assessment failed")

            def build(root, dest, *args):
                dest.write_bytes(b"candidate")

            def command(tool, *args):
                if tool == "/usr/bin/security":
                    calls.append(str(args[-1]))

            out = self.root / str(deny)
            with patch.dict(os.environ, env), patch.dict(P["KEYS"], decode=lambda _: key, private=Mock(),
                    state=lambda *_: {"keys": identities}), patch.dict(G, prepare=lambda *_: self.app,
                    load_keys=lambda *_: "temporary", package=build, image=build, assess=assess,
                    verify_image=lambda *_: assess("mounted-app", self.app), execute=command, verify=Mock(),
                    validate=Mock(), unpack=Mock(), notarize=lambda *_: "test-id"):
                with (self.assertRaises(ValueError) if deny else contextlib.nullcontext()):
                    P["release"]("arm64", self.root, self.root, out, ["original"])
            self.assertEqual(calls[:2], ["original", "app"])
            receipt = out / "receipt.json"
            if deny:
                self.assertEqual(calls[-1], deny)
                self.assertFalse(receipt.exists())
            else:
                self.assertEqual(calls, ["original", "app", "temporary", "original", "dmg", "mounted-app", "pkg"])
                self.assertEqual(json.loads(receipt.read_bytes())["gatekeeper"], ["app", "dmg", "mounted-app", "pkg"])
