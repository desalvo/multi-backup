#!/usr/bin/env bash
# No real infrastructure or tokens. Validate broker role and request boundaries.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
for id in github kubernetes anti-ransomware-vault icloud;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/signed-$id";mkdir -m 700 "$MB_TASK_ROOT"
 roles='["b-in","r-out"]'
 if test "$id" = anti-ransomware-vault;then roles='["b-out","r-in"]';fi
 if test "$id" = icloud;then roles='["b-in","r-in"]';fi
 lib="${id//-/_}"
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$lib.so" "$MB_TASK_ROOT" "$roles"
 for role in b-in b-out r-in r-out;do
  if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL empty request $id $role";exit 1;fi
 done
done
echo 'PASS signed service boundaries; actual provider acceptance remains pending'
