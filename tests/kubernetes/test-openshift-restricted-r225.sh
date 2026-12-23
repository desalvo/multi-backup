#!/usr/bin/env bash
# Real Kubernetes Pod Security Admission + UID/GID emulation, NOT actual SCC.
set -euo pipefail
umask 077
[[ "$(kubectl config current-context)" == kind-multi-backup-ci ]] || exit 1
ns=mb-restricted-r225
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
kubectl create namespace "$ns"
created=1
kubectl label namespace "$ns" pod-security.kubernetes.io/enforce=restricted pod-security.kubernetes.io/enforce-version=v1.32
# No privileged workload in this namespace. Kind's storage provisioner is separate.
kubectl get storageclass
printf '%s\n' '$argon2id$v=19$m=65536,t=3,p=4$T3BlbkFJLU1CLUNJLXIwNDA$l6bp51sbsLonNBWiZD8ckafdxSbf/+nP19GSR0Tmzgc' > "$tmp/admin-hash"
openssl rand -hex 32 > "$tmp/private-gate"
openssl rand -hex 32 > "$tmp/recovery-secret"
age-keygen -o "$tmp/age-identity" >/dev/null 2>&1
gate="$(cat "$tmp/private-gate")"
recipient="$(age-keygen -y "$tmp/age-identity")"
kubectl -n "$ns" create secret generic multi-backup-auth --from-file=admin-hash="$tmp/admin-hash" --from-file=private-gate="$tmp/private-gate" --from-file=recovery-secret="$tmp/recovery-secret" --from-file=age-identity="$tmp/age-identity"
kubectl -n "$ns" create --dry-run=client -f deploy/openshift/pvc.yaml -o json | python3 -c 'import json,sys; p=json.load(sys.stdin); p["spec"]["resources"]["requests"]["storage"]="1Gi"; json.dump(p,sys.stdout)' | kubectl -n "$ns" apply -f -
kubectl -n "$ns" create --dry-run=client -f deploy/openshift/deployment.yaml -o json | python3 -c 'import json,sys; p=json.load(sys.stdin); s=p["spec"]["template"]["spec"]; s["securityContext"].update(runAsUser=1001230000,runAsGroup=1001230000,fsGroup=1001230000); c=s["containers"][0]; c["image"]="multi-backup:ci-kind"; c["imagePullPolicy"]="Never"; json.dump(p,sys.stdout)' | kubectl -n "$ns" apply -f -
kubectl -n "$ns" apply -f deploy/openshift/service.yaml
if ! kubectl -n "$ns" rollout status deployment/multi-backup --timeout=300s; then
  kubectl -n "$ns" describe pods >&2
  kubectl -n "$ns" logs deployment/multi-backup --tail=80 >&2 || :
  exit 1
fi
test "$(kubectl -n "$ns" get pvc multi-backup-data -o jsonpath='{.status.phase}')" = Bound
check_runtime(){
  kubectl -n "$ns" exec deployment/multi-backup -- sh -ec '
    test "$(id -u)" = 1001230000
    set -- /run/private/credentials.????????
    test "$#" -eq 1
    dir=$1
    test -d "$dir" && test ! -L "$dir" || exit 1
    case "$(stat -c %a "$dir")" in 700|2700) ;; *) exit 1 ;; esac
    test "$(stat -c %u "$dir")" = 1001230000
    for name in admin-hash private-gate recovery-secret age-identity; do
      test ! -e "/run/private/$name"
      test -f "$dir/$name" && test ! -L "$dir/$name" || exit 1
      test "$(stat -c %a:%u:%h "$dir/$name")" = 600:1001230000:1
    done
    printf "%s\n" "$dir"
    test ! -e /var/run/secrets/kubernetes.io/serviceaccount/token
    if touch /etc/mb-restricted-must-fail 2>/dev/null; then exit 1; fi
    test -w /data
  '
}
first_dir="$(check_runtime)"
cli=rust/target/debug/multi-backup-native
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
next_dir="$(check_runtime)"
[[ -n "$first_dir" && -n "$next_dir" && "$first_dir" != "$next_dir" ]]
test "$(kubectl -n "$ns" exec deployment/multi-backup -- cat /data/pvc-proof)" = persistent
check_http
# Only request the regular files from our original encrypted fixture.
# Never extract guest-controlled archive paths on the runner.
mkdir "$tmp/returned"
while IFS= read -r -d '' file; do
  rel="${file#"$tmp/store/"}"
  mkdir -p "$tmp/returned/$(dirname "$rel")"
  kubectl -n "$ns" exec deployment/multi-backup -- cat "/data/backups/$rel" > "$tmp/returned/$rel"
  cmp "$file" "$tmp/returned/$rel"
done < <(find "$tmp/store" -type f -print0)
"$cli" storage restore --root "$tmp/returned" --identity "$tmp/age-identity" --id "$id" --destination "$tmp/restore"
cmp "$tmp/fixture/proof.txt" "$tmp/restore/fixture/proof.txt"
echo 'PASS byte-for-byte recovery of encrypted PVC data from the new pod'
echo 'PASS actual restricted Kubernetes admission, high UID runtime, encrypted PVC catalog after pod replacement; no actual OpenShift SCC claim'
