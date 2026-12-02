"""Negative restore tests run as the ordinary CI user; no Cyrus daemon needed."""
import importlib.util
import io
from pathlib import Path
import tarfile
import tempfile
from types import SimpleNamespace
import unittest

SPEC = importlib.util.spec_from_file_location(
    "cyrus_cold", Path(__file__).resolve().parents[2] / "scripts/mail/cyrus-cold.py"
)
assert SPEC is not None and SPEC.loader is not None
cold = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(cold)


class ColdRestoreTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.root.chmod(0o700)
        self.archive = self.root / "archive.tar"
        self.dest = self.root / "new"

    def member(self, name, data=b"x", kind=tarfile.REGTYPE):
        info = tarfile.TarInfo(name)
        info.type = kind
        if kind == tarfile.REGTYPE:
            info.size = len(data)
        if kind == tarfile.SYMTYPE:
            info.linkname = "/etc/passwd"
        return info, io.BytesIO(data) if kind == tarfile.REGTYPE else None

    def write(self, extras=()):
        with tarfile.open(self.archive, "w") as tar:
            for info, stream in [
                self.member("state", kind=tarfile.DIRTYPE),
                self.member("spool", kind=tarfile.DIRTYPE),
                self.member("mailboxes.json", b"{}"),
                self.member("state/mailboxes.db", b"metadata"),
                self.member("spool/message", b"message"),
                *extras,
            ]:
                tar.addfile(info, stream)

    def restore(self, ceiling=1024):
        cold.restore(SimpleNamespace(archive=self.archive,
                                     destination=self.dest, max_bytes=ceiling))

    def test_create_only(self):
        self.write()
        self.restore()
        self.assertEqual((self.dest / "spool/message").read_bytes(), b"message")
        with self.assertRaises(FileExistsError):
            self.restore()
        self.assertEqual((self.dest / "spool/message").read_bytes(), b"message")

    def test_traversal_symlink_and_duplicate(self):
        for extra in (self.member("../escape"),
                      self.member("state/link", kind=tarfile.SYMTYPE),
                      self.member("spool/message", b"replacement"),
                      self.member("/absolute")):
            with self.subTest(member=extra[0].name):
                self.write([extra])
                with self.assertRaises(ValueError):
                    self.restore()
                self.assertFalse(self.dest.exists())
                self.assertFalse((self.root / "escape").exists())

    def test_byte_ceiling(self):
        self.write([self.member("spool/large", b"x" * 2048)])
        with self.assertRaises(ValueError):
            self.restore()
        self.assertFalse(self.dest.exists())


if __name__ == "__main__":
    unittest.main()
