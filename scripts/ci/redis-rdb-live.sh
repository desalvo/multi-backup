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
MB_TASK_ID=redis
mb_sign_fixture redis rust/target/release/libmulti_backup_plugin_redis.so "$W" '["b-in","r-out"]'
mkdir -m 700 "$W/live" "$W/recovery"
openssl rand -hex 32 | tr -d '\n' > "$W/password"
# Use a private config instead of process arguments for the password.
cat > "$W/source.conf" <<EOF
port 0
unixsocket $W/live/redis.sock
unixsocketperm 700
dir $W/live
dbfilename dump.rdb
save ""
appendonly no
requirepass $(cat "$W/password")
EOF
redis-server "$W/source.conf" > "$W/source.log" 2>&1 & P=$!
rcli(){ REDISCLI_AUTH="$(cat "$W/password")" redis-cli -s "$W/live/redis.sock" "$@"; }
for i in $(seq 1 100);do if test "$(rcli ping 2>/dev/null||true)" = PONG;then break;fi;sleep .1;done
test "$(rcli ping)" = PONG
test "$(rcli MSET alpha one beta two)" = OK
test "$(rcli RPUSH numbers 1 2 3)" = 3
test "$(rcli HSET sample field value)" = 1
DEV=$(stat -c %d "$W/live/redis.sock");INO=$(stat -c %i "$W/live/redis.sock")
jq -n --arg ram "$W/ram" --arg socket "$W/live/redis.sock" --argjson dev "$DEV" --argjson ino "$INO" --arg password "$W/password" '{ram_stage:$ram,socket:$socket,socket_dev:$dev,socket_ino:$ino,password_file:$password}' > "$W/source.json"
jq '.socket_ino+=1' "$W/source.json" > "$W/wrong.json"
jq --arg root "$W" '.ram_stage=$root' "$W/source.json" > "$W/unsafe.json"
DEST="$W/recovery/dump.rdb"
jq -n --arg ram "$W/ram" --arg destination "$DEST" '{ram_stage:$ram,destination:$destination}' > "$W/restore.json"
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
CONF="NEW-REDIS-RDB:$DEST"
if restore "$W/wrong.age-id" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
if restore "$W/key.age-id" "$(printf '%064d' 0)" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong SHA';exit 1;fi
if restore "$W/key.age-id" "$SHA" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "$DEST"
restore "$W/key.age-id" "$SHA" "$CONF" mb_server_task > "$W/rout.json"
jq -e '.age_authenticated and .create_only' "$W/rout.json"
if restore "$W/key.age-id" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL overwrite restore';exit 1;fi
if mb_task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unauthorized role';exit 1;fi
test -z "$(find "$W/ram" -mindepth 1 -print -quit)"
test "$(sha256sum "$DEST"|cut -d' ' -f1)" = "$SHA"
# A second genuine Redis process starts from the restored file, independently
# of the source and the adapter's own checker.
cat > "$W/restore.conf" <<EOF
port 0
unixsocket $W/recovery/redis.sock
unixsocketperm 700
dir $W/recovery
dbfilename dump.rdb
save ""
appendonly no
requirepass $(cat "$W/password")
EOF
redis-server "$W/restore.conf" > "$W/restore.log" 2>&1 & Q=$!
qcli(){ REDISCLI_AUTH="$(cat "$W/password")" redis-cli -s "$W/recovery/redis.sock" "$@"; }
for i in $(seq 1 100);do if test "$(qcli ping 2>/dev/null||true)" = PONG;then break;fi;sleep .1;done
test "$(qcli GET alpha)" = one
test "$(qcli GET beta)" = two
test "$(qcli LLEN numbers)" = 3
test "$(qcli HGET sample field)" = value
test "$(qcli DBSIZE)" = 4
echo 'PASS genuine signed Redis RDB snapshot and independent Redis startup; not AOF, cluster or Valkey certification'
