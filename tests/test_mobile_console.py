"""Verify the reviewed Xcode schemes and reject invalid device archive identities."""
from pathlib import Path
import plistlib
import runpy
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
IOS = ROOT / "mobile/ios"
ARC = runpy.run_path(str(IOS / "archive.py"))


class Console(unittest.TestCase):
    def test_build_numbers(self):
        self.assertEqual(ARC["number"](15, 2), "677.2")
        for args in [(0, 1), (12, 100), (9338, 2)]:
            with self.assertRaises(ValueError):
                ARC["number"](*args)

    def test_check_archive_device_identity(self):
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
                        UIDeviceFamily=[1, 2], NSLocalNetworkUsageDescription="local")
            (app / "PrivacyInfo.xcprivacy").write_bytes((IOS / "App/PrivacyInfo.xcprivacy").read_bytes())
            for file in ("Assets.car", "MultiBackupMobile"):
                (app / file).write_bytes(b"fixture")
            (app / "Info.plist").write_bytes(plistlib.dumps(data))
            ARC["verify"](root, "ios", "663.1")
            for override in [dict(CFBundleIdentifier="other"), dict(DTSDKName="iphoneos26.5"),
                             dict(UIDeviceFamily=[1]), dict(CFBundleVersion="662.1"), dict(DTXcode="2600")]:
                (app / "Info.plist").write_bytes(plistlib.dumps(dict(data, **override)))
                with self.assertRaises(ValueError):
                    ARC["verify"](root, "ios", "663.1")

    def test_shared_id_and_restricted_network(self):
        self.assertEqual(plistlib.loads((IOS / "Mac/Console.entitlements").read_bytes()), ARC["ENTITLEMENTS"])
        spec = (IOS / "project.yml").read_text()
        self.assertNotIn("bundleIdPrefix", spec)
        for scheme in ARC["PRODUCTS"].values():
            target = spec.split("  " + scheme + ":", 1)[1].split("    scheme:", 1)[0]
            self.assertIn("        PRODUCT_BUNDLE_IDENTIFIER: " + ARC["BUNDLE"], target)
        flow = (ROOT / ".github/workflows/mobile-unsigned-preview.yml").read_text()
        self.assertIn("xcrun swift mobile/ios/icons.swift", flow)
        self.assertIn("bash mobile/ios/archive.sh", flow)
        self.assertNotIn("environment:", flow)
        self.assertNotIn("secrets.", flow)


if __name__ == "__main__":
    unittest.main()
