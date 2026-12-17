import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "candidate", ROOT / "scripts/ci/build-age-helper-deb-candidate.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


@unittest.skipUnless(sys.platform == "linux", "Linux-only candidate packager")
class AgeCandidate(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.archive = self.root / "archive"
        self.proof = self.root / "proof"
        self.archive.write_bytes(b"fixture archive")
        self.proof.write_bytes(b"fixture proof")
        self.arch = "amd64"
        self.pins = (self.archive.stat().st_size, hashlib.sha256(self.archive.read_bytes()).hexdigest())
        self.proofs = (self.proof.stat().st_size, hashlib.sha256(self.proof.read_bytes()).hexdigest())
        self.verifier = self.root / "sigsum-verify"
        self.verifier.touch()

    def test_pinned_input_rejects_wrong_size_digest_and_symlink(self):
        dest = self.root / "copy"
        m.copy_pinned(self.archive, dest, *self.pins)
        self.assertEqual(dest.read_bytes(), self.archive.read_bytes())
        with self.assertRaises((ValueError, OSError)):
            m.copy_pinned(self.archive, self.root / "wrong-size", self.pins[0]+1, self.pins[1])
        with self.assertRaises((ValueError, OSError)):
            m.copy_pinned(self.archive, self.root / "wrong-digest", self.pins[0], "0"*64)
        link = self.root / "symlink"
        link.symlink_to(self.archive)
        with self.assertRaises((ValueError, OSError)):
            m.copy_pinned(link, self.root / "redirect", *self.pins)

    def test_verifier_provenance_exact_module_and_command(self):
        expected = ("sigsum-verify: go1.27.4\n"
                    "\tpath\tsigsum.org/sigsum-go/cmd/sigsum-verify\n"
                    "\tmod\tsigsum.org/sigsum-go\tv0.13.1\th1:example\n")
        with patch.object(m.subprocess, "check_output", return_value=expected):
            self.assertEqual(m.verifier_receipt(self.verifier)["version"], "v0.13.1")
        for bad in (expected.replace("v0.13.1", "v0.14.1"),
                    expected.replace("cmd/sigsum-verify", "cmd/other"),
                    expected.replace("h1:example", "(devel)")):
            with patch.object(m.subprocess, "check_output", return_value=bad):
                with self.assertRaises(ValueError):
                    m.verifier_receipt(self.verifier)

    def test_bad_proof_never_extracts_or_executes(self):
        work = self.root / "work"
        work.mkdir()
        with patch.dict(m.STAGE.PINS, {self.arch: self.pins}), \
                patch.dict(m.PROOFS, {self.arch: self.proofs}), \
                patch.object(m, "verifier_receipt", return_value={"mock": True}), \
                patch.object(m.subprocess, "run", side_effect=subprocess.CalledProcessError(1, ["sigsum-verify"])) as verify, \
                patch.object(m.STAGE, "stage") as stage:
            with self.assertRaises(subprocess.CalledProcessError):
                m.verify_stage(self.arch, self.archive, self.proof, self.verifier, work)
            args = verify.call_args.args[0]
            self.assertEqual(args[0], str(self.verifier))
            self.assertIn(m.POLICY, args)
            self.assertTrue(verify.call_args.kwargs["check"])
            stage.assert_not_called()

    def test_wrong_pinned_proof_never_invokes_verifier(self):
        work = self.root / "work"
        work.mkdir()
        with patch.dict(m.STAGE.PINS, {self.arch: self.pins}), \
                patch.dict(m.PROOFS, {self.arch: (self.proofs[0], "0"*64)}), \
                patch.object(m, "verifier_receipt") as receipt, \
                patch.object(m.STAGE, "stage") as stage:
            with self.assertRaises(ValueError):
                m.verify_stage(self.arch, self.archive, self.proof, self.verifier, work)
            receipt.assert_not_called()
            stage.assert_not_called()

    def test_verify_then_extract_then_probe(self):
        work = self.root / "work"
        work.mkdir()
        events = []
        def verify(*args, **kwargs):
            events.append("verify")
        def stage(*args):
            events.append("extract")
            dest = args[1]
            dest.mkdir()
            for name in ("age", "age-keygen"):
                (dest / name).write_bytes(name.encode())
        def probe(*args, **kwargs):
            events.append("probe")
            return "v1.4.0\n"
        with patch.dict(m.STAGE.PINS, {self.arch: self.pins}), \
                patch.dict(m.PROOFS, {self.arch: self.proofs}), \
                patch.object(m, "verifier_receipt", return_value={"mock": True}), \
                patch.object(m.subprocess, "run", side_effect=verify), \
                patch.object(m.STAGE, "stage", side_effect=stage), \
                patch.object(m.subprocess, "check_output", side_effect=probe):
            _, receipt = m.verify_stage(self.arch, self.archive, self.proof, self.verifier, work)
        self.assertEqual(events, ["verify", "extract", "probe", "probe"])
        self.assertEqual(set(receipt["helpers"]), {"age", "age-keygen"})
        self.assertEqual(receipt["scope"], "verified upstream bytes; unsigned local candidate package")

    @unittest.skipUnless(shutil.which("dpkg") and shutil.which("dpkg-deb"), "requires Debian packaging tools")
    def test_real_deb_layout_byte_identity_and_no_system_binary(self):
        arch = subprocess.check_output(["dpkg", "--print-architecture"], text=True).strip()
        helpers = self.root / "helpers"
        helpers.mkdir()
        hashes = {}
        for name in ("age", "age-keygen"):
            data = ("mock fixture " + name).encode()
            (helpers / name).write_bytes(data)
            hashes[name] = hashlib.sha256(data).hexdigest()
        pkg = self.root / "fixture.deb"
        receipt = {"helpers": hashes, "scope": "mock fixture only"}
        m.package(arch, helpers, receipt, self.root / "package", pkg)
        self.assertTrue(pkg.is_file())
        self.assertEqual(subprocess.check_output(
            ["dpkg-deb", "--field", str(pkg), "Package"], text=True).strip(), m.PKG_NAME)
        extracted = self.root / "extracted"
        self.assertFalse((extracted / "usr/bin").exists())
        self.assertEqual(json.loads((extracted / m.RECEIPT).read_text()), receipt)
        self.assertEqual((extracted / m.RECEIPT).stat().st_mode & 0o777, 0o644)
        self.assertFalse((extracted / m.DOC / "provenance.json").exists())
        self.assertEqual(subprocess.check_output(
            ["dpkg-deb", "--field", str(pkg), "Version"], text=True).strip(), "1.4.0~candidate2")
        for folder in (m.RECEIPT.parent, m.PRIVATE):
            self.assertEqual((extracted / folder).stat().st_mode & 0o777, 0o755)
        for name in hashes:
            p = extracted / m.PRIVATE / name
            self.assertEqual(hashlib.sha256(p.read_bytes()).hexdigest(), hashes[name])
            self.assertEqual(p.stat().st_mode & 0o777, 0o755)
        # Regression: altered helper cannot create a later candidate.
        (helpers / "age").write_bytes(b"changed")
        with self.assertRaises(ValueError):
            m.package(arch, helpers, receipt, self.root / "another", self.root / "other.deb")
        self.assertFalse((self.root / "other.deb").exists())


if __name__ == "__main__":
    unittest.main()
