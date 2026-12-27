"""The unsigned laboratory artifact must never relax production or reuse another run."""
import ast
import json
from pathlib import Path
import runpy
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
WF = ROOT / ".github/workflows"
trial = runpy.run_path(str(ROOT / "scripts/ci/technical-candidate.py"))


class TechnicalTrial(unittest.TestCase):
    def test_only_explicit_verified_trial(self):
        env = trial["CONTEXT"]
        trial["require_context"](env)
        for key in env:
            with self.subTest(key=key), self.assertRaises(ValueError):
                trial["require_context"](dict(env, **{key: "skipped"}))
        flow = yaml.safe_load((WF / "rc-preflight-r218.yml").read_text())
        self.assertIs(flow.get("on", flow.get(True))["workflow_call"]["inputs"]["technical_trial"]["default"], False)
        gate = flow["jobs"]["exact-source-gate"]
        for job in ("candidate-ram", "candidate-lifecycle"):
            self.assertIn(job, gate["needs"])
        strict = next(step for step in gate["steps"] if "--require-complete" in step.get("run", ""))
        self.assertEqual(strict["if"], "${{ !inputs.technical_trial }}")
        prod = yaml.safe_load((WF / "ci.yml").read_text())["jobs"]["production-gate"]
        for script in ("check-agid-security", "check-dynamic-migration"):
            self.assertIn(script + ".py --require-complete", strict["run"])
            self.assertIn(script + ".py --require-complete", str(prod["steps"]))
        self.assertNotIn("technical_trial", str(prod))

    def test_gates_and_assembler_have_identical_families(self):
        flow = yaml.safe_load((WF / "rc-preflight-r218.yml").read_text())
        step = next(s for s in flow["jobs"]["exact-source-gate"]["steps"] if "names={" in s.get("run", ""))
        code = step["run"].split("<<'PY'\n", 1)[1].split("\nPY", 1)[0]
        names = next(n.value for n in ast.parse(code).body
                     if isinstance(n, ast.Assign) and n.targets[0].id == "names")
        families = trial["script"]("assemble-rc-r236")["REQUIRED_FAMILIES"]
        self.assertEqual(set(map(ast.literal_eval, names.keys)), families)
        self.assertEqual(len(families), 27)
        self.assertEqual(len(names.values), len({ast.unparse(v) for v in names.values}))

    def test_preview_is_excluded_per_role(self):
        data = {"legacy": {"providers": [{"id": "github", "roles": {
            "b-in": "ready", "b-out": "unsupported", "r-out": "preview"}}]},
            "expansion": {"providers": []}}
        inventory = {"github": ["b-in", "r-out"]}
        rows = trial["partition"](data, inventory, {"github": "bounded"}, {})
        self.assertEqual(rows["github"]["eligible"], ["b-in"])
        self.assertEqual(rows["github"]["excluded_preview"], ["r-out"])
        for bad in ("candidate", "ready_scoped", "unsupported"):
            data["legacy"]["providers"][0]["roles"]["r-out"] = bad
            with self.assertRaises(ValueError):
                trial["partition"](data, inventory, {"github": "bounded"}, {})

    def test_no_cross_attempt_or_partial_windows(self):
        driver = trial["script"]("windows-unix-driver")
        identity = dict(source_commit="1" * 40, run_attempt="3", run_id="55")
        receipt = dict(identity, platform="windows-native-linux-pg16", agent_sha256="b" * 64,
                       cases=sorted(driver["CASES"]), comparisons=sorted(driver["COMPARE"]),
                       local_denials=sorted(driver["LOCAL"]), matches=sorted(driver["MATCH"]))
        trial["windows"](receipt, identity)
        for key, bad in (("run_attempt", "2"), ("source_commit", "f" * 40), ("run_id", "56"),
                         ("cases", receipt["cases"][:-1]), ("local_denials", []), ("agent_sha256", "bad")):
            with self.subTest(key=key), self.assertRaises(ValueError):
                trial["windows"](dict(receipt, **{key: bad}), identity)

    def test_no_duplicate_or_partial_matrix(self):
        pkg = trial["script"]("signed-candidate-packages")
        inv = pkg["inventory"]()
        self.assertEqual((len(inv), sum(map(len, inv.values()))), (90, 284))
        with self.assertRaises(ValueError):
            trial["matrix"]({"providers": []}, pkg, inv, {})
        with self.assertRaises(ValueError):
            trial["recovery"]({"completed": []}, {})

    def test_all_verified_references_and_no_attestation(self):
        controls = trial["script"]("agid-automation")
        plan = json.loads((ROOT / controls["PLAN"]).read_bytes())
        controls["validate"](plan)
        plan["controls"]["A-01"]["sections"][next(iter(plan["controls"]["A-01"]["sections"]))] += 1
        with self.assertRaises(ValueError):
            controls["validate"](plan)

    def test_validate_both_architectures_and_detect_replayed_module(self):
        pkg = trial["script"]("signed-candidate-packages")
        inv = pkg["inventory"]()
        meta = dict(source_sha="a" * 40, run_id="12", run_attempt="1", scope="disposable_ci_signer")
        reports = []
        for arch in ("x86_64", "aarch64"):
            for name, roles in inv.items():
                fields = ("module", "manifest", "signer", "catalog", "package", "floor", "advanced_catalog", "update")
                row = {k + "_sha256": f"{len(reports)*10+i:064x}" for i, k in enumerate(fields)}
                scheduled = pkg["scheduler_roles"](name, roles)
                local = pkg["local_roles"](name, roles)
                row.update(id=name, arch=arch, os="linux", roles=roles, abi=1, checks=pkg["CHECKS"],
                           negative_routing=dict(admitted_roles_tested=scheduled, revoked=False,
                             local_only_roles_denied_before_worker=local, actual_worker_launches=len(scheduled),
                             unadmitted_roles_tested=sorted(pkg["ROLES"] - set(roles))),
                           negative_local_routing=dict(local_roles_tested=local, actual_worker_launches=len(local),
                                                       missing_capability_launches=0),
                           revoked_worker_launches=0, rollback_sha256=row["module_sha256"], sequence=8,
                           history_denials=pkg["HISTORY_DENIALS"], change_denials=pkg["CHANGE_DENIALS"],
                           recovery=dict(ciphertext_sha256=f"{len(reports)+2000:064x}",
                                         reinstalled_sha256=row["module_sha256"],
                                         restored_manifest_sha256=row["manifest_sha256"],
                                         wrong_key_rejected=True, overwrite_rejected=True, truncation_rejected=True),
                           restored_routing=dict(tested_roles=roles, module_sha256=row["module_sha256"],
                              signer_sha256=row["signer_sha256"], worker_launches=2*len(roles),
                              removed_role_denials=len(roles), revoked_digest_denials=len(roles),
                              revoked_signer_denials=len(roles), external_operations=0),
                           native_suite=dict(passed=1, ignored=0))
                reports.append(row)
        proof = pkg["package_matrix"](reports, inv, meta)
        trial["matrix"](proof, pkg, inv, meta)
        self.assertEqual((proof["restored_role_checks"], proof["restored_pre_worker_denials"],
                          proof["truncation_denials"]), (568, 1704, 180))
        first = reports[0]
        for field, value in (("external_operations", False), ("worker_launches", 0),
                             ("revoked_signer_denials", 0), ("tested_roles", []),
                             ("module_sha256", reports[1]["module_sha256"]),
                             ("signer_sha256", reports[1]["signer_sha256"])):
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                pkg["check_row"]({**first, "restored_routing": {**first["restored_routing"],
                                  field: value}}, first["arch"], inv, set())
        with self.assertRaises(RuntimeError):
            pkg["check_row"]({**first, "recovery": {**first["recovery"],
                              "truncation_rejected": 1}}, first["arch"], inv, set())
        for key, bad in (("run_attempt", "2"), ("production_qualified", True),
                         ("negative_worker_dispatches", 566), ("native_tests", 0)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                trial["matrix"]({**proof, key: bad}, pkg, inv, meta)
        with self.assertRaises(RuntimeError):
            trial["matrix"]({**proof, "providers": [*reports[:-1], reports[0]]}, pkg, inv, meta)
        for field, value in (("abi", True), ("revoked_worker_launches", 0.0)):
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                pkg["check_row"]({**reports[0], field: value}, "x86_64", inv, set())
        reports[1]["recovery"]["ciphertext_sha256"] = reports[0]["recovery"]["ciphertext_sha256"]
        with self.assertRaises(RuntimeError):
            trial["matrix"](proof, pkg, inv, meta)

    def test_role_changes_require_a_new_scope_decision(self):
        roles = {"one": dict(family="legacy", eligible=list(range(92)), excluded_preview=list(range(36))),
                 "two": dict(family="expansion", eligible=list(range(74)), excluded_preview=list(range(82)))}
        gate = {"jobs": list(range(27))}
        trial["check_policy"](roles, gate)
        roles["one"]["eligible"].append(roles["one"]["excluded_preview"].pop())
        with self.assertRaises(ValueError):
            trial["check_policy"](roles, gate)

    def test_recovery_requires_same_binary_on_x86_64(self):
        names = trial["script"]("provider-recovery")["plan"]()
        rows = [dict(id=name, module_sha256=f"{i:064x}") for i, name in enumerate(names, 1)]
        tested = [dict(r, arch="x86_64") for r in rows] + [
            dict(id=r["id"], module_sha256="b" * 64, arch="aarch64") for r in rows]
        check = trial["match_recovery_modules"]
        self.assertEqual(check({"completed": rows}, {"providers": tested}), 21)
        for wrong in (rows[1:], rows + [rows[0]], rows[1:] + [rows[1]],
                      [dict(rows[0], module_sha256="b" * 64), *rows[1:]]):
            with self.assertRaises(ValueError):
                check({"completed": wrong}, {"providers": tested})
        for wrong in (tested[1:], tested + [tested[0]], tested[1:] + [tested[1]]):
            with self.assertRaises(ValueError):
                check({"completed": rows}, {"providers": wrong})
