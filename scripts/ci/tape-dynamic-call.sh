#!/usr/bin/env bash
# Disposable CI-only adapter; not shipped as legacy CLI fallback.
set -Eeuo pipefail
umask 077
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
CLI="$ROOT/rust/target/debug/multi-backup-native"
MB_TASK_HOST="$ROOT/rust/target/debug/multi-backup-plugin-host"
MB_TASK_ROOT="$1"; shift
MB_TASK_ID=tape-library
source "$ROOT/scripts/ci/signed-task-fixture.sh"
if [[ "$1" == setup ]]; then
  mb_sign_fixture tape-library "$ROOT/rust/target/release/libmulti_backup_plugin_tape_library.so" "$MB_TASK_ROOT" '["b-out","r-in"]'
  exit
fi
verb="$1";shift
action="${verb#tape-}"
case "$action" in
 write|span-plan|span-write|robot-load|robot-unload) role=b-out;;
 read|list|span-read|span-assemble|robot-inventory) role=r-in;;
 *) exit 2;;
esac
request=$(jq -cn --arg action "$action" '{action:$action}')
while (($#)); do
  flag="$1"; shift
  if [[ "$flag" == --json ]];then continue;fi
  (($#)) || exit 2
  value="$1";shift
  case "$flag" in
    --max-transfer-bps) key=rate;;
    --mount|--volume|--confirm-volume|--filename|--archive|--identity|--recipient|--volumes|--max-part-bytes|--plan|--parts-dir|--changer|--serial|--slot|--drive|--confirm) key="${flag#--}"; key="${key//-/_}";;
    *) exit 2;;
  esac
  case "$key" in
    max_part_bytes|rate|slot|drive) request=$(jq -c --arg k "$key" --argjson v "$value" '.+{($k):$v}' <<< "$request");;
    volumes) request=$(jq -c --arg k "$key" --arg v "$value" '.+{($k):($v|split(","))}' <<< "$request");;
    *) request=$(jq -c --arg k "$key" --arg v "$value" '.+{($k):$v}' <<< "$request");;
  esac
done
mb_task "$role" "$request"
