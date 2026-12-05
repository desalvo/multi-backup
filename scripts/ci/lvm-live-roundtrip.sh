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
"$CLI" plugins lvm-snapshot-backup --snapshot-json "$W/snapshot.json" --root "$W/store" --identity "$W/key" --label live-lvm --json > "$W/backup.json"
id="$(jq -er .backup_id "$W/backup.json")"
"$CLI" plugins lvm-restore-image --root "$W/store" --identity "$W/key" --id "$id" --destination "$W/image" --json
actual="$(find "$W/image" -type f -name '*.raw' -print -quit)"
cmp "$actual" "$W/expected.raw"
jq '.volume|{vg,vg_uuid,mode,lv:"mbrestore_fixture"}' "$W/snapshot.json" > "$W/newlv.json"
confirm="NEW-LV:$(jq -r .vg_uuid "$W/newlv.json")/mbrestore_fixture"
if "$CLI" plugins lvm-restore-new-lv --config "$W/newlv.json" --root "$W/store" --identity "$W/key" --id "$id" --confirm-target wrong;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "/dev/$VG/mbrestore_fixture"
"$CLI" plugins lvm-restore-new-lv --config "$W/newlv.json" --root "$W/store" --identity "$W/key" --id "$id" --confirm-target "$confirm" --json > "$W/newlv-receipt.json"
jq -e '.created_new_lv and .verified_block_readback' "$W/newlv-receipt.json"
cmp "/dev/$VG/mbrestore_fixture" "$W/expected.raw"
if "$CLI" plugins lvm-restore-new-lv --config "$W/newlv.json" --root "$W/store" --identity "$W/key" --id "$id" --confirm-target "$confirm";then echo 'FAIL existing LV overwrite';exit 1;fi
cmp "/dev/$VG/mbrestore_fixture" "$W/expected.raw"
jq '.volume.mode="cluster-shared"' "$W/snapshot.json" > "$W/wrong-mode.json"
if "$CLI" plugins lvm-snapshot-backup --snapshot-json "$W/wrong-mode.json" --root "$W/store" --identity "$W/key" --label reject; then echo 'FAIL local VG accepted as clustered';exit 1;fi
jq '.sha256=("0"*64)' "$W/snapshot.json" > "$W/wrong-sha.json"
if "$CLI" plugins lvm-snapshot-backup --snapshot-json "$W/wrong-sha.json" --root "$W/store" --identity "$W/key" --label reject; then echo 'FAIL mismatched snapshot digest';exit 1;fi
mkfs.ext4 -q "/dev/$VG/output"
mount "/dev/$VG/output" "$W/mount"
make_volume output | jq --arg root "$W/mount" '{mountpoint:$root,device:{kind:"lvm",volume:.}}' > "$W/output.json"
printf 'LVM encrypted archive roundtrip\n' > "$W/source/message.txt"
dd if=/dev/urandom of="$W/source/blob" bs=1024 count=512 status=none
"$CLI" plugins lvm-output-backup --config "$W/output.json" --source "$W/source" --filename fixture.tar.gz.age --recipient "$recipient" --identity "$W/key" --json > "$W/out.json"
jq -e '.encrypted and .verified and .provider=="lvm"' "$W/out.json"
"$CLI" plugins lvm-output-restore --config "$W/output.json" --filename fixture.tar.gz.age --identity "$W/key" --destination "$W/recovered" --json
cmp "$W/source/blob" "$W/recovered/multi-backup/block-volume/blob"
cmp "$W/source/message.txt" "$W/recovered/multi-backup/block-volume/message.txt"
if "$CLI" plugins lvm-output-backup --config "$W/output.json" --source "$W/source" --filename fixture.tar.gz.age --recipient "$recipient" --identity "$W/key";then echo 'FAIL overwrite';exit 1;fi
if "$CLI" plugins lvm-output-restore --config "$W/output.json" --filename fixture.tar.gz.age --identity "$W/wrong" --destination "$W/rejected";then echo 'FAIL wrong key';exit 1;fi
test ! -e "$W/rejected"
# Exercise the exact signed task route when invoked from the dynamic matrix.
if test "${MB_SIGNED_SAN_LAB:-}" = 1;then
  source scripts/ci/signed-task-fixture.sh
  MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
  MB_TASK_ROOT="$W/signed";mkdir -m 700 "$MB_TASK_ROOT";MB_TASK_ID=lvm
  chmod 700 "$W/store" "$W/source"
  mb_sign_fixture lvm rust/target/release/libmulti_backup_plugin_lvm.so "$MB_TASK_ROOT"
  import(){ mb_task b-in "$(jq -n --arg p "$1" --arg s "$W/store" --arg k "$W/key" '{profile:$p,root:$s,identity:$k,label:"signed LVM fixture"}')"; }
  if import "$W/wrong-mode.json" >/dev/null 2>&1;then echo 'FAIL signed wrong cluster mode';exit 1;fi
  if import "$W/wrong-sha.json" >/dev/null 2>&1;then echo 'FAIL signed wrong SHA';exit 1;fi
  import "$W/snapshot.json" > "$W/signed-import.json"
  sid=$(jq -er '.id' "$W/signed-import.json")
  restore(){ mb_task r-out "$(jq -n --arg s "$W/store" --arg k "$1" --arg i "$sid" --arg d "$W/signed-image" --arg c "$2" '{root:$s,identity:$k,id:$i,destination:$d,confirm:$c}')"; }
  conf="NEW-BLOCK-IMAGE:lvm:$W/signed-image"
  if restore "$W/wrong" "$conf" >/dev/null 2>&1;then echo 'FAIL signed wrong key';exit 1;fi
  if restore "$W/key" WRONG >/dev/null 2>&1;then echo 'FAIL signed wrong confirmation';exit 1;fi
  restore "$W/key" "$conf"|jq -e '.verified and .offline_image_only and (.block_device_written|not)'
  actual=$(find "$W/signed-image" -type f -name '*.raw' -print -quit);cmp "$actual" "$W/expected.raw"
  if restore "$W/key" "$conf" >/dev/null 2>&1;then echo 'FAIL signed duplicate image';exit 1;fi
  export_task(){ mb_task b-out "$(jq -n --arg p "$W/output.json" --arg s "$W/source" --arg k "$W/key" --arg r "$recipient" --arg c "$1" '{profile:$p,source:$s,identity:$k,recipient:$r,filename:"signed.tar.gz.age",confirm:$c}')"; }
  conf="NEW-BLOCK-ARCHIVE:lvm:$W/mount/signed.tar.gz.age"
  if export_task WRONG >/dev/null 2>&1;then echo 'FAIL signed archive confirmation';exit 1;fi
  export_task "$conf"|jq -e '.encrypted and .verified and .create_only'
  if export_task "$conf" >/dev/null 2>&1;then echo 'FAIL signed archive overwrite';exit 1;fi
  recover(){ mb_task r-in "$(jq -n --arg p "$W/output.json" --arg k "$1" --arg d "$W/signed-recovered" --arg c "NEW-BLOCK-RECOVERY:lvm:$W/signed-recovered" '{profile:$p,identity:$k,filename:"signed.tar.gz.age",destination:$d,confirm:$c}')"; }
  if recover "$W/wrong" >/dev/null 2>&1;then echo 'FAIL signed archive wrong key';exit 1;fi
  recover "$W/key"|jq -e '.verified and .create_only'
  cmp "$W/source/message.txt" "$W/signed-recovered/multi-backup/block-volume/message.txt"
  cmp "$W/source/blob" "$W/signed-recovered/multi-backup/block-volume/blob"
  echo 'PASS genuine LVM2 signed four-role acceptance'
fi
umount "$W/mount"
if "$CLI" plugins lvm-output-backup --config "$W/output.json" --source "$W/source" --filename unmounted.tar.gz.age --recipient "$recipient" --identity "$W/key";then echo 'FAIL unmounted fallback';exit 1;fi
test ! -e "$W/mount/unmounted.tar.gz.age"
echo 'PASS real LVM2 snapshot and ext4 B-Out/R-In, age bytes, no overwrite, wrong key, wrong digest, wrong mode and mount loss'
echo 'NOT QUALIFIED actual clustered lvmlockd/fencing, FC transport or raw remote provisioning'
