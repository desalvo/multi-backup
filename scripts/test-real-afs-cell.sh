#!/usr/bin/env bash
# Exact signed B-In/R-In real-cell acceptance. Never run on production cells.
# Operator independently provisions the read-only lab identity/PAG, source
# volume and independently measured file/archive fixtures. No privileged
# commands, ACL edits, keytab creation or write-role bypass are performed.
set -Eeuo pipefail
umask 077
test "$(id -u)" -ne 0
test "${RUNNER_ENVIRONMENT:-}" = self-hosted
test "${GITHUB_REPOSITORY:-}" = desalvo/multi-backup
test "$(sudo -n cat /etc/multi-backup-ci/allow-disposable-afs)" = DEDICATED_DISPOSABLE_OPENAFS_CELL_VM
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
CLI="$ROOT/rust/target/release/multi-backup-native"
MB_TASK_HOST="$ROOT/rust/target/release/multi-backup-plugin-host"
LIB="$ROOT/rust/target/release/libmulti_backup_plugin_afs.so"
test -x "$CLI" && test -x "$MB_TASK_HOST" && test -f "$LIB"
for exe in /usr/bin/vos /usr/bin/fs /usr/bin/tokens /usr/bin/age;do test -x "$exe";done
for exe in kinit aklog pagsh jq openssl age-keygen;do command -v "$exe" >/dev/null;done
FIXTURE="${MB_AFS_FIELD_FIXTURE:-$HOME/.config/multi-backup/afs-field-fixture.json}"
if ! test -f "$FIXTURE";then
 echo "::error::Signed AFS field fixture not provisioned. See docs/AFS_SIGNED_FIELD_R514.md. No field certification."
 exit 1
fi
# Existing pre-provisioned private keytab is used only inside this fresh PAG.
if test "${1:-}" != --in-pag;then
 export MB_AFS_FIELD_FIXTURE="$FIXTURE"
 case "${MB_AFS_PRIVATE_AGENT:-false}" in
   true) exec pagsh -c 'exec bash scripts/test-real-afs-cell.sh --in-pag --private-agent' ;;
   false) exec pagsh -c 'exec bash scripts/test-real-afs-cell.sh --in-pag' ;;
   *) exit 2 ;;
 esac
fi
private_file(){
 local p="$1"
 test -f "$p" && test ! -L "$p" && test "$(realpath "$p")" = "$p"
 test "$(stat -c %u "$p")" = "$(id -u)"
 case "$(stat -c %a "$p")" in 400|600) ;; *) return 1;;esac
}
private_file "$FIXTURE"
jq -e '.cell=="example.com" and .disposable_lab==true and
 .identity_isolated_attested==true and .protected_transport_attested==true and .snapshot_attested==true
 and (.principal|type=="string") and (.keytab|type=="string") and
 (.mount_profile|type=="string") and (.source_file|type=="object") and (.archive|type=="object")' "$FIXTURE" >/dev/null
PROFILE=$(jq -er .mount_profile "$FIXTURE")
KEYTAB=$(jq -er .keytab "$FIXTURE")
PRINCIPAL=$(jq -er .principal "$FIXTURE")
private_file "$PROFILE";private_file "$KEYTAB"
jq -e --argjson uid "$(id -u)" '.provider=="afs" and .access=="backup-read" and
 .cell=="example.com" and .worker_uid==$uid and .identity_isolated_attested==true and
 .protected_transport_attested==true and .snapshot_attested==true and
 (.afs_id|type=="number") and (.volume_id|type=="number") and .afs_id>0 and .volume_id>0' "$PROFILE" >/dev/null
