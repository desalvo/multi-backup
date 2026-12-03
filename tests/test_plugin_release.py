"""Exercise the actual OpenSSL signing path with disposable keys."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/plugin_release.py"
PUBLISH = SCRIPT.with_name("publish_plugin_release.py")
BUNDLE = SCRIPT.with_name("build_plugin_bundle.py")


class PluginReleaseTests(unittest.TestCase):
    def invoke(self, *args, ok=True):
        result = subprocess.run([sys.executable, str(SCRIPT), *map(str, args)],
                                capture_output=True, text=True)
        if ok:
            self.assertEqual(result.returncode, 0, result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0)
        return result

    def test_signed_package_catalog_and_tamper(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            key = folder / "private.pem"
            subprocess.run(["openssl", "genpkey", "-algorithm", "ED25519", "-out", str(key)], check=True)
            key.chmod(0o600)
            binary = folder / "fixture"
            binary.write_bytes(b"fixture bytes; never execute")
            out = folder / "out"
            self.invoke("package", "--id", "ci-lifecycle", "--version", "0.1.1",
                        "--core-min", "0.1.0", "--core-max-exclusive", "0.2.0",
                        "--os", "linux", "--arch", "x86_64", "--channel", "stable",
                        "--roles", "b-in", "r-out", "--key", key, "--binary", binary, "--output", out)
            descriptor, = out.glob("*.release.json")
            release = json.loads(descriptor.read_bytes())
            blob = out / ("mbp-" + release["package_sha256"] + ".json")
            self.assertEqual(hashlib.sha256(blob.read_bytes()).hexdigest(), release["package_sha256"])
            feed = out / "catalog.json"
            self.invoke("catalog", "--key", key, "--sequence", "1", "--output", feed, descriptor)
            public = folder / "pub.raw"
            der = subprocess.run(["openssl", "pkey", "-in", str(key), "-pubout", "-outform", "DER"],
                                 check=True, stdout=subprocess.PIPE).stdout
            public.write_bytes(der[-32:])
            subprocess.run([sys.executable, str(PUBLISH), "--catalog", str(feed),
                            "--catalog-public", str(public), "--packages", str(out)], check=True)
            bundle = folder / "bundle"
            subprocess.run([sys.executable, str(BUNDLE), "--catalog", str(feed),
                            "--catalog-public", str(public), "--packages", str(out),
                            "--os", "linux", "--arch", "x86_64", "--channel", "stable",
                            "--output", str(bundle)], check=True)
            self.assertEqual((bundle / blob.name).read_bytes(), blob.read_bytes())
            self.assertEqual((bundle / "catalog.json").read_bytes(), feed.read_bytes())
            self.assertFalse((bundle / "policy.json").exists())
            payload = json.loads(json.loads(feed.read_bytes())["payload"])
            self.assertEqual(payload["sequence"], 1)
            self.assertEqual(payload["releases"], [release])
            self.invoke("catalog", "--key", key, "--sequence", "2", "--output", feed, descriptor, ok=False)
            self.invoke("catalog", "--key", key, "--sequence", "2", "--output", out / "duplicate.json",
                        descriptor, descriptor, ok=False)
            blob.write_bytes(blob.read_bytes() + b"x")
            self.invoke("catalog", "--key", key, "--sequence", "2", "--output", out / "bad.json", descriptor, ok=False)
            self.assertFalse((out / "bad.json").exists())


if __name__ == "__main__":
    unittest.main()
