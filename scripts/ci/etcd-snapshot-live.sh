#!/usr/bin/env bash
# Isolated genuine database service, only disposable lab paths.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
P=""; Q=""
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 for pid in "$P" "$Q";do if test -n "$pid";then kill "$pid" 2>/dev/null||true;wait "$pid" 2>/dev/null||true;fi;done
 if mountpoint -q "$W/ram";then umount "$W/ram";fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram"
mount -t ramfs -o nodev,nosuid,noexec ramfs "$W/ram"
chmod 700 "$W/ram"
CLI="$(realpath rust/target/debug/multi-backup-native)"
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-task-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
age-keygen -o "$W/key.age-id" >/dev/null 2>&1
age-keygen -o "$W/wrong.age-id" >/dev/null 2>&1
MB_TASK_ID=etcd
mb_sign_fixture etcd rust/target/release/libmulti_backup_plugin_etcd.so "$W" '["b-in","r-out"]'
# One lab-only CA and mutual TLS certs. No real credentials.
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj '/CN=MB isolated CA' -addext 'basicConstraints=critical,CA:TRUE' -keyout "$W/ca.key" -out "$W/ca.pem" >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj '/CN=mb-etcd' -keyout "$W/tls.key" -out "$W/tls.csr" >/dev/null 2>&1
printf '%s\n' 'basicConstraints=CA:FALSE' 'keyUsage=digitalSignature,keyEncipherment' 'extendedKeyUsage=serverAuth,clientAuth' 'subjectAltName=IP:127.0.0.1' > "$W/tls.ext"
openssl x509 -req -in "$W/tls.csr" -CA "$W/ca.pem" -CAkey "$W/ca.key" -CAcreateserial -days 1 -extfile "$W/tls.ext" -out "$W/tls.pem" >/dev/null 2>&1
chmod 600 "$W/"*.pem "$W/"*.key
EP=https://127.0.0.1:24979; PEER=https://127.0.0.1:24980
tls=(--cert-file "$W/tls.pem" --key-file "$W/tls.key" --trusted-ca-file "$W/ca.pem" --client-cert-auth --peer-cert-file "$W/tls.pem" --peer-key-file "$W/tls.key" --peer-trusted-ca-file "$W/ca.pem" --peer-client-cert-auth)
etcd --name source --data-dir "$W/live" --listen-client-urls "$EP" --advertise-client-urls "$EP" --listen-peer-urls "$PEER" --initial-advertise-peer-urls "$PEER" --initial-cluster "source=$PEER" --initial-cluster-token mb-lab-source "${tls[@]}" > "$W/source.log" 2>&1 & P=$!
ectl(){ ETCDCTL_API=3 etcdctl --endpoints="$EP" --cacert="$W/ca.pem" --cert="$W/tls.pem" --key="$W/tls.key" --dial-timeout=2s --command-timeout=5s "$@"; }
for i in $(seq 1 60);do if ectl endpoint health >/dev/null 2>&1;then break;fi;sleep .5;done
ectl endpoint health >/dev/null
ectl put alpha one >/dev/null
ectl put beta two >/dev/null
ectl --write-out=json endpoint status > "$W/status.json"
# Preserve the exact unsigned 64-bit cluster ID (jq floats would round it).
python3 - "$W" "$EP" <<'PY'
import json,pathlib,sys
w=pathlib.Path(sys.argv[1]);status=json.loads((w/"status.json").read_text())
cid=status[0]["Status"]["header"]["cluster_id"]
p=dict(ram_stage=str(w/"ram"),endpoint=sys.argv[2],cluster_id=cid,ca=str(w/"ca.pem"),cert=str(w/"tls.pem"),key=str(w/"tls.key"))
(w/"source.json").write_text(json.dumps(p))
(w/"wrong.json").write_text(json.dumps(dict(p,cluster_id=cid^1)))
(w/"unsafe.json").write_text(json.dumps(dict(p,ram_stage=str(w))))
PY
DEST="$W/restored"
QEP=https://127.0.0.1:24981; QPEER=https://127.0.0.1:24982
jq -n --arg ram "$W/ram" --arg destination "$DEST" --arg peer "$QPEER" '{ram_stage:$ram,destination:$destination,name:"recovered",peer_url:$peer,cluster_token:"mb-lab-recovered"}' > "$W/restore.json"
backup(){
 local runner="${2:-mb_task}" archive="${3:-$W/snapshot.age}"
 "$runner" b-in "$(jq -n --arg profile "$1" --arg recipient "$(age-keygen -y "$W/key.age-id")" --arg destination "$archive" '{profile:$profile,recipient:$recipient,destination:$destination}')"
}
if backup "$W/unsafe.json" >/dev/null 2>&1;then echo 'FAIL unsafe staging';exit 1;fi
if backup "$W/wrong.json" >/dev/null 2>&1;then echo 'FAIL invalid source identity';exit 1;fi
test ! -e "$W/snapshot.age"
mb_server_start
backup "$W/source.json" mb_server_task > "$W/bin.json"
if backup "$W/source.json" >/dev/null 2>&1;then echo 'FAIL overwrite backup';exit 1;fi
BYTES=$(jq -er .bytes "$W/bin.json");SHA=$(jq -er .sha256 "$W/bin.json")
restore(){
 local runner="${4:-mb_task}"
 "$runner" r-out "$(jq -n --arg profile "$W/restore.json" --arg archive "$W/snapshot.age" --arg identity "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg confirm "$3" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
CONF="NEW-ETCD-DIR:$DEST"
if restore "$W/wrong.age-id" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
if restore "$W/key.age-id" "$(printf '%064d' 0)" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong SHA';exit 1;fi
if restore "$W/key.age-id" "$SHA" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "$DEST"
restore "$W/key.age-id" "$SHA" "$CONF" mb_server_task > "$W/rout.json"
jq -e '.age_authenticated and .create_only' "$W/rout.json"
if restore "$W/key.age-id" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL overwrite restore';exit 1;fi
if mb_task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unauthorized role';exit 1;fi
test -z "$(find "$W/ram" -mindepth 1 -print -quit)"
# Independently start the restored member as an isolated, new cluster.
etcd --name recovered --data-dir "$DEST" --listen-client-urls "$QEP" --advertise-client-urls "$QEP" --listen-peer-urls "$QPEER" --initial-advertise-peer-urls "$QPEER" --initial-cluster "recovered=$QPEER" --initial-cluster-token mb-lab-recovered "${tls[@]}" > "$W/restore.log" 2>&1 & Q=$!
qctl(){ ETCDCTL_API=3 etcdctl --endpoints="$QEP" --cacert="$W/ca.pem" --cert="$W/tls.pem" --key="$W/tls.key" --dial-timeout=2s --command-timeout=5s "$@"; }
for i in $(seq 1 60);do if qctl endpoint health >/dev/null 2>&1;then break;fi;sleep .5;done
test "$(qctl get alpha --print-value-only)" = one
test "$(qctl get beta --print-value-only)" = two
qctl --write-out=json endpoint status > "$W/restored-status.json"
python3 - "$W" <<'PY'
import json,pathlib,sys
w=pathlib.Path(sys.argv[1])
def cluster(name):return json.loads((w/name).read_text())[0]["Status"]["header"]["cluster_id"]
assert cluster("status.json")!=cluster("restored-status.json")
PY
echo 'PASS genuine signed etcd mTLS snapshot and new isolated member restore; not multi-member or Kubernetes recovery certification'
