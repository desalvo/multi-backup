#!/usr/bin/env bash
# Signed boundary checks only, no connection to real user infrastructure.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
for id in rbd proxmox pbs vmware ovirt alfresco;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/$id";mkdir -m 700 "$MB_TASK_ROOT"
 roles='["b-in","b-out","r-in","r-out"]'
 if test "$id" = vmware || test "$id" = ovirt;then roles='["b-in","r-out"]';fi
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$id.so" "$MB_TASK_ROOT" "$roles"
 for role in b-in b-out r-in r-out;do
  if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL empty request $id $role";exit 1;fi
 done
done
echo 'PASS signed virtual storage malformed role requests; not real provider qualification'

# Static oVirt CLI is now a terminal migration notice, not an execution route.
if "$CLI" plugins ovirt-imageio-backup --config "$W/not-read.json" --root "$W/not-written" --identity "$W/not-read-key" --label retired > "$W/retired.out" 2> "$W/retired.err";then
 echo 'FAIL retired oVirt static route accepted';exit 1
fi
grep -F 'Static oVirt IMAGEIO execution retired' "$W/retired.err"
test ! -e "$W/not-written"
# Genuine offline disk recovery from an independently produced encrypted store.
# This is not a real oVirt Engine or guest boot qualification.
MB_TASK_ID=ovirt;MB_TASK_ROOT="$W/ovirt"
mkdir -m 700 "$W/disk-source" "$W/disk-store" "$W/disk-output"
age-keygen -o "$W/ovirt-key" >/dev/null 2>&1
vm=12345678-1234-1234-1234-123456789abc
backup=12345678-1234-1234-1234-123456789abd
disk=12345678-1234-1234-1234-123456789abe
mkdir -p "$W/disk-source/vm/$vm/backup/$backup"
dd if=/dev/urandom of="$W/disk-source/vm/$vm/backup/$backup/$disk.raw" bs=1024 count=64 status=none
"$CLI" storage init --root "$W/disk-store" --recipient "$(age-keygen -y "$W/ovirt-key")" --chunk-mib 1 >/dev/null
jq -n --arg d "$W/disk-source" '[{namespace:"ovirt",directory:$d}]' > "$W/disk-sources.json"
"$CLI" storage backup --sources-json "$W/disk-sources.json" --root "$W/disk-store" --identity "$W/ovirt-key" --label ovirt-fixture --json > "$W/disk-backup.json"
ID=$(jq -er '.id' "$W/disk-backup.json")
request(){
 jq -n --arg r "$W/disk-store" --arg i "$W/ovirt-key" --arg id "$ID" --arg d "$W/disk-output/$1" --arg c "NEW-VIRTUAL-RECOVERY:ovirt:$W/disk-output/$1" '{root:$r,identity:$i,id:$id,destination:$d,confirm:$c}'
}
mb_task r-out "$(request new)" | jq -e '.verified and .create_only and .offline_only and (.guest_boot_certified|not)'
cmp "$W/disk-source/vm/$vm/backup/$backup/$disk.raw" "$W/disk-output/new/ovirt/vm/$vm/backup/$backup/$disk.raw"
if mb_task r-out "$(request new)" >/dev/null 2>&1;then echo 'FAIL duplicate oVirt offline restore';exit 1;fi
mkdir "$W/disk-output/empty"
if mb_task r-out "$(request empty)" >/dev/null 2>&1;then echo 'FAIL existing empty oVirt target overwritten';exit 1;fi
test -z "$(ls -A "$W/disk-output/empty")"
echo 'PASS oVirt static execution retired and independent signed offline disk recovery, no actual Engine qualification'

