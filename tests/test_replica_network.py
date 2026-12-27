"""Restrict the disposable replica profile to its documented peers and ports."""
from pathlib import Path
import subprocess
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]


class ReplicaIsolation(unittest.TestCase):
    def test_replica_and_catalogue(self):
        docs = list(yaml.safe_load_all((ROOT / "deploy/replica-network.yaml").read_text()))
        self.assertEqual(len(docs), 2)
        server, db = (d["spec"] for d in docs)
        pods = {d["spec"]["template"]["metadata"]["labels"]["app"]
                for d in yaml.safe_load_all((ROOT / "tests/kubernetes/ci-cluster.yaml").read_text())
                if d and d["kind"] == "Deployment"}
        self.assertEqual([p["podSelector"]["matchLabels"] for p in (server, db)],
                         [{"app": "mb-ci-server"}, {"app": "mb-ci-postgres"}])
        self.assertEqual(pods, {"mb-ci-server", "mb-ci-postgres"})
        for policy in (server, db):
            self.assertEqual(policy["policyTypes"], ["Ingress", "Egress"])
        self.assertEqual(db["egress"], [])
        self.assertEqual(db["ingress"], [{"from": [{"podSelector": server["podSelector"]}],
                                          "ports": [{"protocol": "TCP", "port": 5432}]}])
        self.assertEqual(server["ingress"], [{
            "from": [{"namespaceSelector": {"matchLabels": {"kubernetes.io/metadata.name": "mb-ci-edge"}},
                      "podSelector": {"matchLabels": {"app": "mb-ci-gateway"}}}],
            "ports": [{"protocol": "TCP", "port": 8080}]}])
        self.assertEqual(server["egress"], [
            {"to": [{"podSelector": db["podSelector"]}], "ports": [{"protocol": "TCP", "port": 5432}]},
            {"to": [{"namespaceSelector": {"matchLabels": {"kubernetes.io/metadata.name": "kube-system"}},
                     "podSelector": {"matchLabels": {"k8s-app": "kube-dns"}}}],
             "ports": [{"protocol": p, "port": 53} for p in ("UDP", "TCP")]}])
        self.assertIn('apply -f "$ROOT/deploy/replica-network.yaml"',
                      (ROOT / 'tests/kubernetes/test-kind-cluster.sh').read_text())

    def test_runner_guard(self):
        for env in ({}, {"GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "self-hosted"}):
            self.assertEqual(subprocess.run(["bash", "scripts/ci/replica-network.sh"], cwd=ROOT, env=env).returncode, 2)
