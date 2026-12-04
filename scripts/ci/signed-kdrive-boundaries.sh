#!/usr/bin/env bash
# Offline signed package rejection lab; never contacts an account.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
MB_TASK_ID=kdrive; MB_TASK_ROOT="$W/signed";mkdir -m 700 "$MB_TASK_ROOT"
mb_sign_fixture kdrive rust/target/release/libmulti_backup_plugin_kdrive.so "$MB_TASK_ROOT"
jq -n '{password:"synthetic-not-an-account"}' > "$W/credential"
jq -n --arg c "$W/config" --arg s "$W/credential" '{provider:"kdrive",access:"backup-read",config:$c,credential:$s}' > "$W/profile"
payload=$(jq -n --arg p "$W/profile" --arg d "$W/never.age" '{profile:$p,object:"fixture.bin",version:"\"fixture\"",bytes:1,sha256:"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",recipient:"age1fixture",destination:$d}')
for endpoint in 'https://124.connect.kdrive.infomaniak.com/backup/' 'https://123.connect.kdrive.infomaniak.com.evil.invalid/backup/' 'https://123.connect.kdrive.infomaniak.com/' 'https://123.connect.kdrive.infomaniak.com/a/%2e%2e/b/' 'http://123.connect.kdrive.infomaniak.com/backup/';do
 jq -n --arg e "$endpoint" '{drive_id:"123",endpoint:$e,username:"ci@example.invalid"}' > "$W/config"
 if mb_task b-in "$payload" >/dev/null 2>&1;then echo 'FAIL unsafe kDrive origin accepted';exit 1;fi
 test ! -e "$W/never.age"
done
for role in b-in b-out r-in r-out;do
 if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL empty kDrive request $role";exit 1;fi
done
echo 'PASS signed kDrive origin and request rejection; no real service qualification'
