"""Small synthetic ZIPs exercise the offline checker. They are never published."""
import copy
import hashlib
import json
from pathlib import Path
import runpy
import stat
import tempfile
import unittest
import warnings
import zipfile

ROOT = Path(__file__).resolve().parents[1]
v = runpy.run_path(str(ROOT / "scripts/ci/verify-technical-rc.py"))
script = v["script"]
SHA = "a" * 40
RUN = "12345"
ATTEMPT = "2"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(data):
    return json.dumps(data, sort_keys=True).encode()


def sample():
    native = script("readiness-r240")
    expansion = script("check-provider-expansion")
    providers = json.loads((ROOT / "docs/PROVIDER_EXPANSION_BACKLOG.json").read_bytes())["proposals"]
    inventory = script("signed-candidate-packages")["inventory"]()
    compiled = sorted(inventory.keys() - {p["id"] for p in providers})
    catalog, rows = [], {}
    for pid in compiled:
        role = tuple("preview" if r in inventory[pid] else "unsupported" for r in expansion["ROLES"])
        role, scope = native["READY_ROLES"].get(pid, (role, None))
        access = ("personal" if pid in native["PERSONAL"] else
                  "administrative" if pid in native["ADMINISTRATIVE"] else "hybrid")
        entry = dict(zip(native["FIELDS"], role, strict=True))
        entry.update(id=pid, ready_scope=scope + "; fixture" if scope else None, access_scope=access)
        catalog.append(entry)
        mapping = dict(zip(expansion["ROLES"], role, strict=True))
        rows[pid] = dict(family="legacy", scope=entry["ready_scope"],
                         eligible=sorted(k for k, s in mapping.items() if s == "ready"),
                         excluded_preview=sorted(k for k, s in mapping.items() if s == "preview"))
    for item in providers:
        scope = item.get("scoped_readiness")
        rows[item["id"]] = dict(family="expansion",
            scope={k: scope[k] for k in ("scope_it", "scope_en", "source_commit")} if scope else None,
            eligible=sorted(k for k, s in item["role_status"].items() if s == "ready_scoped"),
            excluded_preview=sorted(k for k, s in item["role_status"].items() if s == "preview"))
    lab = script("provider-recovery")
    for name in rows:
        rows[name]["recovery_fixture"] = (None if name not in lab["plan"]() else
                "disposable_service" if name in lab["SERVICES"] else "artifact_only")
    readiness = dict(source_sha=SHA, run_id=RUN, plugins=catalog, counts=native["validate"](catalog),
                     default_access_counts=native["validate_access"](catalog), plugin_count=len(catalog),
                     personal_and_delegated_server_execution_qualified=False, **native["role_summary"](catalog))
    identity = dict(run_id=RUN, run_attempt=ATTEMPT)
    limits = dict(channel="technical-rc-unsigned", release_authorized=False, production_qualified=False)
    fields = dict.fromkeys(v["FIELD_CHECKS"], False)
    gate = dict(**identity, source_sha=SHA, branch=v["TRIAL"]["BRANCH"], project="multi-backup",
                lifecycle="success", ram_fuse="success", technical_trial=True, rc_software_qualified=True,
                unsigned_candidate_software_gate=True, stable_release_certified=False, **fields,
                jobs=dict.fromkeys(script("assemble-rc-r236")["REQUIRED_FAMILIES"], "success"))
    proof = dict(**identity, **limits, source_commit=SHA, **script("lab-generations")["scope"](rows),
                 approvals_issued=0, package_recoveries=180, package_tests=180, windows_cases=34,
                 recovery_modules_matched=21, package_tests_ignored=0, linux_ci_wheels=1,
                 package_test_signer="disposable_ci_signer", agid_regressions=132,
                 pending_formal_reviews=script("check-agid-security")["REQUIRED"],
                 migration=dict(providers=90, roles=284, static_removed_providers=90, static_removed_roles=284,
                                fully_migrated=0, migration_role_counts={"dynamic_candidate": 284}),
                 receipt_sha256={k + "/" + n: digest(n.encode()) for k, names in v["RECEIPTS"].items()
                                 for n in names})
    docs = {name: b"synthetic fixture\n" for name in v["METADATA"]}
    docs.update({name: bytes([i]) * 16384 for i, name in enumerate(sorted(v["ASSETS"]), 1)})
    manifest = dict(**limits, **identity, source_sha=SHA, version="0.1.0", rc_software_qualified=True,
                    lab_profile="native-versioned-recovery-v1", lab_only_roles=118,
                    eligible_roles=284, service_eligible_roles=166,
                    stable_release_certified=False, physical_hardware_required=False, field_evidence=fields,
                    assets=[dict(name=n, bytes=len(docs[n]), sha256=digest(docs[n])) for n in sorted(v["ASSETS"])],
                    technical_scope_sha256=digest(encoded(proof)))
    docs.update({"RC-MANIFEST.json": encoded(manifest), "GATE-EVIDENCE.json": encoded(gate),
                 "TECHNICAL-SCOPE.json": encoded(proof), "PLUGIN_READINESS.json": encoded(readiness)})
    return docs


