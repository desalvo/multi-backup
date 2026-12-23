import importlib.util
from pathlib import Path
import unittest

spec=importlib.util.spec_from_file_location("requalification",Path(__file__).resolve().parents[1]/"scripts/ci/requalify-expansion.py")
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)

class Qualification(unittest.TestCase):
    def test_archived_scope_is_only_a_reconciliation_input(self):
        p={"id":"example","roles":["b-in"],"role_status":{"b-in":"candidate"}}
        old={"example":{"id":"example","role_status":{"b-in":"preview"},
             "preview_evidence":{"source_blobs":{"x":"old"}}}}
        restored=m.evidence_input(p,old)
        self.assertEqual(restored["role_status"],{"b-in":"preview"})
        self.assertEqual(p["role_status"],{"b-in":"candidate"})
        self.assertNotIn("preview_evidence",p)
        restored["preview_evidence"]["source_blobs"]["x"]="new"
        self.assertEqual(old["example"]["preview_evidence"]["source_blobs"]["x"],"old")
        with self.assertRaises(ValueError):m.evidence_input(p,{})
        with self.assertRaises(ValueError):m.evidence_input({**p,"role_status":{"b-in":"ready_scoped"}},old)
    def test_unresolved_summary_does_not_promote_or_echo_validator_details(self):
        rows=[
            {"id":"beta","roles":4,"result":"unresolved","reason":"matching preview markers or signed matrix not found",
             "required_workflows":[m.DYNAMIC]},
            {"id":"alpha","roles":2,"result":"unresolved","reason":"strict source/record validation failed: private diagnostic",
             "required_workflows":[m.CALLER]},
            {"id":"gamma","roles":4,"result":"revalidated","required_workflows":[m.DYNAMIC]},
        ]
        out=m.unresolved_summary(rows)
        self.assertEqual(out["role_counts_by_reason"],{
            "matching preview markers or signed matrix not found":4,
            "strict source/record validation failed":2})
        self.assertEqual([p["id"] for p in out["providers"]],["alpha","beta"])
        self.assertNotIn("private diagnostic",str(out))
        self.assertEqual(rows[1]["result"],"unresolved")

    def test_exact_markers_not_shell_echoes(self):
        lines=m.marker_lines("2026-12-06T10:00:00.123Z echo 'PASS actual'\n2026-12-06T10:00:01.123Z PASS actual longer\n")
        self.assertFalse(m.has_marker(lines,"PASS actual"))
        lines=m.marker_lines("2026-12-06T10:00:01.123Z PASS actual\n")
        self.assertTrue(m.has_marker(lines,"PASS actual"))
        self.assertFalse(m.has_marker({"test tests::guard ... FAILED"},"guard"))
        self.assertTrue(m.has_marker({"test tests::guard ... ok"},"guard"))
        self.assertFalse(m.has_marker({"echo 'Run cargo test'"},"Run cargo test"))
        self.assertFalse(m.has_marker({"Run cargo test"},"Run cargo test"))
        self.assertTrue(m.has_marker(m.marker_lines("2026-12-06T10:00:00.123Z ##[group]Run cargo test --locked"),"Run cargo test"))
        self.assertFalse(m.has_marker({"##[group]Run cargo tests"},"Run cargo test"))
        self.assertFalse(m.has_marker({"PASS real; unexpected scope"},"PASS real"))
        self.assertTrue(m.has_marker({"PASS real; not production"},"PASS real; not production"))
    def test_migrated_age_core_must_be_source_bound(self):
        required={"rust/src/age_format.rs","rust/src/lib.rs","rust/src/archive.rs","rust/src/chunk_store.rs"}
        self.assertTrue(required <= m.COMMON)
        target={path:"a"*40 for path in m.COMMON}
        prior=dict(target)
        prior.pop("rust/src/age_format.rs")
        self.assertFalse(m.pins_match(target,prior))
        prior["rust/src/age_format.rs"]="b"*40
        self.assertFalse(m.pins_match(target,prior))
        self.assertTrue(m.pins_match(target,target))

    def test_shared_runtime_gateway_and_server_pins_required_on_both_paths(self):
        target = {path: "a" * 40 for path in m.COMMON}
        self.assertEqual(m.stale_source_pins(target, m.COMMON, target), [])
        for path in ("rust-server/src/main.rs", "rust-server/src/security.rs", "rust/src/age_runtime.rs"):
            self.assertIn(path, m.COMMON)
            prior = dict(target)
            prior.pop(path)
            self.assertEqual(m.stale_source_pins(prior, m.COMMON, target), [path])
            self.assertEqual(m.stale_source_pins(target, m.COMMON, prior), [path])
            self.assertFalse(m.pins_match(target, prior))
            for field in ("scoped_readiness", "preview_evidence"):
                item = {field: {"source_blobs": prior}}
                with self.assertRaisesRegex(ValueError, "missing shared source pins"):
                    m.gate.validate_current_evidence(item)
            prior[path] = "b" * 40
            self.assertFalse(m.pins_match(target, prior))
            self.assertEqual(m.stale_source_pins(prior, m.COMMON, target), [path])

    def test_no_candidate_promotion_and_no_shortcut_for_incomplete_receipts(self):
        candidate = {"id": "test", "roles": ["b-in"], "role_status": {"b-in": "candidate"}}
        self.assertIsNone(m.gate.validate_current_evidence(candidate))
        for field in ("scoped_readiness", "preview_evidence"):
            for record in (False, [], {"source_blobs": None}, {"source_blobs": {}},
                           {"source_blobs": {path: "a" * 40 for path in m.COMMON}}):
                with self.assertRaises(ValueError):
                    m.gate.validate_current_evidence({**candidate, field: record})

    def test_pins_and_workflow(self):
        self.assertTrue(m.pins_match({"a":"x"},{"a":"x","b":"z"}))
        self.assertFalse(m.pins_match({"a":"x"},{"a":"y"}))
        self.assertFalse(m.pins_match({"a":"x"},{}))
        self.assertTrue(m.workflow_allowed(m.CALLER,{m.DYNAMIC}))
        self.assertFalse(m.workflow_allowed(m.CALLER,{"unrelated"}))
    def test_wrong_run_or_attempt_denied(self):
        sha="a"*40
        run={"id":1,"head_sha":sha,"status":"completed","conclusion":"success",
             "event":"push","head_repository":{"full_name":m.REPO},"run_attempt":2}
        job={"id":2,"run_id":1,"head_sha":sha,"status":"completed","conclusion":"success","run_attempt":2}
        self.assertTrue(m.run_valid(run,sha));self.assertTrue(m.job_valid(job,run))
        for changed in ({"head_sha":"b"*40},{"conclusion":"cancelled"},{"event":"pull_request"},
                        {"head_repository":{"full_name":"other/multi-backup"}}):
            self.assertFalse(m.run_valid({**run,**changed},sha))
        for changed in ({"run_attempt":1},{"run_id":3},{"conclusion":"failure"},{"head_sha":"b"*40}):
            self.assertFalse(m.job_valid({**job,**changed},run))
    def test_pending_failed_mismatched_and_unavailable_never_supply_receipt(self):
        import subprocess
        sha="a"*40
        path=".github/workflows/test.yml"
        common={"head_sha":sha,"event":"push","head_repository":{"full_name":m.REPO},
                "run_attempt":1,"path":path}
        api=m.GitHub.__new__(m.GitHub)
        api.searches=[]
        api.trees={sha:{"file":"correct"},"b"*40:{"file":"wrong"}}
        api.runs=[
            {**common,"id":1,"status":"queued","conclusion":None},
            {**common,"id":2,"status":"completed","conclusion":"failure"},
            {**common,"id":3,"head_sha":"b"*40,"status":"completed","conclusion":"success"},
            {**common,"id":4,"status":"completed","conclusion":"success"},
            {**common,"id":5,"status":"completed","conclusion":"success"},
        ]
        def jobs(run):
            return [{"id":run["id"],"name":"test"}]
        def lines(job):
            if job["id"]==4:
                raise subprocess.CalledProcessError(1,["gh"])
            return {"PASS different"}
        api.jobs=jobs
        api.attempt_jobs=lambda run: []
        api.lines=lines
        self.assertIsNone(api.find({"file":"correct"},{path},["PASS expected"]))
        trace=api.searches[-1]
        for field in ("pending","non_success","pin_mismatch","missing_markers","unavailable_evidence"):
            self.assertEqual(trace[field],1,field)
        self.assertFalse(trace["matched"])
        api.lines=lambda job: {"PASS expected"}
        result=api.find({"file":"correct"},{path},["PASS expected"])
        self.assertEqual(result["run_id"],4)
        self.assertTrue(api.searches[-1]["matched"])

    def test_failed_matrix_attempt_is_diagnostic_only_and_private(self):
        sha="a"*40
        path=m.CALLER
        run={"id":21,"head_sha":sha,"status":"completed","conclusion":"failure",
             "event":"push","head_repository":{"full_name":m.REPO},"run_attempt":3,"path":path}
        base={"run_id":21,"head_sha":sha,"status":"completed","run_attempt":3}
        jobs=[{**base,"id":1,"conclusion":"success","name":"private passing job"},
              {**base,"id":2,"conclusion":"cancelled","name":"private cancelled job"},
              {**base,"id":2,"conclusion":"cancelled"},
              {**base,"id":3,"conclusion":"private unexpected text"},
              {**base,"id":4,"conclusion":"success","run_attempt":2},
              {**base,"id":5,"conclusion":"success","head_sha":"b"*40},
              {**base,"id":6,"conclusion":"success","run_id":22}]
        api=m.GitHub.__new__(m.GitHub)
        api.searches=[];api.trees={sha:{"file":"correct"}};api.runs=[run]
        api.attempt_jobs=lambda r:jobs
        api.jobs=lambda r:self.fail("failed workflow cannot reach evidence job selection")
        api.lines=lambda j:self.fail("failed workflow cannot read logs for promotion")
        self.assertIsNone(api.find({"file":"correct"},{m.DYNAMIC}))
        trace=api.searches[-1]
        self.assertEqual(trace["non_success"],1)
        self.assertEqual(trace["failed_run_attempts"],[{
            "run_id":21,"attempt":3,"conclusion":"failure",
            "job_conclusions":{"cancelled":1,"success":1,"unknown":1}}])
        self.assertNotIn("private",str(trace))
        self.assertFalse(trace["matched"])

    def test_ftps_exact_native_replacement_requires_new_pin_and_all_markers(self):
        workflow=".github/workflows/ftps-object-live.yml"
        old={"source_blobs":{m.FTPS_RETIRED:"old",workflow:"old","shared":"old"},
             "runs":[{"kind":"native_provider","run_id":1,"job_id":2,"log_marker":"PASS native"},
                     {"kind":"hardened_server","run_id":1,"job_id":2,"log_markers":["PASS server"]}]}
        p={"id":"ftp-ftps","roles":["b-in"],"role_status":{"b-in":"ready_scoped"},"scoped_readiness":old}
        tree={k:"a"*40 for k in (set(old["source_blobs"])|m.COMMON)-{m.FTPS_RETIRED}}
        tree[m.FTPS_NATIVE]="b"*40
        class Exact:
            def find(self,pins,allowed,markers=(),job_name=None):
                if pins==tree and markers==["PASS native","PASS server"] and allowed=={workflow}:
                    return {"run_id":10,"job_id":20,"conclusion":"success"}
                return None
        updated,reason=m.reconcile(p,tree,"a"*40,Exact())
        self.assertIsNone(reason)
        self.assertEqual(updated["scoped_readiness"]["source_blobs"],tree)
        self.assertIn(m.FTPS_RETIRED,old["source_blobs"])
        self.assertNotIn(m.FTPS_RETIRED,updated["scoped_readiness"]["source_blobs"])
        for bad in ({k:v for k,v in tree.items() if k!=m.FTPS_NATIVE},
                    {**tree,m.FTPS_RETIRED:"old"},
                    {k:v for k,v in tree.items() if k!="shared"}):
            self.assertIsNone(m.reconcile(p,bad,"a"*40,Exact())[0])
        other={**p,"id":"another"}
        self.assertIsNone(m.reconcile(other,tree,"a"*40,Exact())[0])

    def test_combined_job_must_supply_all_markers(self):
        old={"source_blobs":{"x":"old",".github/workflows/test.yml":"old"},
             "runs":[{"kind":"native_provider","run_id":1,"job_id":2,"log_marker":"PASS native"},
                     {"kind":"hardened_server","run_id":1,"job_id":2,"log_markers":["PASS server"]}]}
        p={"id":"example","roles":["b-in"],"role_status":{"b-in":"ready_scoped"},"scoped_readiness":old}
        tree={k:"a"*40 for k in set(old["source_blobs"])|m.COMMON}
        class Partial:
            def find(self,pins,allowed,markers=(),job_name=None):
                return {"run_id":10,"job_id":20} if len(markers)==1 else None
        self.assertIsNone(m.reconcile(p,tree,"a"*40,Partial())[0])
        class Complete:
            def find(self,pins,allowed,markers=(),job_name=None):
                return {"run_id":10,"job_id":20,"conclusion":"success"}
        updated,reason=m.reconcile(p,tree,"a"*40,Complete())
        self.assertIsNone(reason)
        self.assertEqual(updated["role_status"],p["role_status"])
        self.assertEqual(old["source_blobs"]["x"],"old")
        self.assertEqual(updated["scoped_readiness"]["source_blobs"],tree)

