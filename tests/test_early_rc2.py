import base64
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[1]
EARLY = ROOT / "scripts/early"
A = runpy.run_path(str(EARLY / "assemble.py"))
C = runpy.run_path(str(EARLY / "catalog.py"))
U = runpy.run_path(str(EARLY / "mb-early.py"))
P = runpy.run_path(str(EARLY / "pillow_rc.py"))


class Early(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    @patch.dict(os.environ, GITHUB_RUN_ID="10000")
    def test_exact_run_selection(self):
        repo = {"full_name": A["PROJECT"]}
        rows = [dict(id=i, repository=repo, head_repository=repo, path=f".github/workflows/{name}.yml",
                     event="push", head_sha="a"*40, head_branch=A["BRANCH"], status="completed",
                     conclusion="success") for i, name in enumerate(sorted(A["REQUIRED"]), 1)]
        self.assertEqual(len(A["select"](rows, "a"*40)), 7)
        self.assertIsNone(A["select"](rows[1:], "a"*40))
        delegated = dict(rows[0], path=".github/workflows/signed-candidate-packages.yml",
                         id=900, conclusion="skipped")
        self.assertEqual(len(A["select"](rows+[delegated], "a"*40)), 7)
        self.assertIsNone(A["select"](rows[1:]+[delegated], "a"*40))
        self.assertIsNone(A["select"](rows+[dict(delegated, conclusion="failure")], "a"*40))
        self.assertIsNone(A["select"](rows+[dict(delegated, path="unknown.yml")], "a"*40))
        self.assertIsNone(A["select"](rows[1:]+[dict(rows[0], conclusion="failure")], "a"*40))
        for key, value in [("head_sha", "b"*40), ("event", "pull_request"), ("head_branch", "main"),
                           ("head_repository", {"full_name": "other/repo"})]:
            with self.assertRaises(ValueError):
                A["select"]([dict(rows[0], **{key: value})], "a"*40)
        with self.assertRaises(ValueError):
            A["select"](rows + rows, "a"*40)

    def test_retry_attempt_must_be_complete(self):
        self.assertEqual(A["choose"](["try-1-a", "try-1-b", "try-2-a"], ["a", "b"]), "1")
        with self.assertRaises(ValueError):
            A["choose"](["try-1-a", "try-2-b"], ["a", "b"])

    def test_traversal_and_bad_types(self):
        for i, name in enumerate(("../bad", "/bad", "sub/file", "a;cmd", ".env")):
            path = self.root / str(i)
            with zipfile.ZipFile(path, "w") as z:
                z.writestr(name, b"data")
            with self.assertRaises(ValueError):
                A["unpack"](path, self.root / "z", ".*")
        for kind in (tarfile.SYMTYPE, tarfile.LNKTYPE, tarfile.REGTYPE):
            archive = self.root / "x.tar.gz"
            with tarfile.open(archive, "w:gz") as t:
                info = tarfile.TarInfo("../bad" if kind == tarfile.REGTYPE else "file")
                info.type = kind
                t.addfile(info)
            with self.assertRaises(ValueError):
                U["extract"](archive, self.root)
        with tarfile.open(archive, "w:gz") as t:
            info = tarfile.TarInfo("./repodata/repomd.xml")
            info.size = 3
            t.addfile(info, io.BytesIO(b"abc"))
        U["extract"](archive, self.root)
        self.assertEqual((self.root / "repodata/repomd.xml").read_bytes(), b"abc")

    def test_signing_requires_exact_elf_digest_arch_and_roles(self):
        key = self.root/"key.pem"
        subprocess.run(["openssl", "genpkey", "-algorithm", "ED25519", "-out", key], check=True)
        pub = C["public"](key)
        raw = b"\x7fELF\x02\x01" + bytes(10) + b"\x03\x00\x3e\x00"
        binding = dict(roles=["b-in"], sha256=hashlib.sha256(raw).hexdigest())
        def make(data=raw, meta=binding, arch="x86_64"):
            return C["pack"](key, arch, "ad", meta, data, C["sha"](pub))
        bundle, release = make()
        self.assertEqual(release["channel"], "early-release")
        self.assertEqual(release["package_sha256"], C["sha"](bundle))
        package = json.loads(bundle)
        for k in ("manifest", "signature"):
            (self.root/k).write_bytes(base64.b64decode(package[k], validate=True))
        subprocess.run(["openssl", "pkeyutl", "-verify", "-inkey", key, "-rawin", "-in",
                        self.root/"manifest", "-sigfile", self.root/"signature"], check=True)
        for args in [dict(data=raw+b"x"), dict(arch="aarch64"), dict(meta=dict(binding,roles=["admin"])),
                     dict(meta=dict(binding,roles=["b-in", "b-in"]))]:
            with self.assertRaises(ValueError):
                make(**args)

    def test_rolling_repo_and_rollback(self):
        for n in ("1", "3"):
            (self.root/n).mkdir()
        with patch.dict(U["point"].__globals__, ROOT=self.root):
            U["point"]("current", "1")
            U["point"]("previous", "1")
            U["point"]("current", "3")
            self.assertEqual(os.readlink(self.root/"current"), "3")
            with self.assertRaises(ValueError):
                U["point"]("current", "2")
            self.assertEqual(os.readlink(self.root/"current"), "3")
            U["point"]("current", os.readlink(self.root/"previous"))
            self.assertEqual(os.readlink(self.root/"current"), "1")
        self.assertEqual(len(U["TARGETS"]), 11)

    def test_resume_interrupted_activation(self):
        for n in ("1", "3"):
            (self.root/n).mkdir()
        (self.root/"current").symlink_to("1")
        (self.root/"current.new").symlink_to("3")
        (self.root/"pending").write_text("3")
        (self.root/"floor").write_text("3")
        def save(path, content):
            if str(path).startswith("/etc/"):
                path = self.root/"config"
            U["atomic_text"](path, content)
        activate = U["activate"]
        with patch.dict(activate.__globals__, ROOT=self.root, atomic_text=save, verify=lambda *a: 2):
            with self.assertRaises(ValueError):
                activate("pin","debian-13-amd64",False)
            self.assertEqual(os.readlink(self.root/"current"),"1")
        with patch.dict(activate.__globals__, ROOT=self.root, atomic_text=save, verify=lambda *a: 3):
            with self.assertRaises(ValueError):
                activate("pin","debian-13-amd64",True)
            activate("pin","debian-13-amd64",False)
            self.assertEqual(os.readlink(self.root/"current"),"3")
            self.assertEqual(os.readlink(self.root/"previous"),"1")
            self.assertFalse((self.root/"pending").exists())
            self.assertIn("signed-by=", (self.root/"config").read_text())

    def test_pillow_is_offline_and_pinned(self):
        pins = json.loads(P["PINS"].read_bytes())
        self.assertEqual(len({r["zip"] for r in pins.values()}), 9)
        for k, row in pins.items():
            self.assertRegex(row["url"], r"^https://files[.]pythonhosted[.]org/packages/.+pillow-13[.]0[.]0-")
            with patch.object(subprocess, "check_output", return_value=b"changed"), self.assertRaises(ValueError):
                P["bundle"](k, self.root)
        self.assertFalse((self.root/P["NAME"]).exists())

    def test_mount_names_and_isolated_approvals(self):
        fixture = (ROOT / "scripts/ci/mounted-family-roundtrip.sh").read_text()
        self.assertRegex(fixture, r"server_write b-out archive-[a-z-]+[.]age ")
        self.assertRegex(fixture, r"server_write r-out restored-[a-z-]+[.]bin ")
        admin = (EARLY / "admin-lab.sh").read_text()
        self.assertIn('["b-out-isolated","r-out-isolated"]', admin)
        self.assertIn('"$roles" "$approval"', admin)
        self.assertIn("status=403", admin)
        self.assertIn("$local_only == 4", admin)

    def test_publication_boundaries(self):
        flow = (ROOT/".github/workflows/early-rc2.yml").read_text()
        self.assertEqual(flow.count("contents: write"), 1)
        self.assertIn("github.event.before ==", flow)
        self.assertIn("github.actor == 'desalvo'", flow)
        self.assertIn("needs: [reconcile, image]", flow)
        self.assertNotIn("secrets.", flow.split("  sign:\n")[0])
        release = (EARLY/"publish.sh").read_text()
        self.assertIn("force=false",release)
        self.assertIn("--prerelease",release)
        self.assertNotIn("--clobber",release)
        self.assertNotIn(":latest",release)
        self.assertNotIn(":stable",release)
