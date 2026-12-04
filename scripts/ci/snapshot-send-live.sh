#!/usr/bin/env bash
# Real native snapshot send, independent native receive in disposable filesystems.
set -eEuo pipefail
trap 'echo "Snapshot lab failed at line $LINENO" >&2' ERR
umask 077
KIND="$1"
CLI="$(realpath rust/target/debug/multi-backup-native)"
W=$(mktemp -d)
POOL="mbci-$RANDOM-$$"
LOOP="";DST_LOOP="";NATIVE_LOOP=""
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if [ "$KIND" = zfs ];then
  # Only the randomly named pool created by this fixture.
  if [ -e "$W/pool-created" ];then zpool destroy "$POOL";fi
 else
  for M in "$W/native-receive" "$W/receive" "$W/source";do if mountpoint -q "$M";then umount "$M";fi;done
  if [ -n "$LOOP" ];then losetup -d "$LOOP";fi
  if [ -n "$DST_LOOP" ];then losetup -d "$DST_LOOP";fi
  if [ -n "$NATIVE_LOOP" ];then losetup -d "$NATIVE_LOOP";fi
 fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir "$W/source" "$W/receive"
age-keygen -o "$W/key" >/dev/null 2>&1
if [ "$KIND" = btrfs ];then
 truncate -s 512M "$W/src.img";truncate -s 512M "$W/dst.img"
 LOOP=$(losetup --find --show "$W/src.img");DST_LOOP=$(losetup --find --show "$W/dst.img")
 [[ "$LOOP" =~ ^/dev/loop[0-9]+$ && "$DST_LOOP" =~ ^/dev/loop[0-9]+$ && "$LOOP" != "$DST_LOOP" ]]
 mkfs.btrfs -q -f "$LOOP";mkfs.btrfs -q -f "$DST_LOOP"
 mount -o nodev,nosuid,noexec "$LOOP" "$W/source"
 mount -o nodev,nosuid,noexec "$DST_LOOP" "$W/receive"
 btrfs subvolume create "$W/source/live"
 dd if=/dev/urandom of="$W/source/live/data.bin" bs=1M count=3 status=none
 mkdir "$W/source/live/nested"
 echo 'metadata fixture' > "$W/source/live/nested/text"
 chmod 0640 "$W/source/live/nested/text"
 ln "$W/source/live/nested/text" "$W/source/live/hardlink"
 btrfs subvolume snapshot -r "$W/source/live" "$W/source/snap"
 FSUUID=$(blkid -p -s UUID -o value "$LOOP")
 UUID=$(btrfs subvolume show "$W/source/snap" | awk '$1=="UUID:"{print $2}')
 ID=$(btrfs subvolume show "$W/source/snap" | awk '$1=="Subvolume"&&$2=="ID:"{print $3}')
 jq -n --arg snapshot "$W/source/snap" --arg filesystem_uuid "$FSUUID" --arg subvolume_uuid "$UUID" --argjson subvolume_id "$ID" \
 '{provider:"btrfs",snapshot:$snapshot,filesystem_uuid:$filesystem_uuid,subvolume_uuid:$subvolume_uuid,subvolume_id:$subvolume_id}' > "$W/profile.json"
 jq '.subvolume_id+=1' "$W/profile.json" > "$W/wrong.json"
 jq --arg path "$W/source/live" '.snapshot=$path' "$W/profile.json" > "$W/writable.json"
 btrfs send --proto 1 "$W/source/snap" > "$W/reference.stream"
else
 [ "$KIND" = zfs ]
 modprobe zfs
 truncate -s 1G "$W/pool.img"
 zpool create -o cachefile=none -O mountpoint=none "$POOL" "$W/pool.img"
 touch "$W/pool-created"
 zfs create -o mountpoint="$W/source" -o exec=off -o setuid=off -o devices=off "$POOL/src"
 dd if=/dev/urandom of="$W/source/data.bin" bs=1M count=3 status=none
 mkdir "$W/source/nested";echo 'metadata fixture' > "$W/source/nested/text"
 chmod 0640 "$W/source/nested/text";ln "$W/source/nested/text" "$W/source/hardlink"
 zfs snapshot "$POOL/src@snap"
 PG=$(zpool get -H -o value guid "$POOL")
 SG=$(zfs get -H -p -o value guid "$POOL/src@snap")
 jq -n --arg snapshot "$POOL/src@snap" --arg pool_guid "$PG" --arg snapshot_guid "$SG" \
 '{provider:"zfs",snapshot:$snapshot,pool_guid:$pool_guid,snapshot_guid:$snapshot_guid}' > "$W/profile.json"
 jq '.snapshot_guid="1"' "$W/profile.json" > "$W/wrong.json"
 zfs send "$POOL/src@snap" > "$W/reference.stream"
