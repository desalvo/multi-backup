#!/usr/bin/env bash
# Runs only on the already attested disposable three-OSD Rook CI cluster.
set -Eeuo pipefail
trap 'echo "RADOS lab failed at line $LINENO" >&2' ERR
umask 077
test "$GITHUB_ACTIONS" = true && test "$RUNNER_ENVIRONMENT" = github-hosted
test "$CEPH_REAL_CLUSTER_ATTESTED" = true
test "$(kubectl config current-context)" = kind-mb-ceph-rgw
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
W="${1:?isolated work directory}"
POOL=mb-rados-ci
POD=mb-ci-rados-client
tool(){ kubectl -n rook-ceph exec deploy/rook-ceph-tools -- "$@"; }
client(){ kubectl -n rook-ceph exec "$POD" -- "$@"; }
tool ceph osd pool create "$POOL" 8
tool ceph osd pool application enable "$POOL" rados
tool ceph osd pool set "$POOL" size 3
# Fail with useful non-secret diagnostics if the disposable lab did not
# provision msgr2. Never fall back to plaintext msgr1.
FSID=$(tool ceph fsid)
# Use documented stable two-column lspools output, not release-specific
# pool ls detail JSON keys. Reject ambiguous/missing identity.
tool ceph osd lspools > "$W/rados-pool-list.txt"
POOLID=$(awk -v pool="$POOL" '$2==pool && $1 ~ /^[0-9]+$/ {id=$1; n++} END {if(n!=1)exit 1;print id}' "$W/rados-pool-list.txt")
echo "RADOS test pool ID verified: $POOLID"
# Rook can initially expose only the v1 monmap. Enable v2 using Ceph's
# official control command on THIS disposable lab only, then verify every
# advertised v2 endpoint from the actual monmap. No fabricated addresses.
tool ceph mon dump -f json > "$W/rados-monmap.json"
mon_v2(){
 jq -ce '[.mons[] | (.public_addrs.addrvec // [])[] | select(.type=="v2") | "v2:"+(.addr|split("/")[0])] | unique' "$W/rados-monmap.json"
}
MONS=$(mon_v2)
if [ "$(jq length <<< "$MONS")" != 3 ]; then
 echo "RADOS disposable monmap missing three v2 endpoints; enabling msgr2"
 tool ceph mon enable-msgr2
 for attempt in $(seq 1 30);do
  tool ceph mon dump -f json > "$W/rados-monmap.json"
  MONS=$(mon_v2)
  if [ "$(jq length <<< "$MONS")" = 3 ];then break;fi
  sleep 2
 done
fi
echo "RADOS verified v2 monitor count: $(jq length <<< "$MONS")"
test "$(jq length <<< "$MONS")" = 3 || { echo 'FAIL three actual msgr2 endpoints not proven';exit 1; }
cat > "$W/rados-client.yaml" <<'YAML'
apiVersion: v1
kind: Pod
metadata: { name: mb-ci-rados-client, namespace: rook-ceph }
spec:
  restartPolicy: Never
  containers:
    - name: client
      image: quay.io/ceph/ceph:v20.2.4
      command: ["/bin/bash","-lc","sleep 1800"]
      resources:
        requests: {memory: 128Mi, cpu: 100m}
        limits: {memory: 1Gi}
YAML
kubectl apply -f "$W/rados-client.yaml"
kubectl -n rook-ceph wait --for=condition=Ready pod/"$POD" --timeout=300s
client bash -lc '
 set -euo pipefail
 if ! /usr/bin/python3 -I -c "import rados"; then dnf -y install python3-rados; fi
 if ! command -v jq >/dev/null; then dnf -y install jq;fi
 if ! command -v openssl >/dev/null; then dnf -y install openssl;fi
 if ! command -v age-keygen >/dev/null; then
   dnf -y install https://dl.fedoraproject.org/pub/epel/epel-release-latest-9.noarch.rpm
   dnf -y install age
 fi
 if ! command -v curl >/dev/null;then dnf -y install curl-minimal;fi
 if ! python3 -c "import argon2" >/dev/null 2>&1;then
   dnf -y install python3-pip
   python3 -m pip install --no-cache-dir "argon2-cffi==23.1.0"
 fi
 umask 077;mkdir -m 700 /tmp/mb-rados
 mkdir -p /tmp/mb-rados/rust-server/target/debug /tmp/mb-rados/scripts/ci
'
# All real credentials remain in the disposable cluster; never print them.
for entry in source:r:source archive:rw:archive reader:r:archive recovery:rw:recovery;do
 IFS=: read -r ID CAP NS <<< "$entry"
 tool ceph auth get-or-create "client.mb-rados-$ID" mon 'allow r' osd "allow $CAP pool=$POOL namespace=$NS" >/dev/null
 tool ceph auth get-key "client.mb-rados-$ID" | kubectl -n rook-ceph exec -i "$POD" -- bash -c "umask 077;cat > /tmp/mb-rados/$ID.key"
 jq -n --arg fsid "$FSID" --arg pool "$POOL" --argjson pool_id "$POOLID" --arg namespace "$NS" \
    --arg client "client.mb-rados-$ID" --argjson monitors "$MONS" --arg key_file "/tmp/mb-rados/$ID.key" \
    '{fsid:$fsid,pool:$pool,pool_id:$pool_id,namespace:$namespace,client:$client,monitors:$monitors,key_file:$key_file}' \
    | kubectl -n rook-ceph exec -i "$POD" -- bash -c "umask 077;cat > /tmp/mb-rados/$ID.json"
done
tool bash -c 'umask 077; dd if=/dev/urandom of=/tmp/mb-rados-source.bin bs=1M count=2 status=none; rados -p mb-rados-ci -N source put source.bin /tmp/mb-rados-source.bin'
tool cat /tmp/mb-rados-source.bin | kubectl -n rook-ceph exec -i "$POD" -- bash -c 'umask 077;cat > /tmp/mb-rados/reference.bin'
kubectl -n rook-ceph cp "$ROOT/rust/target/debug/multi-backup-native" "$POD":/tmp/mb-rados/native
kubectl -n rook-ceph cp "$ROOT/rust/target/debug/multi-backup-plugin-host" "$POD":/tmp/mb-rados/plugin-host
kubectl -n rook-ceph cp "$ROOT/rust/target/release/libmulti_backup_plugin_rados.so" "$POD":/tmp/mb-rados/plugin-rados.so
kubectl -n rook-ceph cp "$ROOT/scripts/ci/signed-task-fixture.sh" "$POD":/tmp/mb-rados/signed-task-fixture.sh
kubectl -n rook-ceph cp "$ROOT/scripts/ci/rados-object-client.sh" "$POD":/tmp/mb-rados/test.sh
kubectl -n rook-ceph cp "$ROOT/rust-server/target/debug/multi-backup-server" "$POD":/tmp/mb-rados/rust-server/target/debug/multi-backup-server
for helper in signed-admin-task-fixture.sh signed-admin-media-fixture.sh;do
 kubectl -n rook-ceph cp "$ROOT/scripts/ci/$helper" "$POD":"/tmp/mb-rados/scripts/ci/$helper"
done
client chmod 700 /tmp/mb-rados/plugin-host /tmp/mb-rados/native /tmp/mb-rados/rust-server/target/debug/multi-backup-server
client bash /tmp/mb-rados/test.sh
echo 'PASS genuine three-MON three-OSD Ceph native RADOS namespace-scoped four-role acceptance'
