#!/usr/bin/env bash
# Real CephFS in an ephemeral 3 MON/3 OSD Rook kind cluster, never a mock.
set -Eeuo pipefail
umask 077
test "$GITHUB_ACTIONS" = true && test "$RUNNER_ENVIRONMENT" = github-hosted
test "$(kubectl config current-context)" = kind-mb-ceph-rgw
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TEMP="$1"
test -d "$TEMP" && test -x "$ROOT/rust/target/debug/multi-backup-native"
kubectl -n rook-ceph exec deploy/rook-ceph-tools -- ceph -s
cat > "$TEMP/cephfs.yaml" <<'YAML'
apiVersion: ceph.rook.io/v1
kind: CephFilesystem
metadata: { name: mb-ci-fs, namespace: rook-ceph }
spec:
  metadataPool:
    replicated: { size: 3 }
  dataPools:
    - name: data0
      replicated: { size: 3 }
  preservePoolsOnDelete: false
  metadataServer:
    activeCount: 1
    activeStandby: true
YAML
kubectl apply -f "$TEMP/cephfs.yaml"
READY=0
for n in $(seq 1 75);do
  if kubectl -n rook-ceph exec deploy/rook-ceph-tools -- ceph fs status mb-ci-fs -f json \
      >"$TEMP/fs-status.json" 2>/dev/null &&
    python3 - "$TEMP/fs-status.json" <<'PY'
import json,sys
data=json.load(open(sys.argv[1]))
# Ceph "fs status -f json" is NOT stable as a dict across releases:
# Ceph Tentacle 20 emits mdsmap as a LIST. Recurse through objects,
# requiring an actual active MDS entry, not just a Filesystem CRD.
def active_mds(item):
    if isinstance(item,dict):
        state=item.get("state")
        if state in ("active","up:active","up:active (resolve)"):
            return True
        return any(active_mds(v) for v in item.values())
    if isinstance(item,list):
        return any(active_mds(v) for v in item)
    return False
if not active_mds(data):
    raise SystemExit(1)
PY
  then READY=1;break;fi
  sleep 8
done
test "$READY" = 1 || { echo 'FAIL: CephFS never got a real active MDS' >&2; exit 1; }
kubectl -n rook-ceph exec deploy/rook-ceph-tools -- ceph fs status mb-ci-fs
cat > "$TEMP/client.yaml" <<'YAML'
apiVersion: v1
kind: Pod
metadata:
  name: mb-ci-cephfs-client
  namespace: rook-ceph
  labels: { app: mb-ci-cephfs-client }
spec:
  restartPolicy: Never
  containers:
    - name: client
      # The Rook cluster is Ceph Tentacle 20.2.4 (aes256k CephX).
      # Ubuntu 24.04 ships old Ceph 19.2.3: it cannot parse Tentacle
      # keys, so a matching pinned Ceph client image is mandatory.
      image: quay.io/ceph/ceph:v20.2.4
      command: ["/bin/bash", "-lc", "sleep 1800"]
      securityContext:
        privileged: true
      resources:
        requests: { memory: 128Mi, cpu: 100m }
        limits: { memory: 2Gi }
YAML
kubectl apply -f "$TEMP/client.yaml"
kubectl -n rook-ceph wait --for=condition=Ready pod/mb-ci-cephfs-client --timeout=300s
# Install only client tools, never downgrade CephX authentication to legacy AES.
# Use the same hash-pinned Linux pair as the Ubuntu acceptance job. EPEL
# metadata skew must not decide which client tests this disposable cluster.
test "$(uname -m)" = x86_64
AGE_LAB=$(mktemp -d "$TEMP/cephfs-age.XXXXXXXX")
curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
  --retry 3 --max-time 120 --max-filesize 19429511 \
  'https://github.com/FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-linux-amd64.tar.gz' \
  -o "$AGE_LAB/age.tar.gz"
python3 "$ROOT/scripts/ci/stage-age-hybrid-test.py" --arch amd64 \
  --archive "$AGE_LAB/age.tar.gz" --destination "$AGE_LAB/bin"
(cd "$AGE_LAB/bin" && sha256sum age age-keygen) > "$AGE_LAB/checksums"
for helper in age age-keygen; do
  kubectl -n rook-ceph cp "$AGE_LAB/bin/$helper" "mb-ci-cephfs-client:/tmp/mb-$helper"
done
kubectl -n rook-ceph exec -i mb-ci-cephfs-client -- bash -ceu '
  cd /usr/bin
  for helper in age age-keygen; do
    test ! -e "$helper" && test ! -L "$helper" || exit 1
    install -m 0755 "/tmp/mb-$helper" "$helper"
  done
  sha256sum --strict -c -
  test "$(command -v age)" = /usr/bin/age
  test "$(command -v age-keygen)" = /usr/bin/age-keygen
  age --version
  age-keygen --version
