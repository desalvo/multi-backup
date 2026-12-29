"""Unit checks for the Galera lab controller, never accepted as database evidence."""

import subprocess
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = (ROOT / "scripts/test-mariadb-galera-pitr.sh").read_text(encoding="utf-8")
FUNCTION = SCRIPT[
    SCRIPT.index("wait_quorum_rows(){") : SCRIPT.index("\nwait_quorum_rows\n")
]
HARNESS = r"""
set -eu
sleep(){ test "$1" = 1; }
mysql(){
    [[ "$2" == *"BINARY payload"* && "$2" == *"during-outage-"* ]] || return 3
    if [[ "$1" == "$peer" ]]; then
        case "$scenario" in
            lag) if ((attempt < 3)); then printf '39\t39\n'; return; fi ;;
            lost) printf '39\t39\n'; return ;;
            invalid) printf '40\t39\n'; return ;;
            surplus) printf '41\t41\n'; return ;;
            missing) printf '29\t29\n'; return ;;
            malformed) printf '40\t40\textra\n'; return ;;
            sql) printf '40\t40\n'; return 1 ;;
        esac
    fi
    printf '40\t40\n'
}
status(){
    if [[ "$1" == "$peer" && "$scenario" == "$2" ]]; then echo wrong; return; fi
    case "$2" in
        wsrep_cluster_size) echo 2 ;;
        wsrep_cluster_status) echo Primary ;;
        wsrep_ready) echo ON ;;
        wsrep_local_state_comment) echo Synced ;;
        *) return 3 ;;
    esac
}
scenario="$1"
peer="$2"
wait_quorum_rows
"""


class GaleraConvergence(unittest.TestCase):
    def probe(self, scenario, peer):
        return subprocess.run(
            [
                "bash",
                "-c",
                FUNCTION + "\n" + HARNESS,
                "controller",
                scenario,
                str(peer),
            ],
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        )

    def test_wait_before_rejoin(self):
        before, after = SCRIPT.split("\nwait_quorum_rows\n")
        self.assertIn('docker kill "$N3"', before)
        self.assertTrue(after.startswith('docker start "$N3"'))
        self.assertIn("wait_rows 40", after)
        for peer in (13316, 13317):
            for scenario, attempt in [("synced", 1), ("lag", 3)]:
                with self.subTest(peer=peer, scenario=scenario):
                    p = self.probe(scenario, peer)
                    self.assertEqual(p.returncode, 0, p.stderr)
                    self.assertIn(f"in {attempt} poll(s)", p.stdout)

    def test_both_survivors_must_converge(self):
        for peer in (13316, 13317):
            for scenario in (
                "lost",
                "invalid",
                "surplus",
                "missing",
                "malformed",
                "sql",
                "wsrep_cluster_size",
                "wsrep_cluster_status",
                "wsrep_ready",
                "wsrep_local_state_comment",
            ):
                with self.subTest(peer=peer, scenario=scenario):
                    p = self.probe(scenario, peer)
                    self.assertEqual(p.returncode, 1)
                    self.assertNotIn("PASS", p.stdout)
                    if scenario == "lost":
                        self.assertIn("failed to converge", p.stderr)

    def test_stalled_checkout_keeps_full_history(self):
        data = yaml.safe_load(
            (ROOT / ".github/workflows/security-scan-reusable.yml").read_bytes()
        )
        scan = data["jobs"]["scan"]
        checkout = scan["steps"][0]
        self.assertTrue(checkout["uses"].startswith("actions/checkout@"))
        self.assertEqual(checkout["with"]["fetch-depth"], 0)
        self.assertIs(checkout["with"]["persist-credentials"], False)
        self.assertNotIn("continue-on-error", checkout)
        self.assertEqual(checkout["env"]["GIT_HTTP_LOW_SPEED_LIMIT"], "1")
        self.assertLess(
            int(checkout["env"]["GIT_HTTP_LOW_SPEED_TIME"]) * 3,
            scan["timeout-minutes"] * 60,
        )
