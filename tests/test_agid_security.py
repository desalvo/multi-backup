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
        import subprocess,sys
        p=subprocess.run([sys.executable,"-O",str(ROOT/"scripts/ci/check-agid-security.py")],capture_output=True)
        self.assertEqual(p.returncode,0)
        if gate.validate(self.matrix,ROOT):
            p=subprocess.run([sys.executable,"-O",str(ROOT/"scripts/ci/check-agid-security.py"),"--require-complete"],capture_output=True)
            self.assertNotEqual(p.returncode,0)
