#!/usr/bin/env bash
# Disposable hosted SAN acceptance only. Keep the existing raw-target lab
# separate; its input must come from the actual signed B-In worker.
set -Eeuo pipefail
umask 077
test "${RUNNER_ENVIRONMENT:-}" = github-hosted
test "${GITHUB_ACTIONS:-}" = true
test "$(id -u)" = 0
ID="$1"; ROOT="$2"; ACTION="$3"
case "$ID" in iscsi|nvmeof|lvm) ;; *) exit 2;; esac
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
MB_TASK_ROOT="$ROOT/runtime"; MB_TASK_ID="$ID"
test "$(realpath "$ROOT")" = "$ROOT"
test "$(stat -c '%u:%a' "$ROOT")" = 0:700
source scripts/ci/signed-task-fixture.sh
case "$ACTION" in
 install)
  mkdir -m 700 "$MB_TASK_ROOT"
  mb_sign_fixture "$ID" "rust/target/release/libmulti_backup_plugin_$ID.so" "$MB_TASK_ROOT" '["b-in","r-out"]'
  ;;
 backup)
  mb_task b-in "$(jq -n --arg p "$4" --arg s "$5" --arg k "$6" --arg l "$7" '{profile:$p,root:$s,identity:$k,label:$l}')"
  ;;
 restore)
  mb_task r-out "$(jq -n --arg s "$4" --arg k "$5" --arg i "$6" --arg d "$7" --arg c "NEW-BLOCK-IMAGE:$ID:$7" '{root:$s,identity:$k,id:$i,destination:$d,confirm:$c}')"
  ;;
 *) exit 2;;
esac
