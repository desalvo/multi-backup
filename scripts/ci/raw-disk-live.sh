#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
LOOP=""; RW=""; REC=""
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if mountpoint -q "$W/mount";then umount "$W/mount";fi
 for d in "$REC" "$LOOP" "$RW";do if test -n "$d";then losetup -d "$d"||true;fi;done
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/mount" "$W/tree"
printf '%s\n' 'multi-backup raw block fixture' > "$W/tree/proof.txt"
truncate -s 16M "$W/source.img"
mkfs.ext4 -q -F -d "$W/tree" "$W/source.img"
CLI="$(realpath rust/target/debug/multi-backup-native)"
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-task-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"; MB_TASK_ID=raw-disk
mb_sign_fixture raw-disk rust/target/release/libmulti_backup_plugin_raw_disk.so "$W" '["b-in","r-out"]'
age-keygen -o "$W/key.age-id" >/dev/null 2>&1
age-keygen -o "$W/wrong.age-id" >/dev/null 2>&1
SHA=$(sha256sum "$W/source.img"|cut -d' ' -f1); BYTES=$(stat -c %s "$W/source.img")
profile(){
 local dev="$1" path="$2" maj min
 read -r maj min < <(stat -c '%t %T' "$dev")
 jq -n --arg dev "$dev" --argjson maj "$((16#$maj))" --argjson min "$((16#$min))" --argjson bytes "$BYTES" --arg sha "$SHA" '{device:$dev,major:$maj,minor:$min,bytes:$bytes,sha256:$sha,offline_attested:true}' > "$path"
}
backup(){
 local runner="${2:-mb_task}"
 "$runner" b-in "$(jq -n --arg p "$1" --arg r "$(age-keygen -y "$W/key.age-id")" --arg d "$W/archive.age" '{profile:$p,recipient:$r,destination:$d}')"
}
RW=$(losetup --find --show "$W/source.img");profile "$RW" "$W/rw.json"
if backup "$W/rw.json" >/dev/null 2>&1;then echo 'FAIL writable block accepted';exit 1;fi
losetup -d "$RW";RW=""
LOOP=$(losetup --find --show --read-only "$W/source.img");profile "$LOOP" "$W/source.json"
jq '.minor += 1' "$W/source.json" > "$W/wrong-device.json"
jq '.sha256="0000000000000000000000000000000000000000000000000000000000000000"' "$W/source.json" > "$W/wrong-hash.json"
if backup "$W/wrong-device.json" >/dev/null 2>&1;then echo 'FAIL wrong block identity';exit 1;fi
if backup "$W/wrong-hash.json" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
mount -o ro,noload "$LOOP" "$W/mount"
if backup "$W/source.json" >/dev/null 2>&1;then echo 'FAIL mounted source accepted';exit 1;fi
umount "$W/mount"
test ! -e "$W/archive.age"
mb_server_start
backup "$W/source.json" mb_server_task > "$W/bin.json"
jq -e '.exclusive_read_only and .bytes>0' "$W/bin.json"
age -d -i "$W/key.age-id" "$W/archive.age" | cmp "$W/source.img" -
if backup "$W/source.json" >/dev/null 2>&1;then echo 'FAIL duplicate archive';exit 1;fi
jq -n --arg d "$W/recovered.img" '{destination:$d}' > "$W/restore.json"
restore(){
 local runner="${3:-mb_task}"
 "$runner" r-out "$(jq -n --arg p "$W/restore.json" --arg a "$W/archive.age" --arg i "$1" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "$2" '{profile:$p,archive:$a,identity:$i,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
CONF="NEW-RAW-IMAGE:$W/recovered.img"
if restore "$W/wrong.age-id" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if restore "$W/key.age-id" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "$W/recovered.img"
restore "$W/key.age-id" "$CONF" mb_server_task > "$W/rout.json"
jq -e '.age_authenticated and .create_only and .independent_readback and (.block_device_written|not)' "$W/rout.json"
cmp "$W/source.img" "$W/recovered.img"
REC=$(losetup --find --show --read-only "$W/recovered.img")
mount -o ro,noload "$REC" "$W/mount"
cmp "$W/tree/proof.txt" "$W/mount/proof.txt"
umount "$W/mount"
if restore "$W/key.age-id" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
if mb_task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unauthorized role';exit 1;fi
echo 'PASS signed offline raw block image and independent restored ext4 readback; not physical bare-metal qualification'
