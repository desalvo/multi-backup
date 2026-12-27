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

    def test_scoped_ai_decision_expires_on_source_change(self):
        import datetime
        import hashlib
        root = self.root
        plan = dict(controls={"B-01": {"sections": {"5.1": 13}}}, sources={"B": {"sha256": "1"*64}})
        (root / "docs/AGID_AUTOMATION.json").write_text(json.dumps(plan))
        self.git("add", "docs/AGID_AUTOMATION.json")
        self.record()
        today = datetime.date.today().isoformat()
        digest = index.gate.tracked_digest(root)
        row = dict(verdict="APPROVE", scope="Fixture", rationale="Synthetic only",
                   sections={"5.1": 13}, evidence=["source.txt"])
        record = dict(schema=1, kind="internal_ai_review", reviewer="review_b", author="implementation",
                      external_attestation=False, source_sha256=digest, date=today,
                      references={"B": "1"*64}, decisions={"B-01": row})
        name = "docs/agid-evidence/fixture.json"
        path = root / name
        path.parent.mkdir()
        path.write_text(json.dumps(record))
        c = next(v for v in self.matrix["controls"] if v["id"] == "B-01")
        c["status"] = "verified"
        c["review"] = dict(date=today, record=name, record_sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                           reviewer="review_b", rationale=row["rationale"], source_sha256=digest)
        self.git("add", name)
        self.record()
        result = index.review_index(root, self.sha)
        self.assertNotIn("B-01", result["pending"])
        self.assertEqual(len(result["pending"]), 17)
        self.data.write_text("changed")
        self.git("add", "source.txt")
        self.record()
        self.assertIn("B-01", index.review_index(root, self.sha)["pending"])
        path.write_text(json.dumps({**record, "author": "review_b"}))
        self.git("add", name)
        self.record()
        with self.assertRaises(ValueError):
            index.review_index(root, self.sha)
