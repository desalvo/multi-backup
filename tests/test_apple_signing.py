"""Apple setup uses offline fixtures only. No Apple, GitHub or production private material."""

import hashlib
import io
import json
import os
import runpy
import stat
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import yaml

ROOT = Path(__file__).resolve().parents[1]
CI = ROOT / "scripts/ci"
CONTROL, KEYS, PACKAGE, LAB = [
    runpy.run_path(str(CI / ("apple-" + name + ".py"))) for name in ("control", "keys", "package", "lab")
]
FLOW = ROOT / CONTROL["FLOW"]
SHA = "a" * 40


def env():
    ref = "refs/heads/" + CONTROL["BRANCH"]
    return {
        "GITHUB_REPOSITORY": CONTROL["REPO"],
        "GITHUB_EVENT_NAME": "push",
        "GITHUB_REF": ref,
        "GITHUB_ACTOR": "desalvo",
        "GITHUB_TRIGGERING_ACTOR": "desalvo",
        "GITHUB_ACTOR_ID": "5843963",
        "RUNNER_ENVIRONMENT": "github-hosted",
        "GITHUB_RUN_ID": "11",
        "GITHUB_RUN_ATTEMPT": "2",
        "GITHUB_SHA": SHA,
        "APPLE_REQUEST": "csr-11-2",
        "GITHUB_WORKFLOW_REF": CONTROL["REPO"] + "/" + CONTROL["FLOW"] + "@" + ref,
    }