class ReceiptIdentity(unittest.TestCase):
    def setUp(self):
        self.provider = ".github/workflows/azure-object-live.yml"
        self.pins = {path: "a" * 40 for path in (self.provider, m.DYNAMIC, m.CALLER)}
        self.row = dict(run_id=7, job_id=13, evidence_head_sha="b"*40,
                        run_attempt=1, workflow=self.provider)
        self.preview = dict(self.row, source_blobs=self.pins, matrix_run_id=9,
                            matrix_linux_job_id=17, matrix_evidence_head_sha="c"*40,
                            matrix_run_attempt=2, matrix_workflow=m.CALLER)

    def test_native_and_server_can_share_a_consistent_job(self):
        def check(other):
            m.gate.validate_receipt_identity(dict(source_blobs=self.pins, runs=[self.row, other]), False)
        check(dict(self.row))
        check(dict(self.row, job_id=19))
        for change in (dict(run_attempt=2), dict(workflow=m.CALLER),
                       dict(evidence_head_sha="f"*40), dict(run_id=8)):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "Conflicting"):
                check(dict(self.row, **change))

    def test_attempt_source_and_workflow_are_required_for_both_receipts(self):
        m.gate.validate_receipt_identity(self.preview, True)
        for key in ("run_id", "job_id", "run_attempt", "matrix_run_id",
                    "matrix_linux_job_id", "matrix_run_attempt"):
            for value in (True, 0, None, "1"):
                with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                    m.gate.validate_receipt_identity({**self.preview, key: value}, True)
        for key, value in (("evidence_head_sha", "a"*39), ("matrix_evidence_head_sha", "A"*40),
                           ("matrix_workflow", self.provider), ("workflow", ".github/workflows/other.yml"),
                           ("matrix_workflow", None), ("workflow", "../workflow.yml")):
            with self.subTest(key=key), self.assertRaises(ValueError):
                m.gate.validate_receipt_identity({**self.preview, key: value}, True)


