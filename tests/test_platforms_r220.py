from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]

class PlatformPolicyTest(unittest.TestCase):
    def test_scc_does_not_require_fixed_uid_or_elevated_privileges(self):
        manifest = (ROOT / "deploy/openshift/deployment.yaml").read_text()
        for forbidden in ("runAsUser:", "runAsGroup:", "fsGroup:", "privileged: true", "hostPath:"):
            self.assertNotIn(forbidden, manifest)
        for required in ("runAsNonRoot: true", "allowPrivilegeEscalation: false",
                         "automountServiceAccountToken: false", "readOnlyRootFilesystem: true",
                         "MULTI_BACKUP_HARDENED_MODE", "chmod 0600", "chmod 0700",
                         "mktemp -d /run/private/credentials.",
                         "export MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE"):
            self.assertIn(required, manifest)

    def test_route_never_targets_backend(self):
        route = (ROOT / "deploy/openshift/route-gateway.example.yaml").read_text()
        self.assertIn("name: multi-backup-trusted-gateway", route)
        self.assertIn("termination: passthrough", route)
        self.assertNotIn("route-gateway.example.yaml", (ROOT / "deploy/openshift/kustomization.yaml").read_text())

    def test_lxc_guest_only_installer(self):
        script = (ROOT / "deploy/lxc/install-server.sh").read_text()
        self.assertIn("systemd-detect-virt --container", script)
        self.assertIn("sha256sum --check --strict", script)
        self.assertNotIn("systemctl enable", script)
        self.assertNotIn("systemctl start", script)
        self.assertNotIn("pct create", script)

    def test_namespace_role_is_read_only(self):
        role = (ROOT / "deploy/openshift/resource-reader.example.yaml").read_text()
        self.assertNotIn("ClusterRole", role)
        self.assertNotIn('"secrets"', role)
        self.assertNotIn('"create"', role)
        self.assertIn('verbs: ["list"]', role)

if __name__ == "__main__":
    unittest.main()