' < "$AGE_LAB/checksums"
kubectl -n rook-ceph exec mb-ci-cephfs-client -- bash -lc '
  set -euo pipefail
  command -v ceph
  if ! command -v ceph-fuse >/dev/null; then dnf -y --disablerepo="epel*" install ceph-fuse; fi
  if ! command -v jq >/dev/null; then dnf -y --disablerepo="epel*" install jq; fi
  # The flag belongs to the GitHub runner, not to the disposable client pod.
  # This lab always exercises metadata; install the REAL tools unconditionally.
  dnf -y --disablerepo="epel*" install bsdtar acl attr
  command -v bsdtar && command -v setfacl && command -v getfacl
  command -v setfattr && command -v getfattr
  command -v ceph-fuse && command -v age-keygen && command -v jq
'
# Auth material never leaves the disposable cluster, even in logs/artifacts.
kubectl -n rook-ceph exec deploy/rook-ceph-tools -- tar -C / -cf - etc/ceph \
  | kubectl -n rook-ceph exec -i mb-ci-cephfs-client -- tar -C / -xf -
kubectl -n rook-ceph cp "$ROOT/rust/target/debug/multi-backup-native" \
  mb-ci-cephfs-client:/usr/local/bin/multi-backup-native
kubectl -n rook-ceph cp "$ROOT/tests/cephfs/rook-real-client-r182.sh" \
  mb-ci-cephfs-client:/tmp/cephfs-acceptance.sh
# CephFS requires signed-only provisioning even for historical callers.
test "${MB_SIGNED_CEPHFS_TREE_LAB:-0}" = 1 || { echo 'FAIL retired CephFS requires signed lab';exit 1; }
{
  for f in "$ROOT/rust/target/debug/multi-backup-plugin-host" "$ROOT/rust/target/release/libmulti_backup_plugin_cephfs.so";do test -f "$f";done
  kubectl -n rook-ceph exec mb-ci-cephfs-client -- bash -lc 'command -v openssl >/dev/null || dnf -y --disablerepo="epel*" install openssl'
  kubectl -n rook-ceph cp "$ROOT/rust/target/debug/multi-backup-plugin-host" mb-ci-cephfs-client:/usr/local/bin/multi-backup-plugin-host
  kubectl -n rook-ceph cp "$ROOT/rust/target/release/libmulti_backup_plugin_cephfs.so" mb-ci-cephfs-client:/tmp/libmulti_backup_plugin_cephfs.so
  kubectl -n rook-ceph cp "$ROOT/scripts/ci/signed-task-fixture.sh" mb-ci-cephfs-client:/tmp/signed-task-fixture.sh
  kubectl -n rook-ceph cp "$ROOT/scripts/ci/signed-mounted-remote-tree.sh" mb-ci-cephfs-client:/tmp/signed-mounted-remote-tree.sh
  kubectl -n rook-ceph exec mb-ci-cephfs-client -- env MB_SIGNED_CEPHFS_TREE_LAB=1 bash /tmp/cephfs-acceptance.sh
}
if [ "${MB_RBD_LAB:-0}" = 1 ];then
  kubectl -n rook-ceph cp "$ROOT/tests/cephfs/rook-real-rbd-r195.sh" \
    mb-ci-cephfs-client:/tmp/rbd-acceptance.sh
  test "${MB_SIGNED_RBD_LAB:-0}" = 1 || { echo "FAIL retired RBD requires signed lab" >&2; exit 1; }
  {
    kubectl -n rook-ceph exec mb-ci-cephfs-client -- bash -lc 'command -v openssl >/dev/null || dnf -y --disablerepo="epel*" install openssl'
    kubectl -n rook-ceph cp "$ROOT/rust/target/debug/multi-backup-plugin-host" mb-ci-cephfs-client:/usr/local/bin/multi-backup-plugin-host
    kubectl -n rook-ceph cp "$ROOT/rust/target/release/libmulti_backup_plugin_rbd.so" mb-ci-cephfs-client:/tmp/libmulti_backup_plugin_rbd.so
    kubectl -n rook-ceph cp "$ROOT/scripts/ci/signed-task-fixture.sh" mb-ci-cephfs-client:/tmp/signed-task-fixture.sh
    kubectl -n rook-ceph exec mb-ci-cephfs-client -- env MB_SIGNED_RBD_LAB=1 bash /tmp/rbd-acceptance.sh
  }
fi
if [ "${MB_FSMETA_LAB:-0}" = 1 ];then
  kubectl -n rook-ceph cp "$ROOT/tests/cephfs/rook-real-metadata-r196.sh" \
    mb-ci-cephfs-client:/tmp/metadata-acceptance.sh
  kubectl -n rook-ceph exec mb-ci-cephfs-client -- bash /tmp/metadata-acceptance.sh
fi
echo 'PASS: real 3 OSD CephFS MDS, actual client mounts, Rust encrypted full and ciphertext output'
