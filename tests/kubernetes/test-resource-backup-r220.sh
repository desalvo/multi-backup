#!/usr/bin/env bash
# Real disposable Kind API and least-privilege token, not OpenShift/KubeVirt certification.
set -euo pipefail
umask 077
[[ "$(kubectl config current-context)" == kind-multi-backup-ci ]] || { echo 'Refusing non-CI context' >&2; exit 1; }
ns=mb-resource-r220
tmp="$(mktemp -d)"
ca="/usr/local/share/ca-certificates/mb-kind-r220-ci.crt"
[[ ! -e "$ca" ]] || exit 1
created=0
ca_added=0
cleanup() {
  if [[ "$created" == 1 ]]; then kubectl delete namespace "$ns" --wait=false >/dev/null 2>&1 || :; fi
  if [[ "$ca_added" == 1 ]]; then sudo rm -f "$ca"; sudo update-ca-certificates >/dev/null; fi
  rm -rf "$tmp"
}
trap cleanup EXIT
kubectl create namespace "$ns"
created=1
kubectl -n "$ns" apply -f deploy/openshift/resource-reader.example.yaml
kubectl -n "$ns" create deployment inventory-demo --image=nginx:1.27 --replicas=0
kubectl -n "$ns" expose deployment inventory-demo --port=80
kubectl -n "$ns" create deployment inventory-second --image=nginx:1.27 --replicas=0
# Minimal fixture CRDs test the API contracts on a real API server, not
# OpenShift routers, SCC admission or a KubeVirt VM controller.
kubectl apply -f tests/kubernetes/route-vm-fixtures-r225.yaml
kubectl wait --for=condition=Established crd/routes.route.openshift.io crd/virtualmachines.kubevirt.io --timeout=90s
kubectl -n "$ns" apply -f - <<'YAML'
apiVersion: route.openshift.io/v1
kind: Route
metadata: {name: inventory-route}
spec: {host: inventory.example.invalid, to: {kind: Service, name: inventory-demo}}
---
apiVersion: kubevirt.io/v1
kind: VirtualMachine
metadata: {name: inventory-vm}
spec: {running: false}
YAML
kubectl -n "$ns" create token multi-backup-resource-reader --duration=15m > "$tmp/token"
kubectl config view --raw --minify --flatten -o jsonpath='{.clusters[0].cluster.certificate-authority-data}' | base64 -d > "$tmp/ca.crt"
sudo install -m0644 "$tmp/ca.crt" "$ca"
ca_added=1
sudo update-ca-certificates >/dev/null
endpoint="$(kubectl config view --minify -o jsonpath='{.clusters[0].cluster.server}')"
python3 - "$tmp" "$endpoint" "$ns" <<'PY'
import json
import sys
from pathlib import Path
root = Path(sys.argv[1])
profile = {"endpoint":sys.argv[2],"namespace":sys.argv[3],"token_file":str(root/"token"),
           "resources":["deployments","statefulsets","services","persistentvolumeclaims","routes","virtualmachines"],
           "page_size":1,"max_pages_per_resource":10,"max_api_requests_per_sec":4,
           "limits":{"max_concurrent_jobs":1,"threads_per_job":1,"max_transfer_bytes_per_sec":1048576}}
for name, changes in (("good",{}),("secret",{"resources":["secrets"]}),
                      ("other",{"namespace":"default"}),("invalid-limit",{"limits":{"max_concurrent_jobs":1,"threads_per_job":2}}),
                      ("page-ceiling",{"max_pages_per_resource":1}),("invalid-rate",{"max_api_requests_per_sec":0})):
    (root/(name+".json")).write_text(json.dumps({**profile,**changes}))
PY
cli=rust/target/debug/multi-backup-native
age-keygen -o "$tmp/identity" >/dev/null 2>&1
recipient="$(sed -n 's/^# public key: //p' "$tmp/identity")"
"$cli" storage init --root "$tmp/store" --recipient "$recipient"
"$cli" plugins cluster-resource-backup --profile-json "$tmp/good.json" --root "$tmp/store" --identity "$tmp/identity" --label ci-namespace > "$tmp/backup.json"
id="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "$tmp/backup.json")"
"$cli" storage verify --root "$tmp/store" --identity "$tmp/identity" --id "$id"
"$cli" storage restore --root "$tmp/store" --identity "$tmp/identity" --id "$id" --destination "$tmp/restore"
python3 - "$tmp/restore/cluster/$ns/resource-lists.json" <<'PY'
import json
import sys
from pathlib import Path
data=json.loads(Path(sys.argv[1]).read_text())
assert set(data["resource_lists"])=={"deployments","statefulsets","services","persistentvolumeclaims","routes","virtualmachines"}
assert {x["metadata"]["name"] for x in data["resource_lists"]["deployments"]["items"]}=={"inventory-demo","inventory-second"}
assert data["resource_lists"]["routes"]["items"][0]["metadata"]["name"]=="inventory-route"
assert data["resource_lists"]["virtualmachines"]["items"][0]["metadata"]["name"]=="inventory-vm"
assert all(not x["metadata"].get("continue") for x in data["resource_lists"].values())
assert any(x["metadata"]["name"]=="inventory-demo" for x in data["resource_lists"]["services"]["items"])
PY
manifests="$tmp/store/.multi-backup-v1/manifests"
before="$(find "$manifests" -maxdepth 1 -name '*.json.age' | wc -l)"
for profile in secret other invalid-limit page-ceiling invalid-rate; do
  if "$cli" plugins cluster-resource-backup --profile-json "$tmp/$profile.json" --root "$tmp/store" --identity "$tmp/identity" --label must-fail >/dev/null 2>&1; then
    echo "Unexpected acceptance of $profile" >&2; exit 1
  fi
  test "$(find "$manifests" -maxdepth 1 -name '*.json.age' | wc -l)" = "$before"
done
echo 'PASS real Kind paginated API with Route/VM fixture CRDs, least-privilege token, encrypted manifest roundtrip and rejection cases (not real OKD/KubeVirt controllers)'
