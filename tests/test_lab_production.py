"""Production laboratory boundaries and signed measurement integrity."""

import copy
import os
import runpy
import shutil
import subprocess
from unittest import mock
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GATE = runpy.run_path(str(ROOT / "scripts/ci/lab-production.py"))
LAB = GATE["LAB"]
META = {
    "source_sha": "1" * 40,
    "run_id": "321",
    "run_attempt": "1",
    "scope": "disposable_ci_signer",
}


def fixture():
    row = {
        "id": "afs",
        "roles": ["b-out"],
        "arch": "aarch64",
        "module_sha256": "1" * 64,
        "signer_sha256": "2" * 64,
        "package_sha256": "3" * 64,
        "manifest_sha256": "4" * 64,
        "recovery": {"ciphertext_sha256": "5" * 64},
    }
    ctx = LAB["binding"](META, row, "b-out")
    seed = os.urandom(32).hex()
    result = LAB["digest"](LAB["payload"](ctx, seed))
    row["role_archives"] = {
        "b-out": {
            "seed": seed,
            "input_sha256": result,
            "readback_sha256": result,
            "restored_sha256": result,
            "archive_sha256": "6" * 64,
            "denied": ["wrong_identity", "truncation", "overwrite"],
        }
    }
    return row, ctx, row["role_archives"]["b-out"]


