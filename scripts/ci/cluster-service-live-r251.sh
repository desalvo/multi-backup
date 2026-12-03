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
kubectl -n mb-destination create role restorer --verb=create --resource=services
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
"$CLI" plugins cluster-resource-backup --profile-json "$W/source.json" --root "$W/store" --identity "$W/key" --label real-kind --json > "$W/backup.json"
ID=$(jq -er .id "$W/backup.json")
if "$CLI" plugins cluster-restore-services --config "$W/restore.json" --root "$W/store" --identity "$W/key" --id "$ID" --confirm-target wrong;then echo 'FAIL wrong confirmation';exit 1;fi
jq --arg token "$W/read-token" '.token_file=$token' "$W/restore.json" > "$W/read-only.json"
if "$CLI" plugins cluster-restore-services --config "$W/read-only.json" --root "$W/store" --identity "$W/key" --id "$ID" --confirm-target NEW-SERVICES:mb-source:mb-destination;then echo 'FAIL read principal created service';exit 1;fi
test "$(kubectl -n mb-destination get svc -o json | jq '.items|length')" = 0
"$CLI" plugins cluster-restore-services --config "$W/restore.json" --root "$W/store" --identity "$W/key" --id "$ID" --confirm-target NEW-SERVICES:mb-source:mb-destination --json > "$W/receipt.json"
jq -e '.create_only and (.services_created|length)==1 and (.workloads_started==false)' "$W/receipt.json"
kubectl -n mb-destination get svc internal -o json | jq -e '.spec.type=="ClusterIP" and .spec.ports[0].port==80 and .spec.ports[0].targetPort==8080 and (.metadata.annotations.sample==null)'
UID_BEFORE=$(kubectl -n mb-destination get svc internal -o jsonpath='{.metadata.uid}')
if "$CLI" plugins cluster-restore-services --config "$W/restore.json" --root "$W/store" --identity "$W/key" --id "$ID" --confirm-target NEW-SERVICES:mb-source:mb-destination;then echo 'FAIL overwrite';exit 1;fi
test "$(kubectl -n mb-destination get svc internal -o jsonpath='{.metadata.uid}')" = "$UID_BEFORE"
jq '.namespace="mb-denied"' "$W/restore.json" > "$W/denied.json"
if "$CLI" plugins cluster-restore-services --config "$W/denied.json" --root "$W/store" --identity "$W/key" --id "$ID" --confirm-target NEW-SERVICES:mb-source:mb-denied;then echo 'FAIL cross-namespace permission';exit 1;fi
test "$(kubectl -n mb-denied get svc -o json | jq '.items|length')" = 0
echo 'PASS genuine Kubernetes HTTPS scoped manifest backup and create-only internal Service recovery, RBAC and duplicate refusal'
