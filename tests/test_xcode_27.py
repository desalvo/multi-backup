"""Check a runner mismatch before compiling an Apple target."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / ".github/scripts/check-xcode-27.sh"


@unittest.skipUnless(os.name == "posix" and shutil.which("bash"), "Needs a POSIX shell")
class XcodeRunner(unittest.TestCase):
    def test_architecture_toolchain_and_every_sdk(self):
        with tempfile.TemporaryDirectory() as work:
            for name, body in {
                "uname": 'echo "$CPU"',
                "xcodebuild": 'echo "Xcode $XC"; echo "Build version example"',
                "xcrun": 'test "$1" = --sdk && test "$3" = --show-sdk-version || exit 2\n'
                         'if [ "$2" = iphonesimulator ]; then echo "$SIM"; else echo "$SDK"; fi',
            }.items():
                command = Path(work) / name
                command.write_text("#!/bin/sh\n" + body + "\n")
                command.chmod(0o700)
            base = dict(PATH=work + os.pathsep + os.environ["PATH"], CPU="arm64", XC="27.2", SDK="27", SIM="27.1")

            def guard(*sdks, **changes):
                return subprocess.run(["bash", str(SCRIPT), *sdks], env={**base, **changes},
                                      capture_output=True, check=False).returncode

            platforms = ("macosx", "iphoneos", "iphonesimulator")
            self.assertEqual(guard(*platforms), 0)
            for args in ({"CPU": "x86_64"}, {"XC": "26.4"}, {"XC": "270"}, {"XC": "27 beta"},
                         {"SDK": "26"}, {"SIM": "26.2"}, {"SIM": "27x"}):
                self.assertNotEqual(guard(*platforms, **args), 0)
            self.assertNotEqual(guard(), 0)
            self.assertNotEqual(guard("unknown"), 0)


class BranchIsolation(unittest.TestCase):
    def test_preview_has_no_production_access(self):
        flows = ROOT / ".github/workflows"
        preview = (flows / "xcode-27-preview.yml").read_text()
        self.assertIn("branches: ['ci/xcode-27']", preview)
        self.assertIn("fetch-depth: 2", preview)
        for token in ("secrets.", "environment:", "contents: write", "apple-package.py sign", "upload-artifact"):
            self.assertNotIn(token, preview)
        for required in ("runner: xcode-27, arch: arm64", "runner: macos-15-intel, arch: x86_64",
                         "apple-package.py stage agent", "apple-package.py stage desktop", "apple-lab.py"):
            self.assertIn(required, preview)
        apple = (flows / "apple-signing.yml").read_text()
        self.assertNotIn("ci/xcode-27", apple)
        mobile = (flows / "mobile-unsigned-preview.yml").read_text()
        for required in ("macosx iphoneos iphonesimulator", "runs-on: xcode-27", "CODE_SIGNING_ALLOWED=NO",
                         "iphoneos27", "iphonesimulator27"):
            self.assertIn(required, mobile)
        self.assertNotIn("secrets.", mobile)


if __name__ == "__main__":
    unittest.main()
