"""Fail-closed guardrails for interpreting actual Ceph status and CRUSH evidence."""
import importlib.util
import os
import pathlib
import shutil
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "ceph_assert_cluster",
    ROOT / "scripts" / "ci" / "ceph-assert-cluster.py")
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)


def fixture(mons=3, up=3, hosts=3):
    status = {
        "monmap": {"mons": [{"name": f"mon.{n}"} for n in range(mons)]},
        "quorum": list(range(mons)),
        "quorum_names": [f"mon.{n}" for n in range(mons)],
        "osdmap": {"osdmap": {
            "num_osds": up, "num_up_osds": up, "num_in_osds": up,
            "num_remapped_pgs": 0,
        }},
    }
    status["pgmap"] = {"num_pgs": 18,
                       "pgs_by_state": [{"state_name": "active+clean", "count": 18}]}
    tree = {"nodes": (
        [{"type": "host", "name": f"kind-worker{n}",
          "children": [n]} for n in range(hosts)]
        + [{"type": "osd", "id": n, "status": "up"} for n in range(up)]
    )}
    return status, tree


class CephRealClusterAttestationTests(unittest.TestCase):
    @unittest.skipUnless(shutil.which("bash"), "requires Bash")
    def test_rgw_creation_and_readiness_share_a_deadline(self):
        script = (ROOT / "scripts/ci/ceph-rgw-kind-cluster.sh").read_text()
        start = script.index("wait_for_rgw() {")
        function = script[start:script.index("\n}\n", start) + 2]
        harness = r"""
set -eu
delayed=0
sleep() {
  delayed=1
  if [[ $mode == missing ]]; then SECONDS=10000; else SECONDS=200; fi
}
kubectl() {
  if [[ $3 == get ]]; then
    [[ $mode != api_error ]] || return 3
    if (( delayed )); then echo pod/rgw; fi
    return 0
  fi
  [[ $3 == wait && $4 == --for=condition=Ready && $delayed == 1 ]] || return 4
  [[ $* =~ --timeout=([0-9]+)s && ${BASH_REMATCH[1]} -le 701 ]] || return 5
  echo waiting
  [[ $mode == ready ]]
}
mode=$1
SECONDS=0
wait_for_rgw
"""
        for mode in ("ready", "missing", "api_error", "unready"):
            with self.subTest(mode=mode):
                result = subprocess.run(
                    ["bash", "-c", function + harness, "test", mode],
                    capture_output=True, text=True, timeout=5)
                self.assertEqual(result.returncode == 0, mode == "ready", result.stderr)
                self.assertEqual("waiting" in result.stdout, mode in ("ready", "unready"))

    def test_three_mons_osds_hosts_pass(self):
        value = module.attest(*fixture())
        self.assertEqual(value["quorum"], 3)
        self.assertEqual(len(value["hosts"]), 3)

    def test_single_node_fake_cluster_is_not_pass(self):
        with self.assertRaises(ValueError):
            module.attest(*fixture(hosts=1))

    def test_mon_quorum_not_enough(self):
        with self.assertRaises(ValueError):
            module.attest(*fixture(mons=2))

    def test_missing_osd_fails(self):
        with self.assertRaises(ValueError):
            module.attest(*fixture(up=2))

    def test_three_hosts_with_remapped_pgs_fail(self):
        status, tree = fixture()
        status["osdmap"]["osdmap"]["num_remapped_pgs"] = 9
        status["pgmap"]["pgs_by_state"] = [
            {"state_name": "active+clean+remapped", "count": 18}]
        with self.assertRaises(ValueError):
            module.attest(status, tree)

    def test_missing_remapped_evidence_fails(self):
        status, tree = fixture()
        del status["osdmap"]["osdmap"]["num_remapped_pgs"]
        with self.assertRaises(ValueError):
            module.attest(status, tree)

    def test_three_hosts_with_degraded_pgs_fail(self):
        status, tree = fixture()
        status["pgmap"]["pgs_by_state"] = [
            {"state_name": "active+clean+degraded", "count": 18}]
        with self.assertRaises(ValueError):
            module.attest(status, tree)

    def test_ceph20_2_4_status_compact_monmap_uses_real_num_mons(self):
        status, tree = fixture()
        status["monmap"] = {"epoch":4,"num_mons":3,
                             "min_mon_release_name":"tentacle"}
        result = module.attest(status, tree)
        self.assertEqual(result["mons"],3)
        self.assertEqual(result["pgs"],18)

    def test_ceph20_2_4_mon_count_cannot_hide_missing_quorum(self):
        status, tree = fixture()
        status["monmap"] = {"num_mons":3}
        status["quorum_names"]=["a","b"]
        with self.assertRaises(ValueError):
            module.attest(status, tree)

    def test_osd_down_on_one_host_fails(self):
        status, tree = fixture()
        tree["nodes"][-1]["status"] = "down"
        with self.assertRaises(ValueError):
            module.attest(status, tree)


class TentacleClient(unittest.TestCase):
    @unittest.skipUnless(shutil.which("bash") and os.name == "posix",
                         "Requires Bash and POSIX tools")
    def test_signed_noble_pair_and_version_mismatches(self):
        import subprocess
        source = (ROOT / "scripts/ci/rados-object-field.sh").read_text()
        self.assertIn("signed-by=/etc/apt/keyrings/ceph-release.gpg", source)
        self.assertIn("APT::Update::Error-Mode=any", source)
        self.assertIn("08B73419AC32B4E966C1A330E84AC2C0460F3994", source)
        block = source[source.index(" readonly client_version="):source.index(" /usr/bin/python3 -I -c 'import rados")]
        self.assertIn('readonly client_version=20.2.6-1noble', block)
        mocks = """
set -euo pipefail
apt-cache() {
  test "$1" = madison
  local version=20.2.6-1noble repo=https://download.ceph.com/debian-tentacle
  if [[ "$2" = "$missing" ]]; then version=20.2.5-1noble; fi
  if [[ "$2" = "$untrusted" ]]; then repo=https://mirror.invalid; fi
  printf '%s | %s | %s noble/main amd64 Packages\n' "$2" "$version" "$repo"
}
apt-get() {
  [[ "$*" == *"python3-rados=20.2.6-1noble librados2=20.2.6-1noble"* ]] || exit 3
  echo installation
}
dpkg-query() {
  if [[ "$3" = "$mismatch" ]]; then echo 20.2.5-1noble; else echo 20.2.6-1noble; fi
}
"""
        for condition in ("valid", "missing", "untrusted", "mismatch"):
            for package in ("python3-rados", "librados2"):
                env = {k: package if k == condition else "" for k in ("missing", "untrusted", "mismatch")}
                with self.subTest(condition=condition, package=package):
                    result = subprocess.run(["bash", "-s"], input=mocks + block, text=True,
                                            env=env, capture_output=True, timeout=10)
                    self.assertEqual(result.returncode, 0 if condition == "valid" else 1)
                    self.assertEqual("installation" in result.stdout, condition in ("valid", "mismatch"))


if __name__ == "__main__":
    unittest.main()
