#!/usr/bin/env bash
# Disposable image-backed ext4 lab, never select an existing physical disk.
set -eEuo pipefail
trap 'echo "Media lab failed at line $LINENO" >&2' ERR
umask 077
CLI="$(realpath rust/target/debug/multi-backup-native)"
W=$(mktemp -d)
M="$W/mount";LOOP=""
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if mountpoint -q "$M";then sudo umount "$M";fi
 if [ -n "$LOOP" ];then sudo losetup -d "$LOOP";fi
 if [ -d "$M" ];then sudo chmod 0700 "$M";sudo chown "$(id -u):$(id -g)" "$M";fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir "$M"
sudo chown root:root "$M";sudo chmod 0500 "$M"
truncate -s 128M "$W/disposable.img"
LOOP=$(sudo losetup --find --show "$W/disposable.img")
[[ "$LOOP" =~ ^/dev/loop[0-9]+$ ]]
sudo mkfs.ext4 -q -F "$LOOP"
sudo mount -o nodev,nosuid,noexec "$LOOP" "$M"
sudo chown "$(id -u):$(id -g)" "$M";chmod 0700 "$M"
UUID=$(blkid -p -s UUID -o value "$LOOP")
test -n "$UUID"
findmnt -n -M "$M" -o ID,TARGET,SOURCE,FSTYPE,UUID,MAJ:MIN,OPTIONS
jq -n --arg mount "$M" --arg fs_uuid "$UUID" --arg device "$LOOP" --arg loop_backing "$W/disposable.img" \
 '{mount:$mount,fs_uuid:$fs_uuid,device:$device,loop_backing:$loop_backing}' > "$W/media.json"
jq '.fs_uuid="wrong-uuid"' "$W/media.json" > "$W/wrong.json"
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
dd if=/dev/urandom of="$M/source.bin" bs=1M count=2 status=none
SHA=$(sha256sum "$M/source.bin" | cut -d' ' -f1);BYTES=$(stat -c %s "$M/source.bin")
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-media-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_ID=removable
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
mb_sign_fixture removable rust/target/release/libmulti_backup_plugin_removable.so "$W"
POSITIVE_RUNNER=mb_task
if [ "${MB_HARDENED_TEST:-0}" = 1 ];then
 mb_server_start
 POSITIVE_RUNNER=mb_media_task
fi
backup(){
 "${MB_TASK_RUNNER:-mb_task}" b-in "$(jq -n --arg profile "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg recipient "$(age-keygen -y "$W/key")" --arg destination "$W/source.age" '{profile:$profile,filename:"source.bin",bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')"
}
if backup "$W/wrong.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong UUID';exit 1;fi
if backup "$W/media.json" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong SHA';exit 1;fi
test ! -e "$W/source.age"
MB_TASK_RUNNER="$POSITIVE_RUNNER" backup "$W/media.json" "$SHA" > "$W/bin.json"
age -d -i "$W/key" "$W/source.age" | cmp "$M/source.bin" -
if backup "$W/media.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL duplicate B-In';exit 1;fi
CSHA=$(sha256sum "$W/source.age" | cut -d' ' -f1);CBYTES=$(stat -c %s "$W/source.age")
upload(){
 "${MB_TASK_RUNNER:-mb_task}" b-out "$(jq -n --arg profile "$W/media.json" --arg archive "$W/source.age" --arg identity "$1" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg confirm "NEW-MEDIA:$UUID:archive-test.age" '{profile:$profile,filename:"archive-test.age",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
if upload "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong archive key';exit 1;fi
MB_TASK_RUNNER="$POSITIVE_RUNNER" upload "$W/key" > "$W/bout.json"
cmp "$M/archive-test.age" "$W/source.age"
if upload "$W/key" >/dev/null 2>&1;then echo 'FAIL duplicate B-Out';exit 1;fi
recover(){
 "${MB_TASK_RUNNER:-mb_task}" r-in "$(jq -n --arg profile "$W/media.json" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$1" --arg destination "$W/recovered.age" '{profile:$profile,filename:"archive-test.age",bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')"
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong recovery identity';exit 1;fi
test ! -e "$W/recovered.age"
MB_TASK_RUNNER="$POSITIVE_RUNNER" recover "$W/key" > "$W/rin.json"
cmp "$W/source.age" "$W/recovered.age"
restore(){
 "${MB_TASK_RUNNER:-mb_task}" r-out "$(jq -n --arg profile "$W/media.json" --arg filename "$1" --arg archive "$W/recovered.age" --arg identity "$W/key" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "NEW-MEDIA:$UUID:$1" '{profile:$profile,filename:$filename,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
MB_TASK_RUNNER="$POSITIVE_RUNNER" restore restored-data.bin > "$W/rout.json"
cmp "$M/source.bin" "$M/restored-data.bin"
if restore restored-data.bin >/dev/null 2>&1;then echo 'FAIL duplicate R-Out';exit 1;fi
set +e
restore restored-race.bin > "$W/race1.json" 2>/dev/null & A=$!
restore restored-race.bin > "$W/race2.json" 2>/dev/null & B=$!
wait "$A";RA=$?;wait "$B";RB=$?
set -e
test "$(( (RA == 0) + (RB == 0) ))" = 1
cmp "$M/source.bin" "$M/restored-race.bin"
sudo umount "$M"
if restore restored-after-detach.bin >/dev/null 2>&1;then echo 'FAIL missing media accepted';exit 1;fi
sudo test ! -e "$M/restored-after-detach.bin"
sudo mount -o ro,nodev,nosuid,noexec "$LOOP" "$M"
cmp "$M/source.bin" "$M/restored-data.bin"
cmp "$M/archive-test.age" "$W/source.age"
if restore restored-readonly.bin >/dev/null 2>&1;then echo 'FAIL RO media accepted write';exit 1;fi
test ! -e "$M/restored-readonly.bin"
echo 'PASS genuine mounted ext4 loop-backed media all four roles, UUID/key/hash, create-only race, missing and RO rejection, independent remount readback; not USB or partition-management certification'

if [ "${MB_HARDENED_TEST:-0}" = 1 ];then mb_server_stop;fi
