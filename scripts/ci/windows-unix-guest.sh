#!/bin/bash
# This entire guest is disposed of by the native Windows runner.
set -euo pipefail
umask 077
export PATH=/usr/lib/postgresql/16/bin:/usr/sbin:/usr/bin:/bin
command -v runuser >/dev/null
[[ "$(id -u)" == 0 && "$1" =~ ^/mnt/c/mb-ci-[a-f0-9]{32}/exchange$ && -d "$1" ]]
export MB_WINDOWS_EXCHANGE="$1"
[[ "$(cat /opt/source)" == "$2" ]]
root=$(mktemp -d)
export MB_HTTPS_ROOT="$root" MULTI_BACKUP_AGENT_UPLOAD_ROOT="$root/server"
mkdir "$root/server"
pgdir=$(mktemp -d)
chown postgres "$pgdir"
trap 'runuser -u postgres -- pg_ctl -D "$pgdir/data" -m fast -w stop >/dev/null || true' EXIT
cd /tmp
openssl rand -hex 32 > "$pgdir/password"
chown postgres "$pgdir/password"
runuser -u postgres -- initdb -D "$pgdir/data" --locale=C --encoding=UTF8 --auth-host=scram-sha-256 --auth-local=peer --pwfile="$pgdir/password" --no-sync
runuser -u postgres -- pg_ctl -D "$pgdir/data" -l "$pgdir/log" -o "-h 127.0.0.1 -k $pgdir -p 5432 -c dynamic_shared_memory_type=mmap -c jit=off" -w start || { tail "$pgdir/log"; exit 1; }
runuser -u postgres -- createdb -h "$pgdir" mb_ci
runuser -u postgres -- psql -h "$pgdir" -d mb_ci -Atc 'SHOW server_version_num' | grep -Ex '16[0-9]{4}'
export MULTI_BACKUP_TEST_PG_DSN="postgresql://postgres:$(cat "$pgdir/password")@127.0.0.1:5432/mb_ci?sslmode=disable"
export MULTI_BACKUP_AGENT_RECONCILE_MAX_SECONDS=900
source /opt/fixture.sh
/opt/server-test windows_to_unix_pg16 --ignored --test-threads=1 --nocapture | tee "$root/results.log"
grep -Fxq 'MB_WINDOWS_UNIX_PG16_PASS=34' "$root/results.log"
grep -Fxq 'HTTPS_COMPARE=lost MATCH=true BOTH_RETAINED=true' "$root/results.log"
grep -Fxq 'HTTPS_COMPARE=check_remote MATCH=false BOTH_RETAINED=true' "$root/results.log"
for case in check_local_acl check_local_link; do
    grep -Fxq "HTTPS_COMPARE=$case MATCH=false BOTH_RETAINED=true" "$root/results.log"
done
touch "$1/server-ok"
