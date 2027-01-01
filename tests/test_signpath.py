"""The offline stage cannot request a signature or import a certificate."""
from copy import deepcopy
from pathlib import Path
import runpy
import struct
import tempfile
import unittest
from unittest.mock import patch
from defusedxml import ElementTree
import yaml

ROOT = Path(__file__).resolve().parents[1]
SP = runpy.run_path(str(ROOT / "scripts/ci/signpath.py"))
FLOW = ROOT / ".github/workflows/signpath-windows.yml"
PS = (ROOT / "scripts/ci/signpath.ps1").read_text("utf8")
NS = "{http://signpath.io/artifact-configuration/v1}"


def fixture(magic, signed):
    pe = bytearray(512)
    pe[:2] = b"MZ"
    struct.pack_into("<I", pe, 60, 128)
    pe[128:132] = b"PE\0\0"
    struct.pack_into("<H", pe, 148, 240)
    struct.pack_into("<H", pe, 152, magic)
    base = 152 + (96 if magic == 0x10b else 112)
    struct.pack_into("<I", pe, base - 4, 16)
    if signed:
        struct.pack_into("<I", pe, 216, 456)
        struct.pack_into("<II", pe, base+32, 512, 16)
        pe.extend(struct.pack("<IHH8s", 16, 512, 2, b"example!"))
    return bytes(pe)


