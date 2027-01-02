import tempfile
import unittest
import zipfile
from pathlib import Path
from verify import PACKAGE, check_alignment, check_bundle, check_manifest


class TestPlay(unittest.TestCase):
    def test_application(self):
        xml = f"""<manifest xmlns:android="http://schemas.android.com/apk/res/android"
          package="{PACKAGE}" android:versionCode="101">
          <uses-sdk android:minSdkVersion="26" android:targetSdkVersion="36"/>
          <uses-permission android:name="android.permission.INTERNET"/>
          <application android:allowBackup="false" android:usesCleartextTraffic="false"/>
        </manifest>"""
        check_manifest(xml.encode(), "101")
        for old, new in [(PACKAGE, PACKAGE+".preview"), ('"36"', '"35"'), ('"101"', '"100"'),
                         ("INTERNET", "REQUEST_INSTALL_PACKAGES"), ("false", "true"),
                         ("<application", '<application android:debuggable="true"'),
                         ("<application", '<uses-permission android:name="android.permission.CAMERA"/><application'),
                         ("<application", '<uses-permission-sdk-23 android:name="android.permission.READ_CONTACTS"/><application'),
                         ("<application", '<application android:networkSecurityConfig="@xml/custom"'),
                         ("</manifest>", "<application/></manifest>"),
                         ("</manifest>", "<uses-sdk/></manifest>"),
                         ("<manifest", "<!DOCTYPE a><manifest")]:
            with self.subTest(new=new), self.assertRaises(ValueError):
                check_manifest(xml.replace(old, new).encode(), "101")

    def test_bundle(self):
        with tempfile.TemporaryDirectory() as work:
            for name, value in [("", b""), ("base/dex/classes2.dex", b"GitHubUpdateManager"),
                                ("base/assets/private.pem", b"x"), ("base/assets/secret.p8", b"x"),
                                ("base/assets/weights.onnx", b"123"), ("META-INF/KEY.SF", b"x")]:
                path = Path(work) / "app.aab"
                with zipfile.ZipFile(path, "w") as archive:
                    for part in ["base/dex/classes.dex", "base/manifest/AndroidManifest.xml", "BundleConfig.pb"]:
                        archive.writestr(part, b"x")
                    if name:
                        archive.writestr(name, value)
                if name:
                    with self.assertRaises(ValueError):
                        check_bundle(path)
                else:
                    check_bundle(path)

    def test_alignment(self):
        check_alignment(" LOAD 0x0 0x4000\n LOAD 0x1 0x10000")
        for headers in ["", " LOAD 0x0 0x4000\n LOAD 0x1 0x1000"]:
            with self.assertRaises(ValueError):
                check_alignment(headers)