fi
SHA=$(sha256sum "$W/reference.stream" | cut -d' ' -f1);BYTES=$(stat -c %s "$W/reference.stream")
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-media-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_ID="$KIND"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
mb_sign_fixture "$KIND" "rust/target/release/libmulti_backup_plugin_${KIND}.so" "$W"
POSITIVE_RUNNER=mb_task
if [ "${MB_HARDENED_TEST:-0}" = 1 ];then
 mb_server_start
 POSITIVE_RUNNER=mb_media_task
fi
backup(){
 "${MB_TASK_RUNNER:-mb_task}" b-in "$(jq -n --arg profile "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg recipient "$(age-keygen -y "$W/key")" --arg destination "$W/snapshot.age" '{profile:$profile,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')"
}
if backup "$W/wrong.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong snapshot identity';exit 1;fi
if [ "$KIND" = btrfs ] && backup "$W/writable.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL writable subvolume';exit 1;fi
if backup "$W/profile.json" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong SHA';exit 1;fi
test ! -e "$W/snapshot.age"
MB_TASK_RUNNER="$POSITIVE_RUNNER" backup "$W/profile.json" "$SHA" > "$W/receipt.json"
age -d -i "$W/key" "$W/snapshot.age" | cmp "$W/reference.stream" -
if backup "$W/profile.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL duplicate';exit 1;fi
if [ "$KIND" = btrfs ];then
 age -d -i "$W/key" "$W/snapshot.age" | btrfs receive "$W/receive"
 SOURCE="$W/source/snap";DEST="$W/receive/snap"
 test "$(btrfs property get -ts "$DEST" ro)" = ro=true
else
 age -d -i "$W/key" "$W/snapshot.age" | zfs receive -u -o mountpoint="$W/receive" -o readonly=on "$POOL/received"
 test "$(zfs get -H -p -o value guid "$POOL/received@snap")" = "$SG"
 zfs mount "$POOL/received"
 SOURCE="$W/source";DEST="$W/receive"
fi
cmp "$SOURCE/data.bin" "$DEST/data.bin"
cmp "$SOURCE/nested/text" "$DEST/nested/text"
test "$(stat -c %a "$DEST/nested/text")" = 640
test "$(stat -c %i "$DEST/nested/text")" = "$(stat -c %i "$DEST/hardlink")"
echo "PASS genuine $KIND full native snapshot B-In age stream and independent native receive content/mode/hardlink verification; no plugin R-Out claim"

# Native filesystem repository, separate from the source snapshot.
if [ "$KIND" = zfs ];then
 ROOT="$W/archive-root"
 zfs create -o mountpoint="$ROOT" -o exec=off -o setuid=off -o devices=off "$POOL/archive"
 DG=$(zfs get -H -p -o value guid "$POOL/archive")
 IDENT="$PG:$DG"
else
 ROOT="$W/receive/archive"
 btrfs subvolume create "$ROOT"
 DU=$(btrfs subvolume show "$ROOT"|awk '$1=="UUID:"{print $2}')
 DI=$(btrfs subvolume show "$ROOT"|awk '$1=="Subvolume"&&$2=="ID:"{print $3}')
 DF=$(blkid -p -s UUID -o value "$DST_LOOP")
 IDENT="$DF:$DU"
