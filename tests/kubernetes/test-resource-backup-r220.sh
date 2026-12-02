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
           "resources":["deployments","statefulsets","services","persistentvolumeclaims"],
           "limits":{"max_concurrent_jobs":1,"threads_per_job":1,"max_transfer_bytes_per_sec":1048576}}
for name, changes in (("good",{}),("secret",{"resources":["secrets"]}),
                      ("other",{"namespace":"default"}),("invalid-limit",{"limits":{"max_concurrent_jobs":1,"threads_per_job":2}})):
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
assert set(data["resource_lists"])=={"deployments","statefulsets","services","persistentvolumeclaims"}
assert any(x["metadata"]["name"]=="inventory-demo" for x in data["resource_lists"]["deployments"]["items"])
assert any(x["metadata"]["name"]=="inventory-demo" for x in data["resource_lists"]["services"]["items"])
PY
manifests="$tmp/store/.multi-backup-v1/manifests"
before="$(find "$manifests" -maxdepth 1 -name '*.json.age' | wc -l)"
for profile in secret other invalid-limit; do
  if "$cli" plugins cluster-resource-backup --profile-json "$tmp/$profile.json" --root "$tmp/store" --identity "$tmp/identity" --label must-fail >/dev/null 2>&1; then
    echo "Unexpected acceptance of $profile" >&2; exit 1
  fi
  test "$(find "$manifests" -maxdepth 1 -name '*.json.age' | wc -l)" = "$before"
done
echo 'PASS real Kind namespaced resource API, least-privilege token, encrypted manifest roundtrip and rejection cases'
