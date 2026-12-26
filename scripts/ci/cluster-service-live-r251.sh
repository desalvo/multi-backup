#!/usr/bin/env bash
# Real disposable kind API, TLS trust and namespace-scoped separate principals.
set -Eeuo pipefail
umask 077
test "${RUNNER_ENVIRONMENT:-}" = github-hosted
test "${GITHUB_ACTIONS:-}" = true
W=$(mktemp -d)
NAME=mb-r251
CLI="$(realpath rust/target/debug/multi-backup-native)"
cleanup(){
 set +e
 kind delete cluster --name "$NAME"
 sudo rm -f /usr/local/share/ca-certificates/mb-r251.crt
 sudo update-ca-certificates >/dev/null 2>&1
 rm -rf "$W"
}
trap cleanup EXIT
source scripts/ci/signed-task-fixture.sh
MB_TASK_ID=kubernetes
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
MB_TASK_ROOT="$W/signed"
mkdir -m 700 "$MB_TASK_ROOT"
library=rust/target/release/libmulti_backup_plugin_kubernetes.so
# Verify the unmodified release binary before signing. Keep the broker's
# existing size limit and fail here with an actionable diagnostic.
if ! test -s "$library" || test "$(stat -c %s "$library")" -gt 16777216;then
 echo "FAIL missing or oversized $MB_TASK_ID release module (16 MiB limit)" >&2;exit 1
fi
mb_sign_fixture kubernetes "$library" "$MB_TASK_ROOT" '["b-in","r-out"]'
kind create cluster --name "$NAME" --wait 120s
kubectl config view --raw --minify -o jsonpath='{.clusters[0].cluster.certificate-authority-data}' | base64 -d > "$W/ca.crt"
sudo install -m 0644 "$W/ca.crt" /usr/local/share/ca-certificates/mb-r251.crt
sudo update-ca-certificates >/dev/null
ENDPOINT=$(kubectl config view --minify -o jsonpath='{.clusters[0].cluster.server}')
for ns in mb-source mb-destination mb-denied;do kubectl create namespace "$ns";done
kubectl -n mb-source create serviceaccount reader
kubectl -n mb-destination create serviceaccount restorer
kubectl -n mb-source create role reader --verb=get,list --resource=services
kubectl -n mb-source create rolebinding reader --role=reader --serviceaccount=mb-source:reader
# Independent GET is compulsory after POST, restricted to the one restored name.
kubectl -n mb-destination create role restorer --verb=create --resource=services
kubectl -n mb-destination create role readback --verb=get --resource=services --resource-name=internal
kubectl -n mb-destination create rolebinding readback --role=readback --serviceaccount=mb-destination:restorer
kubectl -n mb-destination create rolebinding restorer --role=restorer --serviceaccount=mb-destination:restorer
kubectl -n mb-source create service clusterip internal --tcp=80:8080
kubectl -n mb-source annotate svc internal sample=not-restored
kubectl -n mb-source create token reader --duration=15m > "$W/read-token"
kubectl -n mb-destination create token restorer --duration=15m > "$W/write-token"
jq -n --arg url "$ENDPOINT" --arg token "$W/read-token" '{endpoint:$url,namespace:"mb-source",token_file:$token,resources:["services"],limits:{max_concurrent_jobs:1,threads_per_job:1,max_transfer_bytes_per_sec:10485760},page_size:1,max_api_requests_per_sec:4}' > "$W/source.json"
jq -n --arg url "$ENDPOINT" --arg token "$W/write-token" '{endpoint:$url,namespace:"mb-destination",token_file:$token,limits:{max_concurrent_jobs:1,threads_per_job:1},max_api_requests_per_sec:4}' > "$W/restore.json"
age-keygen -o "$W/key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
"$CLI" storage init --root "$W/store" --recipient "$RECIPIENT"
grant(){
 jq -n --arg access "$2" --arg config "$W/$1.json" \
  '{provider:"kubernetes",access:$access,config:$config}' > "$W/$1.profile"
}
recover(){
 local request
 request=$(jq -n --arg p "$W/$1.profile" --arg root "$W/store" --arg key "$W/key" --arg id "$ID" --arg confirm "$2" \
  '{profile:$p,root:$root,identity:$key,id:$id,confirm:$confirm}') || return 1
 mb_task r-out "$request"
}
refuse(){
 if recover "$1" "$2" >"$W/rejected" 2>&1;then echo "FAIL $3" >&2;exit 1;fi
}
grant source backup-read
grant restore restore-write
request=$(jq -n --arg p "$W/source.profile" --arg root "$W/store" --arg key "$W/key" \
 '{profile:$p,root:$root,identity:$key,label:"real-kind"}')
mb_task b-in "$request" > "$W/backup.json"
jq -e '.plugin=="kubernetes" and .direction=="b-in" and .services_only and
 .encrypted and .verified and .secrets_read==false and .pvc_data_included==false and
 .vm_disks_included==false' "$W/backup.json"
ID=$(jq -er '.id | select(test("^[0-9a-f]{64}$"))' "$W/backup.json")
confirm=NEW-SERVICES:mb-source:mb-destination
refuse restore wrong "wrong confirmation"
refuse source "$confirm" "backup grant accepted for restore"
jq --arg token "$W/read-token" '.token_file=$token' "$W/restore.json" > "$W/read-only.json"
grant read-only restore-write
refuse read-only "$confirm" "read principal created service"
test "$(kubectl -n mb-destination get svc -o json | jq '.items|length')" = 0
recover restore "$confirm" > "$W/receipt.json"
jq -e '.plugin=="kubernetes" and .direction=="r-out" and .verified and .independent_readback and
 .create_only and .services_created==1 and .workloads_started==false and .pvc_data_restored==false' "$W/receipt.json"
kubectl -n mb-destination get svc internal -o json | jq -e '.spec.type=="ClusterIP" and .spec.ports[0].port==80 and .spec.ports[0].targetPort==8080 and (.metadata.annotations.sample==null)'
UID_BEFORE=$(kubectl -n mb-destination get svc internal -o jsonpath='{.metadata.uid}')
refuse restore "$confirm" "overwrite"
test "$(kubectl -n mb-destination get svc internal -o jsonpath='{.metadata.uid}')" = "$UID_BEFORE"
jq '.namespace="mb-denied"' "$W/restore.json" > "$W/denied.json"
grant denied restore-write
refuse denied NEW-SERVICES:mb-source:mb-denied "cross-namespace permission"
test "$(kubectl -n mb-denied get svc -o json | jq '.items|length')" = 0
echo 'PASS genuine Kubernetes HTTPS scoped manifest backup and create-only internal Service recovery, RBAC and duplicate refusal'