fi
mkdir -m 700 "$ROOT/multi-backup-archives"
DEV=$(stat -c %d "$ROOT/multi-backup-archives");INO=$(stat -c %i "$ROOT/multi-backup-archives")
if [ "$KIND" = zfs ];then
 jq -n --arg dataset "$POOL/archive" --arg pool_guid "$PG" --arg dataset_guid "$DG" --arg root "$ROOT" \
 --argjson archive_dev "$DEV" --argjson archive_ino "$INO" \
 '{provider:"zfs",dataset:$dataset,pool_guid:$pool_guid,dataset_guid:$dataset_guid,root:$root,archive_dev:$archive_dev,archive_ino:$archive_ino}' > "$W/archive.json"
else
 jq -n --arg root "$ROOT" --arg filesystem_uuid "$DF" --arg subvolume_uuid "$DU" --argjson subvolume_id "$DI" \
 --argjson archive_dev "$DEV" --argjson archive_ino "$INO" \
 '{provider:"btrfs",root:$root,filesystem_uuid:$filesystem_uuid,subvolume_uuid:$subvolume_uuid,subvolume_id:$subvolume_id,archive_dev:$archive_dev,archive_ino:$archive_ino}' > "$W/archive.json"
fi
jq '.archive_ino+=1' "$W/archive.json" > "$W/wrong-archive.json"
age-keygen -o "$W/wrong-age" >/dev/null 2>&1
CSHA=$(sha256sum "$W/snapshot.age"|cut -d' ' -f1);CBYTES=$(stat -c %s "$W/snapshot.age")
CONFIRM="NEW-SNAPSHOT-ARCHIVE:$KIND:$IDENT:$DEV:$INO:snapshot-full.age"
upload(){
 "${MB_TASK_RUNNER:-mb_task}" b-out "$(jq -n --arg profile "$1" --arg archive "$W/snapshot.age" --arg identity "$2" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg confirm "$3" '{profile:$profile,filename:"snapshot-full.age",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
if upload "$W/wrong-archive.json" "$W/key" "$CONFIRM" >/dev/null 2>&1;then echo 'FAIL wrong archive inode';exit 1;fi
if upload "$W/archive.json" "$W/wrong-age" "$CONFIRM" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
if upload "$W/archive.json" "$W/key" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "$ROOT/multi-backup-archives/snapshot-full.age"
MB_TASK_RUNNER="$POSITIVE_RUNNER" upload "$W/archive.json" "$W/key" "$CONFIRM" > "$W/bout.json"
cmp "$W/snapshot.age" "$ROOT/multi-backup-archives/snapshot-full.age"
if upload "$W/archive.json" "$W/key" "$CONFIRM" >/dev/null 2>&1;then echo 'FAIL overwrite';exit 1;fi
recover(){
 "${MB_TASK_RUNNER:-mb_task}" r-in "$(jq -n --arg profile "$W/archive.json" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$1" --arg destination "$W/recovered.age" '{profile:$profile,filename:"snapshot-full.age",bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')"
}
if recover "$W/wrong-age" >/dev/null 2>&1;then echo 'FAIL wrong recovery identity';exit 1;fi
test ! -e "$W/recovered.age"
MB_TASK_RUNNER="$POSITIVE_RUNNER" recover "$W/key" > "$W/rin.json"
cmp "$W/snapshot.age" "$W/recovered.age"
age -d -i "$W/key" "$W/recovered.age" | cmp "$W/reference.stream" -
if recover "$W/key" >/dev/null 2>&1;then echo 'FAIL overwrite R-In';exit 1;fi
echo "PASS genuine $KIND pinned native archive B-Out/R-In, independent content readback and age authentication"

# Plugin R-Out now consumes the actual recovered B-Out/R-In ciphertext.
if [ "$KIND" = zfs ];then
 PARENT="$POOL/restore-parent";TARGET="$PARENT/restored-full"
 zfs create -o mountpoint=none -o canmount=off "$PARENT"
 PARGUID=$(zfs get -H -p -o value guid "$PARENT")
 jq -n --arg pool_guid "$PG" --arg parent "$PARENT" --arg parent_guid "$PARGUID" --arg dataset "$TARGET" \
 --arg source_snapshot "$POOL/src@snap" --arg snapshot_guid "$SG" \
 '{provider:"zfs",pool_guid:$pool_guid,parent:$parent,parent_guid:$parent_guid,dataset:$dataset,source_snapshot:$source_snapshot,snapshot_guid:$snapshot_guid}' > "$W/target.json"
 RCONF="NEW-ZFS-RECEIVE:$PG:$PARGUID:$TARGET:$SG"
