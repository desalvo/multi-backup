"""The isolated signed libvirt helper must reject DTDs in any XML encoding."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HELPER = Path(__file__).resolve().parents[1] / "rust/plugins/libvirt/src/inspect.py"
VALID = """<domain type="qemu"><name>fixture</name><uuid>12345678-1234-1234-1234-123456789abc</uuid><memory unit="KiB">262144</memory><vcpu>1</vcpu><os><type arch="x86_64">hvm</type></os><devices><disk type="file" device="disk"><driver type="qcow2"/><source file="/fixture/disk.qcow2"/><target bus="virtio"/></disk></devices></domain>"""


class LibvirtXmlSecurity(unittest.TestCase):
    def execute(self, payload, *flags):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "domain.xml"
            path.write_bytes(payload)
            return subprocess.run(
                [sys.executable, "-I", *flags, str(HELPER), str(path)],
                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=5, check=False,
            )

    def test_valid_document(self):
        import json
        result = self.execute(VALID.encode())
        self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))
        self.assertEqual(json.loads(result.stdout)["vcpu"], 1)

    def test_dtd_and_entity_forbidden_utf8_and_utf16(self):
        for prefix in ("<!DOCTYPE domain []>", '<!DOCTYPE domain [<!ENTITY x "fixture">]>'):
            for encoding in ("utf-8", "utf-16"):
                with self.subTest(prefix=prefix, encoding=encoding):
                    result = self.execute((prefix + VALID).encode(encoding))
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(result.stdout)

    def test_optimization_cannot_remove_validation(self):
        result = self.execute(VALID.encode(), "-O")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(result.stdout)

    def test_size_and_unsupported_device(self):
        for payload in ((VALID + " " * 65536).encode(),
                        VALID.replace("</devices>", "<interface/></devices>").encode()):
            result = self.execute(payload)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse(result.stdout)


if __name__ == "__main__":
    unittest.main()
