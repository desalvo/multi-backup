import copy
import importlib.util
import json
from pathlib import Path
import unittest
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("agid_gate",ROOT/"scripts/ci/check-agid-security.py")
gate=importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)
class AgidSecurityTests(unittest.TestCase):
    def setUp(self):
        self.matrix=json.loads((ROOT/gate.MATRIX).read_text(encoding="utf-8"))
    def test_inventory_and_release_contract(self):
        if gate.validate(self.matrix,ROOT):
            with self.assertRaises(ValueError):
                gate.validate(self.matrix,ROOT,True)
        else:
            self.assertEqual(gate.validate(self.matrix,ROOT,True),[])
    def test_missing_duplicate_and_forged_review_fail(self):
        for kind in ("missing","duplicate","forged","disabled"):
            m=copy.deepcopy(self.matrix)
            if kind=="missing":m["controls"].pop()
            elif kind=="duplicate":m["controls"].append(copy.deepcopy(m["controls"][0]))
            elif kind=="forged":
                m["controls"][0]["status"]="verified"
                m["controls"][0]["review"]=None
            else:m["required_for_publication"]=False
            with self.subTest(kind=kind),self.assertRaises(ValueError):
                gate.validate(m,ROOT)
    def test_no_assert_bypass(self):
        import subprocess
        import sys
        p=subprocess.run([sys.executable,"-O",str(ROOT/"scripts/ci/check-agid-security.py")],capture_output=True)
        self.assertEqual(p.returncode,0)
        if gate.validate(self.matrix,ROOT):
            p=subprocess.run([sys.executable,"-O",str(ROOT/"scripts/ci/check-agid-security.py"),"--require-complete"],capture_output=True)
            self.assertNotEqual(p.returncode,0)

    def test_digest_binds_policy_and_executable_mode_not_review_fields(self):
        import subprocess
        import tempfile
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder)
            subprocess.run(["git","init","-q",str(root)],check=True)
            (root/"docs").mkdir()
            (root/"src.py").write_text("print(1)\n",encoding="utf-8")
            matrix=root/gate.MATRIX
            original=copy.deepcopy(self.matrix)
            matrix.write_text(json.dumps(original),encoding="utf-8")
            def stage():
                subprocess.run(["git","add","--all"],cwd=root,check=True)
            stage()
            first=gate.tracked_digest(root)
            modified=copy.deepcopy(original)
            modified["controls"][0]["review"]={"fixture":"review record only"}
            modified["controls"][0]["status"]="verified"
            matrix.write_text(json.dumps(modified),encoding="utf-8")
            stage()
            self.assertEqual(first,gate.tracked_digest(root))
            modified["controls"][0]["en"]="Changed requirement"
            matrix.write_text(json.dumps(modified),encoding="utf-8")
            stage()
            self.assertNotEqual(first,gate.tracked_digest(root))
            matrix.write_text(json.dumps(original),encoding="utf-8")
            stage()
            subprocess.run(["git","update-index","--chmod=+x","src.py"],cwd=root,check=True)
            self.assertNotEqual(first,gate.tracked_digest(root))


class StructuredReview(unittest.TestCase):
    def test_role_digest_decision_scope_and_annex(self):
        plan = json.loads((ROOT / "docs/AGID_AUTOMATION.json").read_bytes())
        c = dict(id="B-01", status="verified", existing_evidence_candidates=["tests/a.py"])
        r = dict(date="2026-12-27", source_sha256="b"*64, reviewer="review_b", rationale="Reviewed")
        decision = dict(verdict="APPROVE", rationale="Reviewed", scope="Input", evidence=["tests/a.py"],
                        sections=plan["controls"]["B-01"]["sections"])
        record = dict(schema=1, kind="internal_ai_review", reviewer="review_b", author="implementation",
                      external_attestation=False, source_sha256=r["source_sha256"], date=r["date"],
                      references={"B": plan["sources"]["B"]["sha256"]}, decisions={"B-01": decision})
        gate.validate_decision(c, r, record, plan)
        hold = dict(c, status="withheld")
        refused = dict(decision, verdict="WITHHOLD")
        with self.assertRaises(ValueError):
            gate.validate_decision(hold, r, dict(record, decisions={"B-01": refused}), plan)
        refused["required"] = "Repeat readback"
        gate.validate_decision(hold, r, dict(record, decisions={"B-01": refused}), plan)
        with self.assertRaises(ValueError):
            gate.validate_decision(c, r, dict(record, decisions={"B-01": refused}), plan)
        for key, value in (("reviewer", "review_a"), ("reviewer", "implementation"), ("date", "2024-12-12"),
                           ("external_attestation", True), ("source_sha256", "d"*64), ("references", {"B": 0})):
            with self.subTest(key=key), self.assertRaises(ValueError):
                gate.validate_decision(c, r, {**record, key: value}, plan)
        for key, value in (("scope",""), ("verdict","WITHHOLD"), ("evidence",["untracked"]),
                           ("sections",{}), ("rationale","other")):
            with self.subTest(key=key), self.assertRaises(ValueError):
                gate.validate_decision(c, r, dict(record, decisions={"B-01": {**decision, key: value}}), plan)
        with self.assertRaises(ValueError):
            json.loads('{"id": 1, "id": 2}', object_pairs_hook=gate.unique_pairs)

    def test_a03_requires_three_distinct_tracked_specialist_summaries(self):
        plan = json.loads((ROOT / "docs/AGID_AUTOMATION.json").read_bytes())
        row = plan["controls"]["A-03"]
        paths = list(row["specialist_reviews"].values())
        control = dict(id="A-03", status="verified", existing_evidence_candidates=paths)
        review = dict(date="2026-12-28", reviewer="review_a", source_sha256="b" * 64, rationale="Reviewed")
        decision = dict(verdict="APPROVE", scope="Lab", rationale="Reviewed", sections=row["sections"],
                        evidence=paths)
        record = dict(schema=1, kind="internal_ai_review", reviewer="review_a", author="implementation",
                      external_attestation=False, source_sha256=review["source_sha256"], date=review["date"],
                      references={"A": plan["sources"]["A"]["sha256"]}, decisions={"A-03": decision})
        gate.validate_decision(control, review, record, plan)
        for value in (None, {}, dict(row["specialist_reviews"], review_b=paths[0]),
                      dict(row["specialist_reviews"], review_c="docs/agid-evidence/other.md")):
            other = copy.deepcopy(plan)
            other["controls"]["A-03"]["specialist_reviews"] = value
            with self.assertRaises(ValueError):
                gate.validate_decision(control, review, record, other)
        for missing in paths:
            decision["evidence"] = [p for p in paths if p != missing]
            with self.assertRaises(ValueError):
                gate.validate_decision(control, review, record, plan)
