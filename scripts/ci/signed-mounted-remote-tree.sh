#!/usr/bin/env bash
# Real isolated SSHFS/CephFS mount acceptance. Run only inside a disposable
# hosted runner or its dedicated Rook client pod. No production mounts.
set -Eeuo pipefail
umask 077
test "${MB_DISPOSABLE_MOUNTED_LAB:-}" = YES_ISOLATED_HOSTED_FIXTURE
ID="$1"; RO="$2"; RW="$3"; BASE="$4"; PROOF="$5"
CLI="$6"; MB_TASK_HOST="$7"; MODULE="$8"; FIXTURE="$9"
case "$ID" in sshfs|cephfs) ;; *) exit 2;; esac
for path in "$RO" "$RW" "$BASE";do test -d "$path" && test "$(realpath "$path")" = "$path";done
test "$RO" != "$RW"
mountpoint -q "$RO";mountpoint -q "$RW"
test -f "$RO/$PROOF"
case "$ID" in
 sshfs) test "$(findmnt -rn --mountpoint "$RO" -o FSTYPE)" = fuse.sshfs;test "$(findmnt -rn --mountpoint "$RW" -o FSTYPE)" = fuse.sshfs;;
 cephfs) for m in "$RO" "$RW";do findmnt -rn --mountpoint "$m" -o FSTYPE | grep -Eq '^(ceph|fuse.ceph-fuse)$';done;;
esac
findmnt -rn --mountpoint "$RO" -o OPTIONS | grep -Eq '(^|,)ro(,|$)'
findmnt -rn --mountpoint "$RW" -o OPTIONS | grep -Eq '(^|,)rw(,|$)'
test "$(stat -c %u "$RW")" = "$(id -u)" && test "$(stat -c %a "$RW")" = 700
test -x "$CLI" && test -x "$MB_TASK_HOST" && test -f "$MODULE"
W=$(mktemp -d "$BASE/signed-tree.XXXXXXXX")
trap 'rm -rf -- "$W"' EXIT
source "$FIXTURE"
MB_TASK_ROOT="$W/runtime";MB_TASK_ID="$ID"
mkdir -m 700 "$MB_TASK_ROOT" "$W/store"
mb_sign_fixture "$ID" "$MODULE" "$MB_TASK_ROOT" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
"$CLI" storage init --root "$W/store" --recipient "$(age-keygen -y "$W/key")" --chunk-mib 1 >/dev/null
SID=$("$CLI" recovery identify --root "$W/store" --identity "$W/key")
profile(){
 local m="$1" access="$2" out="$3"
 jq -n --arg p "$ID" --arg m "$m" --arg s "$(findmnt -rn --mountpoint "$m" -o SOURCE)" --arg t "$(findmnt -rn --mountpoint "$m" -o FSTYPE)" --argjson mi "$(findmnt -rn --mountpoint "$m" -o ID)" --arg a "$access" '{provider:$p,mount:$m,source:$s,fs_type:$t,mount_id:$mi,access:$a,snapshot_attested:($a=="backup-read")}' > "$out"
}
profile "$RO" backup-read "$W/ro.json";profile "$RW" restore-write "$W/rw.json"
backup(){
 jq -n --arg p "$W/ro.json" --arg r "$W/store" --arg k "$W/key" --arg sid "$SID" '{operation:"tree-backup-v1",profile:$p,root:$r,identity:$k,storage_id:$sid,label:"genuine signed remote tree",namespace:"files"}'
}
mb_task b-in "$(backup)" > "$W/backup.json"
B=$(jq -er '.id | select(length==64)' "$W/backup.json")
"$CLI" storage verify-chain --root "$W/store" --identity "$W/key" --id "$B" >/dev/null
restore(){
 jq -n --arg p "$W/rw.json" --arg r "$W/store" --arg k "$W/key" --arg sid "$SID" --arg b "$B" --arg n "$1" --arg c "NEW-TREE:$ID:$(findmnt -rn --mountpoint "$RW" -o ID):$B:$1" --arg pub "$2" --arg proof "files/$PROOF" '{operation:"tree-restore-v1",profile:$p,root:$r,identity:$k,storage_id:$sid,backup_id:$b,filename:$n,confirm:$c,publication:$pub,exclusive_writer_attested:true,selections:[$proof]}'
}
NAME="restored-signed-$ID"
mb_task r-out "$(restore "$NAME" reserved-directory-v1)" > "$W/receipt.json"
jq -e '.create_only and .verified and .restored_members==1 and .publication=="reserved-directory-v1" and (.atomic_directory_visibility|not)' "$W/receipt.json"
test -d "$RW/$NAME/.multi-backup-complete"
cmp "$RO/$PROOF" "$RW/$NAME/files/$PROOF"
if mb_task r-out "$(restore "$NAME" reserved-directory-v1)" >/dev/null 2>&1;then echo 'FAIL duplicate target';exit 1;fi
mkdir "$RW/$NAME-empty"
if mb_task r-out "$(restore "$NAME-empty" reserved-directory-v1)" >/dev/null 2>&1;then echo 'FAIL existing empty target';exit 1;fi
test -z "$(ls -A "$RW/$NAME-empty")"
if mb_task r-out "$(restore "$NAME-no-attestation" reserved-directory-v1 | jq '.exclusive_writer_attested=false')" >/dev/null 2>&1;then echo 'FAIL missing attestation';exit 1;fi
test ! -e "$RW/$NAME-no-attestation"
cmp "$RO/$PROOF" "$RW/$NAME/files/$PROOF"
echo "PASS signed $ID native mounted tree and exclusive reserved-directory recovery with independent bytes and negative controls"
echo 'SCOPE: single selected file from a full tree; no native snapshot, full metadata, HA or atomic whole-tree publication qualification'
