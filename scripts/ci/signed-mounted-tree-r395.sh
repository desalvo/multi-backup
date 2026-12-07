#!/usr/bin/env bash
# Genuine disposable ext4 mount and encrypted full/incremental tree roundtrip.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
W=$(mktemp -d)
LOOP=""
cleanup(){
 for m in "$W/ro" "$W/rw";do if mountpoint -q "$m";then umount "$m";fi;done
 if test -n "$LOOP";then losetup -d "$LOOP";fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/ro" "$W/rw" "$W/private" "$W/private/store"
truncate -s 96M "$W/disposable.img"
LOOP=$(losetup --find --show "$W/disposable.img")
[[ "$LOOP" =~ ^/dev/loop[0-9]+$ ]]
mkfs.ext4 -F -q "$LOOP"
mount -o rw,nodev,nosuid,noexec "$LOOP" "$W/rw"
chmod 700 "$W/rw"
mkdir -p "$W/rw/nested"
printf 'tree root proof\n' > "$W/rw/root.txt"
printf 'first generation\n' > "$W/rw/nested/proof.txt"
mount --bind "$W/rw" "$W/ro";mount -o remount,bind,ro "$W/ro"
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
source scripts/ci/signed-task-fixture.sh
R="$W/private"
age-keygen -o "$R/key" >/dev/null 2>&1
"$CLI" storage init --root "$R/store" --recipient "$(age-keygen -y "$R/key")" --chunk-mib 1
SID=$("$CLI" recovery identify --root "$R/store" --identity "$R/key")
[[ "$SID" =~ ^[0-9a-f]{64}$ ]]
profile(){
 local id="$1" mount="$2" access="$3" out="$4"
 jq -n --arg p "$id" --arg m "$mount" --arg s "$(findmnt -rn --mountpoint "$mount" -o SOURCE)" --arg f "$(findmnt -rn --mountpoint "$mount" -o FSTYPE)" --argjson mi "$(findmnt -rn --mountpoint "$mount" -o ID)" --arg a "$access" '{provider:$p,mount:$m,source:$s,fs_type:$f,mount_id:$mi,access:$a,snapshot_attested:($a=="backup-read")}' > "$out"
}
backup(){
 jq -n --arg p "$1" --arg r "$R/store" --arg i "$R/key" --arg sid "$SID" --arg parent "${2:-}" '{operation:"tree-backup-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,label:"fixture",namespace:"files"}+if $parent=="" then {} else {parent_id:$parent} end'
}
restore(){
 jq -n --arg p "$1" --arg r "$R/store" --arg i "$R/key" --arg sid "$SID" --arg b "$2" --arg name "$3" --arg c "NEW-TREE:posix:$(findmnt -rn --mountpoint "$W/rw" -o ID):$2:$3" --arg pub "${4:-atomic-rename}" '{operation:"tree-restore-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,backup_id:$b,filename:$name,confirm:$c,publication:$pub,exclusive_writer_attested:($pub!="atomic-rename")}'
}
MB_TASK_ID=posix; MB_TASK_ROOT="$R/posix";mkdir -m 700 "$MB_TASK_ROOT"
mb_sign_fixture posix rust/target/release/libmulti_backup_plugin_posix.so "$MB_TASK_ROOT"
profile posix "$W/ro" backup-read "$R/ro.json"
profile posix "$W/rw" restore-write "$R/rw.json"
if mb_task b-in "$(backup "$R/rw.json")" >/dev/null 2>&1;then echo 'FAIL RW tree input';exit 1;fi
jq '.mount_id+=1' "$R/ro.json" > "$R/wrong.json"
if mb_task b-in "$(backup "$R/wrong.json")" >/dev/null 2>&1;then echo 'FAIL wrong mount ID';exit 1;fi
mb_task b-in "$(backup "$R/ro.json")" > "$R/first.json"
FIRST=$(jq -er '.id' "$R/first.json")
printf 'second generation\n' > "$W/rw/nested/proof.txt"
printf 'added later\n' > "$W/rw/added.txt"
mb_task b-in "$(backup "$R/ro.json" "$FIRST")" > "$R/second.json"
SECOND=$(jq -er '.id' "$R/second.json");test "$FIRST" != "$SECOND"
mb_task r-out "$(restore "$R/rw.json" "$FIRST" restored-first)" > "$R/restored-first.json"
mb_task r-out "$(restore "$R/rw.json" "$SECOND" restored-second)" > "$R/restored-second.json"
printf 'first generation\n' | cmp - "$W/rw/restored-first/files/nested/proof.txt"
printf 'second generation\n' | cmp - "$W/rw/restored-second/files/nested/proof.txt"
cmp "$W/rw/added.txt" "$W/rw/restored-second/files/added.txt"
test ! -e "$W/rw/restored-first/files/added.txt"
if mb_task r-out "$(restore "$R/rw.json" "$SECOND" restored-first)" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
printf 'first generation\n' | cmp - "$W/rw/restored-first/files/nested/proof.txt"
mkdir "$W/rw/restored-empty"
if mb_task r-out "$(restore "$R/rw.json" "$SECOND" restored-empty)" >/dev/null 2>&1;then echo 'FAIL empty existing target overwritten';exit 1;fi
test -z "$(ls -A "$W/rw/restored-empty")"
echo 'PASS signed POSIX genuine ext4 full/incremental tree, verified encrypted store and no-replace restore'
jq -e '.publication=="atomic-rename" and .atomic_directory_visibility and .completion_marker==null' "$R/restored-second.json"
mb_task r-out "$(restore "$R/rw.json" "$SECOND" restored-reserved reserved-directory-v1)" > "$R/reserved.json"
jq -e '.publication=="reserved-directory-v1" and (.atomic_directory_visibility|not) and .completion_marker==".multi-backup-complete"' "$R/reserved.json"
test -d "$W/rw/restored-reserved/.multi-backup-complete"
cmp "$W/rw/nested/proof.txt" "$W/rw/restored-reserved/files/nested/proof.txt"
if mb_task r-out "$(restore "$R/rw.json" "$FIRST" restored-reserved reserved-directory-v1)" >/dev/null 2>&1;then echo 'FAIL reserved duplicate';exit 1;fi
if mb_task r-out "$(restore "$R/rw.json" "$SECOND" restored-empty reserved-directory-v1)" >/dev/null 2>&1;then echo 'FAIL reserved existing empty';exit 1;fi
test -z "$(ls -A "$W/rw/restored-empty")"
ln -s "$W/rw/restored-first" "$W/rw/restored-link"
if mb_task r-out "$(restore "$R/rw.json" "$SECOND" restored-link reserved-directory-v1)" >/dev/null 2>&1;then echo 'FAIL symlink target';exit 1;fi
test -L "$W/rw/restored-link"
chmod 755 "$W/rw"
if mb_task r-out "$(restore "$R/rw.json" "$SECOND" restored-shared reserved-directory-v1)" >/dev/null 2>&1;then echo 'FAIL shared writable namespace attestation';exit 1;fi
test ! -e "$W/rw/restored-shared"
chmod 700 "$W/rw"
echo 'PASS signed POSIX exclusive reserved directory, marker, readback and negative controls'

# Full signed encrypted archive transport on a genuine mounted ext4 volume.
# Do not exercise an unrelated provider by disguising its mount type.
mkdir -m 700 "$R/archive-source" "$R/cipher-stage" "$R/recovery"
printf 'signed mounted archive payload\n' > "$R/archive-source/proof.txt"
profile posix "$W/rw" archive-write "$R/archive-write.json"
profile posix "$W/ro" recovery-read "$R/archive-read.json"
jq '.snapshot_attested=true' "$R/archive-read.json" > "$R/archive-read.tmp"
mv "$R/archive-read.tmp" "$R/archive-read.json"
MOUNT_ID=$(findmnt -rn --mountpoint "$W/rw" -o ID)
READ_ID=$(findmnt -rn --mountpoint "$W/ro" -o ID)
ARCHIVE=backup-full.tar.gz.age
REQUEST=$(jq -n --arg p "$R/archive-write.json" --arg s "$R/archive-source" --arg i "$R/key" --arg stage "$R/cipher-stage" --arg name "$ARCHIVE" --arg recipient "$(age-keygen -y "$R/key")" --arg c "NEW-MOUNT-ARCHIVE:posix:$MOUNT_ID:$ARCHIVE" '{operation:"archive-backup-v1",profile:$p,source:$s,identity:$i,stage_root:$stage,filename:$name,recipient:$recipient,confirm:$c,source_snapshot_attested:true,exclusive_writer_attested:true}')
mb_task b-out "$REQUEST" > "$R/archive-receipt.json"
jq -e '.encrypted and .verified and .create_only and (.sha256|length==64)' "$R/archive-receipt.json"
SHA=$(sha256sum "$W/rw/$ARCHIVE"|cut -d' ' -f1)
BYTES=$(stat -c %s "$W/rw/$ARCHIVE")
test "$SHA" = "$(jq -er .sha256 "$R/archive-receipt.json")"
test "$BYTES" = "$(jq -er .bytes "$R/archive-receipt.json")"
test "$SHA" = "$(cut -d' ' -f1 "$W/rw/$ARCHIVE.sha256")"
if mb_task b-out "$REQUEST" >/dev/null 2>&1;then echo 'FAIL duplicate signed archive';exit 1;fi
test "$SHA" = "$(sha256sum "$W/rw/$ARCHIVE"|cut -d' ' -f1)"
archive_recovery(){
 local dest="$1" digest="$2"
 jq -n --arg p "$R/archive-read.json" --arg i "$R/key" --arg stage "$R/cipher-stage" --arg name "$ARCHIVE" --arg d "$dest" --arg c "NEW-MOUNT-RECOVERY:posix:$READ_ID:$dest" --arg sha "$digest" --argjson bytes "$BYTES" '{operation:"archive-recover-v1",profile:$p,identity:$i,stage_root:$stage,destination:$d,filename:$name,confirm:$c,expected_sha256:$sha,expected_bytes:$bytes}'
}
DEST="$R/recovery/new"
if mb_task r-in "$(archive_recovery "$R/recovery/wrong" "$(printf '%064d' 0)")" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
test ! -e "$R/recovery/wrong"
mb_task r-in "$(archive_recovery "$DEST" "$SHA")" > "$R/archive-recovery.json"
jq -e '.verified and .create_only' "$R/archive-recovery.json"
cmp "$R/archive-source/proof.txt" "$DEST/multi-backup/mounted-output/proof.txt"
mkdir "$R/recovery/existing"
if mb_task r-in "$(archive_recovery "$R/recovery/existing" "$SHA")" >/dev/null 2>&1;then echo 'FAIL existing archive recovery destination';exit 1;fi
test -z "$(ls -A "$R/recovery/existing")"
echo 'PASS signed POSIX full ciphertext archive B-Out/R-In, checksum-last, SHA pin, byte-identical recovery and duplicate denial'


# Ordinary local POSIX siblings on the same genuine ext4 filesystem.
# Unlike an exact remote mount, this does not assert kernel-enforced RO.
mkdir -m 700 "$W/rw/local-source" "$W/rw/local-target" "$W/rw/local-private" "$W/rw/local-private/store"
printf 'ordinary local directory proof\n' > "$W/rw/local-source/proof"
cp "$R/key" "$W/rw/local-private/key";chmod 600 "$W/rw/local-private/key"
LOCAL="$W/rw/local-private"
"$CLI" storage init --root "$LOCAL/store" --recipient "$(age-keygen -y "$LOCAL/key")" --chunk-mib 1
LOCAL_SID=$("$CLI" recovery identify --root "$LOCAL/store" --identity "$LOCAL/key")
local_profile(){
 local dir="$1" access="$2" out="$3"
 jq -n --arg p "$dir" --arg s "$(findmnt -rn --target "$dir" -o SOURCE)" --arg f "$(findmnt -rn --target "$dir" -o FSTYPE)" --argjson mi "$(findmnt -rn --target "$dir" -o ID)" --arg a "$access" '{provider:"posix",mount:$p,source:$s,fs_type:$f,mount_id:$mi,access:$a,snapshot_attested:true,local_directory:true}' > "$out"
}
local_profile "$W/rw/local-source" backup-read "$LOCAL/source.json"
local_profile "$W/rw/local-target" restore-write "$LOCAL/target.json"
LOCAL_REQUEST=$(jq -n --arg p "$LOCAL/source.json" --arg r "$LOCAL/store" --arg i "$LOCAL/key" --arg sid "$LOCAL_SID" '{operation:"tree-backup-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,label:"ordinary-posix",namespace:"files"}')
mb_task b-in "$LOCAL_REQUEST" > "$LOCAL/backup.json"
jq -e '.ordinary_posix_directory and .verified and .entries==1' "$LOCAL/backup.json"
LOCAL_ID=$(jq -er .id "$LOCAL/backup.json")
LOCAL_RESTORE=$(jq -n --arg p "$LOCAL/target.json" --arg r "$LOCAL/store" --arg i "$LOCAL/key" --arg sid "$LOCAL_SID" --arg b "$LOCAL_ID" --arg c "NEW-TREE:posix:$(findmnt -rn --target "$W/rw/local-target" -o ID):$LOCAL_ID:restored-local" '{operation:"tree-restore-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,backup_id:$b,filename:"restored-local",confirm:$c,repair_before_restore:true}')
mb_task r-out "$LOCAL_RESTORE" > "$LOCAL/restore.json"
jq -e '.ordinary_posix_directory and .verified and .repair_before_restore' "$LOCAL/restore.json"
cmp "$W/rw/local-source/proof" "$W/rw/local-target/restored-local/files/proof"
if mb_task r-out "$LOCAL_RESTORE" >/dev/null 2>&1;then echo 'FAIL ordinary local duplicate';exit 1;fi
jq '.snapshot_attested=false' "$LOCAL/source.json" > "$LOCAL/unattested.json"
if mb_task b-in "$(jq --arg p "$LOCAL/unattested.json" '.profile=$p' <<<"$LOCAL_REQUEST")" >/dev/null 2>&1;then echo 'FAIL unattested local directory';exit 1;fi
jq --arg p "$W/rw" '.mount=$p' "$LOCAL/source.json" > "$LOCAL/overlap.json"
if mb_task b-in "$(jq --arg p "$LOCAL/overlap.json" '.profile=$p' <<<"$LOCAL_REQUEST")" >/dev/null 2>&1;then echo 'FAIL overlapping local store';exit 1;fi
echo 'PASS signed ordinary POSIX same-filesystem siblings, explicit stability attestation and overlap/duplicate denial'
# Migrate historical command verbs via an exact protected signed request.
ALIAS_REQUEST="$LOCAL/alias-request.json"
printf '%s' "$(jq '.filename="restored-alias"|.confirm=(.confirm|sub("restored-local$";"restored-alias"))' <<<"$LOCAL_RESTORE")" > "$ALIAS_REQUEST"
ALIAS=(--module posix --signed-request "$ALIAS_REQUEST" --module-root "$MB_TASK_ROOT/modules" --policy "$MB_TASK_ROOT/policy.json" --host "$MB_TASK_HOST" --timeout-seconds 120 --json)
"$CLI" plugins restore "${ALIAS[@]}" > "$LOCAL/alias-receipt.json"
jq -e '.operation=="tree-restore-v1" and .verified' "$LOCAL/alias-receipt.json"
cmp "$W/rw/local-source/proof" "$W/rw/local-target/restored-alias/files/proof"
if "$CLI" plugins backup "${ALIAS[@]}" >/dev/null 2>&1;then echo 'FAIL wrong alias operation';exit 1;fi
if "$CLI" plugins restore --module posix --signed-request "$ALIAS_REQUEST" >/dev/null 2>&1;then echo 'FAIL missing signed runtime';exit 1;fi
if "$CLI" plugins restore "${ALIAS[@]}" --destination "$W/rw/local-target/unexpected" >/dev/null 2>&1;then echo 'FAIL mixed legacy flags';exit 1;fi
test ! -e "$W/rw/local-target/unexpected"
echo 'PASS historical filesystem CLI verb signed-only mode, wrong operation and mixed legacy options denied'
# Mandatory actual signed process checkpoint test. The injected authority is
# a disposable test callback, not a PostgreSQL lease or storage fence.
test -x "${MB_GUARD_TEST:?Missing compiled guard integration test}"
printf '%s' "$(jq '.lease_guard_required=true' <<<"$LOCAL_REQUEST")" > "$LOCAL/guarded-request.json"
MB_GUARD_MODULE_ROOT="$MB_TASK_ROOT/modules" MB_GUARD_POLICY="$MB_TASK_ROOT/policy.json" \
 MB_GUARD_HOST="$MB_TASK_HOST" MB_GUARD_REQUEST="$LOCAL/guarded-request.json" \
 "$MB_GUARD_TEST" --ignored --exact exact_signed_worker_cannot_commit_after_coordinator_denies_checkpoint
echo 'PASS guarded signed worker pre-manifest denial, no unguarded fallback, exact positive recovery verification'
# Real PAX stream and root/file xattr/ACL readback on ordinary ext4.
setfattr -n user.mb_root -v root-proof "$W/rw/local-source"
setfattr -n user.mb_file -v file-proof "$W/rw/local-source/proof"
setfacl -m u:12345:r-- "$W/rw/local-source/proof"
setfacl -m u:12345:r-x "$W/rw/local-source"
META_REQUEST=$(jq -n --arg p "$LOCAL/source.json" --arg r "$LOCAL/store" --arg i "$LOCAL/key" --arg sid "$LOCAL_SID" '{operation:"metadata-backup-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,label:"pax-local"}')
mb_task b-in "$META_REQUEST" > "$LOCAL/pax-backup.json"
PAX_ID=$(jq -er .backup_id "$LOCAL/pax-backup.json")
metadata_restore(){
 local name="$1" publication="$2"
 jq -n --arg p "$LOCAL/target.json" --arg r "$LOCAL/store" --arg i "$LOCAL/key" --arg sid "$LOCAL_SID" --arg b "$PAX_ID" --arg n "$name" --arg pub "$publication" --arg c "NEW-METADATA:posix:$(findmnt -rn --target "$W/rw/local-target" -o ID):$PAX_ID:$name" '{operation:"metadata-restore-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,backup_id:$b,filename:$n,confirm:$c,publication:$pub,exclusive_writer_attested:($pub!="atomic-rename")}'
}
for pub in atomic-rename reserved-directory-v1;do
 name="restored-pax-$pub"
 req=$(metadata_restore "$name" "$pub")
 mb_task r-out "$req" > "$LOCAL/pax-$pub.json"
 dest="$W/rw/local-target/$name"
 cmp "$W/rw/local-source/proof" "$dest/proof"
 test "$(getfattr --only-values -n user.mb_root "$dest")" = root-proof
 test "$(getfattr --only-values -n user.mb_file "$dest/proof")" = file-proof
 diff <(getfacl -c -n "$W/rw/local-source") <(getfacl -c -n "$dest")
 diff <(getfacl -c -n "$W/rw/local-source/proof") <(getfacl -c -n "$dest/proof")
 if test "$pub" = reserved-directory-v1;then
  test -d "$W/rw/local-target/$name.multi-backup-complete"
  jq -e '(.atomic_directory_visibility|not) and (.root_file_flags_certified|not)' "$LOCAL/pax-$pub.json"
 fi
 if mb_task r-out "$req" >/dev/null 2>&1;then echo 'FAIL duplicate PAX recovery';exit 1;fi
done
echo 'PASS real signed POSIX PAX ACL/xattr root and file recovery, atomic and explicit reserved publication'

for id in nfs smb cephfs glusterfs lustre sshfs gpfs;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$R/$id";mkdir -m 700 "$MB_TASK_ROOT"
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$id.so" "$MB_TASK_ROOT"
 profile "$id" "$W/ro" backup-read "$R/$id-ro.json"
 if mb_task b-in "$(backup "$R/$id-ro.json")" >/dev/null 2>&1;then echo "FAIL ext4 impersonated $id tree";exit 1;fi
 echo "PASS signed $id tree rejects unrelated genuine ext4; no native provider qualification"
done
