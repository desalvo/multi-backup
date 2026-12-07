"""Synthetic shell boundary drill; real PG/RustFS signed DR is separate."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "db-disaster-restore.sh"


class DisasterRecoveryShellDrill(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.stage = self.root / "stage"
        self.stage.mkdir(mode=0o700)
        self.key = self.root / "identity.txt"
        self.key.write_text("SYNTHETIC KEY NEVER USED FOR REAL DECRYPTION\n")
        self.key.chmod(0o600)
        self.log = self.root / "calls.log"
        self.log.touch()
        self._stub("systemctl", "exit 1\n")
        self._stub("psql", '''
if [[ "$*" == *pg_is_in_recovery* ]]; then
  printf '%s\\n' "${DR_TEST_ROLE:-f}"
else
  printf '%s\\n' "${DR_TEST_TABLES:-0}"
fi
''')
        native = self.bin / "multi-backup-native"
        native.write_text("""#!/usr/bin/env python3
import json, os, pathlib, sys
args=sys.argv[1:]
assert args[:2]==['plugins','dynamic-execute']
def opt(name): return args[args.index(name)+1]
assert opt('--module')=='anti-ransomware-vault' and opt('--role')=='r-in'
assert opt('--module-root')==os.environ['MULTI_BACKUP_DR_PLUGIN_DIR']
assert opt('--policy')==os.environ['MULTI_BACKUP_DR_PLUGIN_POLICY']
assert opt('--host')==os.environ['MULTI_BACKUP_DR_PLUGIN_HOST']
assert not any(k in os.environ for k in ('AWS_ACCESS_KEY_ID','AWS_SECRET_ACCESS_KEY','AWS_SESSION_TOKEN','MB_WORM_RECOVERY_SECRET_ACCESS_KEY'))
request=pathlib.Path(opt('--request'))
assert request.stat().st_mode & 0o077 == 0
r=json.loads(request.read_text())
with open(os.environ['DR_TEST_LOG'],'a') as log: log.write(json.dumps(r)+'\\n')
assert r['identity']==os.environ['MULTI_BACKUP_DR_AGE_IDENTITY']
out={'plugin':'anti-ransomware-vault','direction':'r-in','verified':True,'compliance_locked':True}
if r.get('operation')=='worm-adopt-receipt-v1':
    assert r['confirm']=='ADOPT-WORM:'+r['backup_id']+':'+r['manifest_version']
    record={'id':r['backup_id'],'manifest_version':r['manifest_version']}
    if os.environ.get('DR_TEST_BAD_RECEIPT')==r['backup_id']: record['manifest_version']='mismatch'
    out.update(operation=r['operation'],record=record,plaintext_published=False)
else:
    pin=json.loads(pathlib.Path(r['receipt']).read_text())
    target=pathlib.Path(r['destination'])
    assert r['confirm']=='RECOVER-WORM:'+pin['id']+':'+str(target)
    target.mkdir()
    (target/('internal-postgresql.dump.age' if target.name=='db' else 'example.data')).write_text('MOCK')
    out.update(id=pin['id'],create_only=True)
