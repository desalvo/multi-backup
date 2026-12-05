#!/usr/bin/env bash
# Real disposable Kind API and least-privilege token, not OpenShift/KubeVirt certification.
set -euo pipefail
umask 077
[[ "${RUNNER_ENVIRONMENT:-}" == github-hosted && "${GITHUB_ACTIONS:-}" == true ]] || exit 1
[[ "$(kubectl config current-context)" == kind-multi-backup-ci ]] || { echo 'Refusing non-CI context' >&2; exit 1; }
ns=mb-resource-r220
dest=mb-resource-restore-r412
tmp="$(mktemp -d)"
chmod 700 "$tmp"
ca="/usr/local/share/ca-certificates/mb-kind-r220-ci.crt"
[[ ! -e "$ca" ]] || exit 1
created=0
ca_added=0
cleanup() {
  if [[ "$created" == 1 ]]; then kubectl delete namespace "$ns" --wait=false >/dev/null 2>&1 || :; fi
  if [[ "${dest_created:-0}" == 1 ]]; then kubectl delete namespace "$dest" --wait=false >/dev/null 2>&1 || :; fi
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
CLI="$(realpath rust/target/debug/multi-backup-native)"
cli="$CLI"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
MB_TASK_ID=kubernetes;MB_TASK_ROOT="$tmp/runtime"
mkdir -m 700 "$MB_TASK_ROOT" "$tmp/store"
source scripts/ci/signed-task-fixture.sh
mb_sign_fixture kubernetes rust/target/release/libmulti_backup_plugin_kubernetes.so "$MB_TASK_ROOT" '["b-in","r-out"]'
age-keygen -o "$tmp/identity" >/dev/null 2>&1
recipient="$(sed -n 's/^# public key: //p' "$tmp/identity")"
"$cli" storage init --root "$tmp/store" --recipient "$recipient"
# Old static entry must fail closed even with a valid profile.
if "$cli" plugins cluster-resource-backup --profile-json "$tmp/good.json" --root "$tmp/store" --identity "$tmp/identity" --label legacy >/dev/null 2>&1;then echo 'FAIL retired Kubernetes static backup';exit 1;fi
backup(){
  jq -n --arg p "$tmp/$1.json" '{provider:"kubernetes",access:"backup-read",config:$p}' > "$tmp/outer-$1.json"
  mb_task b-in "$(jq -n --arg p "$tmp/outer-$1.json" --arg s "$tmp/store" --arg k "$tmp/identity" --arg l "$2" '{profile:$p,root:$s,identity:$k,label:$l}')"
}
backup good ci-namespace > "$tmp/backup.json"
jq -e '.encrypted and .verified and (.secrets_read|not) and (.resources|length==6)' "$tmp/backup.json"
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
  if backup "$profile" must-fail >/dev/null 2>&1; then
    echo "Unexpected acceptance of $profile" >&2; exit 1
  fi
  test "$(find "$manifests" -maxdepth 1 -name '*.json.age' | wc -l)" = "$before"
done
echo 'PASS signed Kubernetes real Kind paginated API with Route/VM fixture CRDs, least-privilege token, encrypted manifest roundtrip and rejection cases (not real OKD/KubeVirt controllers)'
kubectl create namespace "$dest";dest_created=1
kubectl -n "$dest" create serviceaccount service-recovery
kubectl -n "$dest" create role service-recovery --verb=create,get --resource=services
kubectl -n "$dest" create rolebinding service-recovery --role=service-recovery --serviceaccount="$dest:service-recovery"
kubectl -n "$dest" create token service-recovery --duration=15m > "$tmp/restore-token"
kubectl auth can-i create services --as="system:serviceaccount:$dest:service-recovery" -n "$dest" | grep -Fx yes
for forbidden in "get secrets" "patch services";do
  read -r verb resource <<< "$forbidden"
  if kubectl auth can-i "$verb" "$resource" --as="system:serviceaccount:$dest:service-recovery" -n "$dest" > "$tmp/rbac-denial";then
    echo "FAIL forbidden RBAC action $forbidden";exit 1
  fi
  grep -Fx no "$tmp/rbac-denial"
done
jq -n --arg e "$endpoint" --arg n "$dest" --arg t "$tmp/restore-token" '{endpoint:$e,namespace:$n,token_file:$t,limits:{max_concurrent_jobs:1,threads_per_job:1,max_transfer_bytes_per_sec:1048576},max_api_requests_per_sec:4}' > "$tmp/restore-config.json"
jq -n --arg c "$tmp/restore-config.json" '{provider:"kubernetes",access:"restore-write",config:$c}' > "$tmp/restore-outer.json"
age-keygen -o "$tmp/wrong-key" >/dev/null 2>&1
restore(){
  mb_task r-out "$(jq -n --arg p "$tmp/restore-outer.json" --arg s "$tmp/store" --arg k "$1" --arg i "$id" --arg c "$2" '{profile:$p,root:$s,identity:$k,id:$i,confirm:$c}')"
}
CONF="NEW-SERVICES:$ns:$dest"
if "$cli" plugins cluster-restore-services --config "$tmp/restore-config.json" --root "$tmp/store" --identity "$tmp/identity" --id "$id" --confirm-target "$CONF" >/dev/null 2>&1;then echo 'FAIL retired static restore';exit 1;fi
if restore "$tmp/wrong-key" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if restore "$tmp/identity" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
cp "$tmp/restore-config.json" "$tmp/restore-good.json"
jq 'del(.limits)' "$tmp/restore-good.json" > "$tmp/restore-config.json"
if restore "$tmp/identity" "$CONF" >/dev/null 2>&1;then echo 'FAIL implicit global parallelism accepted';exit 1;fi
cp "$tmp/restore-good.json" "$tmp/restore-config.json"
test "$(kubectl -n "$dest" get services -o json | jq '.items|length')" = 0
restore "$tmp/identity" "$CONF" > "$tmp/service-receipt.json"
jq -e '.verified and .create_only and .independent_readback and .services_created==1 and (.workloads_started|not) and (.pvc_data_restored|not)' "$tmp/service-receipt.json"
kubectl -n "$ns" get service inventory-demo -o json > "$tmp/source-service.json"
kubectl -n "$dest" get service inventory-demo -o json > "$tmp/dest-service.json"
jq -e --slurpfile src "$tmp/source-service.json" --arg n "$dest" '.metadata.namespace==$n and .metadata.uid!=$src[0].metadata.uid and .spec.type=="ClusterIP" and .spec.ports==$src[0].spec.ports and .spec.selector==$src[0].spec.selector' "$tmp/dest-service.json"
UID_BEFORE=$(jq -er .metadata.uid "$tmp/dest-service.json")
if restore "$tmp/identity" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate Service restore';exit 1;fi
test "$(kubectl -n "$dest" get service inventory-demo -o jsonpath='{.metadata.uid}')" = "$UID_BEFORE"
test "$(kubectl -n "$dest" get deployment,pvc,secret -o json | jq '.items|length')" = 0
echo 'PASS genuine signed Kubernetes create-only internal Service R-Out with independent native API readback, duplicate and wrong key/confirmation denials'