class VerifyBundle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.docs = sample()

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / "bundle.zip"

    def write(self, files, extra=None, link=None, corrupt_sums=False):
        sums = "".join(f"{digest(blob)}  {name}\n" for name, blob in files.items()).encode()
        with zipfile.ZipFile(self.path, "w", compression=zipfile.ZIP_DEFLATED) as z:
            for name, blob in files.items():
                if name == link:
                    info = zipfile.ZipInfo(name)
                    info.external_attr = (stat.S_IFLNK | 0o777) << 16
                    z.writestr(info, blob)
                else:
                    z.writestr(name, blob)
            z.writestr("SHA256SUMS", sums[1:] if corrupt_sums else sums)
            if extra:
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore", UserWarning)
                    z.writestr(extra, b"extra")
        return digest(self.path.read_bytes())

    def test_complete_zip_no_extraction_or_assumed_receipts(self):
        result = v["verify"](self.path, self.write(self.docs), SHA, RUN, ATTEMPT)
        self.assertEqual(result["eligible_roles"], 284)
        self.assertEqual(result["service_eligible_roles"], 166)
        self.assertEqual(result["lab_only_roles"], 118)
        self.assertEqual(result["excluded_preview_roles"], 0)
        self.assertFalse(result["external_receipts_checked"])
        self.assertEqual(list(self.path.parent.iterdir()), [self.path])

    def test_missing_checksum_digit_despite_valid_outer_digest(self):
        sha = self.write(self.docs, corrupt_sums=True)
        with self.assertRaisesRegex(ValueError, "checksum inventory"):
            v["verify"](self.path, sha, SHA, RUN, ATTEMPT)

    def test_trusted_external_identity_and_real_file_required(self):
        sha = self.write(self.docs)
        for args in (("0"*64, SHA, RUN, ATTEMPT), (sha, "f"*40, RUN, ATTEMPT),
                     (sha, SHA, RUN, "02"), (sha, SHA, RUN, "1"), (sha, SHA, "99999", ATTEMPT)):
            with self.subTest(args=args), self.assertRaises(ValueError):
                v["verify"](self.path, *args)
        link = self.path.with_name("link")
        link.symlink_to(self.path)
        with self.assertRaises(ValueError):
            v["verify"](link, sha, SHA, RUN, ATTEMPT)

    def test_unexpected_or_duplicate_members_and_links(self):
        for kwargs in ({"extra": "../bad"}, {"extra": "README.txt"}, {"link": "README.txt"}):
            with self.subTest(kwargs=kwargs), self.assertRaises(ValueError):
                v["verify"](self.path, self.write(self.docs, **kwargs), SHA, RUN, ATTEMPT)
        docs = dict(self.docs)
        del docs[next(iter(v["ASSETS"]))]
        with self.assertRaises(ValueError):
            v["verify"](self.path, self.write(docs), SHA, RUN, ATTEMPT)

    def test_rehashed_bundle_cannot_swap_packages_roles_or_release_claims(self):
        for name, key, wrong in (
            ("GATE-EVIDENCE", "run_attempt", "1"), ("GATE-EVIDENCE", "jobs", {}),
            ("PLUGIN_READINESS", "run_id", "4"), ("RC-MANIFEST", "release_authorized", True),
            ("PLUGIN_READINESS", "plugin_count", 36), ("TECHNICAL-SCOPE", "schema", True),
            ("TECHNICAL-SCOPE", "recovery_modules_matched", 20),
            ("TECHNICAL-SCOPE", "package_tests_ignored", -1),
            ("RC-MANIFEST", "stable_release_certified", True), ("TECHNICAL-SCOPE", "approvals_issued", False),
            ("TECHNICAL-SCOPE", "receipt_sha256", {}), ("TECHNICAL-SCOPE", "windows_cases", 32),
            ("TECHNICAL-SCOPE", "lab_only_roles", 0), ("RC-MANIFEST", "service_eligible_roles", 284),
            ("TECHNICAL-SCOPE", "lab_profile", "live"), ("TECHNICAL-SCOPE", "schema", 1),
            ("TECHNICAL-SCOPE", "service_approved", True), ("RC-MANIFEST", "service_approved", True),
            ("TECHNICAL-SCOPE", "providers", "swap"), ("TECHNICAL-SCOPE", "migration", {}),
        ):
            docs = dict(self.docs)
            obj = json.loads(docs[name + ".json"])
            if wrong == "swap":
                row = obj[key]["github"]
                row["service_eligible"], row["lab_only"] = row["lab_only"], row["service_eligible"]
            else:
                obj[key] = wrong
            docs[name + ".json"] = encoded(obj)
            if name == "TECHNICAL-SCOPE":
                manifest = json.loads(docs["RC-MANIFEST.json"])
                manifest["technical_scope_sha256"] = digest(docs["TECHNICAL-SCOPE.json"])
                docs["RC-MANIFEST.json"] = encoded(manifest)
            with self.subTest(name=name, key=key), self.assertRaises(ValueError):
                v["verify"](self.path, self.write(docs), SHA, RUN, ATTEMPT)
        docs = dict(self.docs)
        docs[next(iter(v["ASSETS"]))] = b"x"*16384
        with self.assertRaises(ValueError):
            v["verify"](self.path, self.write(docs), SHA, RUN, ATTEMPT)

    def test_duplicate_keys_and_invalid_values(self):
        for raw in (b'{"x":0,"x":1}', b'{"a":{"x":1,"x":0}}', b'{"x":NaN}', b'[]'):
            with self.assertRaises(ValueError):
                v["decode"](raw)

    def test_control_receipts_must_agree_without_promoting_reviews(self):
        names = sorted(script("check-agid-security")["REQUIRED"])
        common = dict(pending=names, source_commit=SHA, source_sha256="b" * 64)
        index = dict(common, scope="review_index_only")
        proof = dict(source_commit=SHA, agid_regressions=len(names), pending_formal_reviews=names)
        controls = dict(common, scope="regression_evidence_only", approvals_issued=0,
                        individual_tests=len(names), checks_passed=len(names),
                        test_counts=dict.fromkeys(names, 1),
                        controls={n: dict(checks=[n], pending_independent_review=True) for n in names})
        v["check_controls"](controls, index, proof)
        for field, value in (("pending", []), ("test_counts", {}), ("source_commit", "c" * 40),
                             ("individual_tests", 100), ("approvals_issued", 1), ("checks_passed", 0)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                v["check_controls"]({**controls, field: value}, index, proof)
        controls["controls"][names[0]]["pending_independent_review"] = False
        with self.assertRaises(ValueError):
            v["check_controls"](controls, index, proof)

        for row in controls["controls"].values():
            del row["pending_independent_review"]
            row["pending_internal_review"] = True
        v["check_controls"](controls, index, proof)
        controls["controls"][names[0]]["pending_independent_review"] = True
        with self.assertRaises(ValueError):
            v["check_controls"](controls, index, proof)

    def test_receipt_inventory_is_required_if_requested(self):
        sha = self.write(self.docs)
        with self.assertRaises(ValueError):
            v["verify"](self.path, sha, SHA, RUN, ATTEMPT, self.path.parent)
        proof = copy.deepcopy(json.loads(self.docs["TECHNICAL-SCOPE.json"]))
        receipts = self.path.parent / "receipts"
        for group, files in v["RECEIPTS"].items():
            (receipts / group).mkdir(parents=True)
            for name in files:
                (receipts / group / name).write_bytes(b"{}")
        with self.assertRaisesRegex(ValueError, "digest mismatch"):
            v["check_receipts"](proof, receipts)

    def test_external_recovery_routes_roles_and_source(self):
        lab = script("provider-recovery")
        identity = dict(source_commit=SHA, run_id=RUN, run_attempt=ATTEMPT)
        rows = []
        for i, (name, stem) in enumerate(lab["plan"]().items(), 1):
            file = stem + ".sh"
            rows.append(dict(id=name, roles=["b-in", "r-out"], admin_route=name != "sqlite",
                             scope="disposable_service" if name in lab["SERVICES"] else "artifact_only",
                             module_sha256=f"{i:064x}", script=file,
                             script_blob=lab["git"]("rev-parse", "HEAD:scripts/ci/" + file)))
        matrix = dict(providers=[dict(id=r["id"], module_sha256=r["module_sha256"], arch="x86_64")
                                 for r in rows])
        receipt = dict(identity, qualified_for_production=False, failed=[], completed=rows)
        self.assertEqual(v["check_recovery"](receipt, identity, matrix),
                         dict(recovery_modules_matched=21, recovery_admin_routes=20,
                              recovery_service_fixtures=4))
        for name, field, value in (("sqlite", "admin_route", True), ("redis", "admin_route", 1),
                                   ("mssql", "scope", "disposable_service"), ("xen", "roles", ["b-in"]),
                                   ("gitea", "script", "other.sh"), ("etcd", "script_blob", "0" * 40),
                                   ("gitlab", "module_sha256", "0" * 64)):
            changed = copy.deepcopy(receipt)
            next(r for r in changed["completed"] if r["id"] == name)[field] = value
            with self.subTest(name=name, field=field), self.assertRaises(ValueError):
                v["check_recovery"](changed, identity, matrix)

    def test_release_checks_cover_macos_floor_and_locked_afs(self):
        from unittest.mock import patch

        policy = runpy.run_path(str(ROOT / "scripts/check-production-gate.py"))["validate"]
        docs = runpy.run_path(str(ROOT / "scripts/check-documentation-consistency.py"))["main"]
        policy()
        docs()
        read = Path.read_text
        for check, target, original, changed in (
            (policy, "package-rust-macos-preview.sh", "MACOSX_DEPLOYMENT_TARGET=13.0", "MACOSX_DEPLOYMENT_TARGET=15.0"),
            (policy, "package-rust-macos-preview.sh", "LZMA_API_STATIC=1", ""),
            (policy, "package-rust-macos-preview.sh", "biometric.swift", "missing.swift"),
            (docs, "ci.yml", "cargo test --locked --manifest-path rust/Cargo.toml --test afs_stream_roundtrip",
             "cargo test --manifest-path rust/Cargo.toml --test afs_stream_roundtrip"),
        ):
            def modified(path, *args, **kwargs):
                text = read(path, *args, **kwargs)
                return text.replace(original, changed) if path.name == target else text
            with self.subTest(original=original), patch.object(Path, "read_text", modified):
                with self.assertRaises(AssertionError):
                    check()