class Laboratory(unittest.TestCase):
    def test_timeout_never_counts_as_denial_or_echoes_arguments(self):
        import traceback
        args = ["command", "private-argument"]
        for reject in (True, False):
            with mock.patch.object(subprocess, "run", side_effect=subprocess.TimeoutExpired(args, 60)):
                try:
                    LAB["run"](args, reject=reject)
                except ValueError as exc:
                    self.assertIn("timed out", str(exc))
                    self.assertNotIn(args[1], traceback.format_exc())
                else:
                    self.fail("Timeout was accepted")

    def test_exact_context_and_replay(self):
        _, ctx, observed = fixture()
        used = set()
        LAB["validate"](ctx, observed, used)
        for key in ctx:
            with self.subTest(key=key), self.assertRaises(ValueError):
                LAB["validate"]({**ctx, key: "different"}, observed, set())
        for conflict in (used, {observed["seed"]}, {observed["archive_sha256"]}):
            with self.assertRaises(ValueError):
                LAB["validate"](ctx, observed, conflict)

    def test_bad_evidence(self):
        _, ctx, observed = fixture()
        for key in observed:
            with self.subTest(key=key), self.assertRaises(ValueError):
                LAB["validate"](
                    ctx, {**observed, key: [] if key == "denied" else False}, set()
                )
        for change in (
            {"denied": observed["denied"][:-1]},
            {"seed": "e" * 64},
            {"archive_sha256": observed["input_sha256"]},
            {"approval": True},
        ):
            with self.assertRaises(ValueError):
                LAB["validate"](ctx, {**observed, **change}, set())

    def test_no_other_caller(self):
        ref = "refs/heads/feature/r423-independent-virtual-storage"
        env = {
            "GITHUB_REPOSITORY": "desalvo/multi-backup",
            "GITHUB_REF": ref,
            "GITHUB_EVENT_NAME": "push",
            "GITHUB_ACTIONS": "true",
            "RUNNER_ENVIRONMENT": "github-hosted",
            "GITHUB_JOB": "production-gate",
            "GITHUB_SHA": META["source_sha"],
            "GITHUB_WORKFLOW_SHA": META["source_sha"],
            "GITHUB_WORKFLOW_REF": "desalvo/multi-backup/.github/workflows/ci.yml@"
            + ref,
            "LAB_MATRIX_SHA256": "f" * 64,
        }
        self.assertEqual(GATE["caller"](env), env["LAB_MATRIX_SHA256"])
        with self.assertRaises(ValueError):
            GATE["caller"](dict(env, GITHUB_JOB="publish-container"))
        for job in ("production-gate", "production-module-lab"):
            target = dict(env, GITHUB_JOB=job)
            self.assertEqual(GATE["caller"](target), env["LAB_MATRIX_SHA256"])
            for k in target:
                with self.subTest(job=job, key=k), self.assertRaises(ValueError):
                    GATE["caller"]({**target, k: ""})
        for ref in ("refs/heads/main", "refs/tags/v0.1.0", "refs/pull/42/merge"):
            with self.assertRaises(ValueError):
                GATE["caller"](dict(env, GITHUB_REF=ref))

    def test_digest_file_and_duplicate_fields(self):
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw).resolve() / "data"
            path.write_bytes(b'{"x":1}')
            pin = LAB["digest"](path.read_bytes())
            self.assertEqual(GATE["load_matrix"](path, pin), {"x": 1})
            path.write_bytes(b'{"x":2}')
            with self.assertRaises(ValueError):
                GATE["load_matrix"](path, pin)
            for raw_bytes in (
                b'{"x":1,"x":1}',
                b'{"value":NaN}',
                b"[]",
                b"A" * (4 * 1024 * 1024 + 1),
            ):
                path.write_bytes(raw_bytes)
                with self.assertRaises(ValueError):
                    GATE["load_matrix"](path, LAB["digest"](raw_bytes))

    @unittest.skipUnless(
        sys.platform == "linux" and shutil.which("openssl"), "Linux signing runner"
    )
    def test_signed_observation_rejects_rebinding_and_bad_scope(self):
        with tempfile.TemporaryDirectory() as raw:
            key = Path(raw) / "disposable"
            LAB["run"](["openssl", "genpkey", "-algorithm", "ED25519", "-out", key])
            pub = LAB["run"](
                ["openssl", "pkey", "-in", key, "-pubout", "-outform", "DER"]
            )[-32:]
            row, _, obs = fixture()
            row["signer_sha256"] = LAB["digest"](pub)
            body = LAB["payload"](LAB["binding"](META, row, "b-out"), obs["seed"])
            for field in ("input_sha256", "readback_sha256", "restored_sha256"):
                obs[field] = LAB["digest"](body)
            LAB["sign"](META, row, key, pub)
            LAB["check_all"](META, [row])
            for bad in (dict(META, run_attempt="2"), dict(META, run_id="987")):
                with self.assertRaises(ValueError):
                    LAB["verify"](bad, row)
            for field in (
                "arch",
                "roles",
                "module_sha256",
                "signer_sha256",
                "role_archives",
                "versioned_lab",
            ):
                with self.subTest(key=field), self.assertRaises(ValueError):
                    LAB["verify"](META, {**row, field: "other"})
            other = copy.deepcopy(row)
            other.pop("lab_signature")
            other["role_archives"].clear()
            LAB["sign"](META, other, key, pub)
            with self.assertRaises(ValueError):
                LAB["check_all"](META, [other])

    def test_release_routes_have_no_lab_option(self):
        for name in ("rc-preflight-r218", "build-rust-release"):
            self.assertNotIn(
                "--production-lab", (ROOT / f".github/workflows/{name}.yml").read_text()
            )
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertEqual(workflow.count("--production-lab"), 2)
        for job in ("production-gate", "production-module-lab"):
            steps = workflow.split("  " + job + ":\n")[1].split("\n\n  ", 1)[0]
            self.assertEqual(steps.count("--production-lab"), 1)
            for required in (
                "check-agid-security.py --require-complete",
                "check-dynamic-migration.py --require-complete",
                "needs.signed-candidate-lifecycle.outputs.matrix_sha256",
                "github.run_attempt }}-signed-candidate-package-matrix",
            ):
                self.assertIn(required, steps)
        early = workflow.split("  production-module-lab:\n")[1].split(
            "  production-gate:\n"
        )[0]
        self.assertIn(
            "needs: [mandatory-security-scan, signed-candidate-lifecycle, cloud-ram-fuse-contract]",
            early,
        )
        self.assertIn("github.event_name == 'push'", early)
        self.assertIn("github.ref == 'refs/heads/" + GATE["BRANCH"] + "'", early)
        self.assertIn("contents: read", early)
        self.assertNotIn("secrets.", early)
        self.assertNotIn("write", early)
        self.assertNotIn("needs.production-module-lab", workflow)
        self.assertIn(
            "needs.signed-candidate-lifecycle.outputs.matrix_sha256", workflow
        )
        self.assertIn("check-agid-security.py --require-complete", workflow)
        for job in ("publish-container", "native-release"):
            condition = workflow.split("  " + job + ":\n")[1].split("    permissions:")[
                0
            ]
            self.assertIn("refs/heads/main", condition)
            self.assertNotIn(GATE["BRANCH"], condition)