# All historical VMware static operations must refuse before accessing input.
for op in vmware-ovf-backup vmware-ovf-package-backup vmware-ovf-restore-new;do
 case "$op" in
  vmware-ovf-backup) args=(--profile-json "$W/missing" --label retired);;
  vmware-ovf-package-backup) args=(--source-ovf-dir "$W/missing" --source-moref vm-123 --expected-fingerprint "$(printf '%064d' 0)" --label retired);;
  vmware-ovf-restore-new) args=(--profile-json "$W/missing" --id "$(printf '%064d' 0)" --new-vm retired --confirm-new-vm vmware:retired:missing);;
 esac
 if "$CLI" plugins "$op" --root "$W/retired-vmware-store" --identity "$W/missing-key" --stage-root "$W/missing-stage" "${args[@]}" >"$W/vmware-retired.out" 2>"$W/vmware-retired.err";then
  echo "FAIL retired VMware static route accepted $op";exit 1
 fi
 grep -F 'Static VMware OVF execution retired' "$W/vmware-retired.err"
 test ! -e "$W/retired-vmware-store"
done
echo 'PASS all VMware static OVF execution routes retired'

# Real encrypted store recovery through the module-local PVE and PBS
# implementations. These typed media fixtures do not certify a running guest.
for id in proxmox pbs;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/$id"
 fixture="$W/$id-media";store="$W/$id-store";dest="$W/$id-offline"
 mkdir -m 700 "$fixture" "$store"
 key="$W/$id-key";age-keygen -o "$key" >/dev/null 2>&1
 if test "$id" = proxmox;then
  ns=pve;sub=qemu/101;file=vzdump-qemu-101-2026_11_17-00_00_01.vma.zst
 else
  ns=pbs;sub=$(printf %s 'vm/101/2026-11-17T00:00:00Z'|od -An -v -tx1|tr -d ' \n');file=drive-scsi0.img.fidx
 fi
 mkdir -p "$fixture/$sub"
 dd if=/dev/urandom of="$fixture/$sub/$file" bs=1024 count=64 status=none
 "$CLI" storage init --root "$store" --recipient "$(age-keygen -y "$key")" --chunk-mib 1 >/dev/null
 jq -n --arg ns "$ns" --arg d "$fixture" '[{namespace:$ns,directory:$d}]' > "$W/$id-sources.json"
 "$CLI" storage backup --root "$store" --identity "$key" --label "$id-fixture" --sources-json "$W/$id-sources.json" > "$W/$id-backup.json"
 snap=$(jq -er .id "$W/$id-backup.json")
 req(){ jq -n --arg r "$store" --arg k "$key" --arg i "$snap" --arg d "$1" --arg c "NEW-VIRTUAL-RECOVERY:$id:$1" '{root:$r,identity:$k,id:$i,destination:$d,confirm:$c}'; }
 mkdir -m 700 "$dest-empty"
 if mb_task r-out "$(req "$dest-empty")" >/dev/null 2>&1;then echo 'FAIL existing empty recovery';exit 1;fi
 test -z "$(ls -A "$dest-empty")"
 if test "$id" = proxmox;then
  if mb_task r-out "$(req "$dest" | jq '.max_transfer_bps=0')" >/dev/null 2>&1;then echo 'FAIL zero PVE transfer rate';exit 1;fi
  test ! -e "$dest"
  mb_task r-out "$(req "$dest" | jq '.max_transfer_bps=1048576')" | jq -e --arg p "$id" '.plugin==$p and .verified and .create_only and .offline_only and (.guest_boot_certified|not)'
 else
  mb_task r-out "$(req "$dest")" | jq -e --arg p "$id" '.plugin==$p and .verified and .create_only and .offline_only and (.guest_boot_certified|not)'
 fi
 cmp "$fixture/$sub/$file" "$dest/$ns/$sub/$file"
 if mb_task r-out "$(req "$dest")" >/dev/null 2>&1;then echo 'FAIL duplicate recovery';exit 1;fi
 cmp "$fixture/$sub/$file" "$dest/$ns/$sub/$file"
 echo "PASS $id independent signed offline media recovery, exact byte match and no replacement"
done

# Check the field runner with local signed fixtures only.
bash scripts/ci/pve-pbs-offline-contract.sh