print(json.dumps(out))
""")
        native.chmod(0o700)
        self._stub("age", "printf '%s\\n' 'MOCK decrypted stream'\n")
        self._stub("pg_restore", 'cat >/dev/null\nprintf "%s\\n" "pg_restore" >> "$DR_TEST_LOG"\n')
        self.env = os.environ.copy()
        for field in ("MULTI_BACKUP_DR_DATA_ID", "MULTI_BACKUP_DR_DATA_WORM_PROFILE",
                      "MULTI_BACKUP_DR_DATA_MANIFEST_VERSION", "DR_TEST_ROLE",
                      "DR_TEST_TABLES", "DR_TEST_BAD_RECEIPT"):
            self.env.pop(field, None)
        self.env.update({
            "PATH": f"{self.bin}:{os.environ['PATH']}",
            "MULTI_BACKUP_DR_CONFIRMATION": "ISOLATED-NEW-EMPTY-CLUSTER",
            "MULTI_BACKUP_DR_DB_TARGET_DSN": "postgresql://mock@localhost/mock",
            "MULTI_BACKUP_DR_DB_WORM_PROFILE": str(self.root / "db-profile.json"),
            "MULTI_BACKUP_DR_DB_SNAPSHOT_ID": "db-083",
            "MULTI_BACKUP_DR_DB_MANIFEST_VERSION": "version-db-123",
            "MULTI_BACKUP_DR_AGE_IDENTITY": str(self.key),
            "MULTI_BACKUP_DR_STAGE_ROOT": str(self.stage),
            "MULTI_BACKUP_DR_PLUGIN_DIR": str(self.root / "modules"),
            "MULTI_BACKUP_DR_PLUGIN_POLICY": str(self.root / "policy.json"),
            "MULTI_BACKUP_DR_PLUGIN_HOST": str(self.root / "host"),
            "MULTI_BACKUP_DR_TASK_TIMEOUT_SECONDS": "120",
            "AWS_ACCESS_KEY_ID": "synthetic-ambient",
            "AWS_SECRET_ACCESS_KEY": "synthetic-ambient",
            "MB_WORM_RECOVERY_SECRET_ACCESS_KEY": "synthetic-ambient",
            "DR_TEST_LOG": str(self.log),
        })

    def _stub(self, name, body):
        target = self.bin / name
        target.write_text("#!/usr/bin/env bash\nset -euo pipefail\n" + body)
        target.chmod(0o700)

    def run_dr(self):
        return subprocess.run(["bash", str(SCRIPT)], env=self.env,
                              text=True, capture_output=True, timeout=15, check=False)

    def calls(self):
        return self.log.read_text().splitlines()

    def pair(self):
        self.env.update({
            "MULTI_BACKUP_DR_DATA_ID": "data-083",
            "MULTI_BACKUP_DR_DATA_WORM_PROFILE": str(self.root / "data-profile.json"),
            "MULTI_BACKUP_DR_DATA_MANIFEST_VERSION": "version-data-456",
        })

    def test_without_confirmation_never_contacts_storage(self):
        self.env.pop("MULTI_BACKUP_DR_CONFIRMATION")
        result = self.run_dr()
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(self.calls(), [])

    def test_both_pins_verified_before_any_signed_restore(self):
        self.pair()
        result = self.run_dr()
        self.assertEqual(result.returncode, 0, result.stderr)
        calls = self.calls()
        self.assertEqual(calls[-1], "pg_restore")
        requests = [json.loads(x) for x in calls[:-1]]
        self.assertEqual(len(requests), 4)
        self.assertEqual([r["manifest_version"] for r in requests[:2]],
                         ["version-db-123", "version-data-456"])
        self.assertTrue(all(r["operation"] == "worm-adopt-receipt-v1" for r in requests[:2]))
        for req, id_, version in zip(requests[2:], ["db-083", "data-083"], ["version-db-123", "version-data-456"]):
            pin = json.loads(Path(req["receipt"]).read_text())
            self.assertEqual(pin, {"id": id_, "manifest_version": version})

    def test_absent_pin_refused_before_any_access(self):
        self.env.pop("MULTI_BACKUP_DR_DB_MANIFEST_VERSION")
        result = self.run_dr()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.calls(), [])
        self.assertFalse(list(self.stage.iterdir()))

    def test_mismatched_second_receipt_prevents_both_restores(self):
        self.pair()
        self.env["DR_TEST_BAD_RECEIPT"] = "data-083"
        result = self.run_dr()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(len(self.calls()), 2)
        self.assertTrue(all(json.loads(x)["operation"] == "worm-adopt-receipt-v1" for x in self.calls()))

    def test_nonempty_stage_refused_before_s3_access(self):
        (self.stage / "already-present").write_text("data")
        result = self.run_dr()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("staging root must be empty", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_existing_database_objects_refused_before_s3_access(self):
        self.env["DR_TEST_TABLES"] = "1"
        result = self.run_dr()
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(self.calls(), [])

    def test_standby_is_refused_before_s3_access(self):
        self.env["DR_TEST_ROLE"] = "t"
        result = self.run_dr()
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(self.calls(), [])

    def test_data_version_without_data_snapshot_is_refused(self):
        self.env["MULTI_BACKUP_DR_DATA_MANIFEST_VERSION"] = "not-paired"
        result = self.run_dr()
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(self.calls(), [])

    def test_invalid_timeout_is_refused(self):
        self.env["MULTI_BACKUP_DR_TASK_TIMEOUT_SECONDS"] = "1801"
        result = self.run_dr()
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual(self.calls(), [])


if __name__ == "__main__":
    unittest.main()