class PairedMigration(unittest.TestCase):
    def setUp(self):
        import copy
        self.migration = {"providers": [
            {"id": "p", "origin": "expansion", "migration": "dynamic_candidate"},
            {"id": "q", "origin": "expansion", "migration": "dynamic_candidate"},
        ]}
        self.before = {"proposals": [
            {"id": pid, "roles": ["b-in"], "role_status": {"b-in": "candidate"}}
            for pid in ("p", "q")
        ]}
        self.after = copy.deepcopy(self.before)
        workflow = ".github/workflows/test.yml"
        record = {"source_commit": "a" * 40, "basis": "signed_artifact_handoff", "roles": ["b-in"],
                  "source_blobs": {m.CALLER: "b" * 40, workflow: "c" * 40},
                  "workflow": workflow, "run_id": 11, "run_attempt": 2, "job_id": 51,
                  "evidence_head_sha": "a" * 40, "matrix_workflow": m.CALLER,
                  "matrix_run_id": 12, "matrix_run_attempt": 1, "matrix_linux_job_id": 52,
                  "matrix_evidence_head_sha": "a" * 40}
        self.after["proposals"][0].update(role_status={"b-in": "preview"}, preview_evidence=record)

    def test_partial_pair_keeps_other_candidates_and_cannot_promote(self):
        paired = m.paired_migration(self.migration, self.before, self.after)
        label = paired["providers"][0]["experimental_preview"]
        self.assertIs(label["production_qualified"], False)
        self.assertEqual((label["job_id"], label["run_id"]), (51, 11))
        self.assertEqual(paired["providers"][1], self.migration["providers"][1])
        self.assertNotIn("experimental_preview", self.migration["providers"][0])
        label["roles"].clear()
        self.assertEqual(self.after["proposals"][0]["preview_evidence"]["roles"], ["b-in"])

    def test_refresh_replaces_both_identifiers(self):
        import copy
        paired = m.paired_migration(self.migration, self.before, self.after)
        newer = copy.deepcopy(self.after)
        newer["proposals"][0]["preview_evidence"].update(run_id=15, job_id=55)
        refreshed = m.paired_migration(paired, self.after, newer)
        label = refreshed["providers"][0]["experimental_preview"]
        self.assertEqual((label["run_id"], label["job_id"]), (15, 55))

    def test_bad_receipts_and_role_drift_rejected(self):
        import copy
        for change in ({"matrix_run_attempt": 0}, {"roles": ["r-out"]}, {"matrix_workflow": "other"}):
            bad = copy.deepcopy(self.after)
            bad["proposals"][0]["preview_evidence"].update(change)
            with self.assertRaises(ValueError):
                m.paired_migration(self.migration, self.before, bad)
        self.after["proposals"][1]["roles"].append("b-out")
        with self.assertRaises(ValueError):
            m.paired_migration(self.migration, self.before, self.after)

    def test_matching_label_and_status_cannot_invent_a_role(self):
        proposal = self.after["proposals"][0]
        proposal["preview_evidence"]["roles"] = ["r-out"]
        proposal["role_status"] = {"r-out": "preview"}
        with self.assertRaisesRegex(ValueError, "declared roles"):
            m.paired_migration(self.migration, self.before, self.after)

    def test_existing_stale_label_or_wrong_origin_rejected(self):
        self.migration["providers"][0]["experimental_preview"] = {"run_id": 99}
        with self.assertRaises(ValueError):
            m.paired_migration(self.migration, self.before, self.after)
        del self.migration["providers"][0]["experimental_preview"]
        self.migration["providers"][0]["origin"] = "legacy"
        with self.assertRaises(ValueError):
            m.paired_migration(self.migration, self.before, self.after)

    def test_receipt_hashes_match_both_utf8_proposals(self):
        import hashlib
        import json
        import tempfile
        for complete in (False, True):
            with tempfile.TemporaryDirectory() as folder:
                out = Path(folder)
                report = {"candidate_complete": complete}
                self.after["proposals"][0]["title"] = "Validità"
                m.write_proposal(out, report, self.before, self.after, self.migration)
                suffix = "candidate" if complete else "partial-candidate"
                names = {f"{Path(p).stem}.{suffix}.json" for p in (m.BACKLOG, m.MIGRATION)}
                self.assertEqual(set(report["proposal_sha256"]), names)
                for name, digest in report["proposal_sha256"].items():
                    data = (out / name).read_bytes()
                    self.assertEqual(hashlib.sha256(data).hexdigest(), digest)
                    self.assertTrue(json.loads(data))

    def test_second_write_failure_never_attests_a_partial_pair(self):
        import tempfile
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            report = {"candidate_complete": True}
            prior = out / "PLUGIN_DYNAMIC_MIGRATION.candidate.json"
            prior.write_bytes(b"existing")
            with self.assertRaises(FileExistsError):
                m.write_proposal(out, report, self.before, self.after, self.migration)
            self.assertNotIn("proposal_sha256", report)
            self.assertEqual(prior.read_bytes(), b"existing")


if __name__ == "__main__":
    unittest.main()
