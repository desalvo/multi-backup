#!/usr/bin/env bash
# Disposable GitHub-hosted CI; never bind an external listener or use real secrets.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
P=""
cleanup(){
 if test -n "$P";then kill "$P" 2>/dev/null||true;wait "$P" 2>/dev/null||true;fi
 if mountpoint -q "$W/ram";then umount "$W/ram";fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram" "$W/store" "$W/exports" "$W/job-journal"
mount -t ramfs -o nodev,nosuid,noexec ramfs "$W/ram";chmod 700 "$W/ram"
CLI="$(realpath rust/target/debug/multi-backup-native)"
SERVER="$(realpath rust-server/target/debug/multi-backup-server)"
source scripts/ci/signed-task-fixture.sh
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
mb_sign_fixture sqlite rust/target/release/libmulti_backup_plugin_sqlite.so "$W" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
sqlite3 "$W/source.db" "CREATE TABLE proof(value TEXT);INSERT INTO proof VALUES('signed-server-fixture');"
jq -n --arg ram "$W/ram" --arg src "$W/source.db" '{ram_stage:$ram,source:$src}' > "$W/source.json"
jq -n --arg ram "$W/ram" --arg dst "$W/restored.db" '{ram_stage:$ram,destination:$dst}' > "$W/restore.json"
jq -n --arg p "$W/source.json" --arg r "$(age-keygen -y "$W/key")" --arg d "$W/db.age" '{profile:$p,recipient:$r,destination:$d}' > "$W/backup.request"
DIGEST=$(jq -er '.approved.sqlite.sha256' "$W/policy.json")
task(){
 jq -n --arg role "$1" --arg digest "$DIGEST" --arg request "$2" --arg hash "$(sha256sum "$2"|cut -d' ' -f1)" '{plugin:"sqlite",role:$role,digest:$digest,request:$request,request_sha256:$hash,timeout_seconds:120}'
}
jq -n --argjson t "$(task b-in "$W/backup.request")" '{schema:1,tasks:{backup:$t}}' > "$W/tasks.json"
# Synthetic account only. Real random gate and recovery approvals never logged.
PASSWORD='disposable-ci-test-only-password'
/usr/bin/python3 -c 'from argon2 import PasswordHasher; print(PasswordHasher().hash("disposable-ci-test-only-password"))' > "$W/admin-hash"
GATE=$(openssl rand -hex 32);APPROVAL=$(openssl rand -hex 32)
printf '%s\n' "$GATE" > "$W/gate";printf '%s\n' "$APPROVAL" > "$W/approval"
export MULTI_BACKUP_ADMIN_USER=ciadmin MULTI_BACKUP_ADMIN_HASH_FILE="$W/admin-hash" MULTI_BACKUP_PUBLIC_ORIGIN=https://backup.example.invalid MULTI_BACKUP_HARDENED_MODE=true
export MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE="$W/gate" MULTI_BACKUP_RECOVERY_SECRET_FILE="$W/approval"
export MULTI_BACKUP_DATA_ROOT="$W/store" MULTI_BACKUP_EXPORT_ROOT="$W/exports" MULTI_BACKUP_AUDIT_LOG="$W/audit.jsonl"
export MULTI_BACKUP_PLUGIN_DIR="$W/modules" MULTI_BACKUP_PLUGIN_POLICY="$W/policy.json" MULTI_BACKUP_DYNAMIC_TASKS="$W/tasks.json" MULTI_BACKUP_PLUGIN_HOST="$MB_TASK_HOST"
export MULTI_BACKUP_DYNAMIC_JOURNAL="$W/job-journal"
export MULTI_BACKUP_BIND=127.0.0.1:8080
"$SERVER" > "$W/server.log" 2>&1 & P=$!
BASE=http://127.0.0.1:8080; ORIGIN="$MULTI_BACKUP_PUBLIC_ORIGIN"
for n in $(seq 1 60);do if curl -fsS --max-time 1 "$BASE/healthz" >/dev/null 2>&1;then break;fi;kill -0 "$P";sleep 1;done
curl -fsS "$BASE/healthz" >/dev/null
expect(){
 local wanted="$1";shift
 local actual
 local invocation="${JOB_OVERRIDE:-$(openssl rand -hex 16)}"
 actual=$(curl -sS --max-time 150 -H "X-MB-Invocation: $invocation" -o "$W/response" -w '%{http_code}' "$@")
 if test "$actual" != "$wanted";then echo "HTTP test expected $wanted got $actual";return 1;fi
}
endpoint="$BASE/api/plugins/dynamic/tasks"
expect 404 "$endpoint"
expect 401 -H "X-Multi-Backup-Private-Gate: $GATE" "$endpoint"
curl -sS --max-time 10 -D "$W/login-headers" -o /dev/null -H "X-Multi-Backup-Private-Gate: $GATE" -H "Origin: $ORIGIN" --data-urlencode "username=ciadmin" --data-urlencode "password=$PASSWORD" "$BASE/login"
COOKIE=$(sed -nE 's/^[Ss]et-[Cc]ookie: (mb_session=[^;]*);.*/\1/p' "$W/login-headers")
test -n "$COOKIE"
AUTH=(-H "X-Multi-Backup-Private-Gate: $GATE" -H "Cookie: $COOKIE")
curl -fsS "${AUTH[@]}" "$BASE/" > "$W/dashboard"
CSRF=$(sed -nE 's/.*name="csrf-token" content="([a-f0-9]+)".*/\1/p' "$W/dashboard");test "${#CSRF}" = 64
expect 200 "${AUTH[@]}" "$endpoint"
jq -e '.enabled and (.tasks|length==1)' "$W/response" >/dev/null
if grep -F "$W" "$W/response";then echo 'FAIL task path disclosed';exit 1;fi
REV=$(jq -er '.tasks[0].revision' "$W/response")
BODY=$(jq -n --arg c "RUN:backup:$REV" '{confirm:$c}')
POST=(-H 'Content-Type: application/json' --data "$BODY")
expect 403 "${AUTH[@]}" "${POST[@]}" "$endpoint/backup/run"
expect 403 "${AUTH[@]}" -H "Origin: $ORIGIN" -H "X-CSRF-Token: $CSRF" "${POST[@]}" "$endpoint/backup/run"
APPROVED=("${AUTH[@]}" -H "Origin: $ORIGIN" -H "X-CSRF-Token: $CSRF" -H "X-Multi-Backup-Recovery-Authorization: $APPROVAL" -H 'Content-Type: application/json')
expect 422 "${APPROVED[@]}" --data '{"confirm":"wrong"}' "$endpoint/backup/run"
cp "$W/backup.request" "$W/request.orig";printf ' ' >> "$W/backup.request"
expect 422 "${APPROVED[@]}" --data "$BODY" "$endpoint/backup/run"
mv "$W/request.orig" "$W/backup.request"
cp "$W/policy.json" "$W/policy.orig";jq --arg d "$DIGEST" '.revoked_digests=[$d]' "$W/policy.orig" > "$W/policy.json"
expect 422 "${APPROVED[@]}" --data "$BODY" "$endpoint/backup/run"
mv "$W/policy.orig" "$W/policy.json"
test ! -e "$W/db.age"
JOB_OVERRIDE=$(openssl rand -hex 16)
expect 200 "${APPROVED[@]}" --data "$BODY" "$endpoint/backup/run"
jq -e '.completed and .receipt.online_backup and .receipt.integrity_check' "$W/response" >/dev/null
cp "$W/response" "$W/backup-receipt.json"
expect 409 "${APPROVED[@]}" --data "$BODY" "$endpoint/backup/run"
expect 200 "${AUTH[@]}" "$BASE/api/plugins/dynamic/jobs/$JOB_OVERRIDE"
jq -e '.state=="completed" and .task=="backup"' "$W/response" >/dev/null
unset JOB_OVERRIDE
cp "$W/backup-receipt.json" "$W/response"
BYTES=$(jq -er '.receipt.bytes' "$W/response");SHA=$(jq -er '.receipt.sha256' "$W/response")
jq -n --arg p "$W/restore.json" --arg a "$W/db.age" --arg i "$W/key" --argjson b "$BYTES" --arg sha "$SHA" --arg c "NEW-SQLITE:$W/restored.db" '{profile:$p,archive:$a,identity:$i,bytes:$b,sha256:$sha,confirm:$c}' > "$W/restore.request"
jq -n --argjson t "$(task r-out "$W/restore.request")" '{schema:1,tasks:{restore:$t}}' > "$W/tasks.new";mv "$W/tasks.new" "$W/tasks.json"
expect 422 "${APPROVED[@]}" --data "$BODY" "$endpoint/backup/run"
expect 200 "${AUTH[@]}" "$endpoint"
REV=$(jq -er '.tasks[0].revision' "$W/response")
BODY=$(jq -n --arg c "RUN:restore:$REV" '{confirm:$c}')
expect 403 "${AUTH[@]}" -H "Origin: $ORIGIN" -H "X-CSRF-Token: $CSRF" -H 'Content-Type: application/json' --data "$BODY" "$endpoint/restore/run"
expect 200 "${APPROVED[@]}" --data "$BODY" "$endpoint/restore/run"
jq -e '.completed and .receipt.create_only and .receipt.age_authenticated' "$W/response" >/dev/null
test "$(sqlite3 -readonly "$W/restored.db" 'SELECT value FROM proof')" = signed-server-fixture
expect 422 "${APPROVED[@]}" --data "$BODY" "$endpoint/restore/run"
if grep -F "$W" "$W/job-journal/"*;then echo 'FAIL journal path disclosed';exit 1;fi
if grep -F "$W" "$W/audit.jsonl";then echo 'FAIL sensitive audit path';exit 1;fi
echo 'PASS signed native SQLite via hardened server HTTP, session, CSRF, recovery approval, pinned request, revocation and independent readback'
