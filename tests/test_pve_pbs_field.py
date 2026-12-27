"""Offline-only checks for the manual PVE and PBS acceptance path."""
import importlib.util
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/ci/pve-pbs-real-field-r205.py"
spec = importlib.util.spec_from_file_location("pve_pbs_field", SCRIPT)
lab = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lab)


def config():
    return {
        "node": "lab", "backup_storage": "local", "restore_storage": "new",
        "pbs_storage": "pbs-lab", "source_vm_id": 101, "source_ct_id": 102,
        "new_vm_id": 111, "new_ct_id": 112,
        "pbs_vm": {"source_vmid": 101, "new_vmid": 113, "time": "2026-11-17T00:00:00Z"},
        "pbs_ct": {"source_vmid": 102, "new_vmid": 114, "time": "2026-11-17T00:00:00Z"},
    }


def commands(cli, runtime, c, base, public):
    """Use only nonexistent profiles, invalid confirmation and local data."""
    expected = {"ciphertext_sha256": "a" * 64, "ciphertext_bytes": 64}
    archive = ("new.tar.gz.age", {"storage": "local", "archive_dev": 1, "archive_ino": 2})
    pbs = lab.guest_command(cli, runtime, c, "vm", base)
    pbs[pbs.index("--confirm-new-guest") + 1] = "invalid"
    return [
        lab.backup_start(cli, runtime, c, "vm"),
        lab.media_command(cli, runtime, c, "vm", base, "invalid", "invalid", 64, "a" * 64),
        lab.guest_command(cli, runtime, c, "ct", base, "b" * 64),
        pbs,
        lab.archive_commands(cli, runtime, c, base, public, *archive),
        lab.archive_commands(cli, runtime, c, base, public, *archive, existing=expected),
    ]


def offline_cli(base, cli, host):
    """Native CI lane. No administrator configuration is read."""
    c = config()
    c.update(pve_api_config=base / "absent", pve_archive_profile=base / "absent")
    identity = base / "identity"
    public = lab.run(["age-keygen", "-y", identity])
    for name in ("store", "pbs-store"):
        lab.init_store(cli, base / name, public)
        lab.require(lab.run([cli, "recovery", "identify", "--root", base / name,
                            "--identity", identity]), "Unreadable initialized store")
    runtime = {}
    for provider in lab.PROVIDERS:
        package = base / provider
        source = package / "modules"
        policy = package / "policy.json"
        digest = lab.digest(source / provider / "plugin.so")
        runtime[provider] = lab.stage(cli, host, package / "scratch", source, policy, provider, digest, True)
        revoked = json.loads(policy.read_text())
        revoked["revoked_digests"] = [digest]
        invalid = package / "revoked.json"
        invalid.write_text(json.dumps(revoked))
        with unittest.TestCase().assertRaises(RuntimeError):
            lab.stage(cli, host, package / "blocked", source, invalid, provider, digest, True)
        lab.require(not (package / "blocked" / provider).exists(), "Installed a revoked package")
    # Reach the signed worker with the actual alias translator. Any missing
    # flags, incompatible parser or launcher-policy denial fails this test.
    aliases = commands(cli, runtime, c, base, public)
    for cmd in aliases:
        lab.refusal(cmd)
    for role in ("b-in", "r-out"):
        lab.refusal(lab.pbs_request(cli, runtime, base, role, {}))
    for provider, index, capability, message in (
        ("proxmox", 0, "b-in-vzdump", b"Explicit local vzdump launch authority required"),
        ("proxmox", 2, "r-out-guest", b"Explicit local guest creation authority required"),
        ("pbs", 3, "r-out-guest", b"Explicit local guest creation authority required"),
    ):
        policy = base / provider / "policy.json"
        data = json.loads(policy.read_text())
        data["approved"][provider]["roles"].remove(capability)
        reduced = base / provider / (capability + ".json")
        reduced.write_text(json.dumps(data))
        command = list(aliases[index])
        command[command.index("--policy") + 1] = reduced
        denied = lab.invoke(command)
        lab.require(denied.returncode == 2 and message in denied.stderr
                    and not denied.stdout, "Missing capability was not refused at admission")
    print("PASS offline CLI, two signed packages, two stores, six aliases, two PBS requests, "
          "two revocations and three missing capabilities. No live guest trial.")


