#!/usr/bin/env bash
# Strictly guarded independent field lab: CephFS or IBM GPFS via REAL CES.
# Never masquerade a generic NFS/CIFS share as a licensed GPFS server.
set -euo pipefail
umask 077
MODE="$1"
case "$MODE" in cephfs|gpfs-ces-nfs|gpfs-ces-smb) ;; *) echo 'Usage: cephfs|gpfs-ces-nfs|gpfs-ces-smb' >&2; exit 2;; esac
test "$RUNNER_ENVIRONMENT" = self-hosted
# A self-hosted runner must belong to the separate PRIVATE CI coordinator.
test -n "${MB_PRIVATE_LAB_REPOSITORY:-}"
test "${GITHUB_REPOSITORY:-}" = "$MB_PRIVATE_LAB_REPOSITORY"
test "$MB_PRIVATE_LAB_REPOSITORY" != desalvo/multi-backup
test -n "${MB_APPROVED_PUBLIC_SHA:-}"
APPROVAL=/etc/multi-backup-ci/approved-public-main-sha
test -f "$APPROVAL" && test ! -L "$APPROVAL"
test "$(stat -c %u "$APPROVAL")" = 0
test "$(cat "$APPROVAL")" = "$MB_APPROVED_PUBLIC_SHA"
test "$MB_FIELD_APPROVAL" = APPROVED-DISPOSABLE-FILESYSTEM-LAB
MARKER=/etc/multi-backup-ci/allow-disposable-filesystem-field
test -f "$MARKER" && test ! -L "$MARKER"
test "$(stat -c %u "$MARKER")" = 0
test "$(< "$MARKER")" = APPROVED-DISPOSABLE-R042-ONLY
RO="$MB_FIELD_RO_MOUNT"
RW="$MB_FIELD_RW_MOUNT"
test "$RO" != "$RW" && test "$RO" != / && test "$RW" != /
for path in "$RO" "$RW"; do
  test -d "$path" && test ! -L "$path"
  test "$(realpath "$path")" = "$path"
  test "$(findmnt -rn -T "$path" -o TARGET)" = "$path"
done
test "$(< "$RO/MB_EXPLICIT_TEST_FIXTURE_R042")" = MB_EXPLICIT_TEST_FIXTURE_R042
test "$(< "$RW/MB_EXPLICIT_RECOVERY_TARGET_R042")" = MB_EXPLICIT_RECOVERY_TARGET_R042
test -f "$RO/test.bin" && test -f "$RO/test.sha256"
EXPECTED=$(cut -d' ' -f1 "$RO/test.sha256")
test "$(printf %s "$EXPECTED" | wc -c)" -eq 64
test "$EXPECTED" = "$(sha256sum "$RO/test.bin" | awk '{print $1}')"
test -n "$MB_FIELD_SNAPSHOT_ID" && test "$MB_FIELD_SNAPSHOT_ID" != LIVE_RW_VOLUME
test "$MB_FIELD_SNAPSHOT_ATTESTATION" = COHERENT_READONLY_SNAPSHOT_R042
CLI=rust/target/release/multi-backup-native
test -x "$CLI"
ACCESS=""
case "$MODE" in
cephfs)
  PLUGIN=cephfs
  FS=$(findmnt -rn -T "$RO" -o FSTYPE)
  case "$FS" in ceph|fuse.ceph-fuse) ;; *) echo "FAIL: not a real CephFS client" >&2; exit 1;; esac
  "$CLI" plugins probe --plugin cephfs --mount "$RO" --json >/dev/null
  ;;
gpfs-ces-nfs|gpfs-ces-smb)
  PLUGIN=gpfs
  test "$MB_GPFS_CES_BACKEND_ATTESTED" = IBM_STORAGE_SCALE_CES_LAB
  ATTEST=/etc/multi-backup-ci/gpfs-ces-export-evidence.txt
  test -f "$ATTEST" && test ! -L "$ATTEST"
  test "$(stat -c %u "$ATTEST")" = 0
  if [ "$MODE" = gpfs-ces-nfs ]; then ACCESS=ces-nfs; else ACCESS=ces-smb; fi
  "$CLI" plugins probe --plugin gpfs --mount "$RO" --access "$ACCESS" --json >/dev/null
  ;;
