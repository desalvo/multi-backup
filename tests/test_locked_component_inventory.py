import importlib.util
from pathlib import Path
import tempfile
import unittest
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("locked_inventory",ROOT/"scripts/ci/locked-component-inventory.py")
inventory=importlib.util.module_from_spec(spec)
spec.loader.exec_module(inventory)
class LockedInventoryTests(unittest.TestCase):
    def test_actual_lockfiles_are_deterministic(self):
        a=inventory.inventory(ROOT)
        self.assertEqual(a,inventory.inventory(ROOT))
        self.assertEqual(len(a["components"]),3)
        self.assertTrue(all(c["packages"] for c in a["components"]))
    def test_missing_registry_checksum_is_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            for c in inventory.COMPONENTS:
                (root/c).mkdir()
                (root/c/"Cargo.lock").write_text('version=4\n[[package]]\nname="fixture"\nversion="1.0.0"\nsource="registry+https://example.invalid"\n',encoding="utf-8")
            with self.assertRaises(ValueError):
                inventory.inventory(root)

    def test_release_actions_are_immutable_through_reusable_workflows(self):
        import re

        queue = [".github/workflows/" + stem + ".yml" for stem in (
            "ci", "build-rust-release", "rc-publish-r175", "release-notices-v1",
            "publish-r218-photo-documentation",
        )]
        visited = set()
        while queue:
            path = queue.pop()
            if path in visited:
                continue
            visited.add(path)
            text = (ROOT / path).read_text(encoding="utf-8")
            for line in text.splitlines():
                match = re.match(r"^\s*(?:-\s*)?uses\s*:\s*([^#]*)(?:#.*)?$", line)
                if not match:
                    continue
                action = match[1].strip().strip("\"'")
                if action.startswith("./.github/workflows/"):
                    self.assertRegex(action, r"^\./\.github/workflows/[\w-]+\.ya?ml$")
                    queue.append(action[2:])
                else:
                    self.assertRegex(action, r"^[\w.-]+/[\w./-]+@[0-9a-f]{40}$", path)
        self.assertIn(".github/workflows/tape-vtl-live-r231.yml", visited)
        self.assertIn(".github/workflows/cluster-vault-native.yml", visited)

    def test_production_builds_preserve_reviewed_source(self):
        import re
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        commands = [line.split() for line in workflow.splitlines()
                    if re.match(r"^\s*cargo (?:build|test) ", line)]
        self.assertGreaterEqual(len(commands), 18)
        for command in commands:
            self.assertIn("--locked", command)
        step = workflow.split("name: Mandatory AgID secure development evidence gate", 1)[1]
        checks = step.split("python3 scripts/ci/check-agid-security.py --require-complete", 1)
        self.assertEqual(len(checks), 2)
        self.assertIn('test "$(git rev-parse HEAD)" = "$GITHUB_SHA"', checks[0])
        self.assertIn("git diff --exit-code --name-only HEAD --", checks[0])
        self.assertIn("git diff --cached --exit-code --name-only HEAD --", checks[0])