class Signing(unittest.TestCase):
    def test_exact_signing_sets_and_version(self):
        for batch, members in (("apps", SP["APPS"]), ("setup", SP["SETUPS"])):
            tree = ElementTree.parse(ROOT / f"packaging/signpath/{batch}.xml").getroot()
            self.assertEqual(tree.tag, NS+"artifact-configuration")
            self.assertEqual([x.tag for x in tree], [NS+"parameters", NS+"zip-file"])
            self.assertEqual(tree[0][0].attrib, {"name":"version", "required":"true"})
            self.assertEqual({x.attrib["path"] for x in tree[1]}, members)
            self.assertEqual(len(tree[1]), len(members))
            for row in tree[1]:
                self.assertEqual(row.tag, NS+"pe-file")
                self.assertEqual(row.attrib, {"path":row.attrib["path"], "product-name":"Multi Backup",
                                               "product-version":"${version}"})
                self.assertEqual([x.tag for x in row], [NS+"authenticode-sign"])
        self.assertEqual(len(SP["APPS"] | SP["SETUPS"]), 7)
        for part in ("native","agent"):
            source = (ROOT / f"packaging/windows/rust-{part}-preview.iss").read_text("utf8")
            self.assertIn("VersionInfoProductName=Multi Backup", source)
            self.assertIn("VersionInfoProductTextVersion=0.1.0.658", source)
            self.assertIn("SignedUninstallerDir={#MB_EXTERNAL}", source)
            self.assertIn("InfoBeforeFile=", source)
        self.assertIn("PRODUCTVERSION 0,1,0,658", (ROOT / "packaging/windows/product.rc").read_text())

    def test_both_builds_run_windows_version_regressions(self):
        jobs = yaml.safe_load(FLOW.read_text("utf8"))["jobs"]
        for job in ("lab", "prepare"):
            script = jobs[job]["steps"][1]["run"]
            self.assertLess(script.index("./tests/signpath-version.ps1"), script.index("package-rust-windows-preview"))
        verifier = (ROOT / "scripts/ci/windows-version.ps1").read_text("utf8")
        self.assertIn("if (!(Test-ProductMetadata $info))", verifier)
        self.assertIn("Assert-Product $Path", PS)
        self.assertIn("Assert-Product $file.FullName", PS)

    def test_exact_pe32_and_pe32plus_binding(self):
        for fmt in (0x10b, 0x20b):
            before, after = fixture(fmt, False), fixture(fmt, True)
            self.assertEqual(SP["image"](before, False), SP["image"](after, True))
            for corrupted, signed in [(before, True), (after, False), (after[:-1], True),
                                      (after+b"x", True), (after[:512]+bytes(16), True),
                                      (fixture(0,False),False), (b"MZ", True)]:
                with self.assertRaises(ValueError):
                    SP["image"](corrupted, signed)

    def test_reject_replacement_missing_or_extra_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            src, dst = Path(tmp)/"orig", Path(tmp)/"result"
            src.mkdir()
            dst.mkdir()
            names = SP["SETUPS"]
            for name in names:
                (src/name).write_bytes(fixture(0x10b,False))
                (dst/name).write_bytes(fixture(0x10b,True))
            SP["compare"](src,dst,names)
            extra = dst/"gh.exe"
            extra.write_bytes(b"data")
            with self.assertRaises(ValueError):
                SP["compare"](src,dst,names)
            extra.unlink()
            image = dst/"agent-setup.exe"
            raw = bytearray(image.read_bytes())
            image.unlink()
            with self.assertRaises(ValueError):
                SP["compare"](src,dst,names)
            raw[420] ^= 1
            image.write_bytes(raw)
            with self.assertRaises(ValueError):
                SP["compare"](src,dst,names)

    def test_dependency_changes_after_return_are_blocked(self):
        source = {"bytes":3, "sha256":SP["digest"](b"raw")}
        data = {"desktop":{"MultiBackupRust.exe":source,"bin/multi-backup-native.exe":source},
                "agent":{"multi-backup-agent.exe":source}, "helper":"pinned"}
        match = SP["reconcile"]
        with patch.dict(match.__globals__, {"read":lambda p: b"raw"}):
            match(deepcopy(data), data)
            with self.assertRaises(ValueError):
                match(deepcopy(data), dict(data, helper="modified"))

    def test_inventory_and_agent_match_reviewed_pins(self):
        declarations = SP["rust_licenses"]()
        self.assertGreater(len(declarations), 400)
        self.assertTrue(all(declarations.values()))
        agent = (ROOT / "scripts/package-rust-agent-windows.ps1").read_text()
        self.assertNotIn("choco install", agent)
        self.assertIn("windows-helpers.py agent", agent)
        self.assertIn("LICENSE.age", agent)
        self.assertIn("windows-helpers.py verify", (ROOT / "scripts/package-rust-windows-preview.ps1").read_text())

    def test_manual_provenance_and_credential_isolation(self):
        workflow = yaml.safe_load(FLOW.read_text("utf8"))
        self.assertEqual(workflow["permissions"], {"contents":"read","actions":"read"})
        self.assertEqual(set(workflow[True]), {"push","workflow_dispatch"})
        jobs = workflow["jobs"]
        self.assertIn("github.event_name == 'push'", jobs["lab"]["if"])
        self.assertIn("Phase Lab", str(jobs["lab"]))
        pre = jobs["preflight"]
        for flag in ("workflow_dispatch", "github.ref_protected", "github.actor == 'desalvo'",
                     "SIGNPATH_INNO_APPROVED", "SIGNPATH_REVIEWED_SHA", "SIGNPATH_FOUNDATION_ENABLED"):
            self.assertIn(flag, pre["if"])
        for gate in ('check_run "$PROD" ci', 'check_run "$CANDIDATE" rc-qualification',
                     'check_run "$LAB" signpath-windows', ".head_sha==$sha", 'MB-58 lab wheel blocked'):
            self.assertIn(gate, pre["steps"][-1]["run"])
        prev = "preflight"
        for key in ("prepare","sign-apps","package","sign-setup","verify"):
            self.assertEqual(jobs[key]["needs"], prev)
            prev = key
        for key, job in jobs.items():
            self.assertIn(job["runs-on"], ("windows-2025","ubuntu-24.04"))
            for step in job["steps"]:
                if "uses" in step:
                    self.assertRegex(step["uses"], "@[0-9a-f]{40}$")
            if key not in ("sign-apps","sign-setup"):
                self.assertNotIn("secrets.",str(job))
                continue
            self.assertEqual(job["environment"], "windows-production-signing")
            self.assertNotIn("actions/checkout",str(job))
            self.assertFalse(any("run" in step for step in job["steps"]))
            self.assertIn("workflow_dispatch",job["if"])
            self.assertEqual(len(job["steps"]),2)
            step = job["steps"][0]
            self.assertTrue(step["uses"].startswith("SignPath/github-action-submit-signing-request@"))
            self.assertEqual(step["with"]["api-token"],"${{ secrets.SIGNPATH_API_TOKEN }}")
            self.assertIn("outputs.input", step["with"]["github-artifact-id"])
            self.assertTrue(step["with"]["wait-for-completion"])
            self.assertIn('version: "0.1.0.658"',step["with"]["parameters"])

    def test_no_public_trust_fallback(self):
        for term in ("GetCertHashString('SHA256')", "TimeStamperCertificate", "SignPath Foundation",
                     "verify /pa /all", "HashMismatch", "unins000.exe", "-DeleteKey", "NonExportable",
                     "Sign", "Confirm-Exchange apps", "Confirm-Exchange setup", "Uninstall failed"):
            self.assertIn(term, PS)
        self.assertNotIn("Export-PfxCertificate",PS)
        self.assertNotIn("SIGNPATH_API_TOKEN",PS)
        self.assertNotIn("Import-Certificate",PS.split("    Lab {")[0])
        self.assertIn("STABLE BLOCKED", (ROOT/".github/workflows/build-rust-release.yml").read_text())

    def test_public_policy_and_consent(self):
        for name in ("README.md","README.IT.md","docs/EARLY_RC3.md","docs/RELEASE_CHANNELS.md"):
            self.assertIn("Code signing policy",(ROOT/name).read_text("utf8"))
        self.assertIn("PRIVACY.md",(ROOT/"CODE_SIGNING.md").read_text("utf8"))
        self.assertIn("GitHub",(ROOT/"PRIVACY.md").read_text("utf8"))
        self.assertIn("strip_legacy_consent", (ROOT/"rust-desktop/src/main.rs").read_text("utf8"))
