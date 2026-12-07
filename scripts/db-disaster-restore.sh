#!/usr/bin/env bash
# Explicit, fail-closed DR onto a NEW EMPTY PostgreSQL logical cluster.
# Never stop Patroni, drop a database, overwrite local stores or contact
# a remote personal backup source implicitly.
set -Eeuo pipefail
umask 077
if [ "${MULTI_BACKUP_DR_CONFIRMATION:-}" != "ISOLATED-NEW-EMPTY-CLUSTER" ];then
  echo "REFUSED: disaster recovery requires an isolated NEW EMPTY PostgreSQL cluster" >&2
  exit 3
fi
: "${MULTI_BACKUP_DR_DB_TARGET_DSN:?New EMPTY PostgreSQL target DSN required}"
: "${MULTI_BACKUP_DR_DB_WORM_PROFILE:?Owner-private signed DB WORM recovery profile required}"
: "${MULTI_BACKUP_DR_DB_MANIFEST_VERSION:?Independently escrowed DB manifest version required}"
: "${MULTI_BACKUP_DR_PLUGIN_DIR:?Approved signed module directory required}"
: "${MULTI_BACKUP_DR_PLUGIN_POLICY:?Approved signed module policy required}"
: "${MULTI_BACKUP_DR_PLUGIN_HOST:?Approved signed module host required}"
: "${MULTI_BACKUP_DR_DB_SNAPSHOT_ID:?Database backup id required}"
: "${MULTI_BACKUP_DR_AGE_IDENTITY:?Offline age identity required}"
: "${MULTI_BACKUP_DR_STAGE_ROOT:?Private new empty DR staging root required}"
if [ -n "${MULTI_BACKUP_DR_DATA_ID:-}" ];then
  : "${MULTI_BACKUP_DR_DATA_WORM_PROFILE:?Paired signed data WORM recovery profile required}"
  : "${MULTI_BACKUP_DR_DATA_MANIFEST_VERSION:?Independently escrowed data manifest version required}"
elif [ -n "${MULTI_BACKUP_DR_DATA_MANIFEST_VERSION:-}" ];then
  echo "REFUSED: data manifest pin requires a paired data snapshot ID" >&2
  exit 3
