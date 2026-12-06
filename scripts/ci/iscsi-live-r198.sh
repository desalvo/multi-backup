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
# Signed B-In must reject foreign-owned credentials before any transfer.
test "${MB_SIGNED_SAN_LAB:-}" = 1
S="$WORK/signed-data"
sudo mkdir -m 700 "$S"
signed(){ sudo env RUNNER_ENVIRONMENT="$RUNNER_ENVIRONMENT" GITHUB_ACTIONS="$GITHUB_ACTIONS" bash scripts/ci/signed-san-image-roles.sh iscsi "$S" "$@"; }
signed install
if signed backup "$WORK/source.json" "$WORK/store" "$WORK/identity" wrong-owner >/dev/null 2>&1; then
 echo "FAIL: foreign-owned credential accepted" >&2; exit 1
fi
sudo chown root:root "$WORK/source.json" "$WORK/identity"
sudo chmod 0600 "$WORK/source.json" "$WORK/identity"
sudo chown -R root:root "$WORK/store"
test "$(sudo stat -c '%u:%a' "$WORK/source.json")" = 0:600
test "$(sudo stat -c '%u:%a' "$WORK/identity")" = 0:600
sudo install -m 600 "$WORK/source.json" "$S/source.json"
sudo install -m 600 "$WORK/identity" "$S/identity"
signed backup "$S/source.json" "$WORK/store" "$S/identity" real-iscsi-ro >"$WORK/backup.json"
jq -e '.plugin=="iscsi" and .direction=="b-in" and .encrypted and .verified and .bytes==8388608' "$WORK/backup.json"
SNAP=$(jq -er .id "$WORK/backup.json")
sudo "$CLI" storage verify-chain --root "$WORK/store" --identity "$WORK/identity" --id "$SNAP"
signed restore "$WORK/store" "$S/identity" "$SNAP" "$S/recovered" >"$WORK/restore.json"
jq -e '.create_only and .offline_image_only and (.block_device_written|not)' "$WORK/restore.json"
HEX=$(printf '%s' "$IQN" | xxd -p -c 1000)
sudo cmp "$WORK/lun.img" "$S/recovered/iscsi/$HEX/lun_1.raw"
if signed restore "$WORK/store" "$S/identity" "$SNAP" "$S/recovered" >/dev/null 2>&1;then
 echo "FAIL: overwrite accepted" >&2;exit 1
fi
sudo blockdev --setrw "$DEV"
if signed backup "$S/source.json" "$WORK/store" "$S/identity" bad-writable >/dev/null 2>&1;then
 echo "FAIL: writable LUN accepted" >&2;exit 1
fi
sudo blockdev --setro "$DEV"
sudo mkdir -m 700 "$S/new-lun"
NEW_IQN="iqn.2026-11.example.invalid:mb-new-lun"
CONFIRM="NEW-LOCAL-TGT:$NEW_IQN:10001:$S/new-lun"
if sudo "$CLI" plugins iscsi-restore-new-tgt --root "$WORK/store" --identity "$S/identity" --id "$SNAP" --backing-dir "$S/new-lun" --target-iqn "$NEW_IQN" --target-id 10001 >"$WORK/retired-tgt.log" 2>&1;then echo 'FAIL static TGT route active';exit 1;fi
grep -Fq 'Static iSCSI TGT recovery retired' "$WORK/retired-tgt.log"
sudo test ! -e "$S/new-lun/mb-new-lun-10001.img"
test ! -L "/dev/disk/by-path/ip-127.0.0.1:3260-iscsi-$NEW_IQN-lun-1"
jq -n --arg d "$S/new-lun" --arg q "$NEW_IQN" '{backing_dir:$d,target_iqn:$q,target_id:10001}' > "$WORK/new-target.json"
sudo install -m 600 "$WORK/new-target.json" "$S/new-target.json"
if signed raw "$WORK/store" "$S/identity" "$SNAP" "$S/new-target.json" "$CONFIRM" >/dev/null 2>&1;then echo 'FAIL raw without separate approval';exit 1;fi
test ! -L "/dev/disk/by-path/ip-127.0.0.1:3260-iscsi-$NEW_IQN-lun-1"
signed authorize-raw
if signed raw "$WORK/store" "$S/identity" "$SNAP" "$S/new-target.json" wrong >/dev/null 2>&1;then echo 'FAIL wrong raw confirmation';exit 1;fi
sudo test ! -e "$S/new-lun/mb-new-lun-10001.img"
signed raw "$WORK/store" "$S/identity" "$SNAP" "$S/new-target.json" "$CONFIRM" > "$WORK/new-lun-signed.json"
jq -e '.block_device_written and .verified and .receipt.created_new_lun and .receipt.verified_remote_block_readback and .receipt.bytes==8388608 and (.receipt.remote_san_certified|not)' "$WORK/new-lun-signed.json"
jq '.receipt' "$WORK/new-lun-signed.json" > "$WORK/new-lun.json"
test -b "$(readlink -f /dev/disk/by-path/ip-127.0.0.1:3260-iscsi-$NEW_IQN-lun-1)"
sudo cmp "$WORK/lun.img" "$S/new-lun/mb-new-lun-10001.img"
if signed raw "$WORK/store" "$S/identity" "$SNAP" "$S/new-target.json" "$CONFIRM" >/dev/null 2>&1;then
 echo 'FAIL existing signed iSCSI target accepted duplicate restore' >&2;exit 1
fi
sudo cmp "$WORK/lun.img" "$S/new-lun/mb-new-lun-10001.img"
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
test "${MB_SIGNED_SAN_LAB:-}" = 1 || { echo 'FAIL signed SAN lab required';exit 1; }
sudo env RUNNER_ENVIRONMENT="$RUNNER_ENVIRONMENT" GITHUB_ACTIONS="$GITHUB_ACTIONS" MB_SAN_UNMOUNT_AFTER=1 bash scripts/ci/signed-san-live-roles.sh iscsi "$WORK/source.json" "$WORK/lun.img" "$WORK/archive.json" "$WORK/mount" "$WORK/archive-source"
echo 'PASS genuine iSCSI four-role acceptance with dedicated ext4 archive LUN, readback and negative checks'
