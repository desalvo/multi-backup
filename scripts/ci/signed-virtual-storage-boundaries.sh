#!/usr/bin/env bash
# Signed boundary checks only, no connection to real user infrastructure.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
for id in rbd proxmox pbs vmware ovirt alfresco;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/$id";mkdir -m 700 "$MB_TASK_ROOT"
 roles='["b-in","b-out","r-in","r-out"]'
 if test "$id" = vmware || test "$id" = ovirt;then roles='["b-in","r-out"]';fi
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$id.so" "$MB_TASK_ROOT" "$roles"
 for role in b-in b-out r-in r-out;do
  if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL empty request $id $role";exit 1;fi
 done
done
echo 'PASS signed virtual storage malformed role requests; not real provider qualification'