fi
for cmd in age psql pg_restore multi-backup-native jq;do command -v "$cmd" >/dev/null;done
timeout="${MULTI_BACKUP_DR_TASK_TIMEOUT_SECONDS:-300}"
[[ "$timeout" =~ ^[0-9]{1,4}$ ]] && (( 10#$timeout >= 1 && 10#$timeout <= 1800 )) || { echo "REFUSED: signed task timeout must be 1..1800 seconds" >&2;exit 3; }
for path in "$MULTI_BACKUP_DR_PLUGIN_DIR" "$MULTI_BACKUP_DR_PLUGIN_POLICY" "$MULTI_BACKUP_DR_PLUGIN_HOST" "$MULTI_BACKUP_DR_DB_WORM_PROFILE" "$MULTI_BACKUP_DR_AGE_IDENTITY";do
  [[ "$path" = /* ]] || { echo "REFUSED: absolute signed runtime/profile paths required" >&2;exit 3; }
done
if [[ -n "${MULTI_BACKUP_DR_DATA_ID:-}" ]];then
  [[ "$MULTI_BACKUP_DR_DATA_WORM_PROFILE" = /* ]] || exit 3
fi
if command -v systemctl >/dev/null;then
  if systemctl -q is-active multi-backup-server.service;then
    echo "REFUSED: stop all Multi Backup applications BEFORE database recovery" >&2;exit 3
  fi
fi
test -f "$MULTI_BACKUP_DR_AGE_IDENTITY"
test -d "$MULTI_BACKUP_DR_STAGE_ROOT"
[ ! -L "$MULTI_BACKUP_DR_STAGE_ROOT" ]
[ "$(stat -c %a "$MULTI_BACKUP_DR_STAGE_ROOT")" = "700" ]
if [ "$(stat -c %u "$MULTI_BACKUP_DR_STAGE_ROOT")" != "$(id -u)" ];then
  echo "REFUSED: staging root must be owned by the recovery operator" >&2
  exit 3
fi
if [ -n "$(find "$MULTI_BACKUP_DR_STAGE_ROOT" -mindepth 1 -maxdepth 1 -print -quit)" ];then
  echo "REFUSED: DR staging root must be empty before use" >&2
  exit 3
fi
# Refuse to connect to a PostgreSQL standby; never force a Patroni promotion.
role="$(psql "$MULTI_BACKUP_DR_DB_TARGET_DSN" -X -q -t -A -v ON_ERROR_STOP=1 \
  -c 'SELECT pg_is_in_recovery()')"
if [ "$role" != f ];then
  echo "REFUSED: DR database target is a replica or unavailable" >&2;exit 3
fi
# Refuse to restore into an existing logical schema containing any user table.
tables="$(psql "$MULTI_BACKUP_DR_DB_TARGET_DSN" -X -q -t -A -v ON_ERROR_STOP=1 \
  -c "SELECT count(*) FROM pg_catalog.pg_class c
   JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace
   WHERE c.relkind IN ('r','p','m') AND n.nspname NOT IN
   ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg_toast%'")"
if [ "$tables" != 0 ];then
  echo "REFUSED: PostgreSQL restore target already contains user objects" >&2;exit 3
fi
# Verify both exact immutable archives before any database rows are modified.
# Materialize only private requests and verified receipts. Preserve stage for
# operator reconciliation on ambiguous timeout; never retry implicitly.
work="$(mktemp -d "$MULTI_BACKUP_DR_STAGE_ROOT/dr-XXXXXXXX")"
chmod 0700 "$work"
trap 'echo "DR staging directory retained for operator inspection: $work" >&2' EXIT
signed_recovery(){
  local request="$1"
  (
    unset AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN
    unset MB_WORM_WRITER_ACCESS_KEY_ID MB_WORM_WRITER_SECRET_ACCESS_KEY MB_WORM_RECOVERY_ACCESS_KEY_ID MB_WORM_RECOVERY_SECRET_ACCESS_KEY
    multi-backup-native plugins dynamic-execute --module anti-ransomware-vault --role r-in \
      --module-root "$MULTI_BACKUP_DR_PLUGIN_DIR" --policy "$MULTI_BACKUP_DR_PLUGIN_POLICY" \
      --host "$MULTI_BACKUP_DR_PLUGIN_HOST" --timeout-seconds "$timeout" --request "$request" --json
  )
}
adopt(){
  local kind="$1" profile="$2" id="$3" version="$4"
  jq -n --arg p "$profile" --arg k "$MULTI_BACKUP_DR_AGE_IDENTITY" --arg id "$id" --arg v "$version" --arg c "ADOPT-WORM:$id:$version" \
    '{operation:"worm-adopt-receipt-v1",profile:$p,identity:$k,backup_id:$id,manifest_version:$v,confirm:$c}' > "$work/$kind-adopt.json"
  signed_recovery "$work/$kind-adopt.json" > "$work/$kind-verified.json"
  jq -e --arg id "$id" --arg v "$version" 'select(.plugin=="anti-ransomware-vault" and .direction=="r-in" and .operation=="worm-adopt-receipt-v1" and .verified and .compliance_locked and (.plaintext_published|not) and .record.id==$id and .record.manifest_version==$v)|.record' "$work/$kind-verified.json" > "$work/$kind-receipt.json"
}
restore_pinned(){
  local kind="$1" profile="$2" id="$3"
  jq -n --arg p "$profile" --arg k "$MULTI_BACKUP_DR_AGE_IDENTITY" --arg r "$work/$kind-receipt.json" --arg d "$work/$kind" --arg c "RECOVER-WORM:$id:$work/$kind" \
    '{profile:$p,identity:$k,receipt:$r,destination:$d,confirm:$c}' > "$work/$kind-restore.json"
  signed_recovery "$work/$kind-restore.json" > "$work/$kind-restored.json"
  jq -e --arg id "$id" '.plugin=="anti-ransomware-vault" and .direction=="r-in" and .id==$id and .verified and .create_only and .compliance_locked' "$work/$kind-restored.json" >/dev/null
}
adopt db "$MULTI_BACKUP_DR_DB_WORM_PROFILE" "$MULTI_BACKUP_DR_DB_SNAPSHOT_ID" "$MULTI_BACKUP_DR_DB_MANIFEST_VERSION"
if [ -n "${MULTI_BACKUP_DR_DATA_ID:-}" ];then
  adopt data "$MULTI_BACKUP_DR_DATA_WORM_PROFILE" "$MULTI_BACKUP_DR_DATA_ID" "$MULTI_BACKUP_DR_DATA_MANIFEST_VERSION"
fi
restore_pinned db "$MULTI_BACKUP_DR_DB_WORM_PROFILE" "$MULTI_BACKUP_DR_DB_SNAPSHOT_ID"
mapfile -d '' -t db_files < <(find "$work/db" -type f -name internal-postgresql.dump.age -print0)
if [ "${#db_files[@]}" -ne 1 ];then
  echo "REFUSED: immutable archive missing exactly one encrypted PostgreSQL dump" >&2
  exit 1
fi
if [ -n "${MULTI_BACKUP_DR_DATA_ID:-}" ];then
  # Destination is a NEW directory, not the old primary node data root.
  restore_pinned data "$MULTI_BACKUP_DR_DATA_WORM_PROFILE" "$MULTI_BACKUP_DR_DATA_ID"
fi
# The inner age envelope is authenticated and streamed directly into
# pg_restore; there is NO plaintext PostgreSQL dump on local disk.
age --decrypt --identity "$MULTI_BACKUP_DR_AGE_IDENTITY" "${db_files[0]}" |
 pg_restore --dbname "$MULTI_BACKUP_DR_DB_TARGET_DSN" --single-transaction \
   --exit-on-error --no-owner --no-acl
echo "DB logical restore completed into new empty cluster. Data archive (if requested) staged: $work"
echo "DO NOT enable servers until matching data snapshots, ownership and logical integrity have been independently validated"
