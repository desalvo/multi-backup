#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
MB_TASK_ROOT=$1
MB_TASK_ID=$2
MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
CLI=$(realpath rust/target/debug/multi-backup-native)
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-media-fixture.sh
case "$3" in
 cli) mb_task "$4" "$(cat "$5")";;
 admin)
   trap 'mb_server_stop; mv "$MB_TASK_ROOT/admin-route" "$MB_TASK_ROOT/route-$4"' EXIT
   mb_server_start
   mb_media_task "$4" "$(cat "$5")";;
 *) exit 2;;
esac
