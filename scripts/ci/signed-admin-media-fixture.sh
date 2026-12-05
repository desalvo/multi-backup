#!/usr/bin/env bash
# CI-only extension of the existing hardened route for other roles. Keep
# the already-qualified fixture byte-for-byte unchanged.
source scripts/ci/signed-admin-task-fixture.sh
mb_media_task(){
 local role="$1" payload="$2" request rev invocation
 case "$role" in b-in|b-out|r-in|r-out) ;; *) return 1;; esac
 test -n "${MB_SERVER_PID:-}" && kill -0 "$MB_SERVER_PID" || return 1
 request=$(mktemp "$MB_SERVER_DIR/request.XXXXXXXX")
 printf '%s' "$payload" > "$request"
 jq -n --arg p "$MB_TASK_ID" --arg r "$role" --arg d "$MB_SERVER_DIGEST" --arg q "$request" --arg h "$(sha256sum "$request"|cut -d' ' -f1)" '{schema:1,tasks:{proof:{plugin:$p,role:$r,digest:$d,request:$q,request_sha256:$h,timeout_seconds:120}}}' > "$MB_SERVER_DIR/tasks.new"
 mv "$MB_SERVER_DIR/tasks.new" "$MB_SERVER_DIR/tasks.json"
 mb_server_expect 200 -H "@$MB_SERVER_DIR/auth-headers" "$MB_SERVER_ENDPOINT"
 jq -e --arg p "$MB_TASK_ID" --arg r "$role" '.enabled and (.tasks|length==1) and .tasks[0].plugin==$p and .tasks[0].role==$r' "$MB_SERVER_DIR/response" >/dev/null
 if grep -Fq "$MB_TASK_ROOT" "$MB_SERVER_DIR/response";then echo 'FAIL private task path disclosed' >&2;return 1;fi
 rev=$(jq -er '.tasks[0].revision' "$MB_SERVER_DIR/response")
 jq -n --arg c "RUN:proof:$rev" '{confirm:$c}' > "$MB_SERVER_DIR/confirm.json"
 mb_server_expect 403 -H "@$MB_SERVER_DIR/csrf-headers" --data-binary "@$MB_SERVER_DIR/confirm.json" "$MB_SERVER_ENDPOINT/proof/run"
 mb_server_expect 422 -H "@$MB_SERVER_DIR/approved-headers" --data '{"confirm":"wrong"}' "$MB_SERVER_ENDPOINT/proof/run"
 # Exact request hash must be checked before invoking a signed provider.
 cp "$request" "$MB_SERVER_DIR/request.original";printf ' ' >> "$request"
 mb_server_expect 422 -H "@$MB_SERVER_DIR/approved-headers" --data-binary "@$MB_SERVER_DIR/confirm.json" "$MB_SERVER_ENDPOINT/proof/run"
 mv "$MB_SERVER_DIR/request.original" "$request"
 # The exact signed digest is revocable, even while the server is running.
 cp "$MB_TASK_ROOT/policy.json" "$MB_SERVER_DIR/policy.original"
 jq --arg d "$MB_SERVER_DIGEST" '.revoked_digests=[$d]' "$MB_SERVER_DIR/policy.original" > "$MB_TASK_ROOT/policy.json"
 mb_server_expect 422 -H "@$MB_SERVER_DIR/approved-headers" --data-binary "@$MB_SERVER_DIR/confirm.json" "$MB_SERVER_ENDPOINT/proof/run"
 mv "$MB_SERVER_DIR/policy.original" "$MB_TASK_ROOT/policy.json"
 invocation=$(openssl rand -hex 16)
 MB_SERVER_INVOCATION="$invocation" mb_server_expect 200 -H "@$MB_SERVER_DIR/approved-headers" --data-binary "@$MB_SERVER_DIR/confirm.json" "$MB_SERVER_ENDPOINT/proof/run"
 jq -e --arg p "$MB_TASK_ID" --arg r "$role" '.completed and .receipt.plugin==$p and .receipt.direction==$r' "$MB_SERVER_DIR/response" >/dev/null
 cp "$MB_SERVER_DIR/response" "$MB_SERVER_DIR/success.json"
 MB_SERVER_INVOCATION="$invocation" mb_server_expect 409 -H "@$MB_SERVER_DIR/approved-headers" --data-binary "@$MB_SERVER_DIR/confirm.json" "$MB_SERVER_ENDPOINT/proof/run"
 mb_server_expect 200 -H "@$MB_SERVER_DIR/auth-headers" "$MB_SERVER_BASE/api/plugins/dynamic/jobs/$invocation"
 jq -e '.state=="completed" and .task=="proof"' "$MB_SERVER_DIR/response" >/dev/null
 if grep -Fq "$MB_TASK_ROOT" "$MB_SERVER_DIR/journal/"* "$MB_SERVER_DIR/audit.jsonl";then echo 'FAIL private path in audit/journal' >&2;return 1;fi
 echo "PASS hardened signed server route $MB_TASK_ID $role" >&2
 jq -e '.receipt' "$MB_SERVER_DIR/success.json"
}
