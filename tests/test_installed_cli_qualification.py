import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import subprocess

spec = importlib.util.spec_from_file_location(
    "qualification", Path(__file__).resolve().parents[1] /
    "scripts/ci/run-installed-cli-qualification.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


class InstalledQualification(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.src = self.root / "rust/tests/native_cli_restore_matrix.rs"
        self.src.parent.mkdir(parents=True)
        self.src.touch()
        self.exe = self.root / "rust/target/debug/deps/test"
        self.exe.parent.mkdir(parents=True)
        self.exe.touch()
        self.row = {"reason": "compiler-artifact", "target":
                    {"name": m.TARGET, "kind": ["test"], "src_path": str(self.src)},
                    "executable": str(self.exe)}

    def test_exact_cargo_artifact(self):
        self.assertEqual(m.select_test_artifact(
            [json.dumps({"reason": "build-finished"}), json.dumps(self.row)],
            self.root), self.exe.resolve())

    def test_reject_duplicate_missing_wrong_source_and_outside(self):
        for rows in ([], [self.row, self.row], [{**self.row, "executable": "relative"}],
                     [{**self.row, "executable": str(self.src)}],
                     [{**self.row, "target": {**self.row["target"], "src_path": str(self.exe)}}],
                     [{**self.row, "target": {**self.row["target"], "kind": ["bin"]}}]):
            with self.subTest(rows=rows), self.assertRaises((ValueError, OSError)):
                m.select_test_artifact([json.dumps(r) for r in rows], self.root)

    def test_installed_helpers_first_and_no_redirect(self):
        bin_dir = self.root / "installed/bin"
        bin_dir.mkdir(parents=True)
        suffix = ".exe" if os.name == "nt" else ""
        for name in ("age", "age-keygen", "multi-backup-native"):
            (bin_dir / (name + suffix)).touch()
        env = {"MULTI_BACKUP_REQUIRE_AGE_PQ": "1",
               "MULTI_BACKUP_TEST_INSTALLED_CLI": str(bin_dir / ("multi-backup-native" + suffix)),
               "MULTI_BACKUP_TEST_AGE_BIN_DIR": str(bin_dir), "PATH": str(self.root / "system")}
        got = m.installed_environment(env)
        self.assertEqual(got["PATH"].split(os.pathsep), [str(bin_dir), env["PATH"]])
        self.assertNotEqual(got["PATH"], env["PATH"])
        with self.assertRaises(ValueError):
            m.installed_environment({**env, "MULTI_BACKUP_REQUIRE_AGE_PQ": "0"})
        (bin_dir / ("age-keygen" + suffix)).unlink()
        with self.assertRaises(ValueError):
            m.installed_environment(env)

    def test_build_only_then_direct_process_with_private_cwd(self):
        env = {"PATH": "installed;system"}
        with patch("builtins.print"), patch.object(m, "installed_environment", return_value=env), \
                patch.object(m, "select_test_artifact", return_value=self.exe), \
                patch.object(m.subprocess, "run", side_effect=[
                    subprocess.CompletedProcess(["cargo"], 0, stdout="{}"),
                    subprocess.CompletedProcess([str(self.exe)], 0, stdout=m.MARKER + "\n"),
                ]) as run:
            m.main()
        build, direct = run.call_args_list
        self.assertIn("--no-run", build.args[0])
        self.assertIn("--message-format=json", build.args[0])
        self.assertTrue(build.kwargs["check"])
        self.assertEqual(direct.args[0][0], str(self.exe))
        self.assertIn("--exact", direct.args[0])
        self.assertEqual(direct.kwargs["env"], env)
        self.assertNotEqual(direct.kwargs["cwd"], build.kwargs["cwd"])
        self.assertFalse(Path(direct.kwargs["cwd"]).exists())

    def test_pass_requires_exact_single_marker(self):
        m.require_pass("running 1 test\n" + m.MARKER + "\ntest result: ok")
        for text in ("test result: ok. 0 passed", "echo " + m.MARKER,
                     m.MARKER + "\n" + m.MARKER, "NATIVE_CLI_RECOVERY=PASS_CARGO_HYBRID"):
            with self.assertRaises(ValueError):
                m.require_pass(text)


if __name__ == "__main__":
    unittest.main()
