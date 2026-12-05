#!/usr/bin/env bash
# CI-only adapter, not shipped as legacy runtime fallback.
set -Eeuo pipefail
umask 077
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
CLI="$ROOT/rust/target/release/multi-backup-native"
MB_TASK_HOST="$ROOT/rust/target/release/multi-backup-plugin-host"
MB_TASK_ROOT="$1";shift
MB_TASK_ID=oracle
source "$ROOT/scripts/ci/signed-task-fixture.sh"
if [[ "$1" == setup ]];then
 mkdir -m 700 "$MB_TASK_ROOT"
 mb_sign_fixture oracle "$ROOT/rust/target/release/libmulti_backup_plugin_oracle.so" "$MB_TASK_ROOT" '["b-in","r-out"]'
 exit
fi
case "$1" in
 oracle-rman-media-backup)role=b-in;request='{"completed_media_attested":true}';;
 oracle-rman-media-restore)role=r-out;request='{}';;
 *)exit 2;;
esac
shift
while (($#));do
 flag="$1";shift
 if [[ "$flag" == --json ]];then continue;fi
 (($#))||exit 2
 value="$1";shift
 case "$flag" in
 --pieces|--root|--identity|--label|--id|--destination)key="${flag#--}";;
 *)exit 2;;
 esac
 request=$(jq -c --arg k "$key" --arg v "$value" '.+{($k):$v}' <<< "$request")
done
if [[ "$role" == r-out ]];then
 request=$(jq -c '.+{confirm:("NEW-ORACLE-MEDIA:"+.destination)}' <<< "$request")
fi
payload=$(mktemp "$MB_TASK_ROOT/request.XXXXXXXX")
trap 'rm -f -- "$payload"' EXIT
printf '%s' "$request" > "$payload"
"$CLI" plugins dynamic-execute --module-root "$MB_TASK_ROOT/modules" --policy "$MB_TASK_ROOT/policy.json" --module oracle --role "$role" --host "$MB_TASK_HOST" --request "$payload" --timeout-seconds 1800 --json
