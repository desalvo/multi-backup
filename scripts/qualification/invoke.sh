#!/usr/bin/env bash
# One-shot signed task. Never persist login headers or a signing identity.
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
 isolated)
   [[ $MB_TASK_ID =~ ^(afs|icloud)$ && $4 =~ ^(b|r)-out$ ]]
   trap 'mb_server_stop' EXIT
   mb_server_start
   request=$MB_SERVER_DIR/request.json
   cp "$5" "$request"
   jq -n --arg p "$MB_TASK_ID" --arg r "$4" --arg d "$MB_SERVER_DIGEST" --arg q "$request" \
     --arg h "$(sha256sum "$request"|cut -d' ' -f1)" \
     '{schema:1,tasks:{proof:{plugin:$p,role:$r,digest:$d,request:$q,request_sha256:$h,timeout_seconds:30}}}' > "$MB_SERVER_DIR/tasks.json"
   mb_server_expect 200 -H "@$MB_SERVER_DIR/auth-headers" "$MB_SERVER_ENDPOINT"
   rev=$(jq -er --arg p "$MB_TASK_ID" --arg r "$4" '.tasks[0]|select(.plugin==$p and .role==$r)|.revision' "$MB_SERVER_DIR/response")
   jq -n --arg c "RUN:proof:$rev" '{confirm:$c}' > "$MB_SERVER_DIR/proof"
   mb_server_expect 403 -H "@$MB_SERVER_DIR/approved-headers" --data-binary "@$MB_SERVER_DIR/proof" "$MB_SERVER_ENDPOINT/proof/run"
   mb_server_stop
   mv "$MB_SERVER_DIR" "$(mktemp -d "$MB_TASK_ROOT/completed.XXXXXXXX")/route"
   mb_task "$4" "$(cat "$5")";;
 admin)
   trap 'mb_server_stop' EXIT
   mb_server_start
   mb_media_task "$4" "$(cat "$5")"
   mb_server_stop
   mv "$MB_SERVER_DIR" "$(mktemp -d "$MB_TASK_ROOT/completed.XXXXXXXX")/route";;
 *) exit 2;;
esac
