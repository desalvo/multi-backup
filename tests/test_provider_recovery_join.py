"""Simulated reports to exercise the verifier. These fixtures never qualify a build."""
import copy
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
LAB = ROOT / "scripts/qualification"
OPS = runpy.run_path(str(LAB / "verify-operations.py"))
POST = runpy.run_path(str(LAB / "post-recovery.py"))
E = OPS["E"]
META = dict(source_sha="1" * 40, run_id="3456", run_attempt="1", scope="disposable_ci_signer")


def sha(*parts):
    return hashlib.sha256(json.dumps(parts).encode()).hexdigest()


def fixture(arch):
    original = {name: sha(arch, name) for name in E["ROLES"]}
    models = {p: sha(arch, p, "variant") for p in E["ADAPTED"]}
    cycle = sha("cycle", arch)[:32]
    records = {}
    recovered = {}
    for name, roles in E["ROLES"].items():
        rows = []
        for role, count in zip(roles, OPS["NEGATIVES"][name], strict=True):
            model = E["modeled"](name, role)
            cli = name in ("afs", "icloud") and role.endswith("-out")
            row = dict(provider=name, role=role, module=models[name] if model else original[name],
                       original=original[name], receipt=sha("receipt", name, role), successes=1,
                       refusals=count, boundary_refusals=int(model), route="isolated" if cli else "admin")
            rows.append(dict(row, observation=E["LAB"]["binding"](cycle, row)))
        records[name] = dict(rows=rows, cycle=cycle)
    for name, digest in (original | {p + ".model": v for p, v in models.items()}).items():
        recovered[name] = dict(ciphertext_sha256=sha(arch, name, "backup"), reinstalled_sha256=digest,
                               restored_manifest_sha256=sha(arch, name, "manifest"), overwrite_rejected=True,
                               wrong_key_rejected=True, truncation_rejected=True)
    report = E["evaluate"](records, cycle, original, models)
    report.update(build=META, schema=2, profile="reinstalled-provider-operations-v2", recovered=recovered,
                  arch=arch, runtime={p: sha(arch, p) for p in OPS["PROGRAMS"]})
    OPS["seal"](report)
    return report


