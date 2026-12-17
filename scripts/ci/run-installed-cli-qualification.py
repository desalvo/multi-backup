#!/usr/bin/env python3
"""Build a test with Cargo, then run its exact artifact without Cargo's PATH rewriting.

Installer qualification only. No shell, no artifact globbing or fallback executable.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile

TARGET = "native_cli_restore_matrix"
MARKER = "NATIVE_CLI_RECOVERY=PASS_INSTALLED_HYBRID"


def select_test_artifact(lines, root):
    root = root.resolve(strict=True)
    source = (root / "rust/tests" / (TARGET + ".rs")).resolve(strict=True)
    target_dir = (root / "rust/target").resolve(strict=True)
    candidates = []
    for line in lines:
        if not line.strip():
            continue
        row = json.loads(line)
        if not isinstance(row, dict):
            raise ValueError("Unexpected Cargo message")
        target = row.get("target", {})
        if (row.get("reason") != "compiler-artifact" or
                target.get("name") != TARGET or target.get("kind") != ["test"]):
            continue
        if not isinstance(target.get("src_path"), str) or Path(target["src_path"]).resolve() != source:
            raise ValueError("Wrong integration test source")
        executable = row.get("executable")
        if not isinstance(executable, str) or not Path(executable).is_absolute():
            raise ValueError("Missing or nonabsolute test artifact")
        artifact = Path(executable).resolve(strict=True)
        if not artifact.is_file() or not artifact.is_relative_to(target_dir):
            raise ValueError("Test artifact is outside the actual workspace target")
        candidates.append(artifact)
    if len(candidates) != 1:
        raise ValueError("Expected exactly one Cargo test artifact")
    return candidates[0]


def installed_environment(env):
    result = env.copy()
    if result.get("MULTI_BACKUP_REQUIRE_AGE_PQ") != "1":
        raise ValueError("Installed qualification must require real hybrid recovery")
    cli = Path(result["MULTI_BACKUP_TEST_INSTALLED_CLI"])
    bin_dir = Path(result["MULTI_BACKUP_TEST_AGE_BIN_DIR"])
    expected = "multi-backup-native.exe" if os.name == "nt" else "multi-backup-native"
    if not cli.is_absolute() or not cli.is_file() or cli.name != expected or not bin_dir.is_absolute():
        raise ValueError("Missing installed qualification paths")
    if cli.resolve().parent != bin_dir.resolve(strict=True):
        raise ValueError("Helper directory must be the installed CLI directory")
    for name in ("age", "age-keygen"):
        helper = bin_dir / (name + ".exe" if os.name == "nt" else name)
        if not helper.is_file() or helper.resolve().parent != bin_dir.resolve():
            raise ValueError("Missing or redirected installed helper")
    # Keep runner system paths after the explicit installed directory. No
    # Cargo test process will prepend target/build dependency directories.
    result["PATH"] = str(bin_dir) + os.pathsep + result["PATH"]
    return result


def require_pass(stdout):
    if stdout.splitlines().count(MARKER) != 1:
        raise ValueError("Missing unique installed hybrid recovery marker")


def main():
    root = Path(__file__).resolve().parents[2]
    env = installed_environment(os.environ)
    build = subprocess.run(
        ["cargo", "test", "--locked", "--manifest-path", "rust/Cargo.toml",
         "--test", TARGET, "--no-run", "--message-format=json"],
        cwd=root, check=True, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    artifact = select_test_artifact(build.stdout.splitlines(), root)
    # Empty private cwd prevents repository files from shadowing helpers on
    # Windows. Use the actual Cargo artifact, no search through target dirs.
    with tempfile.TemporaryDirectory(prefix="mb-installed-cli-") as cwd:
        result = subprocess.run([str(artifact), "--nocapture", "--exact",
                                 "native_cli_roundtrip_and_protected_logical_backup"],
                                cwd=cwd, env=env, stdout=subprocess.PIPE,
                                text=True, encoding="utf-8")
        print(result.stdout, end="")
        result.check_returncode()
        require_pass(result.stdout)


if __name__ == "__main__":
    main()
