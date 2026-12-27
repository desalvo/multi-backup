import copy
import importlib.util
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


def script(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts/ci" / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


agid = script("agid-automation")
packages = script("signed-candidate-packages")
providers = script("provider-recovery")


class SecurityAutomation(unittest.TestCase):
    def test_isolated_age_cases_are_explicit_and_never_enable_other_ignored_tests(self):
        plan = json.loads((ROOT / agid.PLAN).read_bytes())
        self.assertEqual(len(agid.AGE_FIXTURES), 6)
        for check in agid.AGE_FIXTURES:
            component, name = check.split(":", 1)
            self.assertEqual(agid.test_command(check, {component: "test-bin"}),
                             ["test-bin", "--exact", name, "--test-threads=1", "--ignored"])
        self.assertNotIn("--ignored", agid.test_command("github:github_native::public_tests::public_reuse",
                                                       {"github": "test-bin"}))
        checks = plan["controls"]["B-08"]["checks"]
        checks.remove(next(iter(agid.AGE_FIXTURES)))
        with self.assertRaises(ValueError):
            agid.validate(plan)
        checks.append("fc:other::unreviewed")
        with self.assertRaises(ValueError):
            agid.validate(plan)

    def test_ceph_client_rechecks_both_helpers_before_use(self):
        source = (ROOT / "scripts/ci/cephfs-kind-real-r182.sh").read_text()
        self.assertNotIn("epel-release", source)
        for line in source.splitlines():
            if "dnf -y" in line:
                self.assertIn('--disablerepo="epel*"', line)
        staged = source.index("stage-age-hybrid-test.py")
        fingerprints = source.index("sha256sum age age-keygen")
        receipt = source.index("sha256sum --strict -c -")
        self.assertLess(staged, fingerprints)
        self.assertLess(fingerprints, receipt)
        for tool in ("age", "age-keygen"):
            self.assertLess(receipt, source.index(tool + " --version"))
        self.assertLess(receipt, source.index("etc/ceph"))

    def test_isolated_xml_dependency_is_checked_before_native_builds(self):
        import yaml

        workflow = (ROOT / ".github/workflows/software-readiness-r168.yml").read_text()
        steps = yaml.safe_load(workflow)["jobs"]["agid-automation"]["steps"]
        runner, = [s["run"] for s in steps if "agid-automation.py" in s.get("run", "")]
        required = [
            'python3 -m venv "$RUNNER_TEMP/assurance-env"',
            'source "$RUNNER_TEMP/assurance-env/bin/activate"',
            "python3 -I -m pip --require-virtualenv install -r requirements.txt",
            "python3 -I -c 'from defusedxml import ElementTree'",
            "python3 scripts/ci/agid-automation.py",
        ]
        offsets = [runner.index(command) for command in required]
        self.assertEqual(offsets, sorted(offsets))
        self.assertNotIn("--user", runner)

    def test_exact_plan_and_invalid_evidence(self):
        plan = json.loads((ROOT / agid.PLAN).read_text())
        agid.validate(plan)
        self.assertEqual(len(plan["controls"]), 18)
        for fault in ("unmapped", "source", "duplicate", "page", "argument"):
            data = copy.deepcopy(plan)
            row = data["controls"]["A-01"]
            if fault == "unmapped":
                del data["controls"]["D-01"]
            elif fault == "source":
                data["sources"]["C"]["url"] = "https://example.invalid"
            elif fault == "duplicate":
                row["checks"] = ["py:agid_security"] * 2
            elif fault == "page":
                row["sections"] = {"5.1": True}
            else:
                row["checks"].append("py:../other")
            with self.subTest(fault=fault), self.assertRaises(ValueError):
                agid.validate(data)

    def test_no_empty_skipped_or_substituted_result(self):
        for result in (b"Ran 0 tests in 0.01s\n\nOK\n", b"Ran 2 tests in 0.01s\n\nOK (skipped=1)\n"):
            with self.assertRaises(ValueError):
                agid.count_passed("py", "suite", b"", result)
        with self.assertRaises(ValueError):
            agid.count_passed("server", "a::test", b"test b::test ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored;", b"")

    def test_native_lab_scope(self):
        routes = providers.plan()
        self.assertEqual(len(routes), 21)
        self.assertTrue(set(routes) <= packages.inventory().keys())
        for script_name in routes.values():
            self.assertTrue((ROOT / "scripts/ci" / (script_name + ".sh")).is_file())

    def test_reject_reused_restore_mismatched_hash_and_empty_suite(self):
        row = dict(module_sha256="a"*64, manifest_sha256="b"*64,
                   native_suite=dict(passed=1, ignored=0),
                   recovery=dict(ciphertext_sha256="c"*64, reinstalled_sha256="a"*64,
                                 restored_manifest_sha256="b"*64, wrong_key_rejected=True, overwrite_rejected=True))
        packages.validate_recovery([row])
        with self.assertRaises(RuntimeError):
            packages.validate_recovery([row, row])
        for field in row["recovery"]:
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                packages.validate_recovery([{**row, "recovery": {**row["recovery"], field: False}}])
        for value in (0, True, -1):
            with self.assertRaises(RuntimeError):
                packages.validate_recovery([{**row, "native_suite": dict(passed=value, ignored=0)}])


class Qualification(unittest.TestCase):
    def test_candidate_retirement_does_not_confer_approval(self):
        migration = script("check-dynamic-migration")
        provider = dict(id="fixture", roles=["b-in"], static_execution_removed=True, migration="dynamic_candidate")
        self.assertTrue(migration.independent(provider))
        provider["migration"] = "dynamic_qualified"
        self.assertTrue(migration.independent(provider))
        import hashlib
        import subprocess
        import tempfile
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        folder = root / 'docs/production-evidence'
        folder.mkdir(parents=True)
        for key, checks in migration.RECEIPTS.items():
            proof = dict(id="fixture", kind=key, production_qualified=True, roles=["b-in"], scope="production",
                         run_id=1, run_attempt=1, job_id=2, source_sha256="a"*64)
            receipt = dict(proof, schema=1, modules={"x86_64":"1"*64, "aarch64":"2"*64},
                           checks={"b-in":dict.fromkeys(checks, True)})
            raw = json.dumps(receipt).encode()
            (folder / f"fixture-{key}.json").write_bytes(raw)
            provider[key] = dict(proof, receipt_sha256=hashlib.sha256(raw).hexdigest())
        def git(*args):
            subprocess.run(['git', '-c', 'user.email=ci@example.invalid', '-c', 'user.name=CI',
                            '-c', 'commit.gpgsign=false', *args], cwd=root, check=True)
        git('init', '-q')
        git('add', 'docs')
        git('commit', '-qm', 'Synthetic receipts only')
        def verify(p, status, sha):
            migration.require_production_evidence(p, status, sha, root=root)
        verify(provider, {"b-in":"ready"}, "a"*64)
        with self.assertRaises(ValueError):
            verify(provider, {"b-in":"preview"}, "a"*64)
        with self.assertRaises(ValueError):
            verify(provider, {"b-in":"ready"}, "c"*64)
        base = provider["signed_package_evidence"]
        for invalid in [True, "historical", None, dict(base, scope="disposable_ci_signer"),
                        dict(base, roles=[]), dict(base, production_qualified=False), dict(base, job_id=True),
                        dict(base, receipt_sha256="d"*64), dict(base, run_attempt=2), dict(base, scope=None)]:
            with self.assertRaises(ValueError):
                verify(dict(provider, signed_package_evidence=invalid), {"b-in":"ready"}, "a"*64)
        path = folder / 'fixture-signed_package_evidence.json'
        row = json.loads(path.read_bytes())
        row["checks"]["b-in"]["revocation"] = False
        path.write_text(json.dumps(row))
        with self.assertRaises(ValueError):
            verify(provider, {"b-in":"ready"}, "a"*64)
        git('commit', '-qam', 'Synthetic failed check')
        base["receipt_sha256"] = hashlib.sha256(path.read_bytes()).hexdigest()
        with self.assertRaises(ValueError):
            verify(provider, {"b-in":"ready"}, "a"*64)
        path.unlink()
        with self.assertRaises(ValueError):
            verify(provider, {"b-in":"ready"}, "a"*64)
