#!/usr/bin/env bash
# Runs only on the already attested disposable three-OSD Rook CI cluster.
set -Eeuo pipefail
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
FSID=$(tool ceph fsid)
POOLID=$(tool ceph osd pool ls detail -f json | jq -er --arg p "$POOL" '.[]|select(.pool_name==$p)|.pool')
MONS=$(tool ceph mon dump -f json | jq -ce '[.mons[].public_addrs.addrvec[]|select(.type=="v2")|"v2:"+.addr]')
test "$(jq length <<< "$MONS")" = 3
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
 if ! command -v age-keygen >/dev/null; then
   dnf -y install https://dl.fedoraproject.org/pub/epel/epel-release-latest-9.noarch.rpm
   dnf -y install age
 fi
 umask 077;mkdir -m 700 /tmp/mb-rados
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
kubectl -n rook-ceph cp "$ROOT/scripts/ci/rados-object-client.sh" "$POD":/tmp/mb-rados/test.sh
client bash /tmp/mb-rados/test.sh
echo 'PASS genuine three-MON three-OSD Ceph native RADOS namespace-scoped four-role acceptance'
