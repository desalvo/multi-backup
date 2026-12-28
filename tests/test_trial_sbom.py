"""Supply-chain and two-architecture checks use disposable, non-production data."""
from copy import deepcopy
from pathlib import Path
import runpy
import unittest

ROOT = Path(__file__).resolve().parents[1]
SB = runpy.run_path(str(ROOT / "scripts/ci/trial-sbom.py"))
OBS = SB["components"]


class SupplyChain(unittest.TestCase):
    def test_locked_crates_and_wheel_substitution(self):
        pin = SB["read"](SB["ARCHIVES"])
        locks = SB["ledger"]["script"]("locked-component-inventory")["inventory"](ROOT)
        wheels = {"wheels": deepcopy(pin["python"])}
        SB["verify_archives"](locks, wheels, pin)
        self.assertEqual(len(pin["rust"]), 555)
        self.assertEqual(len(pin["python"]), 16)
        for group in ("rust", "python"):
            other = deepcopy(pin)
            next(iter(other[group].values()))["sha256"] = "0" * 64
            with self.assertRaises(ValueError):
                SB["verify_archives"](locks, wheels, other)

    def test_four_installed_programs_match_reference_observations(self):
        proof = SB["read"](ROOT / "docs/reviews/r635-supply-chain.json")
        self.assertEqual(len(proof["assets"]), 7)
        self.assertEqual(proof["run_attempt"], "2")
        self.assertFalse(proof["release_authorized"])
        self.assertEqual(set(OBS["GUI"]), set(proof["platforms"]))
        for platform, row in proof["platforms"].items():
            v = OBS["expected_observations"](platform)
            self.assertEqual(v, row["observations"])
            self.assertEqual(len(v["fonts"]), 3)
            self.assertEqual(len(v["helpers"]), 0 if platform == "ubuntu-amd64" else 4)
            self.assertTrue(set(v["helpers"]).union({v["gui"]}) <= row["files"].keys())

    def test_embedded_substitution_and_duplicate_magic(self):
        b = b"abc123"
        name = "ubuntu-amd64"
        cfg = {"fonts": {"font": dict(prefix="616263", bytes=6, sha256=OBS["digest"](b))},
               "helpers": {name: {}}}
        def verify(raw):
            return OBS["inspect"]({OBS["GUI"][name]: raw}, name, cfg)
        self.assertEqual(verify(b)["fonts"]["font"], OBS["digest"](b))
        for bad in (b + b, b[:-1], b"abc321", b""):
            with self.assertRaises(ValueError):
                verify(bad)

    def test_malformed_and_duplicate_go_records(self):
        prefix = b"\xff Go buildinf:\x08\x02" + bytes(16)
        frame = bytes.fromhex("3077af0c9274080241e1c107e6d618e6")
        frame += b"path\texample.org/a\nmod\texample.org/a\tv1.0.0\t\n"
        frame += bytes.fromhex("f932433186182072008242104116d8f2")
        record = prefix + b"\x08go1.27.0" + bytes([len(frame)]) + frame
        self.assertEqual(OBS["go_info"](record)["modules"][0][1], "example.org/a")
        for bad in (prefix, prefix + b"\xff" * 8, record[:-1], record + record, b"0" + record,
                    record.replace(b"example.org/a", b"../secret.txt")):
            with self.assertRaises(ValueError):
                OBS["go_info"](bad)

    def test_notices_and_locked_workflow_order(self):
        for name in ("package-rust-macos-preview.sh", "package-rust-windows-preview.ps1",
                     "ci/package-ubuntu24-r217.sh"):
            self.assertIn(OBS["NOTICE"], (ROOT / "scripts" / name).read_text())
        workflow = (ROOT / ".github/workflows/rc-preflight-r218.yml").read_text()
        self.assertLess(workflow.index("qualification-ledger.py"), workflow.index("trial-sbom.py"))
        self.assertLess(workflow.index("trial-sbom.py"), workflow.index("path: qualified-rc/"))

    def test_identities_unique_per_signing_shard(self):
        names = ["a", "b", "c", "d"]
        rows = []
        for a, arch in enumerate(("aarch64", "x86_64")):
            for i, n in enumerate(names):
                key = str(1 + 2 * a + i % 2) * 64
                rows.append(dict(arch=arch, id=n, signer_sha256=key, restored_routing={"signer_sha256": key}))
        self.assertEqual(SB["cohort"](rows, names, 2), 4)
        for bad in (rows[:-1], rows + [rows[1]], list(reversed(rows))[1:]):
            with self.assertRaises(ValueError):
                SB["cohort"](bad, names, 2)
        for subset in ([0], [0, 2]):
            bad = deepcopy(rows)
            for i in subset:
                bad[i]["signer_sha256"] = bad[i]["restored_routing"]["signer_sha256"] = "3" * 64
            with self.assertRaises(ValueError):
                SB["cohort"](bad, names, 2)
        bad = deepcopy(rows)
        bad[0]["restored_routing"]["signer_sha256"] = "0" * 64
        with self.assertRaises(ValueError):
            SB["cohort"](bad, names, 2)

    def test_component_list_does_not_conflate_inputs_with_installed_files(self):
        bom = SB["build"]({"source_commit": "a" * 40}, {"rust": {}, "python": {}},
                          {}, {}, {"providers": []}, {"assets": [{"name": "a", "sha256": "1" * 64}]}, {})
        self.assertEqual(bom["components"][0]["group"], "trial-package")
        self.assertEqual(bom["bomFormat"], "CycloneDX")
        with self.assertRaises(ValueError):
            SB["build"]({"source_commit": "a" * 40}, {"rust": {}, "python": {}},
                        {}, {}, {"providers": []}, {"assets": [{"name": "a", "sha256": "invalid"}]}, {})
