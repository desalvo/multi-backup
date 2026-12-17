"""Fail-closed synthetic archive tests; no real executable fixture."""
import hashlib
import importlib.util
import io
from pathlib import Path
import tarfile
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location(
    "stage_age", Path(__file__).resolve().parents[1] / "scripts/ci/stage-age-hybrid-test.py")
stage_age = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(stage_age)

class StageAge(unittest.TestCase):
    def make_archive(self, path, entries):
        with tarfile.open(path, "w:gz") as tar:
            for name, kind in entries:
                member = tarfile.TarInfo(name)
                member.type = kind
                if kind == tarfile.REGTYPE:
                    content = b"synthetic test payload, not executable"
                    member.size = len(content)
                    tar.addfile(member, io.BytesIO(content))
                else:
                    member.linkname = "../outside"
                    tar.addfile(member)
        return path.stat().st_size, hashlib.sha256(path.read_bytes()).hexdigest()

    def test_extract_only_two_exact_regular_names(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source, out = root/"test.tar.gz", root/"private"
            size, digest = self.make_archive(source, [
                ("age/age", tarfile.REGTYPE), ("age/age-keygen", tarfile.REGTYPE),
                ("../../outside", tarfile.REGTYPE), ("age/ignored", tarfile.SYMTYPE)])
            stage_age.stage(source, out, size, digest)
            self.assertEqual({p.name for p in out.iterdir()}, {"age", "age-keygen"})
            self.assertFalse((root/"outside").exists())
            with self.assertRaises(FileExistsError):
                stage_age.stage(source, out, size, digest)

    def test_deny_bad_digest_or_size_before_creating_directory(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source, out = root/"test.tar.gz", root/"private"
            size, digest = self.make_archive(source, [("age/age", tarfile.REGTYPE)])
            for bad_size, bad_digest in [(size+1,digest),(size,"0"*64)]:
                with self.assertRaises(ValueError):
                    stage_age.stage(source,out,bad_size,bad_digest)
                self.assertFalse(out.exists())

    def test_deny_duplicate_symlink_and_missing_helper(self):
        for entries in [[("age/age",tarfile.REGTYPE),("age/age",tarfile.REGTYPE),
                         ("age/age-keygen",tarfile.REGTYPE)],
                        [("age/age",tarfile.SYMTYPE),("age/age-keygen",tarfile.REGTYPE)],
                        [("age/age",tarfile.REGTYPE)]]:
            with self.subTest(entries=entries), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                source, out = root/"test.tar.gz",root/"private"
                size,digest = self.make_archive(source,entries)
                with self.assertRaises(ValueError):
                    stage_age.stage(source,out,size,digest)
                self.assertFalse(out.exists())
                self.assertFalse((root/"outside").exists())

if __name__ == "__main__":
    unittest.main()
