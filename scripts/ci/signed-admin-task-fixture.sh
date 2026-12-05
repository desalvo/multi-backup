#!/usr/bin/env bash
# Sourced only by disposable genuine service acceptance scripts.
# Existing signed package/policy is reused. No provider credentials are
# transmitted to the browser or exported in the server journal.
mb_server_stop(){
 if test -n "${MB_SERVER_PID:-}";then
  kill "$MB_SERVER_PID" 2>/dev/null || true
  wait "$MB_SERVER_PID" 2>/dev/null || true
  MB_SERVER_PID=""
 fi
}
mb_server_expect(){
 local wanted="$1";shift
 local actual
 actual=$(curl -sS --max-time 150 -H "X-MB-Invocation: ${MB_SERVER_INVOCATION:-$(openssl rand -hex 16)}" -o "$MB_SERVER_DIR/response" -w '%{http_code}' "$@") || return 1
 if test "$actual" != "$wanted";then echo "FAIL hardened server expected $wanted got $actual" >&2;return 1;fi
}
mb_server_start(){
 test -n "${MB_TASK_ROOT:-}" && test -n "${MB_TASK_ID:-}" || return 1
 MB_SERVER_DIR="$MB_TASK_ROOT/admin-route"
 mkdir -m 700 "$MB_SERVER_DIR" "$MB_SERVER_DIR/store" "$MB_SERVER_DIR/exports" "$MB_SERVER_DIR/journal"
 local server
 server="$(realpath rust-server/target/debug/multi-backup-server)"
 test -x "$server"
 MB_SERVER_BASE=http://127.0.0.1:18080
 MB_SERVER_ORIGIN=https://backup.example.invalid
 MB_SERVER_ENDPOINT="$MB_SERVER_BASE/api/plugins/dynamic/tasks"
 MB_SERVER_DIGEST=$(jq -er --arg p "$MB_TASK_ID" '.approved[$p].sha256' "$MB_TASK_ROOT/policy.json")
 printf '%s\n' '{"schema":1,"tasks":{}}' > "$MB_SERVER_DIR/tasks.json"
 local password="disposable-ci-test-only-password" gate approval
 python3 -c 'from argon2 import PasswordHasher; print(PasswordHasher().hash("disposable-ci-test-only-password"))' > "$MB_SERVER_DIR/admin-hash"
 gate=$(openssl rand -hex 32);approval=$(openssl rand -hex 32)
 printf '%s\n' "$gate" > "$MB_SERVER_DIR/gate"
 printf '%s\n' "$approval" > "$MB_SERVER_DIR/approval"
 # Curl receives the synthetic headers from owner-private files, not argv.
 printf 'X-Multi-Backup-Private-Gate: %s\n' "$gate" > "$MB_SERVER_DIR/gate-header"
 (
   export MULTI_BACKUP_ADMIN_USER=ciadmin MULTI_BACKUP_ADMIN_HASH_FILE="$MB_SERVER_DIR/admin-hash" MULTI_BACKUP_PUBLIC_ORIGIN="$MB_SERVER_ORIGIN" MULTI_BACKUP_HARDENED_MODE=true
   export MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE="$MB_SERVER_DIR/gate" MULTI_BACKUP_RECOVERY_SECRET_FILE="$MB_SERVER_DIR/approval"
   export MULTI_BACKUP_DATA_ROOT="$MB_SERVER_DIR/store" MULTI_BACKUP_EXPORT_ROOT="$MB_SERVER_DIR/exports" MULTI_BACKUP_AUDIT_LOG="$MB_SERVER_DIR/audit.jsonl"
   export MULTI_BACKUP_PLUGIN_DIR="$MB_TASK_ROOT/modules" MULTI_BACKUP_PLUGIN_POLICY="$MB_TASK_ROOT/policy.json" MULTI_BACKUP_DYNAMIC_TASKS="$MB_SERVER_DIR/tasks.json" MULTI_BACKUP_PLUGIN_HOST="$MB_TASK_HOST"
   export MULTI_BACKUP_DYNAMIC_JOURNAL="$MB_SERVER_DIR/journal" MULTI_BACKUP_BIND=127.0.0.1:18080
   exec "$server"
 ) > "$MB_SERVER_DIR/server.log" 2>&1 & MB_SERVER_PID=$!
 for n in $(seq 1 60);do
  if curl -fsS --max-time 1 "$MB_SERVER_BASE/healthz" >/dev/null 2>&1;then break;fi
  kill -0 "$MB_SERVER_PID";sleep 1
 done
 curl -fsS "$MB_SERVER_BASE/healthz" >/dev/null
 mb_server_expect 404 "$MB_SERVER_ENDPOINT"
 mb_server_expect 401 -H "@$MB_SERVER_DIR/gate-header" "$MB_SERVER_ENDPOINT"
 printf '%s' "$password" > "$MB_SERVER_DIR/login-password"
 curl -sS --max-time 10 -D "$MB_SERVER_DIR/login-headers" -o /dev/null -H "@$MB_SERVER_DIR/gate-header" -H "Origin: $MB_SERVER_ORIGIN" --data-urlencode "username=ciadmin" --data-urlencode "password@$MB_SERVER_DIR/login-password" "$MB_SERVER_BASE/login"
 local cookie csrf
 cookie=$(sed -nE 's/^[Ss]et-[Cc]ookie: (mb_session=[^;]*);.*/\1/p' "$MB_SERVER_DIR/login-headers")
 test -n "$cookie"
 cat "$MB_SERVER_DIR/gate-header" > "$MB_SERVER_DIR/auth-headers"
 printf 'Cookie: %s\n' "$cookie" >> "$MB_SERVER_DIR/auth-headers"
 curl -fsS -H "@$MB_SERVER_DIR/auth-headers" "$MB_SERVER_BASE/" > "$MB_SERVER_DIR/dashboard"
 csrf=$(sed -nE 's/.*name="csrf-token" content="([a-f0-9]+)".*/\1/p' "$MB_SERVER_DIR/dashboard")
 test "${#csrf}" = 64
 cat "$MB_SERVER_DIR/auth-headers" > "$MB_SERVER_DIR/csrf-headers"
 printf 'Origin: %s\nX-CSRF-Token: %s\nContent-Type: application/json\n' "$MB_SERVER_ORIGIN" "$csrf" >> "$MB_SERVER_DIR/csrf-headers"
 cat "$MB_SERVER_DIR/csrf-headers" > "$MB_SERVER_DIR/approved-headers"
 printf 'X-Multi-Backup-Recovery-Authorization: %s\n' "$approval" >> "$MB_SERVER_DIR/approved-headers"
 mb_server_expect 200 -H "@$MB_SERVER_DIR/auth-headers" "$MB_SERVER_ENDPOINT"
 jq -e '.enabled and (.tasks|length==0)' "$MB_SERVER_DIR/response" >/dev/null
}
mb_server_task(){
 local role="$1" payload="$2" request rev invocation
 case "$role" in b-in|r-out) ;; *) return 1;; esac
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
