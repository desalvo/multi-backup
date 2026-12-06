#!/usr/bin/env bash
# Existing disposable SAN fixture only; no raw block write, allocation or login.
set -Eeuo pipefail
umask 077
test "${RUNNER_ENVIRONMENT:-}" = github-hosted && test "${GITHUB_ACTIONS:-}" = true && test "$(id -u)" = 0
ID="$1"; PROFILE="$2"; RAW="$3"; ARCH="$4"; MOUNT="$5"; SRC="$6"
case "$ID" in iscsi|nvmeof|lvm) ;; *) exit 2;; esac
for f in "$PROFILE" "$RAW" "$ARCH";do test -f "$f" && test ! -L "$f";done
mountpoint -q "$MOUNT"; test -d "$SRC"
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
W=$(mktemp -d /var/tmp/mb-signed-san.XXXXXXXX)
trap 'rm -rf -- "$W"' EXIT
chmod 700 "$W";mkdir -m 700 "$W/store" "$W/runtime" "$W/source"
install -m 600 "$PROFILE" "$W/snapshot.json"
install -m 600 "$ARCH" "$W/archive.json"
test "$(jq -er .mountpoint "$W/archive.json")" = "$MOUNT"
# Copy only a disposable regular fixture file; no imported symlinks.
test -f "$SRC/message.txt" && test ! -L "$SRC/message.txt"
install -m 600 "$SRC/message.txt" "$W/source/message.txt"
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
"$CLI" storage init --root "$W/store" --recipient "$RECIPIENT" --chunk-mib 1 >/dev/null
MB_TASK_ID="$ID"; MB_TASK_ROOT="$W/runtime"
source scripts/ci/signed-task-fixture.sh
mb_sign_fixture "$ID" "rust/target/release/libmulti_backup_plugin_$ID.so" "$MB_TASK_ROOT"
import(){
 jq -n --arg p "$1" --arg s "$W/store" --arg k "$W/key" '{profile:$p,root:$s,identity:$k,label:"genuine signed SAN snapshot",max_transfer_bps:10485760}'
}
jq '.sha256=("0"*64)' "$W/snapshot.json" > "$W/bad.json"
if mb_task b-in "$(import "$W/bad.json")" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
if mb_task b-in "$(import "$W/snapshot.json" | jq '.max_transfer_bps=0')" >/dev/null 2>&1;then echo "FAIL zero SAN transfer rate";exit 1;fi
mb_task b-in "$(import "$W/snapshot.json")" > "$W/b-in.json"
jq -e --arg p "$ID" '.plugin==$p and .verified and .encrypted and .direction=="b-in"' "$W/b-in.json"
B=$(jq -er '.id|select(length==64)' "$W/b-in.json")
"$CLI" storage verify-chain --root "$W/store" --identity "$W/key" --id "$B" >/dev/null
restore(){
 jq -n --arg s "$W/store" --arg k "$1" --arg i "$B" --arg d "$W/image" --arg c "$2" '{root:$s,identity:$k,id:$i,destination:$d,confirm:$c}'
}
CONF="NEW-BLOCK-IMAGE:$ID:$W/image"
if mb_task r-out "$(restore "$W/wrong" "$CONF")" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if mb_task r-out "$(restore "$W/key" WRONG)" >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
mb_task r-out "$(restore "$W/key" "$CONF")" > "$W/r-out.json"
jq -e '.verified and .create_only and .offline_image_only and (.block_device_written|not)' "$W/r-out.json"
ACTUAL=$(find "$W/image" -type f -name '*.raw' -print -quit);test -n "$ACTUAL";cmp "$RAW" "$ACTUAL"
if mb_task r-out "$(restore "$W/key" "$CONF")" >/dev/null 2>&1;then echo 'FAIL duplicate image';exit 1;fi
NAME="signed-$ID.tar.gz.age"
export_task(){
 jq -n --arg p "$W/archive.json" --arg s "$W/source" --arg k "$W/key" --arg r "$RECIPIENT" --arg n "$NAME" --arg c "$1" '{profile:$p,source:$s,identity:$k,recipient:$r,filename:$n,confirm:$c,max_transfer_bps:10485760}'
}
CONF="NEW-BLOCK-ARCHIVE:$ID:$MOUNT/$NAME"
if mb_task b-out "$(export_task WRONG)" >/dev/null 2>&1;then echo 'FAIL archive confirmation';exit 1;fi
mb_task b-out "$(export_task "$CONF")" > "$W/b-out.json"
jq -e '.encrypted and .verified and .create_only' "$W/b-out.json"
if mb_task b-out "$(export_task "$CONF")" >/dev/null 2>&1;then echo 'FAIL duplicate archive';exit 1;fi
recover(){
 jq -n --arg p "$W/archive.json" --arg k "$1" --arg d "$W/recovery" --arg n "$NAME" --arg c "NEW-BLOCK-RECOVERY:$ID:$W/recovery" '{profile:$p,identity:$k,filename:$n,destination:$d,confirm:$c,max_transfer_bps:10485760}'
}
if mb_task r-in "$(recover "$W/wrong")" >/dev/null 2>&1;then echo 'FAIL archive wrong key';exit 1;fi
mb_task r-in "$(recover "$W/key")" > "$W/r-in.json"
jq -e '.verified and .create_only' "$W/r-in.json"
cmp "$W/source/message.txt" "$W/recovery/multi-backup/block-volume/message.txt"
if mb_task r-in "$(recover "$W/key")" >/dev/null 2>&1;then echo 'FAIL duplicate recovery';exit 1;fi
echo "PASS genuine $ID signed four-role acceptance; independently verified snapshot and archive bytes, no raw device write by signed tasks"