CELL=$(jq -er .cell "$PROFILE")
VOLUME=$(jq -er .volume "$PROFILE")
VID=$(jq -er .volume_id "$PROFILE")
AFSID=$(jq -er .afs_id "$PROFILE")
MOUNT=$(jq -er .mount "$PROFILE")
test -d "$MOUNT"
case "$MOUNT" in /afs/example.com/*|/afs/.example.com/*) ;; *) exit 1;; esac
W=$(mktemp -d /tmp/mb-afs-field.XXXXXXXX)
trap 'kdestroy >/dev/null 2>&1 || :; rm -rf -- "$W"' EXIT
export KRB5CCNAME="FILE:$W/krb5cc"
kinit -k -t "$KEYTAB" "$PRINCIPAL"
klist -s
aklog -cell "$CELL"
tokens | grep -F "User's (AFS ID $AFSID) tokens for afs@$CELL "
fs getcrypt | grep -F 'Security level is currently crypt (data security).'
# The signed module independently repeats actual fs magic, FID, token,
# read/list-only ACL and cell/mount checks. No privilege elevation.
fs getfid -path "$MOUNT"
fs getcalleraccess -path "$MOUNT"
mkdir -m 700 "$W/signed" "$W/store"
MB_TASK_ID=afs
MB_TASK_ROOT="$W/signed"
source "$ROOT/scripts/ci/signed-task-fixture.sh"
mb_sign_fixture afs "$LIB" "$MB_TASK_ROOT" '["b-in","r-in"]'
age-keygen -o "$W/identity" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/identity")
"$CLI" storage init --root "$W/store" --recipient "$RECIPIENT"
jq -n --arg cell "$CELL" --arg vol "$VOLUME" \
 '{id:"signed-field",cell:$cell,volume:$vol,auth:{type:"existing_token"},execution:{type:"local"},mode:{kind:"full"}}' > "$W/job.json"
jq -n --arg mount "$PROFILE" --arg root "$W/store" --arg key "$W/identity" --slurpfile job "$W/job.json" \
 '{provider:"afs",access:"volume-backup-read",mount_profile:$mount,job:$job[0],root:$root,identity:$key,max_bytes:34359738368}' > "$W/volume-profile.json"
REQUEST=$(jq -nc --arg p "$W/volume-profile.json" --arg root "$W/store" --arg key "$W/identity" --slurpfile job "$W/job.json" \
 '{operation:"afs-volume-dump-v1",profile:$p,job:$job[0],root:$root,identity:$key,label:"signed-real-afs-full"}')
mb_task b-in "$REQUEST" > "$W/volume-receipt.json"
jq -e --argjson id "$VID" '.plugin=="afs" and .direction=="b-in" and .operation=="afs-volume-dump-v1" and .volume_id==$id and .encrypted and .verified and .remote_modified==false' "$W/volume-receipt.json"
ID=$(jq -er .backup_id "$W/volume-receipt.json")
"$CLI" storage verify --root "$W/store" --identity "$W/identity" --id "$ID"
# B-In exact-file proof must use independently supplied bytes/SHA/FID,
# not a freshly calculated digest of the remote source used as authority.
FILE_REQUEST=$(jq -c --arg p "$PROFILE" --arg dst "$W/exact.age" --arg recipient "$RECIPIENT" \
 '.source_file + {profile:$p,destination:$dst,recipient:$recipient}' "$FIXTURE")
mb_task b-in "$FILE_REQUEST" > "$W/exact-receipt.json"
jq -e '.plugin=="afs" and .direction=="b-in" and .encrypted and .independent_descriptor_read and .remote_modified==false' "$W/exact-receipt.json"
test "$(age -d -i "$W/identity" "$W/exact.age" | sha256sum | cut -d' ' -f1)" = "$(jq -er .source_file.sha256 "$FIXTURE")"
# Historical tar.gz.age fixture was sealed independently for a separate
# protected recovery key. Recovery uses a new directory and exact FID.
ARCHIVE_KEY=$(jq -er .archive_identity "$FIXTURE")
private_file "$ARCHIVE_KEY"
jq '.access="recovery-read"' "$PROFILE" > "$W/recovery-profile.json"
AR=$(jq -c --arg p "$W/recovery-profile.json" --arg key "$ARCHIVE_KEY" --arg dst "$W/restored" --arg cell "$CELL" --arg vid "$VID" \
 '.archive | {operation:"afs-archive-recover-v1",profile:$p,filename,vnode,unique,bytes,sha256,identity:$key,destination:$dst,
 confirm:("RECOVER-AFS-ARCHIVE:"+$cell+":"+$vid+":"+(.vnode|tostring)+":"+(.unique|tostring)+":"+.sha256+":"+$dst)}' "$FIXTURE")
mb_task r-in "$AR" > "$W/recover-receipt.json"
jq -e '.plugin=="afs" and .direction=="r-in" and .age_authenticated and .independent_descriptor_read and .create_only and .remote_modified==false' "$W/recover-receipt.json"
MEMBER=$(jq -er .archive.member "$FIXTURE")
case "$MEMBER" in /*|*..*|*\\*) exit 1;;esac
test "$(sha256sum "$W/restored/$MEMBER" | cut -d' ' -f1)" = "$(jq -er .archive.member_sha256 "$FIXTURE")"
if mb_task r-in "$AR" >/dev/null 2>&1;then echo 'FAIL duplicate AFS recovery';exit 1;fi
for role in b-out r-out;do
 if mb_task "$role" "$REQUEST" >/dev/null 2>&1;then echo 'FAIL unadmitted AFS write';exit 1;fi
done
WRONG=$(jq -c --arg dst "$W/wrong.age" '.sha256=("0"*64) | .destination=$dst' <<< "$FILE_REQUEST")
if mb_task b-in "$WRONG" >/dev/null 2>&1;then echo 'FAIL wrong file pin';exit 1;fi
test ! -e "$W/wrong.age"
echo 'PASS genuine signed AFS full dump, exact file B-In, historical archive R-In, and write-role denial'
if test "${2:-}" = --private-agent; then
 test "${MB_AFS_PRIVATE_AGENT:-}" = true
 test "$GITHUB_ACTOR" = desalvo
 test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
 field_test="$ROOT/rust/target/release/mb-private-afs-field-test"
 test -x "$field_test" && test ! -L "$field_test"
 MULTI_BACKUP_TEST_PRIVATE_AGE=installed MULTI_BACKUP_AGE_MODE=private-linux \
    MULTI_BACKUP_TEST_REAL_AFS_LIB="$LIB" MB_AFS_PRIVATE_MOUNT="$PROFILE" \
    "$field_test" --ignored --exact private_agent_disposable_cell --nocapture > "$W/agent-result"
 grep -Fq 'PRIVATE_AGE_AFS_FIELD=PASS_AUTHENTICATED_AGENT_DUMP' "$W/agent-result"
 echo 'PASS signed standalone agent full dump, private age recovery and wrong-key denial'
else
 test "${MB_AFS_PRIVATE_AGENT:-false}" = false
 echo 'Private agent qualification was not requested'
fi
echo 'NOT CERTIFIED incremental live delta, SSH, server upload, B-Out/R-Out, distributed atomicity or production readiness'