class FieldTests(unittest.TestCase):
    def test_approval_is_bound_to_commit_run_attempt_and_artifacts(self):
        c = {"source_commit": "a" * 40, "run_id": "321", "run_attempt": "1"}
        keys = (lab.CLI, lab.HOST, *lab.PROVIDERS)
        ticket = dict(c, confirm=lab.ACCESS, helper="b" * 64, hashes=dict.fromkeys(keys, "c" * 64))
        lab.check_ticket(c, ticket, "b" * 64)
        for k in ("source_commit", "run_id", "run_attempt", "confirm", "helper"):
            with self.assertRaises(RuntimeError):
                lab.check_ticket(c, {**ticket, k: "wrong"}, "b" * 64)
        for k in keys:
            incomplete = {a: b for a, b in ticket["hashes"].items() if a != k}
            with self.assertRaises(RuntimeError):
                lab.check_ticket(c, dict(ticket, hashes=incomplete), "b" * 64)

    def test_root_private_file_permissions(self):
        key = Path("/private/fixture/identity").absolute()
        parent = SimpleNamespace(st_uid=0, st_mode=stat.S_IFDIR | 0o700)
        info = SimpleNamespace(st_uid=0, st_mode=stat.S_IFREG | 0o600, st_nlink=1, st_size=8)
        with mock.patch.object(Path, "resolve", return_value=key), \
                mock.patch.object(Path, "stat", return_value=parent), \
                mock.patch.object(Path, "lstat", autospec=True, side_effect=lambda p: info if p == key else parent):
            self.assertEqual(lab.protected(key), key)
            for attr, value in (("st_uid", 1000), ("st_nlink", 2), ("st_mode", stat.S_IFREG | 0o640),
                                ("st_mode", stat.S_IFLNK | 0o600)):
                with mock.patch.object(info, attr, value), self.assertRaises(RuntimeError):
                    lab.protected(key)
            parent.st_mode |= 0o002
            with self.assertRaises(RuntimeError):
                lab.protected(key)

    def test_binary_drift_rejected_before_provider_contact(self):
        with mock.patch.object(lab, "protected", side_effect=lambda p, **_: p), \
                mock.patch.object(lab.os, "access", return_value=True), \
                mock.patch.object(lab, "digest", return_value="b" * 64), \
                mock.patch.object(lab, "stage") as stage, self.assertRaises(RuntimeError):
            lab.installed_runtime({}, Path("unused"), {lab.CLI: "a" * 64})
        stage.assert_not_called()

    def test_denies_non_dispatch_before_io(self):
        env = {"GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "self-hosted",
               "GITHUB_EVENT_NAME": "push", "MB_PVE_PBS_FIELD": lab.ACCESS,
               "GITHUB_REPOSITORY": "desalvo/multi-backup"}
        with mock.patch.dict(os.environ, env, clear=True), mock.patch.object(lab, "run") as run:
            with self.assertRaises(RuntimeError):
                lab.launch()
            os.environ.update(GITHUB_EVENT_NAME="workflow_dispatch", RUNNER_ENVIRONMENT="github-hosted")
            with self.assertRaises(RuntimeError):
                lab.launch()
            run.assert_not_called()

    def test_no_root_checkout_execution(self):
        with mock.patch.object(lab, "private_json") as reader, self.assertRaises(RuntimeError):
            lab.approved()
        reader.assert_not_called()

    def test_text_initialization_and_missing_receipt(self):
        with tempfile.TemporaryDirectory() as work, mock.patch.object(lab, "run") as run:
            run.return_value = "Initialized age-encrypted chunk store (zstd); legacy archives untouched"
            lab.init_store("cli", Path(work) / "new", "unused")
            self.assertNotIn("--json", run.call_args.args[0])
            run.return_value = "{}"
            with self.assertRaises(RuntimeError):
                lab.init_store("cli", Path(work) / "bad", "unused")

    def test_ids_across_pbs_and_both_guest_types(self):
        c = config()
        self.assertEqual(lab.validate_ids(c), {111, 112, 113, 114})
        for bad in (102, 111, 112, 114, True, 99, "115"):
            c["pbs_vm"]["new_vmid"] = bad
            with self.assertRaises(RuntimeError):
                lab.validate_ids(c)

    def test_bad_date_or_storage(self):
        c = config()
        c["pbs_ct"]["time"] = "2026-02-31T12:23:34Z"
        with self.assertRaises(ValueError):
            lab.validate_ids(c)
        c = config()
        c["backup_storage"] = "-other"
        with self.assertRaises(RuntimeError):
            lab.validate_ids(c)

    def test_wrong_kind_occupied_or_unreadable_is_not_absent(self):
        with mock.patch.object(lab, "run") as run:
            for reply in ("[]", "{}", '[{"vmid":"222","type":"qemu"}]',
                          '[{"vmid":1,"type":"lxc"},{"vmid":1,"type":"qemu"}]'):
                run.return_value = reply
                with self.assertRaises(RuntimeError):
                    lab.cluster()
        with mock.patch.object(lab, "cluster", return_value={113: {"type": "lxc"}}), \
                mock.patch.object(lab, "receipt") as call, self.assertRaises(RuntimeError):
            lab.restore_guest("cli", {"pbs": []}, config(), "vm", Path("."))
        call.assert_not_called()

    def test_precise_guest_tag(self):
        with mock.patch.object(lab, "run") as run:
            row = {101: {"type": "qemu", "node": "lab"}}
            run.return_value = "tags: backup;mb-field-fixture;test"
            lab.source_check(config(), "vm", row)
            run.return_value = "tags: not-mb-field-fixture"
            with self.assertRaises(RuntimeError):
                lab.source_check(config(), "vm", row)

    def test_policy_requires_separate_capabilities_and_all_roles(self):
        for provider in lab.PROVIDERS:
            normal, extra = lab.roles(provider, True)
            manifest = {"id": provider, "library": "plugin.so", "sha256": "x", "roles": list(normal)}
            policy = {"approved": {provider: {"sha256": "x", "roles": list(normal | extra)}}}
            lab.check_roles(provider, True, manifest, policy, "x")
            for missing in normal | extra:
                policy["approved"][provider]["roles"] = list((normal | extra) - {missing})
                with self.assertRaises(RuntimeError):
                    lab.check_roles(provider, True, manifest, policy, "x")
            policy["approved"][provider]["roles"] = list(normal | extra)
            manifest["roles"].remove("r-out")
            with self.assertRaises(RuntimeError):
                lab.check_roles(provider, True, manifest, policy, "x")

    def test_missing_approval_and_deadline_stop_before_backup(self):
        with mock.patch.object(lab, "backup") as backup, mock.patch.object(lab, "installed_runtime",
                side_effect=RuntimeError("unauthorized")), mock.patch.object(lab, "preflight") as inspect:
            with self.assertRaises(RuntimeError):
                lab.field(config(), {}, Path("."))
            backup.assert_not_called()
            inspect.assert_not_called()
        with mock.patch.object(lab, "TASK", 1801), mock.patch.object(lab, "receipt") as receipt:
            with self.assertRaises(RuntimeError):
                lab.stage(None, None, None, None, None, None, None, False)
            receipt.assert_not_called()

    def test_only_exact_worker_rejection_is_eligible_for_repeat(self):
        with mock.patch.object(lab, "invoke") as invoke:
            for code, error in ((0, b""), (2, b"missing argument"), (1, b"permission denied"),
                                (2, b"Dynamic task deadline"), (3, lab.WORKER_ERROR)):
                invoke.return_value = subprocess.CompletedProcess([], code, b"", error)
                with self.assertRaises(RuntimeError):
                    lab.refusal([])
            invoke.return_value = subprocess.CompletedProcess([], 2, b"", lab.WORKER_ERROR)
            lab.refusal([])

    def test_duplicate_uses_exact_signed_args_and_checks_config(self):
        runtime = {"pbs": ["--module-root", "root", "--host", "host", "--policy", "policy",
                           "--timeout-seconds", "900"]}
        c = config()
        result = {"provider": "pbs", "source_storage": c["pbs_storage"], "kind": "vm",
                  "source_volid": lab.pbs_volume(c, "vm"), "source_vmid": 101, "new_vmid": 113,
                  "destination_storage": "new", "native_pve_guest_created": True,
                  "guest_boot_verified": False, "guest_content_verified": False,
                  "age_roundtrip_verified": False}
        with mock.patch.object(lab, "cluster", return_value={}), \
                mock.patch.object(lab, "receipt", return_value=result) as first, \
                mock.patch.object(lab, "refusal") as second, \
                mock.patch.object(lab, "stopped", side_effect=["before", "after"]), \
                self.assertRaisesRegex(RuntimeError, "Guest changed"):
            lab.restore_guest("cli", runtime, c, "vm", Path("."))
        self.assertEqual(first.call_args, second.call_args)
        self.assertIn("--operation-timeout-seconds", first.call_args.args[0])

    def test_running_or_onboot_guest_is_not_success(self):
        for state, config_text in (("running", "onboot: 0"), ("stopped", "onboot: 1"),
                                   ("stopped", "onboot: 0\nonboot: 1")):
            with mock.patch.object(lab, "run", side_effect=[config_text, "status: " + state]), \
                    mock.patch.object(lab, "cluster", return_value={110: {"node": "lab", "type": "qemu"}}), \
                    self.assertRaises(RuntimeError):
                lab.stopped("lab", "vm", 110)

    def test_ambiguous_authorization_rejected(self):
        with self.assertRaises(RuntimeError):
            lab.decode('{"approved": true, "approved": false}')
        with self.assertRaises(RuntimeError):
            lab.matches({"created": 1}, created=True)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--offline-cli"]:
        offline_cli(*map(Path, sys.argv[2:]))
    else:
        unittest.main()
