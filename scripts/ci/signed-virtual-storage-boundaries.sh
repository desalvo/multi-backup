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
"$CLI" plugins backup --input posix --output posix --source "$W/disk-source" --root "$W/disk-store" --identity "$W/ovirt-key" --label ovirt-fixture --namespace ovirt --json > "$W/disk-backup.json"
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
