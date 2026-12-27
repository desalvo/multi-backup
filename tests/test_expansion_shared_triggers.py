"""Ensure every archived scope can actually refresh all of its evidence."""
import collections
import importlib.util
import json
import subprocess
from pathlib import Path
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("requalification", ROOT / "scripts/ci/requalify-expansion.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

BRANCH = "feature/r423-independent-virtual-storage"
SHARED = {"rust-server/src/main.rs", "rust-server/src/security.rs", "rust/src/age_runtime.rs"}


def trigger_contract():
    archived = json.loads((ROOT / m.HISTORICAL).read_text())["providers"]
    current = json.loads((ROOT / m.BACKLOG).read_text())["proposals"]
    history = {p["id"]: p for p in archived}
    if (len(current) != 53 or len(archived) != 53 or len(history) != 53
            or set(history) != {p["id"] for p in current}
            or sum(len(p["roles"]) for p in current) != 156):
        raise ValueError("Unexpected provider or role inventory")
    # required_paths only needs source membership for the narrow FTPS
    # replacement. Keep the retired helper out of future trigger lists.
    sources = {p for p in (m.FTPS_RETIRED, m.FTPS_NATIVE) if (ROOT / p).is_file()}
    by_workflow = collections.defaultdict(set)
    for proposal in current:
        item = m.evidence_input(proposal, history)
        required = m.required_paths(item, sources) | SHARED
        targets = {p for p in required if p.startswith(".github/workflows/")} - {m.DYNAMIC}
        if not targets:
            raise ValueError("Provider has no triggering workflow")
        if (item.get("preview_evidence") or item["id"] == "sqlite") and m.CALLER not in targets:
            raise ValueError("Reusable contract cannot run on the development branch")
        for path in targets:
            by_workflow[path].update(required)
    return by_workflow


def uncovered(required, filters):
    # Literal paths or an existing subtree match. Never treat a single '*'
    # as a cross-directory wildcard or accept a global catch-all.
    if any(p in {"**", "**/*", "*"} or p.startswith("!") for p in filters):
        raise ValueError("Unexpected unbounded or negative trigger")
    return {p for p in required if p not in filters and not any(
        f.endswith("/**") and p.startswith(f[:-2]) for f in filters
    )}


class SharedTriggerContract(unittest.TestCase):
    def test_exact_pins_companions_and_self_trigger(self):
        workflows = trigger_contract()
        self.assertEqual(len(workflows), 24)
        self.assertIn(".github/workflows/provider-native-recovery.yml", workflows)
        for path, required in workflows.items():
            with self.subTest(path=path):
                data = yaml.safe_load((ROOT / path).read_text())
                push = data.get("on", data.get(True))["push"]
                changes = set(push["paths"])
                self.assertIn(path, changes)
                self.assertTrue(m.COMMON <= changes, m.COMMON - changes)
                self.assertTrue(SHARED <= changes, SHARED - changes)
                self.assertEqual(uncovered(required, changes), set())
                self.assertTrue(set(push["branches"]) & {"feature/**", BRANCH})
                self.assertEqual(data["permissions"]["contents"], "read")

    def test_guard_detects_missing_main_and_partial_or_overbroad_patterns(self):
        missing = "rust-server/src/main.rs"
        self.assertEqual(uncovered(SHARED, SHARED - {missing}), {missing})
        self.assertEqual(uncovered({missing}, {"rust-server/*"}), {missing})
        self.assertEqual(uncovered({missing}, {"rust-server/src/**"}), set())
        self.assertEqual(uncovered({missing}, {"rust-server/src/ma/**"}), {missing})
        for forbidden in ("**", "**/*", "*", "!" + missing):
            with self.assertRaises(ValueError):
                uncovered({missing}, {missing, forbidden})

    def test_dav_fixture_is_runner_only_and_uses_a_private_httpd(self):
        path = "scripts/ci/signed-dav-apache-live.sh"
        caller = yaml.safe_load((ROOT / m.CALLER).read_text())
        self.assertIn(path, caller.get("on", caller.get(True))["push"]["paths"])
        script = (ROOT / path).read_text()
        self.assertIn("sudo -u www-data /usr/sbin/apache2", script)
        self.assertIn("Listen 127.0.0.1:24443 https", script)
        self.assertIn('if [[ "$status" == 401 ]]', script)
        self.assertIn('--cacert "$R/ca.crt"', script)
        self.assertNotIn("systemctl", script)
        self.assertNotIn("a2enmod", script)
        self.assertNotIn("--insecure", script)
        for env in ({}, {"GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "self-hosted"},
                    {"RUNNER_ENVIRONMENT": "github-hosted"}):
            result = subprocess.run(["bash", path], cwd=ROOT, env=env, capture_output=True)
            self.assertEqual(result.returncode, 2)
            self.assertIn(b"disposable GitHub-hosted runner", result.stderr)

    def test_reusable_matrix_preserved_and_no_installer_upload(self):
        caller = yaml.safe_load((ROOT / m.CALLER).read_text())
        self.assertEqual(caller["jobs"]["exact-module-contract"]["uses"], "./" + m.DYNAMIC)
        wrapper = yaml.safe_load((ROOT / ".github/workflows/native-adopted-installer-qualification.yml").read_text())
        self.assertIs(wrapper["jobs"]["qualification"]["with"]["retain_artifacts"], False)


if __name__ == "__main__":
    unittest.main()
