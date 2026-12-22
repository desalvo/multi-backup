"""Git fixtures for the preflight only. Never invoke the private scanner."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

CHECK = Path(__file__).resolve().parents[1] / "scripts/ci/check-review-history.sh"


@unittest.skipUnless(os.name == "posix" and shutil.which("bash"), "Bash preflight")
class History(unittest.TestCase):
    def git(self, *args):
        return subprocess.check_output(["git", "-c", "user.name=CI", "-c",
                                        "user.email=ci@example.invalid", "-c", "commit.gpgsign=false",
                                        *args], cwd=self.repo).decode().strip()

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.repo = self.root / "source"
        self.repo.mkdir()
        self.git("init", "-q")
        for text in ("one", "two"):
            (self.repo / "file").write_text(text)
            self.git("add", "file")
            self.git("commit", "-qm", "Synthetic input")

    def preflight(self, directory, accepted=False):
        result = subprocess.run(["bash", str(CHECK)], cwd=directory, capture_output=True, timeout=15)
        self.assertEqual(result.returncode, 0 if accepted else 2)
        self.assertFalse(result.stdout)
        self.assertNotIn(str(directory).encode(), result.stderr)

    def test_complete_and_shallow(self):
        self.preflight(self.repo, True)
        shallow = self.root / "short"
        self.git("clone", "--quiet", "--depth=1", self.repo.as_uri(), str(shallow))
        self.preflight(shallow)

    def test_missing_older_object(self):
        blob = self.git("rev-parse", "HEAD~1:file")
        (self.repo / ".git/objects" / blob[:2] / blob[2:]).unlink()
        self.preflight(self.repo)

    def test_partial_and_linked(self):
        linked = self.root / "linked"
        self.git("worktree", "add", "--quiet", "--detach", str(linked))
        self.preflight(linked)
        self.git("config", "remote.origin.promisor", "true")
        self.preflight(self.repo)

    def test_alternate_or_replaced_history(self):
        shared = self.root / "shared"
        self.git("clone", "--quiet", "--shared", str(self.repo), str(shared))
        self.preflight(shared)
        self.git("replace", "HEAD", "HEAD~1")
        self.preflight(self.repo)
