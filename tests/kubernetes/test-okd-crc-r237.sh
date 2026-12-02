#!/usr/bin/env bash
# Real OKD/OpenShift admission in disposable CRC, never a production cluster.
set -euo pipefail
umask 077
[[ "$GITHUB_ACTIONS" == true && "$RUNNER_ENVIRONMENT" == github-hosted ]] || exit 1
test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
test -n "$KUBECONFIG"
test "$(oc config view --minify -o jsonpath='{.clusters[0].cluster.server}')" = https://api.crc.testing:6443
oc get clusterversion version >/dev/null
oc get scc restricted-v2 >/dev/null
kubectl(){ oc "$@"; }
ns=mb-okd-r237
tmp="$(mktemp -d)"
pf=""
created=0
cleanup(){
  if [[ -n "$pf" ]]; then kill "$pf" 2>/dev/null || :; wait "$pf" 2>/dev/null || :; fi
  if [[ "$created" == 1 ]]; then
    kubectl -n "$ns" get pods,pvc -o wide >&2 || :
    kubectl delete namespace "$ns" --wait=false >/dev/null 2>&1 || :
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT
# The image publisher prepared this dedicated project on the disposable VM.
oc get namespace "$ns" >/dev/null
created=1
oc get storageclass
uid_range="$(oc get namespace "$ns" -o jsonpath='{.metadata.annotations.openshift\.io/sa\.scc\.uid-range}')"
[[ "$uid_range" =~ ^[0-9]+/[0-9]+$ ]]
expected_uid="${uid_range%/*}"
# No SCC exemptions or fixed UID: controller must assign a restricted SCC.
oc -n "$ns" create role mb-pod-probe --verb=create --resource=pods
oc -n "$ns" create rolebinding mb-pod-probe --role=mb-pod-probe --serviceaccount="$ns:default"
if oc -n "$ns" --as="system:serviceaccount:$ns:default" create --dry-run=server -f - > "$tmp/scc-negative.log" 2>&1 <<'YAML'
apiVersion: v1
kind: Pod
metadata: {name: must-reject}
spec:
  containers:
  - name: probe
    image: invalid.example.invalid/never-pull
    securityContext: {privileged: true, runAsUser: 0}
YAML
then
  echo 'Privileged root pod admitted unexpectedly' >&2; exit 1
fi
grep -Ei 'security context constraint|securitycontextconstraints|unable to validate against any security' "$tmp/scc-negative.log"
oc -n "$ns" delete rolebinding mb-pod-probe
oc -n "$ns" delete role mb-pod-probe
printf '%s\n' '$argon2id$v=19$m=65536,t=3,p=4$T3BlbkFJLU1CLUNJLXIwNDA$l6bp51sbsLonNBWiZD8ckafdxSbf/+nP19GSR0Tmzgc' > "$tmp/admin-hash"
openssl rand -hex 32 > "$tmp/private-gate"
openssl rand -hex 32 > "$tmp/recovery-secret"
age-keygen -o "$tmp/age-identity" >/dev/null 2>&1
gate="$(cat "$tmp/private-gate")"
recipient="$(age-keygen -y "$tmp/age-identity")"
kubectl -n "$ns" create secret generic multi-backup-auth --from-file=admin-hash="$tmp/admin-hash" --from-file=private-gate="$tmp/private-gate" --from-file=recovery-secret="$tmp/recovery-secret" --from-file=age-identity="$tmp/age-identity"
kubectl -n "$ns" create --dry-run=client -f deploy/openshift/pvc.yaml -o json | python3 -c 'import json,sys; p=json.load(sys.stdin); p["spec"]["resources"]["requests"]["storage"]="1Gi"; json.dump(p,sys.stdout)' | kubectl -n "$ns" apply -f -
kubectl -n "$ns" create --dry-run=client -f deploy/openshift/deployment.yaml -o json | python3 -c 'import json,os,sys; p=json.load(sys.stdin); c=p["spec"]["template"]["spec"]["containers"][0]; c["image"]=os.environ["MB_OKD_IMAGE"]; c["imagePullPolicy"]="Always"; json.dump(p,sys.stdout)' | kubectl -n "$ns" apply -f -
kubectl -n "$ns" apply -f deploy/openshift/service.yaml
# Validate actual Route API, never expose the private backend directly.
oc -n "$ns" create --dry-run=server -f deploy/openshift/route-gateway.example.yaml -o json > "$MB_OKD_EVIDENCE/route-dry-run.json"
python3 - "$MB_OKD_EVIDENCE/route-dry-run.json" <<'PY'
import json,sys
route=json.load(open(sys.argv[1]))
assert route["spec"]["to"]["name"]=="multi-backup-trusted-gateway"
assert route["spec"]["tls"]["termination"]=="passthrough"
PY
oc -n "$ns" apply -f deploy/openshift/resource-reader.example.yaml
if ! kubectl -n "$ns" rollout status deployment/multi-backup --timeout=300s; then
  kubectl -n "$ns" describe pods >&2
  kubectl -n "$ns" logs deployment/multi-backup --tail=80 >&2 || :
  exit 1
fi
test "$(kubectl -n "$ns" get pvc multi-backup-data -o jsonpath='{.status.phase}')" = Bound
check_runtime(){
  scc="$(oc -n "$ns" get pod -l app=multi-backup -o jsonpath='{.items[0].metadata.annotations.openshift\.io/scc}')"
  [[ "$scc" == restricted-v2 || "$scc" == restricted-v3 ]]
  actual_uid="$(oc -n "$ns" exec deployment/multi-backup -- id -u)"
  test "$actual_uid" = "$expected_uid"
  printf '%s %s\n' "$scc" "$actual_uid" | tee -a "$MB_OKD_EVIDENCE/scc.txt"
  kubectl -n "$ns" exec deployment/multi-backup -- sh -ec '
    test "$(id -u)" -gt 0
    test "$(stat -c %a /run/private/admin-hash)" = 600
    test "$(stat -c %a /run/private/age-identity)" = 600
    test "$(stat -c %u /run/private/age-identity)" = "$(id -u)"
    test ! -e /var/run/secrets/kubernetes.io/serviceaccount/token
    ! touch /etc/mb-restricted-must-fail 2>/dev/null
    test -w /data
  '
}
check_runtime
cli="$MB_OKD_CLI"
"$cli" storage init --root "$tmp/store" --recipient "$recipient"
mkdir "$tmp/fixture"
printf 'Persistent archive on replacement restricted pod\n' > "$tmp/fixture/proof.txt"
python3 - "$tmp" <<'PY'
import json,sys
from pathlib import Path
p=Path(sys.argv[1])
(p/"sources.json").write_text(json.dumps([{"namespace":"fixture","directory":str(p/"fixture")}]))
PY
"$cli" storage backup --root "$tmp/store" --identity "$tmp/age-identity" --label restricted-pvc --sources-json "$tmp/sources.json" > "$tmp/snapshot.json"
id="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "$tmp/snapshot.json")"
kubectl -n "$ns" exec deployment/multi-backup -- mkdir -p /data/backups
tar -C "$tmp/store" -cf - . | kubectl -n "$ns" exec -i deployment/multi-backup -- tar -C /data/backups -xf - --no-same-owner
kubectl -n "$ns" exec deployment/multi-backup -- sh -ec 'printf "persistent\n" > /data/pvc-proof'
check_http(){
  kubectl -n "$ns" port-forward service/multi-backup 18082:8080 > "$tmp/pf.log" 2>&1 &
  pf=$!
  url=http://127.0.0.1:18082
  for _ in {1..30}; do curl -fsS --max-time 2 "$url/healthz" >/dev/null && break; kill -0 "$pf"; sleep 1; done
  curl -fsS "$url/readyz" >/dev/null
  test "$(curl -s -o /dev/null -w '%{http_code}' "$url/login")" = 404
  test "$(curl -s -o /dev/null -w '%{http_code}' -H "X-Multi-Backup-Private-Gate: $gate" "$url/api/backups")" = 401
  test "$(curl -s -D "$tmp/headers" -o /dev/null -w '%{http_code}' -H "X-Multi-Backup-Private-Gate: $gate" -H 'Origin: https://backup.example.org' --data-urlencode 'username=admin' --data-urlencode 'password=MB-CI-Only-Password-2026!' "$url/login")" = 303
  token="$(sed -nE 's/^[Ss]et-[Cc]ookie:[[:space:]]*mb_session=([[:xdigit:]]{64}).*/\1/p' "$tmp/headers" | tr -d '\r' | head -n1)"
  [[ "$token" =~ ^[[:xdigit:]]{64}$ ]]
  curl -fsS -H "X-Multi-Backup-Private-Gate: $gate" -H "Cookie: mb_session=$token" "$url/api/backups" > "$tmp/catalog.json"
  python3 - "$tmp/catalog.json" "$id" <<'PY'
import json,sys
p=json.load(open(sys.argv[1]))
assert any(x["id"]==sys.argv[2] and x["label"]=="restricted-pvc" for x in p["backups"])
PY
  kill "$pf"; wait "$pf" || :; pf=""
}
check_http
old="$(kubectl -n "$ns" get pod -l app=multi-backup -o jsonpath='{.items[0].metadata.uid}')"
kubectl -n "$ns" rollout restart deployment/multi-backup
kubectl -n "$ns" rollout status deployment/multi-backup --timeout=300s
new="$(kubectl -n "$ns" get pod -l app=multi-backup -o jsonpath='{.items[0].metadata.uid}')"
[[ "$old" != "$new" ]]
check_runtime
test "$(kubectl -n "$ns" exec deployment/multi-backup -- cat /data/pvc-proof)" = persistent
check_http
# Recover and authenticate the exact persisted encrypted snapshot using native CLI.
mkdir "$tmp/returned"
oc -n "$ns" exec deployment/multi-backup -- tar -C /data/backups -cf - . | tar -C "$tmp/returned" -xf -
"$cli" storage verify --root "$tmp/returned" --identity "$tmp/age-identity" --id "$id"
"$cli" storage restore --root "$tmp/returned" --identity "$tmp/age-identity" --id "$id" --destination "$tmp/restored"
cmp "$tmp/fixture/proof.txt" "$tmp/restored/fixture/proof.txt"
cp "$tmp/scc-negative.log" "$MB_OKD_EVIDENCE/scc-negative.log"
printf '%s\n' "$GITHUB_SHA" > "$MB_OKD_EVIDENCE/SOURCE_SHA"
echo 'PASS actual OpenShift/OKD restricted SCC, negative admission, namespace UID, private secrets, persistent encrypted catalog and native verification after pod restart' | tee "$MB_OKD_EVIDENCE/PASS"
