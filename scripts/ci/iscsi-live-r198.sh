#!/usr/bin/env bash
# Disposable real Linux kernel target/initiator acceptance, not a fake block file.
set -Eeuo pipefail
umask 077
test "$RUNNER_ENVIRONMENT" = github-hosted
CLI=rust/target/debug/multi-backup-native
test -x "$CLI"
WORK=$(mktemp -d)
IQN=iqn.2026-11.example.invalid:mb-ci-lun
DEVLINK="/dev/disk/by-path/ip-127.0.0.1:3260-iscsi-$IQN-lun-1"
cleanup(){
 set +e
 if mountpoint -q "$WORK/mount";then sudo umount "$WORK/mount";fi
 sudo iscsiadm -m node -T "iqn.2026-11.example.invalid:mb-archive" -p 127.0.0.1:3260 --logout >/dev/null 2>&1 || :
 sudo tgtadm --lld iscsi --mode target --op delete --tid 10002 >/dev/null 2>&1 || :
 sudo iscsiadm -m node -T "$IQN" -p 127.0.0.1:3260 --logout >/dev/null 2>&1 || :
 sudo tgtadm --lld iscsi --mode target --op delete --tid 1 >/dev/null 2>&1 || :
 sudo iscsiadm -m node -T "iqn.2026-11.example.invalid:mb-new-lun" -p 127.0.0.1:3260 --logout >/dev/null 2>&1 || :
 sudo tgtadm --lld iscsi --mode target --op delete --tid 10001 >/dev/null 2>&1 || :
 sudo rm -rf -- "$WORK"
}
trap cleanup EXIT
sudo modprobe iscsi_tcp
sudo systemctl start tgt
sudo dd if=/dev/urandom of="$WORK/lun.img" bs=1M count=8 status=none
sudo tgtadm --lld iscsi --mode target --op new --tid 1 --targetname "$IQN"
sudo tgtadm --lld iscsi --mode logicalunit --op new --tid 1 --lun 1 -b "$WORK/lun.img"
sudo tgtadm --lld iscsi --mode target --op bind --tid 1 -I 127.0.0.1
sudo iscsiadm -m discovery -t sendtargets -p 127.0.0.1:3260
sudo iscsiadm -m node -T "$IQN" -p 127.0.0.1:3260 --login
sudo udevadm settle
for i in $(seq 1 35);do test -L "$DEVLINK" && break;sleep 1;done
test -L "$DEVLINK"
DEV=$(readlink -f "$DEVLINK")
test -b "$DEV"
sudo blockdev --setro "$DEV"
test "$(sudo blockdev --getro "$DEV")" = 1
SERIAL=$(sudo udevadm info --query=property --name "$DEV" | awk -F= '$1=="ID_SERIAL" {print $2; exit}')
test -n "$SERIAL"
HASH=$(sudo sha256sum "$WORK/lun.img" | awk '{print $1}')
SIZE=$(sudo blockdev --getsize64 "$DEV")
test "$SIZE" -eq 8388608
jq -n --arg device "$DEVLINK" --arg iqn "$IQN" --arg serial "$SERIAL" \
 --arg hash "$HASH" --argjson bytes "$SIZE" \
 '{device:$device,target_iqn:$iqn,lun:1,expected_serial:$serial,bytes:$bytes,sha256:$hash}' \
 >"$WORK/source.json"
chmod 0600 "$WORK/source.json"
age-keygen -o "$WORK/identity" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$WORK/identity")
"$CLI" storage init --root "$WORK/store" --recipient "$RECIPIENT"
# Privileged block-device commands must use credentials owned by their effective UID.
# Keep the owner check fail-closed: prove rejection before transferring this disposable fixture.
if sudo "$CLI" plugins iscsi-snapshot-backup --snapshot-json "$WORK/source.json" \
 --root "$WORK/store" --identity "$WORK/identity" --label wrong-owner >/dev/null 2>&1; then
 echo "FAIL: foreign-owned credential accepted" >&2; exit 1