else
 mkdir "$W/native-receive"
 truncate -s 512M "$W/native.img"
 NATIVE_LOOP=$(losetup --find --show "$W/native.img")
 [[ "$NATIVE_LOOP" =~ ^/dev/loop[0-9]+$ && "$NATIVE_LOOP" != "$LOOP" && "$NATIVE_LOOP" != "$DST_LOOP" ]]
 mkfs.btrfs -q -f "$NATIVE_LOOP"
 mount -o nodev,nosuid,noexec "$NATIVE_LOOP" "$W/native-receive"
 chmod 0700 "$W/native-receive"
 NF=$(blkid -p -s UUID -o value "$NATIVE_LOOP")
 jq -n --arg mount "$W/native-receive" --arg filesystem_uuid "$NF" --arg source_uuid "$UUID" \
 '{provider:"btrfs",mount:$mount,filesystem_uuid:$filesystem_uuid,source_subvolume:"snap",source_uuid:$source_uuid}' > "$W/target.json"
 RCONF="NEW-BTRFS-RECEIVE:$NF:snap:$UUID"
fi
restore(){
 "${MB_TASK_RUNNER:-mb_task}" r-out "$(jq -n --arg profile "$W/target.json" --arg archive "$W/recovered.age" --arg identity "$1" --argjson bytes "$BYTES" --arg sha "$2" --argjson cbytes "$CBYTES" --arg csha "$CSHA" --arg confirm "$3" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,ciphertext_bytes:$cbytes,ciphertext_sha256:$csha,confirm:$confirm}')"
}
if restore "$W/wrong-age" "$SHA" "$RCONF" >/dev/null 2>&1;then echo 'FAIL wrong key native R-Out';exit 1;fi
if restore "$W/key" "$(printf '%064d' 0)" "$RCONF" >/dev/null 2>&1;then echo 'FAIL wrong digest native R-Out';exit 1;fi
if restore "$W/key" "$SHA" WRONG >/dev/null 2>&1;then echo 'FAIL wrong target confirmation';exit 1;fi
if [ "$KIND" = zfs ];then
 if zfs list -H "$TARGET" >/dev/null 2>&1;then echo 'FAIL destination created before authentication';exit 1;fi
else
 test -z "$(find "$W/native-receive" -mindepth 1 -print -quit)"
fi
MB_TASK_RUNNER="$POSITIVE_RUNNER" restore "$W/key" "$SHA" "$RCONF" > "$W/rout.json"
jq -e '.native_full_receive and .create_only and .age_authenticated_before_receive and (.plaintext_spool|not)' "$W/rout.json"
if restore "$W/key" "$SHA" "$RCONF" >/dev/null 2>&1;then echo 'FAIL duplicate native restore';exit 1;fi
if [ "$KIND" = zfs ];then
 test "$(zfs get -H -o value mounted "$TARGET")" = no
 test "$(zfs get -H -o value readonly "$TARGET")" = on
 test "$(zfs get -H -p -o value guid "$TARGET@snap")" = "$SG"
 # Operator deliberately mounts only this newly received test dataset.
 mkdir "$W/native-receive"
 zfs set mountpoint="$W/native-receive" canmount=noauto "$TARGET"
 zfs mount "$TARGET"
 NEW="$W/native-receive"
else
 NEW="$W/native-receive/snap"
 test "$(btrfs property get -ts "$NEW" ro)" = ro=true
 test "$(btrfs subvolume show "$NEW"|awk '$1=="Received"&&$2=="UUID:"{print $3}')" = "$UUID"
fi
cmp "$SOURCE/data.bin" "$NEW/data.bin"
cmp "$SOURCE/nested/text" "$NEW/nested/text"
test "$(stat -c %a "$NEW/nested/text")" = 640
test "$(stat -c %i "$NEW/nested/text")" = "$(stat -c %i "$NEW/hardlink")"
echo "PASS genuine $KIND native plugin all four roles with trusted full receive, source GUID/UUID, independent content and duplicate refusal"

if [ "${MB_HARDENED_TEST:-0}" = 1 ];then mb_server_stop;fi
