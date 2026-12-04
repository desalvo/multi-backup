#!/usr/bin/env bash
# No network or real accounts: signed broker/profile/role rejection tests.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
printf 'synthetic-not-a-live-token' > "$W/token"
for id in google-drive onedrive dropbox box;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/signed-$id";mkdir -m 700 "$MB_TASK_ROOT"
 lib="${id//-/_}"
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$lib.so" "$MB_TASK_ROOT"
 jq -n --arg p "$id" --arg k "$W/token" '{provider:$p,principal_id:"fixture",parent_id:"folder",token_file:$k}' > "$W/config"
 jq -n --arg p "$id" --arg c "$W/config" '{provider:$p,access:"archive-write",config:$c}' > "$W/profile"
 for role in b-in b-out r-in r-out;do
  if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL empty request $id $role";exit 1;fi
 done
 payload=$(jq -n --arg p "$W/profile" --arg d "$W/never.age" '{profile:$p,id:"fixture",version:"1",bytes:1,sha256:"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",recipient:"age1fixture",destination:$d}')
 if mb_task b-in "$payload" >/dev/null 2>&1;then echo "FAIL crossed role $id";exit 1;fi
 test ! -e "$W/never.age"
done
echo 'PASS signed native cloud negative boundaries; no live account qualification'