fi
sudo chown root:root "$WORK/source.json" "$WORK/identity"
sudo chmod 0600 "$WORK/source.json" "$WORK/identity"
sudo chown -R root:root "$WORK/store"
test "$(sudo stat -c '%u:%a' "$WORK/source.json")" = 0:600
test "$(sudo stat -c '%u:%a' "$WORK/identity")" = 0:600
sudo "$CLI" plugins iscsi-snapshot-backup --snapshot-json "$WORK/source.json" \
 --root "$WORK/store" --identity "$WORK/identity" --label real-iscsi-ro \
 --json >"$WORK/backup.json"
jq -e '.provider=="iscsi" and .encrypted==true and .verified==true and .bytes==8388608' "$WORK/backup.json"
SNAP=$(jq -er .backup_id "$WORK/backup.json")
sudo "$CLI" storage verify-chain --root "$WORK/store" --identity "$WORK/identity" --id "$SNAP"
sudo "$CLI" plugins iscsi-restore-image --root "$WORK/store" --identity "$WORK/identity" \
 --id "$SNAP" --destination "$WORK/recovered" --json >"$WORK/restore.json"
jq -e '.create_only_local_image==true and .iscsi_lun_restore_certified==false' "$WORK/restore.json"
HEX=$(printf '%s' "$IQN" | xxd -p -c 1000)
sudo cmp "$WORK/lun.img" "$WORK/recovered/iscsi/$HEX/lun_1.raw"
if sudo "$CLI" plugins iscsi-restore-image --root "$WORK/store" \
 --identity "$WORK/identity" --id "$SNAP" --destination "$WORK/recovered" >/dev/null 2>&1;then
 echo "FAIL: overwrite accepted" >&2;exit 1
fi
sudo blockdev --setrw "$DEV"
if sudo "$CLI" plugins iscsi-snapshot-backup --snapshot-json "$WORK/source.json" \
 --root "$WORK/store" --identity "$WORK/identity" --label bad-writable >/dev/null 2>&1;then
 echo "FAIL: writable LUN accepted" >&2;exit 1
fi
sudo blockdev --setro "$DEV"
mkdir -p "$WORK/new-lun"
sudo "$CLI" plugins iscsi-restore-new-tgt --root "$WORK/store" \
 --identity "$WORK/identity" --id "$SNAP" --backing-dir "$WORK/new-lun" \
 --target-iqn "iqn.2026-11.example.invalid:mb-new-lun" --target-id 10001 \
 --json > "$WORK/new-lun.json"
jq -e '.created_new_lun==true and .verified_remote_block_readback==true and .bytes==8388608 and .remote_san_certified==false' "$WORK/new-lun.json"
test -b "$(readlink -f /dev/disk/by-path/ip-127.0.0.1:3260-iscsi-iqn.2026-11.example.invalid:mb-new-lun-lun-1)"
sudo cmp "$WORK/lun.img" "$WORK/new-lun/mb-new-lun-10001.img"
if sudo "$CLI" plugins iscsi-restore-new-tgt --root "$WORK/store" \
 --identity "$WORK/identity" --id "$SNAP" --backing-dir "$WORK/new-lun" \
 --target-iqn "iqn.2026-11.example.invalid:mb-new-lun" --target-id 10001 >/dev/null 2>&1;then
 echo 'FAIL: existing iSCSI target accepted duplicate restore' >&2;exit 1
fi
echo "PASS real NEW iSCSI LUN B-Out over kernel SCSI with independent SHA256 device readback"
echo "PASS real iSCSI target and kernel initiator, pinned read-only LUN and age backup, offline NEW-image restore, negative tests"