esac
WORK=$(mktemp -d)
trap 'rm -rf -- "$WORK"' EXIT
age-keygen -o "$WORK/identity" >/dev/null 2>&1
RECIPIENT=$(sed -n 's/^# public key: //p' "$WORK/identity" | head -1)
"$CLI" storage init --root "$WORK/store" --recipient "$RECIPIENT" >/dev/null
# This private lab uses an independently provisioned, approved signed
# runtime, never an ephemeral production signer or an implicit fallback.
: "${MB_FIELD_MODULE_ROOT:?Operator-approved installed module root required}"
: "${MB_FIELD_MODULE_POLICY:?Operator-approved policy required}"
: "${MB_FIELD_MODULE_HOST:?Operator-approved plugin host required}"
for p in "$MB_FIELD_MODULE_ROOT" "$MB_FIELD_MODULE_POLICY" "$MB_FIELD_MODULE_HOST";do
  test "${p:0:1}" = / && test -e "$p" && test ! -L "$p"
done
test -x "$MB_FIELD_MODULE_HOST"
SID=$("$CLI" recovery identify --root "$WORK/store" --identity "$WORK/identity")
profile(){
 local m="$1" access="$2" out="$3"
 jq -n --arg p "$PLUGIN" --arg m "$m" --arg s "$(findmnt -rn --mountpoint "$m" -o SOURCE)" --arg t "$(findmnt -rn --mountpoint "$m" -o FSTYPE)" --argjson mi "$(findmnt -rn --mountpoint "$m" -o ID)" --arg a "$access" '{provider:$p,mount:$m,source:$s,fs_type:$t,mount_id:$mi,access:$a,snapshot_attested:($a=="backup-read")}' > "$out"
}
profile "$RO" backup-read "$WORK/ro.json"
jq -n --arg p "$WORK/ro.json" --arg r "$WORK/store" --arg i "$WORK/identity" --arg sid "$SID" '{operation:"tree-backup-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,label:"independent field",namespace:"data"}' > "$WORK/backup-request.json"
ALIAS=(--module "$PLUGIN" --module-root "$MB_FIELD_MODULE_ROOT" --policy "$MB_FIELD_MODULE_POLICY" --host "$MB_FIELD_MODULE_HOST" --timeout-seconds 180 --json)
"$CLI" plugins backup "${ALIAS[@]}" --signed-request "$WORK/backup-request.json" > "$WORK/backup.json"
ID=$(jq -er '.id | select(length==64)' "$WORK/backup.json")
"$CLI" storage verify-chain --root "$WORK/store" --identity "$WORK/identity" --id "$ID" >/dev/null
"$CLI" plugins restore --input posix --output posix --root "$WORK/store" --identity "$WORK/identity" --id "$ID" --destination "$WORK/recovered" >/dev/null
cmp "$RO/test.bin" "$WORK/recovered/data/test.bin"
if [ "$MODE" = cephfs ];then
  "$CLI" plugins probe --plugin cephfs --mount "$RW" --json > "$WORK/rw.json"
  test "$(jq -r .rw_mount_option "$WORK/rw.json")" = true
  # The private operator must explicitly attest exclusive ownership of the
  # disposable RW recovery mount before reserving a new target.
  test "${MB_FIELD_EXCLUSIVE_WRITER_ATTESTATION:-}" = EXCLUSIVE_DISPOSABLE_WRITER_R042
  NAME="r042-recovery-$(date +%s)-$$"
  profile "$RW" restore-write "$WORK/rw-profile.json"
  jq -n --arg p "$WORK/rw-profile.json" --arg r "$WORK/store" --arg i "$WORK/identity" --arg sid "$SID" --arg b "$ID" --arg n "$NAME" --arg c "NEW-TREE:cephfs:$(findmnt -rn --mountpoint "$RW" -o ID):$ID:$NAME" '{operation:"tree-restore-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,backup_id:$b,filename:$n,confirm:$c,publication:"auto",exclusive_writer_attested:true}' > "$WORK/restore-request.json"
  "$CLI" plugins restore "${ALIAS[@]}" --signed-request "$WORK/restore-request.json" >/dev/null
  cmp "$RO/test.bin" "$RW/$NAME/data/test.bin"
  if "$CLI" plugins restore "${ALIAS[@]}" --signed-request "$WORK/restore-request.json" >/dev/null 2>&1;then echo 'FAIL duplicate field recovery';exit 1;fi
  echo 'PASS real CephFS signed field backup and create-only recovery'
else
  echo 'PASS operator-attested GPFS CES signed snapshot to encrypted storage and local recovery'
  echo 'NOT CERTIFIED: native GPFS driver, GPFS direct restore or ILM/ACL preservation'
fi
echo 'NOT CERTIFIED: production snapshots, metadata fidelity, crash atomicity and physical write fencing'
