"""Offline checks for the exact build, owner approval and Apple handoff."""
import base64
import hashlib
import io
import os
from pathlib import Path
import plistlib
import runpy
import stat
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch
import zipfile


ROOT = Path(__file__).resolve().parents[1]
IOS = ROOT / "mobile/ios"
TF = runpy.run_path(str(IOS / "testflight.py"))
ARC = TF["archive_tools"]
BRANCH = "ci/xcode-27"
SHA = "a" * 40


def env():
    return dict(GITHUB_REPOSITORY=TF["REPO"], GITHUB_EVENT_NAME="push", GITHUB_REF_NAME=BRANCH,
                GITHUB_REF="refs/heads/" + BRANCH, RUNNER_ENVIRONMENT="github-hosted",
                GITHUB_WORKFLOW_REF=TF["REPO"] + "/" + TF["FLOW"] + "@refs/heads/" + BRANCH,
                GITHUB_ACTOR="desalvo", GITHUB_TRIGGERING_ACTOR="desalvo", GITHUB_ACTOR_ID="5843963",
                GITHUB_SHA=SHA, GITHUB_RUN_ID="104", GITHUB_RUN_ATTEMPT="2",
                TESTFLIGHT_SCOPE="standard", TESTFLIGHT_REQUEST="internal-104-2")


def bundle(entries):
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as archive:
        archive.writestr("SOURCE_SHA", SHA + "\n")
        for entry in entries:
            archive.writestr(entry, b"example")
    outer = io.BytesIO()
    with zipfile.ZipFile(outer, "w") as archive:
        archive.writestr("console.zip", data.getvalue())
    raw = outer.getvalue()
    return raw, dict(digest="sha256:" + hashlib.sha256(raw).hexdigest(), size_in_bytes=len(raw))


