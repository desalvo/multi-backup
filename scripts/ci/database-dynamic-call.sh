#!/usr/bin/env bash
# CI-only adapter, not shipped as legacy runtime fallback.
set -Eeuo pipefail
umask 077
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
CLI="$ROOT/rust/target/debug/multi-backup-native"
MB_TASK_HOST="$ROOT/rust/target/debug/multi-backup-plugin-host"
MB_TASK_ROOT="$1";MB_TASK_ID="$2";shift 2
source "$ROOT/scripts/ci/signed-task-fixture.sh"
case "$MB_TASK_ID" in postgresql|mysql);;*)exit 2;;esac
if [[ "$1" == setup ]];then
 mkdir -m 700 "$MB_TASK_ROOT"
 mb_sign_fixture "$MB_TASK_ID" "$ROOT/rust/target/release/libmulti_backup_plugin_${MB_TASK_ID}.so" "$MB_TASK_ROOT" '["b-in","r-out"]'
 exit
fi
case "$1" in database-backup)role=b-in;;database-restore-new)role=r-out;;*)exit 2;;esac
shift
request='{}'
while (($#));do
 flag="$1";shift
 if [[ "$flag" == --json ]];then continue;fi
 (($#))||exit 2
 value="$1";shift
 case "$flag" in
  --profile-json)key=profile;;
  --confirm-target)key=confirm;;
  --max-transfer-bps)key=rate;;
  --root|--identity|--label|--id)key="${flag#--}";;
  *)exit 2;;
 esac
 if [[ "$key" == rate ]];then request=$(jq -c --arg k "$key" --argjson v "$value" '.+{($k):$v}' <<< "$request")
 else request=$(jq -c --arg k "$key" --arg v "$value" '.+{($k):$v}' <<< "$request");fi
done
mb_task "$role" "$request"
