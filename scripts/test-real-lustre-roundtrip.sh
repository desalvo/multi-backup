#!/usr/bin/env bash
# Manual field acceptance: genuine pre-mounted Lustre RO snapshots -> encrypted Rust store -> NEW Lustre RW targets.
# This DOES NOT provision a Lustre cluster or certify snapshot consistency by itself.
set -euo pipefail
umask 077
: "$LUSTRE_FULL_MOUNT" "$LUSTRE_INCREMENTAL_MOUNT" "$LUSTRE_RESTORE_MOUNT" "$LUSTRE_SNAPSHOT_ATTESTED"
[[ "$LUSTRE_SNAPSHOT_ATTESTED" == "COORDINATED_MDT_OST_LAB_SNAPSHOTS" ]] || { echo "FAIL: explicit MDT+OST snapshot attestation missing" >&2; exit 1; }
CLI=rust/target/release/multi-backup-native
test -x "$CLI"
for tool in age-keygen jq cmp sha256sum getfattr getfacl stat lfs; do command -v "$tool" >/dev/null || { echo "FAIL: $tool is missing" >&2; exit 1; }; done
for src in "$LUSTRE_FULL_MOUNT" "$LUSTRE_INCREMENTAL_MOUNT"; do
  test -d "$src"
  test -f "$src/.multi-backup-ci-fixture"
  [[ "$(cat "$src/.multi-backup-ci-fixture")" == "DEDICATED_LUSTRE_TEST_DATA_V1" ]] || { echo "FAIL: non-lab Lustre source refused" >&2; exit 1; }
  "$CLI" plugins probe --plugin lustre --mount "$src" --json | jq -e '.fs_type == "lustre" and .rw_mount_option == false' >/dev/null
done
test -d "$LUSTRE_RESTORE_MOUNT"
"$CLI" plugins probe --plugin lustre --mount "$LUSTRE_RESTORE_MOUNT" --json | jq -e '.fs_type == "lustre" and .rw_mount_option == true' >/dev/null
test -f "$LUSTRE_FULL_MOUNT/README.txt"
test -f "$LUSTRE_FULL_MOUNT/payload/removed.bin"
test -f "$LUSTRE_FULL_MOUNT/payload/stripe.bin"
test -f "$LUSTRE_INCREMENTAL_MOUNT/README.txt"
test -f "$LUSTRE_INCREMENTAL_MOUNT/payload/new.bin"
test -f "$LUSTRE_INCREMENTAL_MOUNT/payload/stripe.bin"
test ! -e "$LUSTRE_INCREMENTAL_MOUNT/payload/removed.bin"
if cmp -s "$LUSTRE_FULL_MOUNT/README.txt" "$LUSTRE_INCREMENTAL_MOUNT/README.txt"; then echo "FAIL: incremental fixture is unchanged" >&2; exit 1; fi
WORK=$(mktemp -d)
trap 'rm -rf -- "$WORK"' EXIT
age-keygen -o "$WORK/identity" >/dev/null 2>&1
RECIPIENT=$(sed -n 's/^# public key: //p' "$WORK/identity" | head -1)
test -n "$RECIPIENT"
"$CLI" storage init --root "$WORK/encrypted-store" --recipient "$RECIPIENT"
 : "${MB_FIELD_MODULE_ROOT:?Operator-approved module root}" "${MB_FIELD_MODULE_POLICY:?Operator-approved policy}" "${MB_FIELD_MODULE_HOST:?Operator-approved host}"