class Console(unittest.TestCase):
    def test_owner_only_no_debug_and_one_use(self):
        self.assertEqual(TF["request"](env()), ("ios", "mac"))
        self.assertEqual(TF["BRANCHES"], (BRANCH,))
        self.assertNotIn("feature/r423-independent-virtual-storage",
                         (ROOT / ".github/workflows/mobile-testflight.yml").read_text())
        for mode in ("mac", "ios"):
            self.assertEqual(TF["request"](dict(env(), TESTFLIGHT_REQUEST=mode + "-104-2")), (mode,))
        for key in env():
            with self.subTest(key=key), self.assertRaises(ValueError):
                TF["request"]({**env(), key: "wrong"})
        for options in [dict(RUNNER_DEBUG="1"), dict(GITHUB_RUN_ATTEMPT="1", TESTFLIGHT_REQUEST="internal-104-1"),
                        dict(TESTFLIGHT_REQUEST="internal-104-3"), dict(TESTFLIGHT_REQUEST="public-104-2")]:
            with self.assertRaises(ValueError):
                TF["request"](dict(env(), **options))

    def test_mac_recovery_never_accepts_ios_or_combined(self):
        flow = (ROOT / ".github/workflows/mobile-testflight.yml").read_text()
        self.assertIn("contains(github.event.head_commit.message, '[testflight-mac-only]')", flow)
        self.assertIn('mode=mac', flow)
        mac = dict(env(), TESTFLIGHT_SCOPE="mac", TESTFLIGHT_REQUEST="mac-104-2")
        self.assertEqual(TF["request"](mac), ("mac",))
        for request in ("internal-104-2", "ios-104-2", "mac-104-1", "mac-105-2", "mac-104-3", ""):
            with self.assertRaises(ValueError):
                TF["request"](dict(mac, TESTFLIGHT_REQUEST=request))
        with self.assertRaises(ValueError):
            TF["request"](dict(mac, TESTFLIGHT_SCOPE=""))

    def test_mac_only_at_export_and_source_rechecked(self):
        main = TF["main"]
        for changed in (False, True):
            with tempfile.TemporaryDirectory() as dest:
                deployment = dict(env(), TESTFLIGHT_SCOPE="mac", TESTFLIGHT_REQUEST="mac-104-2",
                                  REVIEWED_IDENTITY="reviewed/mac", RUNNER_TEMP=dest)
                first = ("reviewed/mac", {"id": 123}, "676.1", TF["request"](deployment))
                after = ("changed",) if changed else first
                upload = Mock()
                mock = dict(admit=Mock(side_effect=[first, after]), api=Mock(), credentials=Mock(),
                            unpack=Mock(), verify_archives=Mock(), upload=upload)
                with patch.dict(main.__globals__, mock), patch.dict(os.environ, deployment, clear=True), \
                        patch("sys.argv", ["testflight.py", "upload"]), patch("os.umask"), patch("builtins.print"):
                    if changed:
                        with self.assertRaises(SystemExit):
                            main()
                        upload.assert_not_called()
                    else:
                        main()
                        upload.assert_called_once()
                        self.assertEqual(upload.call_args.args[0].name, "mac.xcarchive")
                    self.assertEqual(mock["admit"].call_count, 2)

    def test_only_one_protected_environment(self):
        data = dict(name="apple-testflight", can_admins_bypass=False,
                    protection_rules=[dict(type="required_reviewers",
                                           reviewers=[dict(type="User", reviewer=dict(login="desalvo", id=5843963))])],
                    deployment_branch_policy=dict(protected_branches=False, custom_branch_policies=True))
        rules = dict(total_count=1, branch_policies=[dict(name=BRANCH, type="branch")])
        TF["protection"](data, rules, BRANCH)
        for override in [dict(name="apple-signing"), dict(protection_rules=[]), dict(can_admins_bypass=True)]:
            with self.assertRaises(ValueError):
                TF["protection"](dict(data, **override), rules, BRANCH)
        for policy in [dict(name=BRANCH, type="tag"), dict(name="*")]:
            with self.assertRaises(ValueError):
                TF["protection"](data, dict(rules, branch_policies=[policy]), BRANCH)

    def test_green_source_and_version(self):
        repo = dict(full_name=TF["REPO"])
        job = dict(id=45, repository=repo, head_repository=repo, event="push", head_branch=BRANCH,
                   path=TF["BUILD_FLOW"], head_sha=SHA, status="completed", conclusion="success")

        def qualified(**update):
            return TF["qualified"](dict(total_count=1, workflow_runs=[dict(job, **update)]), SHA, BRANCH)

        self.assertEqual(qualified(), job)
        for key in job:
            with self.assertRaises(ValueError):
                qualified(**{key: {"full_name": "other"} if "repository" in key else "other"})
        self.assertEqual(ARC["number"](15, 2), "677.2")
        for args in [(0, 1), (12, 100), (9338, 2)]:
            with self.assertRaises(ValueError):
                ARC["number"](*args)

    def test_bound_and_confined_extraction(self):
        good = "mac.xcarchive/Contents/Info.plist"
        link = zipfile.ZipInfo("ios.xcarchive/link")
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        raw, meta = bundle([good])
        with tempfile.TemporaryDirectory() as dest:
            TF["unpack"](raw, meta, Path(dest), SHA)
            self.assertEqual((Path(dest) / good).read_bytes(), b"example")
        for name in (link, "../escape", "/absolute", "mac.xcarchive/../escape", "unexpected/file",
                     "ios.xcarchive/another\\file", "mac.xcarchive/contents/info.plist"):
            with tempfile.TemporaryDirectory() as dest, self.assertRaises(ValueError):
                TF["unpack"](*bundle([good, name]), Path(dest), SHA)
        with tempfile.TemporaryDirectory() as dest, self.assertRaises(ValueError):
            TF["unpack"](raw, dict(meta, digest="sha256:" + SHA), Path(dest), SHA)
        with tempfile.TemporaryDirectory() as dest, self.assertRaises(ValueError):
            TF["unpack"](raw, meta, Path(dest), "b" * 40)

    def test_mac_app_modes_in_private_archive(self):
        name = "mac.xcarchive/Products/Applications/MultiBackupMac.app"
        binary = zipfile.ZipInfo(name + "/Contents/MacOS/MultiBackupMac")
        binary.external_attr = (stat.S_IFREG | 0o755) << 16
        entries = [binary, name + "/Contents/Resources/Assets.car", "ios.xcarchive/Info.plist"]
        with tempfile.TemporaryDirectory() as dest:
            root = Path(dest)
            old = os.umask(0o077)
            try:
                TF["unpack"](*bundle(entries), root, SHA)
            finally:
                os.umask(old)
            app = root / name
            TF["mac_payload"](root / "mac.xcarchive")
            for path, mode in ((app, 0o755), (app / "Contents", 0o755), (root / binary.filename, 0o755),
                               (root / entries[1], 0o644), (root / entries[2], 0o600),
                               (root / "mac.xcarchive", 0o700), (root / "SOURCE_SHA", 0o600)):
                self.assertEqual(stat.S_IMODE(path.stat().st_mode), mode)
            self.assertEqual((root / binary.filename).read_bytes(), b"example")
            self.assertIn("testflight.py check-archive", (IOS / "archive.sh").read_text())

    def test_mac_rejects_unexpected_executables_and_links(self):
        for kind in ("missing", "no-exec", "extra", "hardlink", "symlink", "parent"):
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as dest:
                root = Path(dest)
                target = root / "private"
                target.write_bytes(b"fixture")
                target.chmod(0o600)
                if kind == "parent":
                    (root / "Products").symlink_to(root)
                else:
                    app = root / "Products/Applications/MultiBackupMac.app"
                    binary = app / "Contents/MacOS/MultiBackupMac"
                    binary.parent.mkdir(parents=True)
                    if kind != "missing":
                        binary.write_bytes(b"fixture")
                        binary.chmod(0o600 if kind == "no-exec" else 0o700)
                    extra = app / "other"
                    if kind == "extra":
                        extra.write_bytes(b"fixture")
                        extra.chmod(0o700)
                    elif kind == "symlink":
                        extra.symlink_to(target)
                    elif kind == "hardlink":
                        os.link(target, extra)
                with self.assertRaises(ValueError):
                    TF["mac_payload"](root)
                self.assertEqual(stat.S_IMODE(target.stat().st_mode), 0o600)

    def test_exact_native_slices(self):
        self.assertNotIn("-verify_arch", (IOS / "archive.sh").read_text())
        binary = Path("/example dir/console")
        for platform, output in [("ios", "arm64"), ("mac", "arm64 x86_64"), ("mac", "x86_64 arm64")]:
            with patch("subprocess.check_output", return_value=output + "\n") as lipo:
                ARC["verify_slices"](binary, platform, {})
                lipo.assert_called_once_with(["/usr/bin/lipo", "-archs", binary], text=True, env={})
        for platform, output in [("ios", ""), ("ios", "x86_64"), ("ios", "arm64 x86_64"),
                                 ("mac", "arm64"), ("mac", "x86_64"), ("mac", "arm64 arm64 x86_64"),
                                 ("mac", "arm64 x86_64 i386")]:
            with self.subTest(platform=platform, output=output), patch("subprocess.check_output", return_value=output):
                with self.assertRaises(ValueError):
                    ARC["verify_slices"](binary, platform, {})
        with patch("subprocess.check_output", side_effect=OSError), self.assertRaises(OSError):
            ARC["verify_slices"](binary, "mac", {})

    def test_native_welcome_is_offline_and_uses_local_art(self):
        photo = (ROOT / "mobile/welcome.jpg").read_bytes()
        self.assertTrue(photo.startswith(b"\xff\xd8\xff") and photo.endswith(b"\xff\xd9"))
        self.assertEqual(hashlib.sha256(photo).hexdigest(),
                         "91b2ab77fca2f78e6653925eee0d397b4e2259fa0a934b424f709c13b37e2687")
        ios = (IOS / "App/WelcomeView.swift").read_text()
        android = ROOT / "mobile/android/app"
        java = android / "src/main/java/eu/desalvo/multibackup/mobile"
        welcome = (java / "Welcome.java").read_text()
        self.assertIn("mobile/welcome.jpg", (IOS / "icons.swift").read_text())
        self.assertIn("../welcome.jpg", (android / "build.gradle").read_text())
        self.assertIn('Image("ServerRoom")', ios)
        self.assertIn("R.drawable.welcome", welcome)
        for screen in (ios, welcome):
            for control in ("Guida rapida", "Quick guide", "Informazioni", "About Multi Backup",
                            "Server address", "Indirizzo del server", "welcomeLanguage", "ScrollView"):
                self.assertIn(control, screen)
            for unsafe in ("URLSession", "loadUrl(", "loadRequest(", "HttpURLConnection", "AsyncImage(",
                           "startActivity(", "putString(SERVER", "addJavascriptInterface(", "http://"):
                self.assertNotIn(unsafe, screen)
        self.assertIn("canonicalOrigin(input)", (IOS / "App/MultiBackupApp.swift").read_text())
        self.assertIn("origin = normalizeOrigin(input)", (java / "MainActivity.java").read_text())
        self.assertIn("address.setSaveEnabled(false)", welcome)
        self.assertNotIn("@AppStorage(\"address", ios)

    def test_welcome_check_uses_clean_simulators(self):
        select = runpy.run_path(str(ROOT / "mobile/checks/welcome-ios.py"))["select"]
        key = "com.apple.CoreSimulator.SimRuntime.iOS-27-1"
        kind = "com.apple.CoreSimulator.SimDeviceType.iPhone-17"
        phone = dict(isAvailable=True, deviceTypeIdentifier=kind)
        self.assertEqual(select({key: [phone]}, "iPhone"), (kind, key))
        for devices, name in (({}, "iPhone"), ({key: [phone]}, "iPad"),
                              ({key: [dict(phone, isAvailable=False)]}, "iPhone"),
                              ({key.replace("27", "26"): [phone]}, "iPhone")):
            with self.assertRaises(RuntimeError):
                select(devices, name)
        flow = (ROOT / ".github/workflows/mobile-unsigned-preview.yml").read_text()
        self.assertIn("mobile/checks/welcome-ios.py", flow)
        self.assertIn("mobile/checks/welcome-android.sh", flow)
        self.assertNotIn("welcome-check", (ROOT / ".github/workflows/mobile-testflight.yml").read_text())

    def test_isolated_welcome_install_for_each_family(self):
        module = runpy.run_path(str(ROOT / "mobile/checks/welcome-ios.py"))
        capture = module["capture"]
        bundle = "eu.desalvo.multibackup.mobile"
        for product in ("iPhone", "iPad"):
            for timeout in (True, False):
                calls = []
                def fake(command, *args, **kwargs):
                    calls.append(command)
                    if command == "list":
                        return '{"devices":{}}'
                    if command == "create":
                        return "00000000-0000-0000-0000-000000000001"
                    if command == "install":
                        self.assertEqual(kwargs["timeout"], 420)
                        if timeout:
                            raise subprocess.TimeoutExpired(command, 420)
                    if command == "spawn":
                        return bundle
                    if command == "io":
                        args[-1].write_bytes(b"x" * 51000)
                with tempfile.TemporaryDirectory() as dest, patch("time.sleep"), patch.dict(
                        capture.__globals__, sim=fake, select=Mock(return_value=(product, "runtime"))):
                    if timeout:
                        with self.assertRaises(subprocess.TimeoutExpired):
                            capture(product, Path("app"), Path(dest))
                        self.assertNotIn("launch", calls)
                    else:
                        capture(product, Path("app"), Path(dest))
                        self.assertTrue((Path(dest) / (product + ".png")).is_file())
                    self.assertEqual(calls.count("create"), 1)
                    self.assertEqual(calls[-2:], ["shutdown", "delete"])
        flow = (ROOT / ".github/workflows/mobile-unsigned-preview.yml").read_text()
        self.assertIn("product: [iPhone, iPad]", flow)
        self.assertIn("fail-fast: false", flow.split("  apple-welcome:", 1)[1])
        self.assertIn("needs.ios-ipados-unsigned.outputs.simulator_sha", flow)

    def test_welcome_rejects_wrong_simulator_input(self):
        unpack = runpy.run_path(str(ROOT / "mobile/checks/welcome-ios.py"))["unpack"]
        with tempfile.TemporaryDirectory() as dest:
            root = Path(dest)
            (root / "SOURCE_SHA").write_text(SHA + "\n")
            name = root / "multi-backup-r218-ios-ipados-simulator.zip"
            info = dict(CFBundleIdentifier="eu.desalvo.multibackup.mobile", CFBundleExecutable="MultiBackupMobile",
                        CFBundleSupportedPlatforms=["iPhoneSimulator"], ITSAppUsesNonExemptEncryption=False)
            def make(props, extra="other", mode=stat.S_IFREG):
                with zipfile.ZipFile(name, "w") as archive:
                    for part, content in [("MultiBackupMobile", b"fixture"), ("Info.plist", plistlib.dumps(props)),
                                          ("Assets.car", b"assets"), (extra, b"fixture")]:
                        item = zipfile.ZipInfo("MultiBackupMobile.app/" + part)
                        item.external_attr = (mode if part == extra else stat.S_IFREG) << 16
                        archive.writestr(item, content)
                return hashlib.sha256(name.read_bytes()).hexdigest()
            digest = make(info)
            with self.assertRaises(ValueError):
                unpack(root, root, SHA, "0" * 64)
            with self.assertRaises(ValueError):
                unpack(root, root, "b" * 40, digest)
            app = unpack(root, root, SHA, digest)
            self.assertTrue((app / "MultiBackupMobile").stat().st_mode & 0o100)
            for bad in [(info, "../escape"), (info, "link", stat.S_IFLNK),
                        (dict(info, CFBundleSupportedPlatforms=["iPhoneOS"]),),
                        (dict(info, ITSAppUsesNonExemptEncryption=0),)]:
                with tempfile.TemporaryDirectory() as path, self.assertRaises(ValueError):
                    unpack(root, Path(path), SHA, make(*bad))

    def test_console_export_declarations_in_source(self):
        project = (IOS / "project.yml").read_text()
        for target, path in (("MultiBackupMobile", "App/Info.plist"), ("MultiBackupMac", "Mac/Info.plist")):
            with self.subTest(target=target):
                spec = project.split("  " + target + ":", 1)[1].split("    scheme:", 1)[0]
                self.assertIn("INFOPLIST_FILE: " + path, spec)
                info = plistlib.loads((IOS / path).read_bytes())
                self.assertIs(info.get("ITSAppUsesNonExemptEncryption"), False)
                self.assertNotIn("ITSEncryptionExportComplianceCode", info)

    def check_export_errors(self, root, platform, path, data):
        key = "ITSAppUsesNonExemptEncryption"
        missing = data.copy()
        del missing[key]
        invalid = [missing, dict(data, ITSEncryptionExportComplianceCode="stale")]
        invalid.extend({**data, key: value} for value in (True, 0, "NO", "false"))
        for props in invalid:
            with self.subTest(platform=platform, value=props.get(key)):
                path.write_bytes(plistlib.dumps(props, fmt=plistlib.FMT_BINARY))
                with self.assertRaisesRegex(ValueError, "console encryption"):
                    ARC["verify"](root, platform, "663.1")
        path.write_bytes(plistlib.dumps(data))

    @patch("subprocess.check_output", return_value="arm64\n")
    def test_check_archive_device_identity(self, lipo):
        with tempfile.TemporaryDirectory() as dest:
            root = Path(dest)
            app = root / "Products/Applications/MultiBackupMobile.app"
            app.mkdir(parents=True)
            data = dict(CFBundleIdentifier=ARC["BUNDLE"], CFBundleVersion="663.1",
                        CFBundleShortVersionString=ARC["VERSION"])
            (root / "Info.plist").write_bytes(plistlib.dumps(dict(ApplicationProperties=dict(
                data, ApplicationPath="Applications/" + app.name))))
            data.update(CFBundleExecutable="MultiBackupMobile", CFBundlePackageType="APPL",
                        CFBundleSupportedPlatforms=["iPhoneOS"], DTSDKName="iphoneos27.1", DTXcode="2710",
                        UIDeviceFamily=[1, 2], NSLocalNetworkUsageDescription="local",
                        ITSAppUsesNonExemptEncryption=False)
            (app / "PrivacyInfo.xcprivacy").write_bytes((IOS / "App/PrivacyInfo.xcprivacy").read_bytes())
            for file in ("Assets.car", "MultiBackupMobile"):
                (app / file).write_bytes(b"fixture")
            (app / "Info.plist").write_bytes(plistlib.dumps(data))
            ARC["verify"](root, "ios", "663.1")
            self.assertEqual(lipo.call_args.args[0][-1], app / "MultiBackupMobile")
            self.check_export_errors(root, "ios", app / "Info.plist", data)
            for override in [dict(CFBundleIdentifier="other"), dict(DTSDKName="iphoneos26.5"),
                             dict(UIDeviceFamily=[1]), dict(CFBundleVersion="662.1"), dict(DTXcode="2600")]:
                (app / "Info.plist").write_bytes(plistlib.dumps(dict(data, **override)))
                with self.assertRaises(ValueError):
                    ARC["verify"](root, "ios", "663.1")

    def test_internal_cloud_signing_only(self):
        self.assertEqual(plistlib.loads((IOS / "Mac/Console.entitlements").read_bytes()), ARC["ENTITLEMENTS"])
        auth = dict(APPLE_TEAM_ID="A" * 10, ASC_KEY_ID="B" * 10, ASC_ISSUER_ID="abcdabcd-abcd-abcd-abcd-abcdabcdabcd",
                    ASC_PRIVATE_KEY_BASE64=base64.b64encode(
                        b"-----BEGIN PRIVATE KEY-----\nZml4dHVyZQ==\n-----END PRIVATE KEY-----\n").decode())
        for field in auth:
            with self.assertRaises(ValueError):
                TF["credentials"]({**auth, field: ""})

        def failed_export(args, **kw):
            self.assertNotIn("ASC_PRIVATE_KEY_BASE64", kw["env"])
            self.assertNotIn("GH_TOKEN", kw["env"])
            key = args[args.index("-authenticationKeyPath") + 1]
            self.assertEqual(stat.S_IMODE(key.stat().st_mode), 0o600)
            plist = plistlib.loads(args[args.index("-exportOptionsPlist") + 1].read_bytes())
            self.assertIs(plist["testFlightInternalTestingOnly"], True)
            self.assertIs(plist["manageAppVersionAndBuildNumber"], False)
            self.assertEqual(plist["destination"], "upload")
            self.assertNotIn("archive", args)
            raise TimeoutError()

        with tempfile.TemporaryDirectory() as dest, patch.dict(os.environ, auth):
            with self.assertRaisesRegex(ValueError, "could not finish"):
                TF["upload"](Path("test.xcarchive"), Path(dest), TF["credentials"](auth), run=failed_export)
            self.assertFalse(list(Path(dest).glob("*.p8")))

    def test_masked_xcode_errors_and_private_key_cleanup(self):
        auth = ("A" * 10, "B" * 10, "issuer-fixture", b"key-fixture")
        raw = b"/private/user/secret.p8 name@example.org ITMS-90189 INSTALLER DISTRIBUTION"
        for timeout in (True, False):
            with tempfile.TemporaryDirectory() as dest:
                folder = Path(dest)

                def run(cmd, **kwargs):
                    self.assertEqual(kwargs["umask"], 0o022)
                    self.assertEqual(Path(kwargs["env"]["TMPDIR"]).parent, folder)
                    self.assertEqual(stat.S_IMODE(Path(kwargs["env"]["TMPDIR"]).stat().st_mode), 0o700)
                    if timeout:
                        raise subprocess.TimeoutExpired(cmd, 1200, output=raw)
                    return subprocess.CompletedProcess(cmd, 70, stdout=raw)

                with self.assertRaises(ValueError) as error:
                    TF["upload"](Path("mac.xcarchive"), folder, auth, run)
                self.assertFalse(list(folder.glob("*.p8")))
                if not timeout:
                    self.assertIn("(70). ITMS-90189 duplicate-build installer-signing", str(error.exception))
                self.assertNotRegex(str(error.exception), "fixture|private|secret|example|BBBB")
        self.assertEqual(TF["export_error"](b"secret 4017 ITMS-123456"), "unclassified")

    def test_shared_id_and_restricted_network(self):
        spec = (IOS / "project.yml").read_text()
        self.assertNotIn("bundleIdPrefix", spec)
        for scheme in ARC["PRODUCTS"].values():
            target = spec.split("  " + scheme + ":", 1)[1].split("    scheme:", 1)[0]
            self.assertIn("        PRODUCT_BUNDLE_IDENTIFIER: " + ARC["BUNDLE"], target)
        source = next((ROOT / "mobile/android/app/src").rglob("MainActivity.java")).read_text()
        self.assertIn("shouldInterceptRequest", source)
        self.assertIn("serverOrigin.equals(requestOrigin(request.getUrl()))", source)
        self.assertIn("target.getRawUserInfo() != null", source)
        self.assertIn("request.isForMainFrame() && request.hasGesture() && !request.isRedirect()", source)
        self.assertIn("setAcceptThirdPartyCookies(webView, false)", source)

    def test_codesign_environment_is_limited(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            app = root / "Products/Applications/MultiBackupMac.app"
            contents = app / "Contents"
            res = contents / "Resources"
            res.mkdir(parents=True)
            (contents / "MacOS").mkdir()
            (contents / "MacOS/MultiBackupMac").write_bytes(b"fixture")
            (res / "Assets.car").write_bytes(b"fixture")
            (res / "PrivacyInfo.xcprivacy").write_bytes((IOS / "App/PrivacyInfo.xcprivacy").read_bytes())
            common = dict(CFBundleIdentifier=ARC["BUNDLE"], CFBundleVersion="663.1",
                          CFBundleShortVersionString=ARC["VERSION"])
            (root / "Info.plist").write_bytes(plistlib.dumps(dict(ApplicationProperties=dict(
                common, ApplicationPath="Applications/" + app.name))))
            data = dict(common, CFBundleExecutable="MultiBackupMac", CFBundlePackageType="APPL",
                        CFBundleSupportedPlatforms=["MacOSX"], DTSDKName="macosx27.1", DTXcode="2710",
                        LSApplicationCategoryType="public.app-category.utilities", NSLocalNetworkUsageDescription="local",
                        ITSAppUsesNonExemptEncryption=False)
            (contents / "Info.plist").write_bytes(plistlib.dumps(data))
            with patch.dict(os.environ, GH_TOKEN="fixture", ASC_PRIVATE_KEY_BASE64="fixture"), \
                    patch("subprocess.run") as verify, patch("subprocess.check_output") as inspect:
                inspect.side_effect = ["x86_64 arm64", plistlib.dumps(ARC["ENTITLEMENTS"])]
                ARC["verify"](root, "mac", "663.1")
                first = inspect.call_args_list[0]
                self.assertEqual(first.args[0][-1], contents / "MacOS/MultiBackupMac")
                self.assertLessEqual(set(first.kwargs["env"]), {"PATH", "HOME", "LANG", "TMPDIR"})
                for call in (verify, inspect):
                    self.assertLessEqual(set(call.call_args.kwargs["env"]), {"PATH", "HOME", "LANG", "TMPDIR"})
                self.assertEqual(inspect.call_args.args[0],
                                 ["/usr/bin/codesign", "-d", "--entitlements", "-", "--xml", app])
                sandbox = "com.apple.security.app-sandbox"
                inspect.side_effect = ["arm64 x86_64", plistlib.dumps(ARC["ENTITLEMENTS"])] * 6
                self.check_export_errors(root, "mac", contents / "Info.plist", data)
                for bad in [b"", b"[Dict]\n[Key] com.apple.security.app-sandbox\n[Bool] true",
                            b"<plist><dict>", plistlib.dumps(ARC["ENTITLEMENTS"], fmt=plistlib.FMT_BINARY),
                            plistlib.dumps([sandbox]), plistlib.dumps({sandbox: True}),
                            plistlib.dumps({**ARC["ENTITLEMENTS"], sandbox: 1}),
                            plistlib.dumps({**ARC["ENTITLEMENTS"], sandbox: False}),
                            plistlib.dumps({**ARC["ENTITLEMENTS"], "com.apple.security.network.server": True})]:
                    inspect.side_effect = ["arm64 x86_64", bad]
                    with self.subTest(data=bad[:25]), self.assertRaises(ValueError):
                        ARC["verify"](root, "mac", "663.1")
                inspect.side_effect = ["arm64 x86_64", OSError("codesign unavailable")]
                with self.assertRaises(OSError):
                    ARC["verify"](root, "mac", "663.1")

    def test_isolated_ci_and_android(self):
        flow = (ROOT / ".github/workflows/mobile-testflight.yml").read_text()
        self.assertEqual(flow.count("secrets."), 1)
        self.assertNotIn("apple-signing", flow)
        self.assertNotIn("contents: write", flow)
        self.assertNotIn("pull_request", flow)
        self.assertIn("needs: plan", flow)
        self.assertIn("environment: apple-testflight", flow)
        self.assertNotIn("secrets.", flow.split("\n  internal:")[0])
        gradle = (ROOT / "mobile/android/app/build.gradle").read_text()
        self.assertIn("applicationIdSuffix '.preview'", gradle)
        self.assertIn("debuggable false", gradle)
        self.assertNotIn("signingConfig =", gradle.split("release {")[1])
        self.assertIn("icon-512.png", gradle)
        mobile = (ROOT / ".github/workflows/mobile-unsigned-preview.yml").read_text()
        for part in ("check-agid-security.py --require-complete", "assembleRelease :app:assemblePreview", "apksigner", "MultiBackup-Android-preview.apk",
                     "mobile/ios/icons.swift", "mobile/ios/archive.sh"):
            self.assertIn(part, mobile)
        self.assertNotIn("secrets.", mobile)


if __name__ == "__main__":
    unittest.main()
