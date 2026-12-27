"""Contract checks for the protected GitHub field workflow and the offline lab."""
import hashlib
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
CI = ROOT / "scripts" / "ci"
WF = ROOT / ".github" / "workflows"
CHECK = runpy.run_path(str(CI / "github-recovery-check.py"))
SOURCE = "mb-fixture/mb-field-source"


class GitHubRecoveryFieldTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()

    def test_owner_and_ids_must_be_explicit_and_unambiguous(self):
        fields = ["mb-fixture", "401", SOURCE, "511", "631", "1"]
        CHECK["validate"](*fields)
        for index, value in [(0, "other"), (1, "0"), (1, "01"), (2, "mb-fixture/ordinary"),
                             (2, SOURCE + "/../other"), (2, SOURCE + "\n"), (3, "-1"),
                             (3, str(2**53)), (4, "1:label"), (5, "")]:
            case = list(fields)
            case[index] = value
            with self.subTest(index=index, value=value), self.assertRaises(ValueError):
                CHECK["validate"](*case)
        for owner in ("desalvo", "Desalvo", "unsafe--lab", "-lab"):
            with self.subTest(owner=owner), self.assertRaises(ValueError):
                CHECK["validate"](owner, "401", owner + "/mb-field-source", "511", "631", "1")

    def snapshot(self):
        folder = self.root / "repositories" / SOURCE / "native-snapshots"
        folder.mkdir(parents=True, mode=0o700)
        item = folder / ("a" * 64 + ".tar.gz.age")
        item.write_bytes(os.urandom(96))
        digest = hashlib.sha256(item.read_bytes()).hexdigest()
        side = item.with_suffix(".age.sha256")
        side.write_text(f"{digest}  {item.name}\n")
        for path in (item, side):
            path.chmod(0o600)
        return item, side, digest

    @unittest.skipUnless(os.name == "posix", "Linux field script checks POSIX owner permissions")
    def test_pin_exact_encrypted_bytes_and_named_sidecar(self):
        item, side, digest = self.snapshot()
        self.assertEqual(CHECK["archive"](self.root, SOURCE), (item, digest))
        original = side.read_bytes()
        side.write_text(f"{digest}  other.tar.gz.age\n")
        with self.assertRaises(ValueError):
            CHECK["archive"](self.root, SOURCE)
        side.write_bytes(original)
        item.write_bytes(item.read_bytes() + b"x")
        with self.assertRaises(ValueError):
            CHECK["archive"](self.root, SOURCE)

    @unittest.skipUnless(os.name == "posix", "Linux field script checks POSIX owner permissions")
    def test_missing_multiple_linked_and_public_snapshots_are_denied(self):
        item, side, _ = self.snapshot()
        second = item.with_name("b" * 64 + ".tar.gz.age")
        second.touch()
        with self.assertRaises(ValueError):
            CHECK["archive"](self.root, SOURCE)
        second.unlink()
        item.chmod(0o640)
        with self.assertRaises(ValueError):
            CHECK["archive"](self.root, SOURCE)
        item.chmod(0o600)
        real = self.root / "side"
        side.rename(real)
        side.symlink_to(real)
        with self.assertRaises(ValueError):
            CHECK["archive"](self.root, SOURCE)
        item.unlink()
        with self.assertRaises(ValueError):
            CHECK["archive"](self.root, SOURCE)

    def test_remote_refs_must_be_the_same_set(self):
        original = self.root / "before"
        candidate = self.root / "after"
        branch = b"a" * 40 + b"\trefs/heads/main\n"
        tag = b"b" * 40 + b"\trefs/tags/example\n"
        pr = b"c" * 40 + b"\trefs/pull/42/head\n"
        original.write_bytes(branch + tag + pr)
        candidate.write_bytes(tag + branch)
        refs = CHECK["refs"]
        self.assertEqual(refs(original, source=True), refs(candidate))
        for bad in (branch + pr, branch + branch, tag, branch[:-2] + b" x\n", b"invalid"):
            candidate.write_bytes(bad)
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                refs(candidate)
        candidate.write_bytes(branch)
        self.assertNotEqual(refs(original, source=True), refs(candidate))

    def test_dispatch_only_and_isolated_automatic_test(self):
        field = (WF / "github-remote-recovery-field.yml").read_text()
        regular = (WF / "github-real-source-r207.yml").read_text()
        self.assertIn("workflow_dispatch:", field)
        self.assertNotIn("push:", field)
        self.assertNotIn("pull_request", field)
        self.assertIn("github.triggering_actor == 'desalvo'", field)
        self.assertIn("environment: multi-backup-github-recovery-field", field)
        self.assertIn("persist-credentials: false", field)
        self.assertIn("contents: read", field)
        self.assertNotIn("contents: write", field)
        self.assertIn("MULTI_BACKUP_GITHUB_RECOVERY_TEST_SOURCE_ID", field)
        for workflow in (field, regular):
            self.assertIn("--bin multi-backup-plugin-host", workflow)
            self.assertIn("cargo build --release --locked --manifest-path rust/Cargo.toml "
                          "-p multi-backup-plugin-github", workflow)
            self.assertIn("bash scripts/ci/github-recovery-isolated.sh", workflow)
        self.assertNotIn("--live", regular)
        for role in ("READ", "WRITE"):
            secret = "MULTI_BACKUP_GITHUB_RECOVERY_" + role + "_TOKEN"
            self.assertLess(field.index("github-recovery-isolated.sh"), field.index(secret))
            self.assertNotIn(secret, regular)

    @unittest.skipUnless(os.name == "posix", "Linux field workflow")
    def test_no_default_mode_no_ambient_authority(self):
        script = str(CI / "github-remote-recovery-field.sh")
        for args in ([], ["--live"], ["--offline"], ["--unknown"]):
            child = subprocess.run(["bash", script, *args], cwd=self.root, timeout=10,
                                   env={"PATH": "/usr/bin:/bin"}, capture_output=True)
            self.assertNotEqual(child.returncode, 0)
            self.assertIn(b"FAIL GitHub recovery trial", child.stderr)
        self.assertEqual(list(self.root.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
