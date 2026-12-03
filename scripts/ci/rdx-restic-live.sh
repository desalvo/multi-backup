#!/usr/bin/env bash
# Disposable GitHub-hosted CI; never select a physical device or production repository.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
W=$(mktemp -d)
LOOP=""
cleanup(){
 if mountpoint -q "$W/readonly";then umount "$W/readonly";fi
 if mountpoint -q "$W/media";then umount "$W/media";fi
 if test -n "$LOOP";then losetup -d "$LOOP"||true;fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/media" "$W/rdx" "$W/restic" "$W/source" "$W/repository" "$W/readonly"
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
printf 'native signed RDX and Restic recovery fixture\n' > "$W/source/proof.bin"
age -r "$RECIPIENT" -o "$W/source/source.age" "$W/source/proof.bin"
CSHA=$(sha256sum "$W/source/source.age"|cut -d' ' -f1);CBYTES=$(stat -c %s "$W/source/source.age")
SHA=$(sha256sum "$W/source/proof.bin"|cut -d' ' -f1);BYTES=$(stat -c %s "$W/source/proof.bin")
truncate -s 64M "$W/disposable.img"
LOOP=$(losetup --find --show "$W/disposable.img")
[[ "$LOOP" =~ ^/dev/loop[0-9]+$ ]]
mkfs.ext4 -q -F "$LOOP"
mount -o nodev,nosuid,noexec "$LOOP" "$W/media";chmod 700 "$W/media"
UUID=$(blkid -p -s UUID -o value "$LOOP")
test -n "$UUID"
jq -n --arg mount "$W/media" --arg fs_uuid "$UUID" --arg device "$LOOP" --arg loop_backing "$W/disposable.img" '{mount:$mount,fs_uuid:$fs_uuid,device:$device,loop_backing:$loop_backing}' > "$W/media.json"
jq -n --arg p "$W/media.json" '{media_kind:"rdx",media_profile:$p}' > "$W/rdx.json"
jq '.media_kind="optical"' "$W/rdx.json" > "$W/optical.json"
MB_TASK_ROOT="$W/rdx";MB_TASK_ID=optical-rdx
mb_sign_fixture optical-rdx rust/target/release/libmulti_backup_plugin_optical_rdx.so "$MB_TASK_ROOT" '["b-out","r-in"]'
rdx_write(){
 mb_task b-out "$(jq -n --arg profile "$1" --arg a "$W/source/source.age" --arg i "$2" --argjson b "$CBYTES" --arg s "$CSHA" --arg c "$3" '{profile:$profile,filename:"archive-test.age",archive:$a,identity:$i,bytes:$b,sha256:$s,confirm:$c}')"
}
CONF="NEW-MEDIA:$UUID:archive-test.age"
if rdx_write "$W/optical.json" "$W/key" "$CONF" >/dev/null 2>&1;then echo 'FAIL optical unsupported scope';exit 1;fi
if rdx_write "$W/rdx.json" "$W/wrong-key" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if rdx_write "$W/rdx.json" "$W/key" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
rdx_write "$W/rdx.json" "$W/key" "$CONF" | jq -e '.plugin=="optical-rdx" and .readback_verified'
if rdx_write "$W/rdx.json" "$W/key" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate RDX';exit 1;fi
umount "$W/media";mount -o ro,nodev,nosuid,noexec "$LOOP" "$W/media"
cmp "$W/source/source.age" "$W/media/archive-test.age"
rdx_read(){
 mb_task r-in "$(jq -n --arg p "$W/rdx.json" --arg a "$W/rdx-recovered.age" --arg i "$1" --argjson b "$CBYTES" --arg s "$CSHA" '{profile:$p,filename:"archive-test.age",archive:$a,identity:$i,bytes:$b,sha256:$s}')"
}
if rdx_read "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong recovery key';exit 1;fi
rdx_read "$W/key" | jq -e '.age_authenticated and .media_kind=="rdx"'
cmp "$W/source/source.age" "$W/rdx-recovered.age"
if mb_task r-out '{}' >/dev/null 2>&1;then echo 'FAIL unapproved role';exit 1;fi
echo 'PASS signed RDX-class loop-mounted cartridge B-Out/R-In; physical and optical unqualified'
# Real native Restic repository; the worker reads only a separate read-only mount.
printf '%s\n' 'disposable-ci-restic-password' > "$W/password"
printf '%s\n' 'wrong-disposable-ci-password' > "$W/wrong-password"
RESTIC=(restic -r "$W/repository" --password-file "$W/password" --no-cache)
"${RESTIC[@]}" init >/dev/null
"${RESTIC[@]}" backup "$W/source" >/dev/null
SNAP=$("${RESTIC[@]}" snapshots --json | jq -er '.[0].id')
test "${#SNAP}" = 64
find "$W/repository" -type f -print0 | sort -z | xargs -0 sha256sum > "$W/before.sha"
mount --bind "$W/repository" "$W/readonly"
mount -o remount,bind,ro "$W/readonly"
profile(){
 jq -n --arg repo "$1" --arg password "$2" --arg snapshot "$SNAP" --arg file "$3" '{repository:$repo,password_file:$password,snapshot:$snapshot,file:$file,offline_attested:true}' > "$4"
}
profile "$W/readonly" "$W/password" "$W/source/proof.bin" "$W/restic.json"
profile "$W/repository" "$W/password" "$W/source/proof.bin" "$W/rw.json"
profile "$W/readonly" "$W/wrong-password" "$W/source/proof.bin" "$W/wrong.json"
profile "$W/readonly" "$W/password" "$W/source/source.age" "$W/restic-age.json"
MB_TASK_ROOT="$W/restic";MB_TASK_ID=restic-borg-import
mb_sign_fixture restic-borg-import rust/target/release/libmulti_backup_plugin_restic_borg_import.so "$MB_TASK_ROOT" '["b-in","r-in"]'
import(){
 mb_task b-in "$(jq -n --arg p "$1" --arg d "$W/import.age" --argjson b "$BYTES" --arg s "$2" --arg r "$RECIPIENT" '{profile:$p,destination:$d,bytes:$b,sha256:$s,recipient:$r}')"
}
if import "$W/rw.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL writable repo';exit 1;fi
if import "$W/wrong.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong repository key';exit 1;fi
if import "$W/restic.json" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong hash';exit 1;fi
test ! -e "$W/import.age"
import "$W/restic.json" "$SHA" | jq -e '.encrypted and .read_only and .engine=="restic"'
age -d -i "$W/key" "$W/import.age"|cmp "$W/source/proof.bin" -
if import "$W/restic.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL duplicate import';exit 1;fi
recover(){
 mb_task r-in "$(jq -n --arg p "$W/restic-age.json" --arg d "$W/restic-recovered.age" --argjson b "$CBYTES" --arg s "$CSHA" --arg i "$1" '{profile:$p,destination:$d,bytes:$b,sha256:$s,identity:$i}')"
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
recover "$W/key"|jq -e '.age_authenticated and .read_only'
cmp "$W/source/source.age" "$W/restic-recovered.age"
if mb_task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unapproved role';exit 1;fi
find "$W/repository" -type f -print0 | sort -z | xargs -0 sha256sum > "$W/after.sha"
cmp "$W/before.sha" "$W/after.sha"
echo 'PASS signed native Restic read-only snapshot B-In/R-In, exact age recovery, unchanged repository; Borg/Kopia unqualified'
