#!/usr/bin/env bash
# Real isolated LVM2 + loop device + ext4 and age. Hosted ephemeral Linux only.
set -Eeuo pipefail
umask 077
test "${RUNNER_ENVIRONMENT:-}" = github-hosted
test "$(id -u)" = 0
test "${GITHUB_ACTIONS:-}" = true
CLI="$(realpath rust/target/debug/multi-backup-native)"
test -x "$CLI"
W="$(mktemp -d /var/tmp/mb-lvm-ci.XXXXXXXX)"
VG="mbci_$(openssl rand -hex 8)"
LOOP=""
cleanup(){
  set +e
  if mountpoint -q "$W/mount"; then umount "$W/mount"; fi
  if test -n "$LOOP"; then
    # Only the uniquely generated VG on this runner-owned loop image.
    vgremove -ff -y "$VG" >/dev/null 2>&1 || :
    pvremove -ff -y "$LOOP" >/dev/null 2>&1 || :
    losetup -d "$LOOP" || :
  fi
  rm -rf -- "$W"
}
trap cleanup EXIT
mkdir "$W/mount" "$W/source"
truncate -s 256M "$W/pv.img"
LOOP="$(losetup --find --show "$W/pv.img")"
test "$(losetup -n -O BACK-FILE "$LOOP")" = "$W/pv.img"
if vgs "$VG" >/dev/null 2>&1; then echo "Unexpected VG collision"; exit 1; fi
pvcreate --yes "$LOOP"
vgcreate "$VG" "$LOOP"
lvcreate -L 32M -n origin "$VG"
lvcreate -L 96M -n output "$VG"
dd if=/dev/urandom of="$W/expected.raw" bs=1M count=32 status=none
dd if="$W/expected.raw" of="/dev/$VG/origin" bs=1M conv=fsync status=none
lvcreate -s -L 32M -n frozen -pr "$VG/origin"
udevadm settle
test "$(blockdev --getro "/dev/$VG/frozen")" = 1
lvs -o lv_name,lv_attr,origin,segtype,vg_lock_type,lv_size "$VG"
make_volume(){
  local lv="$1" path="/dev/$VG/$1" vg_id lv_id bytes
  vg_id="$(vgs --noheadings -o vg_uuid "$VG" | xargs)"
  lv_id="$(lvs --noheadings -o lv_uuid "$path" | xargs)"
  bytes="$(blockdev --getsize64 "$path")"
  jq -n --arg vg "$VG" --arg lv "$lv" --arg vgu "$vg_id" --arg lvu "$lv_id" --argjson bytes "$bytes" \
      '{vg:$vg,lv:$lv,vg_uuid:$vgu,lv_uuid:$lvu,bytes:$bytes,mode:"local"}'
}
make_volume frozen > "$W/volume.json"
sha="$(sha256sum "$W/expected.raw" | cut -d' ' -f1)"
jq --arg sha "$sha" '{volume:.,sha256:$sha}' "$W/volume.json" > "$W/snapshot.json"
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong" >/dev/null 2>&1
recipient="$(age-keygen -y "$W/key")"
"$CLI" storage init --root "$W/store" --recipient "$recipient"
test "${MB_SIGNED_SAN_LAB:-}" = 1
signed(){ bash scripts/ci/signed-san-image-roles.sh lvm "$W" "$@"; }
signed install
signed backup "$W/snapshot.json" "$W/store" "$W/key" live-lvm > "$W/backup.json"
jq -e '.plugin=="lvm" and .direction=="b-in" and .encrypted and .verified' "$W/backup.json"
id="$(jq -er .id "$W/backup.json")"
for op in lvm-snapshot-backup fc-lvm-snapshot-backup;do
 if "$CLI" plugins "$op" --snapshot-json "$W/snapshot.json" --root "$W/store" --identity "$W/key" --label retired >"$W/retired.log" 2>&1;then echo 'FAIL static LVM input active';exit 1;fi
 grep -Fq 'Static LVM execution retired' "$W/retired.log"
