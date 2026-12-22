"""Use an isolated Git history, never a production review or scanner report."""
import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

SOURCE = Path(__file__).resolve().parents[1] / "scripts/ci/agid-review-index.py"
SPEC = importlib.util.spec_from_file_location("review_index", SOURCE)
index = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(index)


class ReviewIndex(unittest.TestCase):
    def git(self, *args):
        return subprocess.check_output(["git", "-c", "user.name=CI", "-c",
                                        "user.email=ci@example.invalid", "-c", "commit.gpgsign=false",
                                        *args], cwd=self.root).decode().strip()

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.git("init", "-q")
        self.path = self.root / index.gate.MATRIX
        self.path.parent.mkdir()
        self.data = self.root / "source.txt"
        self.data.write_text("synthetic-content-must-not-leak")
        self.matrix = {"schema": 1, "required_for_publication": True, "controls": [
            {"id": cid, "annex": cid[0], "en": "Example", "it": "Esempio",
             "status": "pending_review", "existing_evidence_candidates": ["source.txt"]}
            for cid in index.gate.REQUIRED]}
        self.git("add", "source.txt")
        self.record()

    def record(self):
        self.path.write_text(json.dumps(self.matrix))
        self.git("add", index.gate.MATRIX)
        self.git("commit", "-qm", "Synthetic review input")
        self.sha = self.git("rev-parse", "HEAD")

    def test_exact_blob_and_gate_digest_no_input_content(self):
        result = index.review_index(self.root, self.sha)
        self.assertEqual(result["blobs"], {"source.txt": self.git("rev-parse", "HEAD:source.txt")})
        self.assertEqual(result["pending"], sorted(index.gate.REQUIRED))
        self.assertEqual(result["source_sha256"], index.gate.tracked_digest(self.root))
        self.assertNotIn("synthetic-content", json.dumps(result))
        self.assertNotIn("approved", result)

    def test_wrong_commit_and_dirty_tree_or_index(self):
        with self.assertRaises(ValueError):
            index.review_index(self.root, "0" * 40)
        self.data.write_text("modified")
        with self.assertRaises(subprocess.CalledProcessError):
            index.review_index(self.root, self.sha)
        self.git("add", "source.txt")
        with self.assertRaises(subprocess.CalledProcessError):
            index.review_index(self.root, self.sha)

    def test_untracked_candidate_and_duplicate_rejected(self):
        (self.root / "untracked").write_text("private")
        for name in ("untracked", "source.txt"):
            self.matrix["controls"][0]["existing_evidence_candidates"] = ["source.txt", name]
            self.record()
            with self.assertRaises(ValueError):
                index.review_index(self.root, self.sha)
