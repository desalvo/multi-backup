import importlib.util
from pathlib import Path
import unittest

spec=importlib.util.spec_from_file_location("probe",Path(__file__).resolve().parents[1]/"scripts/ci/probe-eframe-migration.py")
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)

BASE='''[target.'cfg(windows)'.dependencies]
eframe = { version = "0.30", default-features = false, features = ["wgpu","glow","default_fonts"] }
[target.'cfg(not(windows))'.dependencies]
eframe = { version = "0.30", default-features = false, features = ["glow","default_fonts","x11","wayland"] }
'''
def lock(*packages):
    return "".join(f'[[package]]\nname = "{n}"\nversion = "{v}"\n' for n,v in packages)

class EframeMigrationProbe(unittest.TestCase):
    def test_exact_two_feature_preserving_changes(self):
        new=m.prepare(BASE)
        self.assertEqual(new,BASE.replace('"0.30"','"='+m.CANDIDATE+'"'))
    def test_changed_or_extra_baseline_is_denied(self):
        for changed in (BASE.replace("0.30","0.31"),BASE.replace("false","true"),
                        BASE+'\n[dependencies]\neframe = { version = "0.30", default-features = false }\n'):
            with self.assertRaises(ValueError):m.prepare(changed)
    def test_lock_requires_exact_and_no_original_blockers(self):
        with self.assertRaises(ValueError):m.inspect(lock(("eframe","0.30.0")))
        with self.assertRaises(ValueError):m.inspect(lock(("eframe",m.CANDIDATE),("eframe","0.30.0")))
        present=m.inspect(lock(("eframe",m.CANDIDATE),("paste","1.0.15"),("ttf-parser","0.25.1")))
        self.assertFalse(present["original_blockers_removed"])
        self.assertEqual(present["remaining_original_blockers"],["paste","ttf-parser"])
        clean=m.inspect(lock(("eframe",m.CANDIDATE),("skrifa","1.0.0")))
        self.assertTrue(clean["original_blockers_removed"])
if __name__=="__main__":
    unittest.main()