GEN = GATE["RC"]["script"]("lab-generations")


def generations(name):
    """Synthetic unit test records, without a package signature."""
    full, delta = [LAB["digest"](b) for b in GEN["exports"](META, name)]
    proof = dict(
        roles=list(GEN["ROLES"][name]),
        generations=[
            dict(kind="full", id="1"*64, parent=None, chunks=["2"*64, "3"*64],
                 manifest_sha256="4"*64, restored_sha256=full),
            dict(kind="incremental", id="5"*64, parent="1"*64, chunks=["2"*64, "6"*64],
                 manifest_sha256="7"*64, restored_sha256=delta),
        ],
        denied=list(GEN["DENIED"]),
    )
    if name in GEN["MEDIA"]:
        proof["offline_r_out_sha256"] = full
        proof["denied"].append("media_overwrite")
    return proof


class VersionedRecovery(unittest.TestCase):
    def test_exact_membership_and_partial_grants(self):
        inventory = GATE["PKG"]["inventory"]()
        rows = {}
        for name, roles in inventory.items():
            extra = GEN["ROLES"].get(name, [])
            self.assertLessEqual(set(extra), set(roles))
            rows[name] = dict(family="test", recovery_fixture=None, scope=None,
                              eligible=sorted(set(roles) - set(extra)), excluded_preview=extra)
        result = GEN["scope"](rows)
        self.assertEqual((result["eligible_roles"], result["service_eligible_roles"],
                          result["lab_only_roles"], result["excluded_preview_roles"]),
                         (284, 166, 118, 0))
        for name in ("pbs", "github"):
            self.assertEqual(result["providers"][name]["lab_only"], ["r-out"])
        rows["github"].update(eligible=["r-out"], excluded_preview=["b-in"])
        with self.assertRaises(ValueError):
            GEN["scope"](rows)

    def test_two_generations_reject_replay_and_substitution(self):
        observed = generations("afs")
        used = set()
        GEN["validate"](META, "afs", observed, used)
        with self.assertRaises(ValueError):
            GEN["validate"](META, "afs", observed, used)
        for label in META:
            with self.subTest(key=label), self.assertRaises(ValueError):
                GEN["validate"]({**META, label: "different"}, "afs", observed, set())
        with self.assertRaises(ValueError):
            GEN["validate"](META, "icloud", observed, set())
        for field in ("id", "kind", "parent", "chunks", "manifest_sha256", "restored_sha256"):
            changed = copy.deepcopy(observed)
            full, delta = changed["generations"]
            delta[field] = full[field]
            with self.subTest(field=field), self.assertRaises(ValueError):
                GEN["validate"](META, "afs", changed, set())
        for change in (dict(denied=observed["denied"][:-1]), dict(roles=["b-in"]),
                       dict(service_approved=True)):
            with self.assertRaises(ValueError):
                GEN["validate"](META, "afs", {**observed, **change}, set())

    def test_signed_matrix_requires_both_architectures(self):
        with self.assertRaises(ValueError):
            GEN["check"](META, [])

    def test_offline_media_and_no_overwrite_required(self):
        for name in ("ovirt", "pbs", "proxmox"):
            with self.subTest(name=name):
                observed = generations(name)
                GEN["validate"](META, name, observed, set())
                for field in ("offline_r_out_sha256", "denied"):
                    changed = copy.deepcopy(observed)
                    del changed[field]
                    with self.assertRaises(ValueError):
                        GEN["validate"](META, name, changed, set())

    def test_unsafe_recovery_rejected(self):
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw).resolve()
            data = root / "data.bin"
            data.write_bytes(b"exact")
            with self.assertRaises(ValueError):
                GEN["compare_file"](root, data.name, b"wrong")
            self.assertEqual(GEN["compare_file"](root, data.name, b"exact"),
                             LAB["digest"](b"exact"))
            os.link(data, root / "alias")
            with self.assertRaises(ValueError):
                GEN["compare_file"](root, data.name, b"exact")
