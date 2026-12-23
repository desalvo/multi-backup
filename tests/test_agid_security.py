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
