"""Prevent ambiguous selection when Actions lists several attempts in one run."""
from pathlib import Path
import runpy
import tempfile
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
trial = runpy.run_path(str(ROOT / "scripts/ci/attempt-artifacts.py"))
WF = ROOT / ".github/workflows"


class AttemptArtifacts(unittest.TestCase):
    def test_require_exact_attempt_and_complete_inventory(self):
        for group, names in trial["GROUPS"].items():
            with tempfile.TemporaryDirectory() as folder, self.subTest(group=group):
                root = Path(folder) / group
                root.mkdir()
                for name in names:
                    (root / ("try-12-" + name)).mkdir()
                original = set(root.iterdir())
                for attempt in ("0", "012", "1", "2", "11", "../", ""):
                    with self.assertRaises(ValueError):
                        trial["normalize"](root, attempt)
                    self.assertEqual(set(root.iterdir()), original)
                stale = root / ("try-1-" + next(iter(names)))
                stale.mkdir()
                with self.assertRaises(ValueError):
                    trial["normalize"](root, "12")
                stale.rmdir()
                missing = next(iter(original))
                missing.rmdir()
                with self.assertRaises(ValueError):
                    trial["normalize"](root, "12")
                missing.touch()
                with self.assertRaises(ValueError):
                    trial["normalize"](root, "12")
                missing.unlink()
                missing.mkdir()
                trial["normalize"](root, "12")
                self.assertEqual({p.name for p in root.iterdir()}, names)

    def test_upload_and_download_share_attempt_prefix(self):
        prefix = "try-${{ github.run_attempt }}-"
        flow = (WF / "rc-preflight-r218.yml").read_text()
        jobs = yaml.safe_load(flow)["jobs"]
        self.assertIs(jobs["native-installers"]["with"]["isolate_attempt"], True)
        self.assertEqual(flow.count("pattern: " + prefix + "rc217-*"), 2)
        self.assertEqual(flow.count("attempt-artifacts.py platform-assets"), 2)
        self.assertIn("attempt-artifacts.py receipts", flow)
        mac = (WF / "native-installers-r217.yml").read_text()
        self.assertEqual(mac.count("inputs.isolate_attempt && format('try-{0}-', github.run_attempt)"), 3)
        shards = (WF / "signed-candidate-packages.yml").read_text()
        self.assertIn("pattern: " + prefix + "candidate-package-*", shards)
        self.assertIn("name: " + prefix + "candidate-package-${{ matrix.arch }}", shards)
        win = (WF / "windows-unix.yml").read_text()
        self.assertEqual(win.count("name: " + prefix + "isolated-pg16-guest"), 2)
        producers = shards + win + (WF / "software-readiness-r168.yml").read_text()
        for name in trial["RECEIPTS"]:
            self.assertIn("name: " + prefix + name, producers)
        pattern = next(s["with"]["pattern"] for s in jobs["exact-source-gate"]["steps"]
                       if s.get("with", {}).get("path") == "receipts")
        self.assertTrue(pattern.startswith(prefix + "{") and pattern.endswith("}"))
        self.assertEqual(set(pattern[len(prefix)+1:-1].split(",")), trial["RECEIPTS"])