test "${MB_FIELD_EXCLUSIVE_WRITER_ATTESTATION:-}" = EXCLUSIVE_DISPOSABLE_WRITER_R042
SID=$("$CLI" recovery identify --root "$WORK/encrypted-store" --identity "$WORK/identity")
ALIAS=(--module lustre --module-root "$MB_FIELD_MODULE_ROOT" --policy "$MB_FIELD_MODULE_POLICY" --host "$MB_FIELD_MODULE_HOST" --timeout-seconds 180 --json)
profile(){
 local m="$1" access="$2" out="$3"
 jq -n --arg p lustre --arg m "$m" --arg s "$(findmnt -rn --mountpoint "$m" -o SOURCE)" --arg t "$(findmnt -rn --mountpoint "$m" -o FSTYPE)" --argjson mi "$(findmnt -rn --mountpoint "$m" -o ID)" --arg a "$access" '{provider:$p,mount:$m,source:$s,fs_type:$t,mount_id:$mi,access:$a,snapshot_attested:($a=="backup-read")}' > "$out"
}
profile "$LUSTRE_FULL_MOUNT" backup-read "$WORK/full-profile.json"
profile "$LUSTRE_INCREMENTAL_MOUNT" backup-read "$WORK/inc-profile.json"
profile "$LUSTRE_RESTORE_MOUNT" restore-write "$WORK/rw-profile.json"
backup_req(){
 jq -n --arg p "$1" --arg r "$WORK/encrypted-store" --arg i "$WORK/identity" --arg sid "$SID" --arg label "$2" '{operation:"tree-backup-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,label:$label,namespace:"lustre",top_namespace:"field"}'
}
backup_req "$WORK/full-profile.json" lustre-field-full > "$WORK/full-request.json"
"$CLI" plugins backup "${ALIAS[@]}" --signed-request "$WORK/full-request.json" > "$WORK/full.json"
FULL=$(jq -er '.id | select(length==64)' "$WORK/full.json")
"$CLI" storage verify --root "$WORK/encrypted-store" --identity "$WORK/identity" --id "$FULL"
backup_req "$WORK/inc-profile.json" lustre-field-incremental | jq --arg parent "$FULL" '.parent_id=$parent' > "$WORK/inc-request.json"
"$CLI" plugins backup "${ALIAS[@]}" --signed-request "$WORK/inc-request.json" > "$WORK/incremental.json"
INCREMENTAL=$(jq -er '.id | select(length==64)' "$WORK/incremental.json")
test "$FULL" != "$INCREMENTAL"
"$CLI" storage verify-chain --root "$WORK/encrypted-store" --identity "$WORK/identity" --id "$INCREMENTAL" --json >/dev/null
TAG="mb-lustre-ci-$(date +%s)-$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')"
FULL_DEST="$LUSTRE_RESTORE_MOUNT/$TAG-full"
INCREMENTAL_DEST="$LUSTRE_RESTORE_MOUNT/$TAG-incremental"
restore_req(){
 jq -n --arg p "$WORK/rw-profile.json" --arg r "$WORK/encrypted-store" --arg i "$WORK/identity" --arg sid "$SID" --arg b "$1" --arg n "$2" --arg c "NEW-TREE:lustre:$(findmnt -rn --mountpoint "$LUSTRE_RESTORE_MOUNT" -o ID):$1:$2" '{operation:"tree-restore-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,backup_id:$b,filename:$n,confirm:$c,publication:"auto",exclusive_writer_attested:true}'
}
restore_req "$FULL" "$TAG-full" > "$WORK/restore-full.json"
restore_req "$INCREMENTAL" "$TAG-incremental" > "$WORK/restore-inc.json"
"$CLI" plugins restore "${ALIAS[@]}" --signed-request "$WORK/restore-full.json" >/dev/null
"$CLI" plugins restore "${ALIAS[@]}" --signed-request "$WORK/restore-inc.json" >/dev/null
for file in README.txt payload/removed.bin payload/stripe.bin; do
  cmp "$LUSTRE_FULL_MOUNT/$file" "$FULL_DEST/field/lustre/$file"
done
for file in README.txt payload/new.bin payload/stripe.bin; do
  cmp "$LUSTRE_INCREMENTAL_MOUNT/$file" "$INCREMENTAL_DEST/field/lustre/$file"
done
test ! -e "$INCREMENTAL_DEST/field/lustre/payload/removed.bin"
if "$CLI" plugins restore "${ALIAS[@]}" --signed-request "$WORK/restore-full.json" >/dev/null 2>&1; then
  echo "FAIL: existing Lustre destination overwritten" >&2; exit 1
fi
# Recovery fidelity is independently mandatory; current generic Rust file-byte
# preview is not assumed to preserve these attributes.
for pair in "$LUSTRE_FULL_MOUNT|$FULL_DEST" "$LUSTRE_INCREMENTAL_MOUNT|$INCREMENTAL_DEST"; do
  SRC=${pair%%|*}; DST=${pair#*|}
  A="$SRC/payload/stripe.bin"; B="$DST/field/lustre/payload/stripe.bin"
  [[ "$(stat -c '%a:%u:%g:%Y' "$A")" == "$(stat -c '%a:%u:%g:%Y' "$B")" ]] || { echo "FAIL: Lustre mode/owner/mtime not preserved" >&2; exit 1; }
  SRC_ACL=$(getfacl -cp "$A") || { echo "FAIL: cannot read source Lustre ACL" >&2; exit 1; }
  DST_ACL=$(getfacl -cp "$B") || { echo "FAIL: cannot read recovered Lustre ACL" >&2; exit 1; }
  [[ "$SRC_ACL" == "$DST_ACL" ]] || { echo "FAIL: Lustre POSIX ACL not preserved" >&2; exit 1; }
  SRC_XATTR=$(getfattr --only-values -n user.multi_backup_ci "$A") || { echo "FAIL: source Lustre xattr fixture missing" >&2; exit 1; }
  DST_XATTR=$(getfattr --only-values -n user.multi_backup_ci "$B") || { echo "FAIL: recovered Lustre xattr missing" >&2; exit 1; }
  [[ "$SRC_XATTR" == "$DST_XATTR" ]] || { echo "FAIL: Lustre xattr not preserved" >&2; exit 1; }
  SRC_STRIPE=$(lfs getstripe -c "$A") || { echo "FAIL: cannot inspect source Lustre stripe" >&2; exit 1; }
  DST_STRIPE=$(lfs getstripe -c "$B") || { echo "FAIL: cannot inspect restored Lustre stripe" >&2; exit 1; }
  [[ "$SRC_STRIPE" == "$DST_STRIPE" ]] || { echo "FAIL: Lustre stripe-count not preserved" >&2; exit 1; }
done
echo "PASS genuine Lustre field acceptance: full/incremental encrypted store, new-target restore, bytes, ACL/xattr/mode/mtime/owner and striping"
echo "Lustre restore evidence retained at: $FULL_DEST and $INCREMENTAL_DEST"
echo "Full ID: $FULL"
echo "Incremental ID: $INCREMENTAL"
