"""Render Helm fixtures locally. No credentials, kubectl, or deployment."""
import json
import subprocess
import yaml

PREFIX = "protection.networkPolicy."
VALUES = {PREFIX + "enabled": True, PREFIX + "isolatedReader": True,
          PREFIX + "gatewayNamespaceLabels": {"environment": "edge"},
          PREFIX + "gatewayPodLabels": {"app": "reader-proxy"}}


def render(**settings):
    params = {**VALUES, **settings}
    return subprocess.run(["helm", "template", "lab", "deploy/helm/multi-backup", "-f", "-"],
                          input=json.dumps(nested(params)), capture_output=True, text=True, timeout=30)


def nested(settings):
    result = {}
    for key, value in settings.items():
        node = result
        *parents, field = key.split(".")
        for parent in parents:
            node = node.setdefault(parent, {})
        node[field] = value
    return result


def main():
    result = render()
    result.check_returncode()
    resources = {o["kind"]: o["spec"] for o in yaml.safe_load_all(result.stdout) if o}
    policy = resources["NetworkPolicy"]
    labels = resources["Deployment"]["template"]["metadata"]["labels"]
    if policy != {
        "podSelector": {"matchLabels": labels}, "policyTypes": ["Ingress", "Egress"], "egress": [],
        "ingress": [{"from": [{"namespaceSelector": {"matchLabels": {"environment": "edge"}},
                               "podSelector": {"matchLabels": {"app": "reader-proxy"}}}],
                     "ports": [{"protocol": "TCP", "port": 8080}]}]
    } or "Ingress" in resources or labels.get("app.kubernetes.io/instance") != "lab":
        raise ValueError("Unexpected policy")
    for key, value in [(PREFIX+"enabled", False), (PREFIX+"gatewayNamespaceLabels", {}),
                       (PREFIX+"gatewayPodLabels", {}), ("protection.hardenedMode", False),
                       ("protection.readonlyVault", False), ("ingress.enabled", True),
                       *[("auth."+field+".enabled", True) for field in ("dav", "ldap", "oidc", "smtp")]]:
        refused = render(**{key: value})
        if not refused.returncode or not any(s in refused.stderr for s in ("Isolated reader", "trusted gateway namespace")):
            raise ValueError("Gateway guard failed for " + key)
    print("PASS isolated reader template and 10 configuration refusals")


if __name__ == "__main__":
    main()