done
if "$CLI" plugins lvm-restore-image --root "$W/store" --identity "$W/key" --id "$id" --destination "$W/retired-image" >"$W/retired.log" 2>&1;then echo 'FAIL static LVM image active';exit 1;fi
grep -Fq 'Static LVM execution retired' "$W/retired.log"
test ! -e "$W/retired-image"
signed restore "$W/store" "$W/key" "$id" "$W/image" | jq -e '.create_only and .offline_image_only and (.block_device_written|not)'
actual="$(find "$W/image" -type f -name '*.raw' -print -quit)"
cmp "$actual" "$W/expected.raw"
jq '.volume|{vg,vg_uuid,mode,lv:"mbrestore_fixture"}' "$W/snapshot.json" > "$W/newlv.json"
confirm="NEW-LV:$(jq -r .vg_uuid "$W/newlv.json")/mbrestore_fixture"
for op in lvm-restore-new-lv fc-lvm-restore-new-lv;do
 if "$CLI" plugins "$op" --config "$W/newlv.json" --root "$W/store" --identity "$W/key" --id "$id" --confirm-target "$confirm" >"$W/retired.log" 2>&1;then echo 'FAIL static LVM raw route active';exit 1;fi
 grep -Fq 'Static LVM execution retired' "$W/retired.log"
done
test ! -e "/dev/$VG/mbrestore_fixture"
if signed raw "$W/store" "$W/key" "$id" "$W/newlv.json" "$confirm" >/dev/null 2>&1;then echo 'FAIL raw without separate approval';exit 1;fi
test ! -e "/dev/$VG/mbrestore_fixture"
signed authorize-raw
if signed raw "$W/store" "$W/key" "$id" "$W/newlv.json" wrong >/dev/null 2>&1;then echo 'FAIL signed wrong confirmation';exit 1;fi
test ! -e "/dev/$VG/mbrestore_fixture"
signed raw "$W/store" "$W/key" "$id" "$W/newlv.json" "$confirm" > "$W/newlv-signed.json"
jq -e '.block_device_written and .verified and .receipt.created_new_lv and .receipt.verified_block_readback' "$W/newlv-signed.json"
jq '.receipt' "$W/newlv-signed.json" > "$W/newlv-receipt.json"
cmp "/dev/$VG/mbrestore_fixture" "$W/expected.raw"
if signed raw "$W/store" "$W/key" "$id" "$W/newlv.json" "$confirm";then echo 'FAIL signed existing LV overwrite';exit 1;fi
cmp "/dev/$VG/mbrestore_fixture" "$W/expected.raw"
jq '.volume.mode="cluster-shared"' "$W/snapshot.json" > "$W/wrong-mode.json"
if signed backup "$W/wrong-mode.json" "$W/store" "$W/key" reject; then echo 'FAIL local VG accepted as clustered';exit 1;fi
jq '.sha256=("0"*64)' "$W/snapshot.json" > "$W/wrong-sha.json"
if signed backup "$W/wrong-sha.json" "$W/store" "$W/key" reject; then echo 'FAIL mismatched snapshot digest';exit 1;fi
mkfs.ext4 -q "/dev/$VG/output"
mount "/dev/$VG/output" "$W/mount"
make_volume output | jq --arg root "$W/mount" '{mountpoint:$root,device:{kind:"lvm",volume:.}}' > "$W/output.json"
printf 'LVM encrypted archive roundtrip\n' > "$W/source/message.txt"
dd if=/dev/urandom of="$W/source/blob" bs=1024 count=512 status=none
test "${MB_SIGNED_SAN_LAB:-}" = 1 || { echo 'FAIL signed SAN lab required';exit 1; }
MB_SAN_UNMOUNT_AFTER=1 bash scripts/ci/signed-san-live-roles.sh lvm "$W/snapshot.json" "$W/expected.raw" "$W/output.json" "$W/mount" "$W/source"
echo 'PASS genuine LVM2 signed four-role acceptance'
echo 'PASS real LVM2 snapshot and ext4 B-Out/R-In, age bytes, no overwrite, wrong key, wrong digest, wrong mode and mount loss'
echo 'NOT QUALIFIED actual clustered lvmlockd/fencing, FC transport or raw remote provisioning'
