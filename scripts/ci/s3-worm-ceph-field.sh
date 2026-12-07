#!/usr/bin/env bash
# Real Ceph RGW S3 Object Lock field qualification. NEVER run on production.
# Private lab only: prerequisites are checked before ANY S3 PUT.
set -Eeuo pipefail
umask 077
test "${CEPH_WORM_FIELD_APPROVAL:-}" = "YES-DEDICATED-DISPOSABLE-CI-BUCKET" || {
  echo "NOT RUN: explicit disposable Ceph RGW lab approval is required" >&2; exit 3;
}
: "${CEPH_S3_VAULT_CONFIG:?NOT RUN: provide private Ceph config}"
: "${CEPH_ADMIN_ACCESS_KEY_ID:?NOT RUN: independent Ceph admin key}"
: "${CEPH_ADMIN_SECRET_ACCESS_KEY:?NOT RUN: independent Ceph admin secret}"
: "${CEPH_ADMIN_CONTROL_BUCKET:?NOT RUN: independent delete-control bucket}"
test -x rust/target/debug/multi-backup-native || {
  echo "NOT RUN: compile Rust native executable first" >&2; exit 3;
}
command -v aws >/dev/null || { echo "NOT RUN: awscli needed ONLY for adversarial test" >&2; exit 3;}
command -v age-keygen >/dev/null || { echo "NOT RUN: age needed" >&2; exit 3;}
mapfile -t FIELDS < <(python3 - "$CEPH_S3_VAULT_CONFIG" "$CEPH_ADMIN_CONTROL_BUCKET" <<'PY'
import json,sys
with open(sys.argv[1],encoding='utf-8') as f: c=json.load(f)
b=c.get("bucket","");control=sys.argv[2]
if c.get("provider")!="ceph-rgw" or not c.get("endpoint","").startswith("https://"):
    raise SystemExit("Ceph RGW HTTPS provider required")
if not b.endswith("-ci-worm") or not control.endswith("-ci-control") or b==control:
    raise SystemExit("ONLY dedicated -ci-worm and -ci-control buckets are permitted")
print(c["endpoint"]);print(b);print(c.get("prefix",""));print(control);print(c.get("region","us-east-1"))
PY
)
test "${#FIELDS[@]}" -eq 5 || { echo "NOT RUN: invalid lab config" >&2;exit 3;}
ENDPOINT="${FIELDS[0]}"; BUCKET="${FIELDS[1]}"; PREFIX="${FIELDS[2]}"
CONTROL="${FIELDS[3]}"; REGION="${FIELDS[4]}"
# Signed runtime must be preinstalled and approved independently.
: "${CEPH_WORM_FIELD_MODULE_DIR:?NOT RUN: approved module directory}"
: "${CEPH_WORM_FIELD_POLICY:?NOT RUN: independent approval policy}"
: "${CEPH_WORM_FIELD_HOST:?NOT RUN: trusted plugin host}"
: "${CEPH_WORM_FIELD_WRITER_CREDENTIAL:?NOT RUN: owner-only writer credential file}"
: "${CEPH_WORM_FIELD_RECOVERY_CREDENTIAL:?NOT RUN: owner-only recovery credential file}"
: "${CEPH_WORM_FIELD_RECEIPT_DIR:?NOT RUN: existing independent private receipt directory}"
command -v jq >/dev/null || { echo "NOT RUN: jq required" >&2; exit 3;}
for path in "$CEPH_WORM_FIELD_MODULE_DIR" "$CEPH_WORM_FIELD_POLICY" "$CEPH_WORM_FIELD_HOST" "$CEPH_WORM_FIELD_WRITER_CREDENTIAL" "$CEPH_WORM_FIELD_RECOVERY_CREDENTIAL" "$CEPH_WORM_FIELD_RECEIPT_DIR";do
  [[ "$path" = /* ]] || { echo "NOT RUN: absolute provision paths required" >&2;exit 3;}
done
test -x "$CEPH_WORM_FIELD_HOST"
test -d "$CEPH_WORM_FIELD_MODULE_DIR"
test -f "$CEPH_WORM_FIELD_POLICY"
test "$(realpath "$CEPH_WORM_FIELD_WRITER_CREDENTIAL")" != "$(realpath "$CEPH_WORM_FIELD_RECOVERY_CREDENTIAL")"
python3 - "$CEPH_WORM_FIELD_RECEIPT_DIR" "$CEPH_WORM_FIELD_WRITER_CREDENTIAL" "$CEPH_WORM_FIELD_RECOVERY_CREDENTIAL" <<'PY'
import os,stat,sys
d,w,r=sys.argv[1:]
def private(p,directory=False):
    st=os.lstat(p)
    assert os.path.realpath(p)==p and st.st_uid==os.geteuid() and st.st_mode&0o077==0
    assert (stat.S_ISDIR(st.st_mode) if directory else stat.S_ISREG(st.st_mode) and st.st_nlink==1)
private(d,True)
private(w)
private(r)
PY
TIMEOUT="${CEPH_WORM_FIELD_TIMEOUT_SECONDS:-300}"
if ! [[ "$TIMEOUT" =~ ^[0-9]{1,4}$ ]] || ! (( 10#$TIMEOUT >= 1 && 10#$TIMEOUT <= 1800 ));then
  echo "NOT RUN: timeout must be 1–1800 seconds" >&2;exit 3
fi
ROOT="$(mktemp -d)"
trap 'rm -rf -- "$ROOT"' EXIT
NATIVE=rust/target/debug/multi-backup-native
age-keygen -o "$ROOT/identity" >/dev/null 2>&1
PUBLIC="$(age-keygen -y "$ROOT/identity")"
CONF="$ROOT/ci-s3.json"
jq --arg recipient "$PUBLIC" '.recipient=$recipient|.allow_loopback_http_for_testing=false' "$CEPH_S3_VAULT_CONFIG" > "$CONF"
for role in writer recovery;do
  if [[ "$role" = writer ]];then access=archive-write;cred="$CEPH_WORM_FIELD_WRITER_CREDENTIAL";else access=recovery-read;cred="$CEPH_WORM_FIELD_RECOVERY_CREDENTIAL";fi
  jq -n --arg c "$CONF" --arg k "$cred" '{config:$c,credential:$k}' > "$ROOT/$role-inner.json"
  jq -n --arg c "$ROOT/$role-inner.json" --arg a "$access" '{provider:"anti-ransomware-vault",access:$a,config:$c}' > "$ROOT/$role-profile.json"
done
signed_task(){
  local role="$1" request="$2"
  env -u AWS_ACCESS_KEY_ID -u AWS_SECRET_ACCESS_KEY -u AWS_SESSION_TOKEN \
      -u CEPH_ADMIN_ACCESS_KEY_ID -u CEPH_ADMIN_SECRET_ACCESS_KEY \
      -u MB_WORM_WRITER_ACCESS_KEY_ID -u MB_WORM_WRITER_SECRET_ACCESS_KEY -u MB_WORM_WRITER_SESSION_TOKEN \
      -u MB_WORM_RECOVERY_ACCESS_KEY_ID -u MB_WORM_RECOVERY_SECRET_ACCESS_KEY -u MB_WORM_RECOVERY_SESSION_TOKEN \
      "$NATIVE" plugins dynamic-execute --module-root "$CEPH_WORM_FIELD_MODULE_DIR" \
      --policy "$CEPH_WORM_FIELD_POLICY" --host "$CEPH_WORM_FIELD_HOST" --module anti-ransomware-vault \
      --role "$role" --request "$request" --timeout-seconds "$TIMEOUT" --json
}
for role in b-out r-in;do
  if [[ "$role" = b-out ]];then profile="$ROOT/writer-profile.json";else profile="$ROOT/recovery-profile.json";fi
  jq -n --arg p "$profile" --arg c "PREFLIGHT-WORM:$ENDPOINT:$BUCKET:$PREFIX:$role" '{operation:"worm-preflight-v1",profile:$p,confirm:$c}' > "$ROOT/preflight.json"
  signed_task "$role" "$ROOT/preflight.json" | jq -e '.versioning_enabled and .default_compliance_lock' >/dev/null
done
# Independently prove admin delete permission on the unprotected control bucket.
printf 'control permissions\n' > "$ROOT/control.txt"
admin_aws(){
  ( unset AWS_SESSION_TOKEN
    export AWS_ACCESS_KEY_ID="$CEPH_ADMIN_ACCESS_KEY_ID" AWS_SECRET_ACCESS_KEY="$CEPH_ADMIN_SECRET_ACCESS_KEY"
    exec aws --endpoint-url "$ENDPOINT" --region "$REGION" "$@" )
}
SENTINEL="multi-backup-field-delete-control-$$"
admin_aws s3api put-object --bucket "$CONTROL" --key "$SENTINEL" --body "$ROOT/control.txt" >/dev/null
admin_aws s3api delete-object --bucket "$CONTROL" --key "$SENTINEL" >/dev/null
mkdir "$ROOT/source"
printf 'Ceph RGW genuine encrypted restore test\n' > "$ROOT/source/real.txt"
RECEIPT="$(mktemp "$CEPH_WORM_FIELD_RECEIPT_DIR/ceph-field-receipt.XXXXXXXX.json")"
echo "Independent receipt: $RECEIPT"
jq -n --arg p "$ROOT/writer-profile.json" --arg s "$ROOT/source" --arg c "NEW-WORM:$ENDPOINT:$BUCKET:$PREFIX" '{profile:$p,source:$s,confirm:$c}' > "$ROOT/backup.json"
signed_task b-out "$ROOT/backup.json" | jq -e 'select(.compliance_locked and (.writer_received_age_identity|not) and (.recovery_verified|not))|.record|select(.manifest_version and .archive_version)' > "$RECEIPT"
# The receipt directory must remain external to the lab source and temporary workspace.
# The disposable identity is removed at exit; this is a destructive lab fixture, not an operator backup.
sync -f "$RECEIPT"
ID="$(jq -er .id "$RECEIPT")";VERSION="$(jq -er .archive_version "$RECEIPT")";MANIFEST="$(jq -er .manifest_version "$RECEIPT")"
jq -n --arg p "$ROOT/recovery-profile.json" --arg r "$RECEIPT" --arg k "$ROOT/identity" --arg c "VERIFY-WORM:$ID:$MANIFEST" '{operation:"worm-verify-v1",profile:$p,receipt:$r,identity:$k,confirm:$c}' > "$ROOT/verify.json"
signed_task r-in "$ROOT/verify.json" | jq -e '.verified and .compliance_locked and (.plaintext_published|not)' >/dev/null
jq -n --arg p "$ROOT/recovery-profile.json" --arg r "$RECEIPT" --arg k "$ROOT/identity" --arg d "$ROOT/restored" --arg c "RECOVER-WORM:$ID:$ROOT/restored" '{profile:$p,receipt:$r,identity:$k,destination:$d,confirm:$c}' > "$ROOT/restore.json"
signed_task r-in "$ROOT/restore.json" | jq -e '.verified and .create_only and .compliance_locked' >/dev/null
cmp "$ROOT/source/real.txt" "$ROOT/restored/multi-backup/s3-vault/$ID/real.txt"
KEY="$(jq -er .archive_key "$RECEIPT")"
if admin_aws s3api delete-object --bucket "$BUCKET" --key "$KEY" --version-id "$VERSION" >/dev/null 2>&1;then
  echo "FAIL: independently proven admin deleted COMPLIANCE retained version" >&2;exit 1
fi
signed_task r-in "$ROOT/verify.json" | jq -e '.verified and .compliance_locked' >/dev/null
echo "PASS: Ceph RGW signed WORM, independent receipt, admin negative version-delete, verified restore"
echo "NOTE: retained test version remains until expiry; do not silently purge it"
