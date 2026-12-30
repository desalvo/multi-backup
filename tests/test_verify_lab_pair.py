"""Cross-workflow qualification is stricter than either individual matrix."""
import copy
import hashlib
import io
import json
from pathlib import Path
import runpy
import stat
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import yaml


ROOT = Path(__file__).resolve().parents[1]
PAIR = runpy.run_path(str(ROOT / "scripts/ci/verify-lab-pair.py"))
SOURCE = "1" * 40
FIRST, SECOND = ("411", "1"), ("412", "2")


def matrix(prefix):
    rows = []
    for i in range(180):
        # Counts only. Signed row validation is exercised in test_lab_production.
        row = dict(id=str(i // 2), arch=("x86_64", "aarch64")[i % 2],
                   signer_sha256=prefix + str(i % 12), module_sha256=str(i),
                   role_archives={str(k): {"denied": [1, 2, 3]} for k in range(3 + (i < 28))})
        if i < 70:
            row["versioned_lab"] = {"denied": [1, 2, 3, 4]}
            if i < 6:
                row["versioned_lab"].update(offline_r_out_sha256="digest")
                row["versioned_lab"]["denied"].append(5)
        rows.append(row)
    return rows


def archive(files):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as z:
        for name, value in files.items():
            z.writestr(name, value)
    return stream.getvalue()


def pin(data):
    return hashlib.sha256(data).hexdigest()


class Pair(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name).resolve()

    def test_match_by_target_and_reject_reuse_missing_results_or_different_modules(self):
        a, b = matrix("first"), matrix("second")
        self.assertEqual(PAIR["compare"](a, b[::-1])["pairs"], 70)
        for mutate in (
            lambda r: r.pop(),
            lambda r: r[1].update(arch=r[0]["arch"]),
            lambda r: r[0].update(module_sha256="different"),
            lambda r: r[0]["versioned_lab"]["denied"].pop(),
            lambda r: r[1].pop("versioned_lab"),
            lambda r: r[2]["versioned_lab"].pop("offline_r_out_sha256"),
            lambda r: r[3]["role_archives"].pop("0"),
            lambda r: r[4]["role_archives"]["1"]["denied"].pop(),
            lambda r: [p.update(signer_sha256="first0") for p in r if p["signer_sha256"] == "second0"],
        ):
            changed = copy.deepcopy(b)
            mutate(changed)
            with self.assertRaises(ValueError):
                PAIR["compare"](a, changed)

    def test_only_exact_members_and_trusted_bytes(self):
        path = self.root / "receipt.zip"
        link = zipfile.ZipInfo("file.json")
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        for files in ({"../file.json": b"x"}, {"file.json": b"x", "extra": b"x"},
                      {"file.json": b"x" * (PAIR["LIMIT"] + 1)}, {link: b"x"}, {"file.json": b""}):
            data = archive(files)
            path.write_bytes(data)
            with self.assertRaises(ValueError):
                PAIR["receipt"](path, pin(data), {"file.json"})
        self.assertEqual(list(self.root.iterdir()), [path])
        path.write_bytes(archive({"file.json": b"data"}))
        with self.assertRaises(ValueError):
            PAIR["receipt"](path, "0" * 64, {"file.json"})
        alias = self.root / "link"
        alias.symlink_to(path)
        with self.assertRaises(ValueError):
            PAIR["receipt"](alias, pin(path.read_bytes()), {"file.json"})

    def test_distinct_attempts_exact_set_and_production_identity(self):
        pins = {"integrated/" + PAIR["BUNDLE"]: "0" * 64}
        for side, attempt, groups in (("production", "1", PAIR["PRODUCTION"]),
                                      ("integrated", "2", PAIR["RC"]["RECEIPTS"])):
            (self.root / side).mkdir()
            for group, names in groups.items():
                key = f"{side}/try-{attempt}-{group}.zip"
                raw = archive({name: b"{}" for name in names})
                (self.root / key).write_bytes(raw)
                pins[key] = pin(raw)
        data = PAIR["inputs"](self.root, SOURCE, FIRST, SECOND, pins)
        self.assertEqual(len(data["integrated"]), 4)
        for prod, trial, mapping in ((FIRST, FIRST, pins), (FIRST, ("412", "1"), pins),
                                     (FIRST, SECOND, dict(pins, extra="a" * 64)),
                                     (("411", "01"), SECOND, pins), (FIRST, SECOND, {})):
            with self.assertRaises(ValueError):
                PAIR["inputs"](self.root, SOURCE, prod, trial, mapping)
        key = "production/try-1-production-module-lab.zip"
        altered = archive({PAIR["REPORT"]: b"{ }"})
        (self.root / key).write_bytes(altered)
        pins[key] = pin(altered)
        with self.assertRaisesRegex(ValueError, "different measurements"):
            PAIR["inputs"](self.root, SOURCE, FIRST, SECOND, pins)

    def test_mismatch_and_incomplete_control_review_fail_before_replay(self):
        with self.assertRaisesRegex(ValueError, "matching source"):
            PAIR["verify"](self.root, SOURCE, FIRST, SECOND, {})
        data = {"integrated": {"automated-control-evidence": {
            "index.json": json.dumps({"pending": ["A-01"]}).encode()}}, "production": {}}
        with patch.dict(PAIR["verify"].__globals__, inputs=lambda *args: data), \
                patch.object(subprocess, "check_output", side_effect=[SOURCE, SOURCE.encode(), b"", b""]), \
                patch.object(subprocess, "run"):
            with self.assertRaisesRegex(ValueError, "unresolved internal controls"):
                PAIR["verify"](self.root, SOURCE, FIRST, SECOND, {})

    def test_ubuntu_installation_has_bounded_download_and_stops_on_update_failure(self):
        workflow = yaml.safe_load((ROOT / ".github/workflows/native-installers-r217.yml").read_text())
        step = workflow["jobs"]["ubuntu-deb"]["steps"][1]
        self.assertEqual(step["timeout-minutes"], 12)
        for code in (0, 100):
            # Keep the real package manager outside this fixture.
            run = 'sudo() { echo "$*"; return ' + str(code) + '; }\n' + step["run"]
            result = subprocess.run(["bash", "-c", run], text=True, capture_output=True)
            self.assertEqual(result.returncode, code)
            commands = result.stdout.splitlines()
            self.assertEqual(len(commands), 1 if code else 2)
            self.assertIn("APT::Update::Error-Mode=any update", commands[0])
            for cmd in commands:
                self.assertIn("Acquire::Retries=3", cmd)
                self.assertIn("Acquire::https::Timeout=30", cmd)
                self.assertIn("Acquire::http::Timeout=30", cmd)
                self.assertNotIn("allow-unauthenticated", cmd)
            if code == 0:
                self.assertIn("install -y --no-install-recommends", commands[1])


if __name__ == "__main__":
    unittest.main()