class RecoveredOperations(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.reports = {a: fixture(a) for a in OPS["TARGETS"]}
        cls.matrix = {"providers": [dict(id=p, arch=a, module_sha256=sha(a, p), signer_sha256=sha("key", a),
                                         recovery=dict(ciphertext_sha256=sha("matrix", p, a)))
                                    for p in OPS["PKG"]["inventory"]() for a in OPS["TARGETS"]]}

    def test_exact_pair_and_no_service_grants(self):
        used = set()
        result = OPS["join"](self.matrix, self.reports, META, used)
        self.assertEqual((result["operations"], result["original_modules_matched"],
                          result["reinstalled_packages"]), (236, 70, 86))
        self.assertFalse(result["production_qualified"] or result["release_authorized"] or result["service_promotions"])
        self.assertEqual(result["targets"]["x86_64"]["refusals"], 443)
        with self.assertRaises(ValueError):
            OPS["join"](self.matrix, self.reports, META, used)

    def test_independent_repeat_can_reproduce_programs_but_not_observations(self):
        used = set()
        OPS["join"](self.matrix, self.reports, META, used)
        second = copy.deepcopy(self.reports)
        new_meta = dict(META, run_id="3457")
        for arch, report in second.items():
            report.pop("lab_signature")
            report.update(build=new_meta, cycle=sha("another", arch)[:32])
            for name, receipt in report["recovered"].items():
                receipt.update(ciphertext_sha256=sha("fresh", name, arch))
            for row in report["roles"]:
                fields = {k: v for k, v in row.items() if k not in ("observation", "fixture", "modeled_module")}
                row["observation"] = E["LAB"]["binding"](report["cycle"], fields)
            OPS["seal"](report)
        matrix = copy.deepcopy(self.matrix)
        for row in matrix["providers"]:
            row["recovery"]["ciphertext_sha256"] = sha("matrix2", row["id"], row["arch"])
        self.assertEqual(OPS["join"](matrix, second, new_meta, used)["operations"], 236)

    def test_package_recovery_cannot_be_reused_as_operation_recovery(self):
        matrix = copy.deepcopy(self.matrix)
        matrix["providers"][0]["recovery"] = self.reports["x86_64"]["recovered"]["ad"]
        with self.assertRaisesRegex(ValueError, "Replayed recovery"):
            OPS["join"](matrix, self.reports, META, set())

    def test_cannot_transfer_one_refusal_to_another_role(self):
        second = copy.deepcopy(self.reports)
        report = second["x86_64"]
        report.pop("lab_signature")
        for row, adjustment in zip(report["roles"][:2], (-1, 1)):
            row["refusals"] += adjustment
            fields = {k: v for k, v in row.items() if k not in ("observation", "fixture", "modeled_module")}
            row["observation"] = E["LAB"]["binding"](report["cycle"], fields)
        OPS["seal"](report)
        with self.assertRaisesRegex(ValueError, "per-role"):
            OPS["join"](self.matrix, second, META, set())

    def test_signature_and_attempt_are_mandatory(self):
        for delta in (dict(source_sha="2" * 40), dict(run_attempt="2"), dict(run_id="3457"), dict(scope="production")):
            with self.assertRaises(ValueError):
                OPS["join"](self.matrix, self.reports, META | delta, set())
        reports = copy.deepcopy(self.reports)
        reports["x86_64"]["runtime"]["multi-backup-server"] = sha("substituted")
        with self.assertRaises(ValueError):
            OPS["join"](self.matrix, reports, META, set())

    def test_guard_against_resigned_invalid_evidence(self):
        for mutate in (
            lambda r: r["roles"].pop(),
            lambda r: r.update(release_authorized=True),
            lambda r: r.update(service_promotions=1),
            lambda r: r["roles"][0].update(modeled_module=True),
            lambda r: r["roles"][0].update(fixture="unrelated"),
            lambda r: r["recovered"].pop("afs.model"),
            lambda r: r["recovered"]["ad"].update(reinstalled_sha256=sha("different")),
            lambda r: r["recovered"]["ad"].update(overwrite_rejected=1),
            lambda r: r["recovered"]["ad"].update(wrong_key_rejected=False),
            lambda r: r["recovered"]["ad"].update(truncation_rejected=False),
            lambda r: r["recovered"]["ad"].update(ciphertext_sha256=r["recovered"]["box"]["ciphertext_sha256"]),
            lambda r: r["recovered"]["ad"].update(unexpected="extra"),
        ):
            reports = copy.deepcopy(self.reports)
            report = reports["aarch64"]
            report.pop("lab_signature")
            mutate(report)
            OPS["seal"](report)
            with self.assertRaises(ValueError):
                OPS["join"](self.matrix, reports, META, set())

    def test_matrix_missing_or_substituted(self):
        with self.assertRaises(ValueError):
            OPS["join"](self.matrix, {"aarch64": self.reports["aarch64"]}, META, set())
        changed = copy.deepcopy(self.matrix)
        next(r for r in changed["providers"] if r["id"] == "fc")["module_sha256"] = sha("other")
        with self.assertRaises(ValueError):
            OPS["join"](changed, self.reports, META, set())

    def test_authenticated_digest_before_decoding(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work).resolve()
            data = folder / "data"
            for raw in (b'{"id":1,"id":2}', b'{"value":NaN}', b"{} " * 180000):
                data.write_bytes(raw)
                with self.assertRaises(ValueError):
                    OPS["checked"](data, hashlib.sha256(raw).hexdigest())
            data.write_bytes(b"{}")
            pin = hashlib.sha256(b"{}").hexdigest()
            self.assertEqual(OPS["checked"](data, pin), {})
            with self.assertRaises(ValueError):
                OPS["checked"](data, sha("other"))
            link = folder / "alias"
            link.symlink_to(data)
            with self.assertRaises(ValueError):
                OPS["checked"](link, pin)
            os.link(data, folder / "hardlink")
            with self.assertRaises(ValueError):
                OPS["checked"](data, pin)

    def test_failed_restore_preserves_first_install(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work).resolve()
            (root / "policy.json").write_bytes(b"policy")
            (root / "policy.json").chmod(0o600)
            for name in ("incoming", "modules"):
                (root / name).mkdir(mode=0o700)
                folder = root / name / "ad"
                folder.mkdir(mode=0o700)
                for file in POST["PARTS"]:
                    (folder / file).write_bytes(b"test")
                    (folder / file).chmod(0o600)
            original = (folder / "plugin.so").stat()
            def fail(*args):
                raise ValueError("simulated failure")
            with patch.dict(POST["PKG"], exercise_recovery=fail), self.assertRaises(ValueError):
                POST["reinstall"](root, "ad")
            self.assertTrue(os.path.samestat(original, (folder / "plugin.so").stat()))
            self.assertFalse((root / "reinstall.json").exists())
            os.link(folder / "manifest.sig", root / "extra")
            with self.assertRaises(ValueError):
                POST["inventory"](root / "modules", "ad")

    def test_restore_refusals_exclude_crashes_timeouts_and_output(self):
        deny = OPS["PKG"]["expect_restore_denial"]
        for code, output in [(-9, b""), (1, b""), (0, b""), (127, b""), (2, b"success")]:
            result = subprocess.CompletedProcess([], code, output)
            with patch.object(subprocess, "run", return_value=result), self.assertRaises(RuntimeError):
                deny(["archive"])
        for exc in (OSError("private"), subprocess.TimeoutExpired("private", 180)):
            with patch.object(subprocess, "run", side_effect=exc), self.assertRaises(RuntimeError) as caught:
                deny(["archive"])
            self.assertNotIn("private", str(caught.exception))
        with patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 2, b"")):
            deny(["archive"])

    def test_same_bytes_at_a_new_inode_do_not_count_as_replay_denial(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            (root / "ad").mkdir()
            path = root / "ad" / "plugin.so"
            path.write_bytes(b"sample")
            path.chmod(0o600)
            def observed():
                return OPS["PKG"]["restored_state"](root, "ad", ["plugin.so"], path.parent)
            before = observed()
            alternate = root / "other"
            alternate.write_bytes(b"sample")
            alternate.chmod(0o600)
            alternate.replace(path)
            self.assertNotEqual(before, observed())
            os.link(path, root / "second")
            with self.assertRaises(RuntimeError):
                observed()

    def test_both_callers_block_before_matrix_pin(self):
        flow = (ROOT / ".github/workflows/signed-candidate-packages.yml").read_text()
        self.assertEqual(flow.count("uses: ./.github/workflows/qualification-roles.yml"), 2)
        self.assertIn("needs: [package, ops-x86, ops-arm]", flow)
        self.assertIn("needs.ops-x86.outputs.digest", flow)
        self.assertIn("needs.ops-arm.outputs.digest", flow)
        self.assertLess(flow.index("verify-operations.py"), flow.index("- id: pin"))
        self.assertNotIn("continue-on-error", flow)
        self.assertIn("try-${{ github.run_attempt }}-offline-roles-*", flow)
        self.assertIn("post-recovery.py", (LAB / "trial.sh").read_text())
