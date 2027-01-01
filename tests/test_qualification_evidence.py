"""Verify the offline evidence contract separately from the service gate."""
import hashlib
import json
from pathlib import Path
import runpy
import shutil
import ssl
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/qualification"
E = runpy.run_path(str(SCRIPT / "evidence.py"))
LAB = E["LAB"]
CYCLE = "a0" * 16


def sha(value):
    return hashlib.sha256(value.encode()).hexdigest()


class Operations(unittest.TestCase):
    def setUp(self):
        self.stock = {p: sha(p) for p in E["ROLES"]}
        self.models = {p: sha(p + "-model") for p in E["ADAPTED"]}
        self.records = {}
        for provider, roles in E["ROLES"].items():
            rows = []
            for role in roles:
                model = E["modeled"](provider, role)
                stock = self.stock[provider]
                cli = role.endswith("-out") and provider in {"icloud", "afs"}
                rows.append(dict(provider=provider, role=role, route="isolated" if cli else "admin",
                                 receipt=sha(provider + "/" + role), original=stock, successes=1, refusals=3,
                                 module=self.models[provider] if model else stock, boundary_refusals=int(model)))
                rows[-1]["observation"] = LAB["binding"](CYCLE, rows[-1])
            self.records[provider] = dict(cycle=CYCLE, rows=rows)

    def verify(self):
        return E["evaluate"](self.records, CYCLE, self.stock, self.models)

    @unittest.skipUnless(shutil.which("openssl") and ssl.OPENSSL_VERSION_INFO >= (3, 0), "needs OpenSSL 3")
    def test_disposable_tls_chain_supports_strict_clients(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            LAB["tls_identity"](folder, ["api.example.invalid"])
            self.assertFalse((folder / "ca.key").exists())
            for host, ok in [("api.example.invalid", True), ("other.example.invalid", False)]:
                result = subprocess.run(["openssl", "verify", "-x509_strict", "-purpose", "sslserver",
                                         "-CAfile", "ca.crt", "-verify_hostname", host, "local.crt"],
                                        cwd=folder, capture_output=True, timeout=15)
                self.assertEqual(result.returncode == 0, ok)

    def test_cannot_splice_one_observation_from_another_cycle(self):
        record = self.records["pbs"]["rows"][0]
        record.pop("observation")
        record["observation"] = LAB["binding"]("ff" * 16, record)
        with self.assertRaisesRegex(ValueError, "checksum"):
            self.verify()

    def test_scoped_counts_and_no_publication(self):
        out = self.verify()
        self.assertEqual(len(out["roles"]), 118)
        self.assertEqual((out["providers"], out["admin"], out["isolated"]), (35, 114, 4))
        self.assertEqual((out["stock"], out["modeled"]), (87, 31))
        self.assertFalse(out["production_qualified"] or out["release_authorized"] or out["service_promotions"])
        self.assertEqual(E["ROLES"]["github"], ["r-out"])
        self.assertEqual(E["ROLES"]["pbs"], ["r-out"])
        self.assertFalse(E["modeled"]("fc", "r-out"))

    def test_wrong_cycle_and_missing_or_extra_role(self):
        self.records["github"]["cycle"] = "df" * 16
        with self.assertRaises(ValueError):
            self.verify()
        self.records["github"]["cycle"] = CYCLE
        self.records["github"]["rows"].append(self.records["pbs"]["rows"][0])
        with self.assertRaises(ValueError):
            self.verify()
        del self.records["github"]
        with self.assertRaises(ValueError):
            self.verify()

    def test_duplicate_or_invented_receipts_and_unexpected_properties(self):
        for delta in [{"receipt": self.records["github"]["rows"][0]["receipt"]},
                      {"receipt": "text"}, {"successes": True}, {"successes": 2}, {"refusals": 0},
                      {"refusals": True}, {"production_qualified": True}, {"credentials": "redacted"},
                      {"provider": "fc"}, {"module": sha("fc")}, {"original": sha("fc")},
                      {"boundary_refusals": 1}]:
            with self.subTest(delta=delta):
                row = self.records["pbs"]["rows"][0]
                changed = row | delta
                changed.pop("observation")
                changed["observation"] = LAB["binding"](CYCLE, changed)
                self.records["pbs"]["rows"][0] = changed
                with self.assertRaises(ValueError):
                    self.verify()
                self.records["pbs"]["rows"][0] = row

    def test_native_must_reject_models_and_server_must_deny_isolated_writes(self):
        row = self.records["afs"]["rows"][1]
        for key, wrong in [("route", "admin"), ("module", self.stock["afs"]), ("boundary_refusals", 0)]:
            with self.subTest(key=key):
                changed = row | {key: wrong}
                changed.pop("observation")
                changed["observation"] = LAB["binding"](CYCLE, changed)
                self.records["afs"]["rows"][1] = changed
                with self.assertRaises(ValueError):
                    self.verify()
        self.records["afs"]["rows"][1] = row
        self.models["afs"] = self.stock["afs"]
        with self.assertRaises(ValueError):
            self.verify()

    def test_duplicate_json_and_symlink_are_not_observations(self):
        with tempfile.TemporaryDirectory() as work:
            path = Path(work)
            data = path / "data"
            data.write_text('{"cycle":1,"cycle":2}')
            with self.assertRaises(ValueError):
                E["read"](data)
            data.write_text(json.dumps({}))
            (path / "link").symlink_to(data)
            with self.assertRaises(ValueError):
                E["read"](path / "link")

    def test_host_injection_and_overwrites(self):
        for name in ["a\nb", "a\rb", "a:80", "a b", "a/..", "*", "x." + "a" * 64]:
            with self.assertRaises(ValueError):
                LAB["names"]([name])
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            file = LAB["private"](root, "entry", b"first")
            with self.assertRaises(FileExistsError):
                LAB["private"](root, "entry", b"second")
            for bad in ["../bad", "/tmp/bad", ".", ""]:
                with self.assertRaises(ValueError):
                    LAB["private"](root, bad, b"value")
            self.assertEqual(file.read_bytes(), b"first")

    def test_separate_targets_and_only_sanitized_output(self):
        workflow = (ROOT / ".github/workflows/qualification-roles.yml").read_text()
        self.assertIn("ubuntu-24.04-arm", workflow)
        self.assertIn("contents: read", workflow)
        self.assertIn("path: role-evidence/verified.json", workflow)
        for forbidden in ("secrets.", "contents: write", "pull_request_target", "workflow_dispatch"):
            self.assertNotIn(forbidden, workflow)
        script = (SCRIPT / "trial.sh").read_text()
        self.assertIn('git archive "$GITHUB_SHA"', script)
        self.assertIn('--target-dir "$work/build"', script)
        self.assertIn("--mount --net --propagation private", script)
        isolation = (SCRIPT / "namespace.sh").read_text()
        for guard in ("== lo", "== private", "--no-new-privs", "--bounding-set=-all", "--clear-groups"):
            self.assertIn(guard, isolation)