class AppleSigning(unittest.TestCase):
    def test_owner_only_on_exact_rerun(self):
        for op in ("csr", "recover", "import", "sign"):
            self.assertEqual(CONTROL["request"](dict(env(), APPLE_REQUEST=op + "-11-2")), op)
        for k, v in (
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("GITHUB_RUN_ATTEMPT", "3"),
            ("GITHUB_RUN_ID", "12"),
            ("GITHUB_REPOSITORY", "other/multi-backup"),
            ("GITHUB_ACTOR", "other"),
            ("GITHUB_TRIGGERING_ACTOR", "other"),
            ("GITHUB_ACTOR_ID", "1"),
            ("GITHUB_WORKFLOW_REF", "other"),
            ("RUNNER_ENVIRONMENT", "self-hosted"),
            ("GITHUB_REF", "refs/heads/main"),
            ("GITHUB_EVENT_NAME", "pull_request_target"),
            ("APPLE_REQUEST", "csr"),
            ("APPLE_REQUEST", "publish-11-2"),
        ):
            with self.subTest(k=k, v=v), self.assertRaises(ValueError):
                CONTROL["request"]({**env(), k: v})

    def test_environment_requires_owner_and_only_one_branch(self):
        reviewer = {"type": "User", "reviewer": {"login": "desalvo", "id": 5843963}}
        policy = {"protected_branches": False, "custom_branch_policies": True}
        rules = {"type": "required_reviewers", "reviewers": [reviewer]}
        data = {"protection_rules": [rules], "deployment_branch_policy": policy}
        entry = {"type": "branch", "name": CONTROL["BRANCH"]}
        policies = {"total_count": 1, "branch_policies": [entry]}
        check = CONTROL["restrictions"]
        check(data, policies)
        for bad in (
            dict(data, protection_rules=[]),
            dict(data, can_admins_bypass=True),
            dict(data, deployment_branch_policy=None),
            dict(data, protection_rules=[dict(rules, reviewers=[reviewer, reviewer])]),
            dict(data, protection_rules=[dict(rules, reviewers=[dict(reviewer, type="Team")])]),
        ):
            with self.assertRaises(ValueError):
                check(bad, policies)
        for row in (dict(entry, type="tag"), dict(entry, name="*"), dict(entry, name="main")):
            with self.assertRaises(ValueError):
                check(data, dict(policies, branch_policies=[row]))
        with self.assertRaises(ValueError):
            check(data, dict(policies, total_count=2))

    def test_both_real_runs_must_match_source(self):
        repo = {"full_name": "desalvo/multi-backup"}
        run = {
            "head_sha": SHA,
            "head_branch": CONTROL["BRANCH"],
            "event": "push",
            "head_repository": repo,
            "repository": repo,
            "path": ".github/workflows/ci.yml",
            "head_commit": {"message": "candidate [full-ci]"},
            "status": "completed",
            "conclusion": "success",
            "run_attempt": 1,
            "id": 13,
        }
        validate = CONTROL["verify_run"]
        self.assertEqual(validate(run, SHA, "ci.yml"), 13)
        for k, v in (
            ("head_sha", "b" * 40),
            ("event", "workflow_dispatch"),
            ("head_branch", "main"),
            ("run_attempt", 2),
            ("status", "queued"),
            ("conclusion", "failure"),
            ("head_repository", {"full_name": "fork/multi-backup"}),
            ("head_commit", {"message": "docs"}),
            ("path", ".github/workflows/rc-qualification.yml"),
        ):
            with self.assertRaises(ValueError):
                validate({**run, k: v}, SHA, "ci.yml")

    def test_provider_downloads_are_digest_bound(self):
        get = CONTROL["download"]
        rows = [
            {
                "name": "apple-input-" + kind + "-arm64",
                "id": i + 1,
                "expired": False,
                "workflow_run": {"id": 12, "head_sha": SHA},
                "size_in_bytes": 6,
                "digest": "sha256:" + hashlib.sha256(b"sample").hexdigest(),
            }
            for i, kind in enumerate(("agent", "desktop"))
        ]

        def execute(data, bad):
            def api(url, binary=False):
                return b"sample" if binary else {"total_count": len(data), "artifacts": data}

            with tempfile.TemporaryDirectory() as d, patch.dict(get.__globals__, {"api": api}):
                if bad:
                    with self.assertRaises(ValueError):
                        get("arm64", 12, SHA, Path(d))
                else:
                    get("arm64", 12, SHA, Path(d))
                    self.assertEqual((Path(d) / "desktop.zip").read_bytes(), b"sample")

        execute(rows, False)
        for data in (
            rows[1:],
            rows + rows,
            [dict(rows[0], digest="sha256:00"), rows[1]],
            [dict(rows[0], expired=True), rows[1]],
        ):
            execute(data, True)

    def test_disposable_keys_csr_certificate_pair_roundtrip(self):
        with tempfile.TemporaryDirectory() as d:
            LAB["exercise"](Path(d))

    def test_pending_state_is_not_signing_state_and_cannot_rotate_implicitly(self):
        provision = KEYS["provision"]
        with tempfile.TemporaryDirectory() as d, patch.dict(os.environ, {}, clear=True):
            for op in ("recover", "unknown"):
                with self.assertRaises(ValueError):
                    provision(Path(d), op, Path(d))
            for name in ("MB_APPLE_PENDING", "MB_APPLE_IDENTITIES"):
                with patch.dict(os.environ, {name: "already exists"}), self.assertRaises(ValueError):
                    provision(Path(d), "csr", Path(d))
            raw = KEYS["packed"]("pending", {"Application": "x", "Installer": "y"})
            with self.assertRaises(ValueError):
                KEYS["state"](raw, "active")
            with self.assertRaises(ValueError):
                KEYS["decode"]("%%%")

    def test_setup_writes_only_environment_secrets_and_refuses_overwrite(self):
        store = KEYS["store"]
        calls = []

        def gh(args, value=None):
            calls.append((args, value))
            if args[0] == "api" and "?" in args[-1]:
                return json.dumps({"secrets": [], "total_count": 0})
            return json.dumps({"name": KEYS["PENDING"]})

        with patch.dict(store.__globals__, {"gh": gh}):
            store(KEYS["PENDING"], "example")
            self.assertEqual(
                calls[1],
                (
                    [
                        "secret",
                        "set",
                        "MB_APPLE_PENDING",
                        "--env",
                        "apple-signing",
                        "--repo",
                        "desalvo/multi-backup",
                    ],
                    b"example",
                ),
            )
        for vals in (
            {"secrets": [{"name": KEYS["PENDING"]}], "total_count": 1},
            {"secrets": [], "total_count": 101},
        ):
            with (
                patch.dict(store.__globals__, {"gh": lambda args, response=vals: json.dumps(response)}),
                self.assertRaises(ValueError),
            ):
                store(KEYS["PENDING"], "example")

    def test_pkcs12_rejects_mismatched_der_and_untrusted_certificate(self):
        issue = KEYS["issue"]
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            pending = KEYS["state"](KEYS["enroll"](root), "pending")
            app = LAB["fixture"](root, "Application", root / "Application.key")
            cer = KEYS["encode"](app.read_bytes())
            sub = root / "test"
            sub.mkdir()
            calls = []

            def refuse(argv, *args):
                if "-issuer" in argv:
                    return b"issuer=\nCN=Developer ID Certification Authority\nO=Apple Inc.\n"
                if argv[0] == "/usr/bin/security":
                    calls.append(argv[1])
                    raise ValueError("untrusted")
                return KEYS["run"](argv, *args)

            with patch.dict(issue.__globals__, {"run": refuse}), self.assertRaises(ValueError):
                issue(sub, pending, {"Application": cer}, LAB["TEAM"])
            self.assertEqual(calls, ["verify-cert"])

    def test_exact_package_paths_and_no_archives_or_links(self):
        def read(entries):
            buf = io.BytesIO()
            with zipfile.ZipFile(buf, "w") as out:
                for path, mode in entries:
                    zi = zipfile.ZipInfo(path)
                    zi.external_attr = mode << 16
                    out.writestr(zi, b"test")
            return PACKAGE["unpack"](buf, "agent")

        name = PACKAGE["BIN"]
        valid = (name, stat.S_IFREG)
        self.assertEqual(read([valid]), {name: b"test"})
        for rows in (
            [],
            [(name, stat.S_IFLNK)],
            [valid, ("a", 0)],
            [("../" + name, 0)],
            [(name + ".zip", 0)],
        ):
            with self.assertRaises(ValueError):
                read(rows)
        self.assertFalse(any("Pillow" in x for x in PACKAGE["FILES"]["desktop"]))
        with self.assertRaises(ValueError):
            PACKAGE["validate"]({name: b"not Mach-O"}, "agent", "arm64")

    def test_installer_chain_and_leaf_fingerprint(self):
        check = PACKAGE["check_installer"]
        row = {"name": "Developer ID Installer: Example (LAB0000000)", "fingerprint": "ab" * 32}
        status = "Status: signed by a developer certificate issued by Apple for distribution"
        proof = "\n".join([
            'Package "candidate.pkg":', "   " + status,
            "   Signed with a trusted timestamp on: 2027-01-01 01:00:00 +0000",
            "   Certificate Chain:", "    1. " + row["name"], "       Expires: later",
            "       SHA256 Fingerprint:", "          " + "AB " * 22, "          " + "AB " * 10,
            "       " + "-" * 72, "    2. Developer ID Certification Authority",
            "       SHA256 Fingerprint: " + "BC" * 32, "    3. Apple Root CA",
            "       SHA256 Fingerprint: " + "DE" * 32,
        ])
        check(proof, row)
        for system in ("macOS", "Mac OS X"):
            check(proof.replace(status, "Status: signed by a certificate trusted by " + system), row)
        for bad in (
            proof.replace(status, status + " (expired)"),
            proof.replace(status, "Status: no signature"),
            proof.replace(status, "Status: signed by a certificate trusted by a different service"),
            proof.replace(status, "Status: invalid\n" + status),
            proof.replace("Installer:", "Application:"),
            proof.replace("LAB0000000", "LAB0000001"),
            proof.replace("Apple Root CA", "Other Apple Root CA"),
            proof.replace("2. Developer", "3. Developer"),
            proof.replace("AB ", "AC ", 1),
            proof.replace("AB ", "", 1),
            proof.replace("AB ", "AB AB ", 1),
            proof.replace("SHA256 Fingerprint:", "SHA256 Fingerprint:\nSHA256 Fingerprint:", 1),
        ):
            with self.assertRaises(ValueError):
                check(bad, row)
        for other in ("bc", "de"):
            with self.assertRaises(ValueError):
                check(proof, dict(row, fingerprint=other * 32))

    def test_signing_diagnostic_keeps_only_safe_locations(self):
        canary = "private-credential-never-print"
        fn = PACKAGE["check_installer"]
        with patch.dict(fn.__globals__, {"require": lambda *_: (_ for _ in ()).throw(ValueError(canary))}):
            try:
                fn(canary, {})
            except ValueError as exc:
                message = PACKAGE["diagnostic"](exc)
            else:
                self.fail("invalid package accepted")
        self.assertRegex(message, r"^Apple signing stopped \(ValueError\) at check_installer line [0-9]+$")
        self.assertNotIn(canary, message)
        self.assertNotIn(canary, PACKAGE["diagnostic"](type(canary, (Exception,), {})(canary)))

    def test_only_accepted_notarizations(self):
        val = "12345678-9999-9999-9999-123456789abc"
        self.assertEqual(PACKAGE["accepted"]({"status": "Accepted", "id": val}), val)
        for status in ("Invalid", "Rejected", "In Progress", "accepted", ""):
            with self.assertRaises(ValueError):
                PACKAGE["accepted"]({"status": status, "id": val})
        with self.assertRaises(ValueError):
            PACKAGE["accepted"]({"status": "Accepted", "id": "bad"})

    def test_workflow_boundaries(self):
        workflow = yaml.safe_load(FLOW.read_text("utf8"))
        self.assertEqual(workflow["permissions"], {"contents": "read", "actions": "read"})
        self.assertEqual(workflow[True], {"push": {"branches": [CONTROL["BRANCH"]]}})
        jobs = workflow["jobs"]
        self.assertEqual(jobs["register"]["environment"], "apple-signing")
        self.assertNotIn("environment", jobs["instructions"])
        self.assertEqual(jobs["instructions"]["permissions"], {})
        self.assertIn("sign-$GITHUB_RUN_ID-2", str(jobs["instructions"]["steps"]))
        for job in ("register", "plan", "instructions"):
            self.assertNotIn("secrets.", str(jobs[job]))
        for job in ("candidate", "identities"):
            self.assertEqual(jobs[job]["needs"], "plan")
            self.assertIn("github.run_attempt > 1", jobs[job]["if"])
            self.assertEqual(jobs[job]["environment"], "apple-signing")
            self.assertNotIn("self-hosted", str(jobs[job]))
        self.assertNotIn("APPLE_SETUP_TOKEN", str(jobs["candidate"]))
        self.assertNotIn("NOTARY_API", str(jobs["identities"]))
        self.assertIn("apple-control.py fetch", str(jobs["candidate"]))
        for job in jobs.values():
            for step in job["steps"]:
                if "uses" in step:
                    self.assertRegex(step["uses"], "@[0-9a-f]{40}$")
                    if "upload-artifact" in step["uses"]:
                        for path in step["with"]["path"].splitlines():
                            self.assertTrue(
                                path.endswith((".certSigningRequest", ".dmg", ".pkg", "/receipt.json"))
                            )
        ci = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertNotIn("MB_APPLE_IDENTITIES", ci)
        for kind in ("desktop", "agent"):
            self.assertIn("apple-package.py stage " + kind, ci)
            self.assertIn("apple-input-" + kind, ci)
        self.assertIn("STABLE BLOCKED", (ROOT / ".github/workflows/build-rust-release.yml").read_text())