# Real dedicated writable archive LUN, separate from the source and raw restore.
ARCH_IQN=iqn.2026-11.example.invalid:mb-archive
ARCH_LINK="/dev/disk/by-path/ip-127.0.0.1:3260-iscsi-$ARCH_IQN-lun-1"
truncate -s 96M "$WORK/archive.img"
sudo tgtadm --lld iscsi --mode target --op new --tid 10002 --targetname "$ARCH_IQN"
sudo tgtadm --lld iscsi --mode logicalunit --op new --tid 10002 --lun 1 -b "$WORK/archive.img"
sudo tgtadm --lld iscsi --mode target --op bind --tid 10002 -I 127.0.0.1
sudo iscsiadm -m discovery -t sendtargets -p 127.0.0.1:3260
sudo iscsiadm -m node -T "$ARCH_IQN" -p 127.0.0.1:3260 --login
sudo udevadm settle
for i in $(seq 1 35);do test -L "$ARCH_LINK" && break;sleep 1;done
test -L "$ARCH_LINK"
ARCH_DEV=$(readlink -f "$ARCH_LINK")
test -b "$ARCH_DEV";test "$ARCH_DEV" != "$DEV"
test "$(sudo blockdev --getsize64 "$ARCH_DEV")" = 100663296
ARCH_SERIAL=$(sudo udevadm info --query=property --name "$ARCH_DEV" | awk -F= '$1=="ID_SERIAL" {print $2; exit}')
test -n "$ARCH_SERIAL";test "$ARCH_SERIAL" != "$SERIAL"
mkdir "$WORK/mount" "$WORK/archive-source"
printf 'iSCSI mounted ciphertext fixture\n' > "$WORK/archive-source/message.txt"
sudo mkfs.ext4 -q "$ARCH_DEV"
sudo mount "$ARCH_DEV" "$WORK/mount"
jq -n --arg mount "$WORK/mount" --arg dev "$ARCH_LINK" --arg iqn "$ARCH_IQN" --arg serial "$ARCH_SERIAL" '{mountpoint:$mount,device:{kind:"iscsi",device:{device:$dev,target_iqn:$iqn,lun:1,expected_serial:$serial,bytes:100663296}}}' > "$WORK/archive.json"
sudo chown root:root "$WORK/archive.json";sudo chmod 0600 "$WORK/archive.json"
sudo "$CLI" plugins iscsi-output-backup --config "$WORK/archive.json" --source "$WORK/archive-source" --filename fixture.tar.gz.age --recipient "$RECIPIENT" --identity "$WORK/identity" --max-transfer-bps 10485760 --json > "$WORK/archive-receipt.json"
jq -e '.provider=="iscsi" and .encrypted and .verified' "$WORK/archive-receipt.json"
sudo "$CLI" plugins iscsi-output-restore --config "$WORK/archive.json" --filename fixture.tar.gz.age --identity "$WORK/identity" --destination "$WORK/archive-recovered" --json
sudo cmp "$WORK/archive-source/message.txt" "$WORK/archive-recovered/multi-backup/block-volume/message.txt"
if sudo "$CLI" plugins iscsi-output-backup --config "$WORK/archive.json" --source "$WORK/archive-source" --filename fixture.tar.gz.age --recipient "$RECIPIENT" --identity "$WORK/identity";then echo 'FAIL duplicate archive';exit 1;fi
sudo jq '.device.device.expected_serial="wrong"' "$WORK/archive.json" > "$WORK/wrong-archive.json"
sudo chown root:root "$WORK/wrong-archive.json";sudo chmod 0600 "$WORK/wrong-archive.json"
if sudo "$CLI" plugins iscsi-output-restore --config "$WORK/wrong-archive.json" --filename fixture.tar.gz.age --identity "$WORK/identity" --destination "$WORK/wrong";then echo 'FAIL wrong serial';exit 1;fi
if test "${MB_SIGNED_SAN_LAB:-}" = 1;then
 sudo env RUNNER_ENVIRONMENT="$RUNNER_ENVIRONMENT" GITHUB_ACTIONS="$GITHUB_ACTIONS" bash scripts/ci/signed-san-live-roles.sh iscsi "$WORK/source.json" "$WORK/lun.img" "$WORK/archive.json" "$WORK/mount" "$WORK/archive-source"
fi
sudo umount "$WORK/mount"
if sudo "$CLI" plugins iscsi-output-backup --config "$WORK/archive.json" --source "$WORK/archive-source" --filename unmounted.tar.gz.age --recipient "$RECIPIENT" --identity "$WORK/identity";then echo 'FAIL unmounted fallback';exit 1;fi
test ! -e "$WORK/mount/unmounted.tar.gz.age"
echo 'PASS genuine iSCSI four-role acceptance with dedicated ext4 archive LUN, readback and negative checks'
