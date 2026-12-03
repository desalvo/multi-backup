#!/usr/bin/env bash
# Real native snapshot send, independent native receive in disposable filesystems.
set -eEuo pipefail
trap 'echo "Snapshot lab failed at line $LINENO" >&2' ERR
umask 077
KIND="$1"
CLI="$(realpath rust/target/debug/multi-backup-native)"
W=$(mktemp -d)
POOL="mbci-$RANDOM-$$"
LOOP="";DST_LOOP=""
cleanup(){
 if [ "$KIND" = zfs ];then
  # Only the randomly named pool created by this fixture.
  if [ -e "$W/pool-created" ];then zpool destroy "$POOL";fi
 else
  for M in "$W/receive" "$W/source";do if mountpoint -q "$M";then umount "$M";fi;done
  if [ -n "$LOOP" ];then losetup -d "$LOOP";fi
  if [ -n "$DST_LOOP" ];then losetup -d "$DST_LOOP";fi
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
backup(){
 "$CLI" plugins snapshot-stream-backup --config "$1" --expected-bytes "$BYTES" --expected-sha256 "$2" \
 --recipient "$(age-keygen -y "$W/key")" --destination "$W/snapshot.age" --json
}
if backup "$W/wrong.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong snapshot identity';exit 1;fi
if [ "$KIND" = btrfs ] && backup "$W/writable.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL writable subvolume';exit 1;fi
if backup "$W/profile.json" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong SHA';exit 1;fi
test ! -e "$W/snapshot.age"
backup "$W/profile.json" "$SHA" > "$W/receipt.json"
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
 "$CLI" plugins snapshot-archive-upload --config "$1" --filename snapshot-full.age --archive "$W/snapshot.age" \
 --identity "$2" --expected-bytes "$CBYTES" --expected-sha256 "$CSHA" --confirm-target "$3" --json
}
if upload "$W/wrong-archive.json" "$W/key" "$CONFIRM" >/dev/null 2>&1;then echo 'FAIL wrong archive inode';exit 1;fi
if upload "$W/archive.json" "$W/wrong-age" "$CONFIRM" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
if upload "$W/archive.json" "$W/key" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "$ROOT/multi-backup-archives/snapshot-full.age"
upload "$W/archive.json" "$W/key" "$CONFIRM" > "$W/bout.json"
cmp "$W/snapshot.age" "$ROOT/multi-backup-archives/snapshot-full.age"
if upload "$W/archive.json" "$W/key" "$CONFIRM" >/dev/null 2>&1;then echo 'FAIL overwrite';exit 1;fi
recover(){
 "$CLI" plugins snapshot-archive-recover --config "$W/archive.json" --filename snapshot-full.age \
 --identity "$1" --expected-bytes "$CBYTES" --expected-sha256 "$CSHA" --destination "$W/recovered.age" --json
}
if recover "$W/wrong-age" >/dev/null 2>&1;then echo 'FAIL wrong recovery identity';exit 1;fi
test ! -e "$W/recovered.age"
recover "$W/key" > "$W/rin.json"
cmp "$W/snapshot.age" "$W/recovered.age"
age -d -i "$W/key" "$W/recovered.age" | cmp "$W/reference.stream" -
if recover "$W/key" >/dev/null 2>&1;then echo 'FAIL overwrite R-In';exit 1;fi
echo "PASS genuine $KIND pinned native archive B-Out/R-In, independent content readback and age authentication"
