#!/usr/bin/env bash
# Disposable, local-only PostgreSQL physical replication integration lab.
# No production DSN, no access to production PGDATA, no automatic promotion.
set -Eeuo pipefail
umask 077
# Never inherit a service, production DSN, postmaster or socket selection.
for key in "${!PG@}"; do unset "$key"; done
test "$(id -u)" -ne 0
test "${GITHUB_ACTIONS:-}" = true
test "${RUNNER_ENVIRONMENT:-}" = github-hosted
PG=/usr/lib/postgresql/16/bin
for bin in initdb postgres pg_ctl pg_basebackup pg_verifybackup psql;do test -x "$PG/$bin";done
[[ "$("$PG/postgres" --version)" == "postgres (PostgreSQL) 16."* ]]
W=$(mktemp -d /tmp/mb-ha.XXXXXXXX)
P="$W/primary";S="$W/standby";T="$W/standby-two";R="$W/replacement";R2="$W/replacement-two"
cleanup(){
 for d in "$W/tunnel-standby" "$R2" "$R" "$T" "$S" "$P";do
  if test -f "$d/postmaster.pid";then "$PG/pg_ctl" -D "$d" -m immediate -w stop >/dev/null 2>&1 || true;fi
 done
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/primary-sock" "$W/standby-sock" "$W/standby-two-sock" "$W/replacement-sock" "$W/replacement-two-sock" "$W/tunnel-standby-sock"
# Fixture uses its own CA. The private key and database are never uploaded.
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj '/CN=MB isolated PG CI CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout "$W/ca.key" -out "$W/ca.pem" >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj '/CN=localhost' -keyout "$W/server.key" -out "$W/server.csr" >/dev/null 2>&1
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'keyUsage=critical,digitalSignature,keyEncipherment' 'extendedKeyUsage=serverAuth' 'subjectAltName=DNS:localhost,IP:127.0.0.1' > "$W/ext"
openssl x509 -req -in "$W/server.csr" -CA "$W/ca.pem" -CAkey "$W/ca.key" -CAcreateserial -days 1 -extfile "$W/ext" -out "$W/server.pem" >/dev/null 2>&1
chmod 600 "$W/server.key"
# Real mTLS client certificates, distinct identities under the fixture CA.
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'keyUsage=critical,digitalSignature' 'extendedKeyUsage=clientAuth' > "$W/client-ext"
for client in peer other;do
 openssl req -new -newkey rsa:2048 -nodes -subj "/CN=$client" -keyout "$W/$client.key" -out "$W/$client.csr" >/dev/null 2>&1
 openssl x509 -req -in "$W/$client.csr" -CA "$W/ca.pem" -CAkey "$W/ca.key" -CAcreateserial -days 1 -extfile "$W/client-ext" -out "$W/$client.pem" >/dev/null 2>&1
 chmod 600 "$W/$client.key"
done
for name in ca server peer other;do openssl x509 -in "$W/$name.pem" -outform DER -out "$W/$name.der";done
openssl pkcs8 -topk8 -nocrypt -in "$W/server.key" -outform DER -out "$W/server-key.der"
openssl pkcs8 -topk8 -nocrypt -in "$W/peer.key" -outform DER -out "$W/peer-key.der"
openssl pkcs8 -topk8 -nocrypt -in "$W/other.key" -outform DER -out "$W/other-key.der"
"$PG/initdb" -D "$P" --auth-local=trust --auth-host=scram-sha-256 --data-checksums --no-locale >/dev/null
cat >> "$P/postgresql.conf" <<EOF
listen_addresses = '127.0.0.1'
port = 25432
unix_socket_directories = '$W/primary-sock'
ssl = on
ssl_cert_file = '$W/server.pem'
ssl_key_file = '$W/server.key'
ssl_min_protocol_version = 'TLSv1.2'
wal_level = replica
max_wal_senders = 5
max_replication_slots = 5
wal_keep_size = '128MB'
wal_receiver_status_interval = '1s'
hot_standby = on
synchronous_commit = on
EOF
# Unix trust is solely inside this 0700 disposable test directory.
printf '%s\n' 'local all all trust' 'hostssl replication mb_repl 127.0.0.1/32 scram-sha-256' 'host all all 127.0.0.1/32 reject' 'host replication all 127.0.0.1/32 reject' > "$P/pg_hba.conf"
"$PG/pg_ctl" -D "$P" -l "$W/primary.log" -w start >/dev/null
sql(){ local sock="$1" port="$2";shift 2;"$PG/psql" -X -qAt -v ON_ERROR_STOP=1 -h "$W/$sock-sock" -p "$port" -d postgres "$@";}
password=$(openssl rand -hex 32)
printf "CREATE ROLE mb_repl LOGIN REPLICATION PASSWORD '%s';\n" "$password" | sql primary 25432 >/dev/null
printf 'localhost:25432:replication:mb_repl:%s\nlocalhost:25433:replication:mb_repl:%s\n' "$password" "$password" > "$W/pgpass"
printf 'localhost:*:replication:mb_repl:%s\n' "$password" > "$W/tunnel-pgpass"
unset password
sql primary 25432 -c "CREATE TABLE mb_ha_fixture (id integer PRIMARY KEY, acl_revision bigint NOT NULL, marker text NOT NULL); INSERT INTO mb_ha_fixture VALUES (1,1,'seed');" >/dev/null
system_id=$(sql primary 25432 -c 'SELECT system_identifier FROM pg_control_system()')
seed(){
 local dest="$1" port="$2" name="$3" local_port="$4" sock="$5"
 test ! -e "$dest"
 local dsn="host=localhost hostaddr=127.0.0.1 port=$port user=mb_repl sslmode=verify-full sslrootcert=$W/ca.pem passfile=$W/pgpass application_name=$name"
 "$PG/pg_basebackup" -D "$dest" -d "$dsn" --no-password --checkpoint=fast --wal-method=stream --write-recovery-conf --manifest-checksums=SHA256
 "$PG/pg_verifybackup" "$dest"
 cat >> "$dest/postgresql.conf" <<EOF
port = $local_port
unix_socket_directories = '$W/$sock-sock'
EOF
 # A standby must not accidentally inherit primary synchronous settings.
 printf "\nsynchronous_standby_names = ''\n" >> "$dest/postgresql.auto.conf"
 "$PG/pg_ctl" -D "$dest" -l "$W/$sock.log" -w start >/dev/null
 test "$(sql "$sock" "$local_port" -c 'SELECT pg_is_in_recovery()')" = t
 test "$(sql "$sock" "$local_port" -c 'SELECT system_identifier FROM pg_control_system()')" = "$system_id"
}
wait_sql(){
 local sock="$1" port="$2" query="$3" expected="$4"
 for attempt in $(seq 1 60);do
  if test "$(sql "$sock" "$port" -c "$query" 2>/dev/null || true)" = "$expected";then return 0;fi
  sleep 1
 done
 echo 'FAIL bounded PostgreSQL replication condition' >&2;return 1
}
run_exact(){
 local case_name="$1"
 MB_OFFLINE_TEST_SOCKET="$W/primary-sock" MB_OFFLINE_TEST_STANDBY_SOCKET="$W/standby-sock" \
  cargo test --locked --manifest-path rust-server/Cargo.toml "$case_name" -- --ignored --exact --nocapture 2>&1 | tee "$W/case.log"
 # An empty test filter exits successfully, but is never evidence.
 grep -Fq 'test result: ok. 1 passed; 0 failed' "$W/case.log"
}
probe(){
 MB_HA_CASE="$1" run_exact cluster::durability::physical::quorum_probe
}
seed "$S" 25432 mb_standby 25433 standby
seed "$T" 25432 mb_standby_two 25435 standby-two
wait_sql primary 25432 "SELECT count(*) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.application_name IN ('mb_standby','mb_standby_two') AND r.state='streaming' AND s.ssl" 2
wait_sql primary 25432 "SELECT count(*) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.application_name='mb_standby' AND r.state='streaming' AND s.ssl" 1
wait_sql standby 25433 "SELECT marker FROM mb_ha_fixture WHERE id=1" seed
sql primary 25432 -c "ALTER SYSTEM SET synchronous_standby_names='ANY 2 (mb_standby,mb_standby_two)'" >/dev/null
sql primary 25432 -c 'SELECT pg_reload_conf()' >/dev/null
wait_sql primary 25432 "SELECT count(*) FROM pg_stat_replication WHERE application_name='mb_standby' AND sync_state='quorum'" 1
# remote_apply waits until the standby has replayed the ACL update.
sql primary 25432 -c "SET statement_timeout='30s'; SET synchronous_commit=remote_apply; UPDATE mb_ha_fixture SET acl_revision=2,marker='acknowledged' WHERE id=1;" >/dev/null
wait_sql standby 25433 'SELECT acl_revision FROM mb_ha_fixture WHERE id=1' 2
wait_sql standby-two 25435 'SELECT acl_revision FROM mb_ha_fixture WHERE id=1' 2
if sql standby 25433 -c "UPDATE mb_ha_fixture SET marker='forbidden' WHERE id=1" >/dev/null 2>&1;then echo 'FAIL standby accepted write';exit 1;fi
echo 'PASS physical standby seed verification, TLS streaming, read-only replica and synchronous acknowledged ACL revision'
# Two connected quorum senders are not evidence that two ACKs are required.
probe healthy
sql primary 25432 -c "ALTER SYSTEM SET synchronous_standby_names='ANY 1 (mb_standby,mb_standby_two)'"
sql primary 25432 -c 'SELECT pg_reload_conf()' >/dev/null
wait_sql primary 25432 'SHOW synchronous_standby_names' 'ANY 1 (mb_standby,mb_standby_two)'
probe weakened
sql primary 25432 -c "ALTER SYSTEM SET synchronous_standby_names='ANY 2 (mb_standby,mb_standby_two)'"
sql primary 25432 -c 'SELECT pg_reload_conf()' >/dev/null
wait_sql primary 25432 'SHOW synchronous_standby_names' 'ANY 2 (mb_standby,mb_standby_two)'
# Stop only the disposable second standby. No write can be admitted with one.
"$PG/pg_ctl" -D "$T" -m fast -w stop >/dev/null
wait_sql primary 25432 "SELECT count(*) FROM pg_stat_replication WHERE state='streaming' AND sync_state='quorum'" 1
probe missing
"$PG/pg_ctl" -D "$T" -l "$W/standby-two.log" -w start >/dev/null
wait_sql primary 25432 "SELECT count(*) FROM pg_stat_replication WHERE state='streaming' AND sync_state='quorum' AND replay_lsn IS NOT NULL" 2
probe healthy
echo 'PASS reduced ACK policy and lost standby refused, synchronous pair restored'

# Hold actual WAL replay. The backend must still be waiting for SyncRep after
# the first standby has applied the row. A timeout alone is not protection.
sql standby-two 25435 -c 'SELECT pg_wal_replay_pause()' >/dev/null
wait_sql standby-two 25435 'SELECT pg_get_wal_replay_pause_state()' paused
PGAPPNAME=mb_barrier sql primary 25432 -c "SET statement_timeout='60s'; SET synchronous_commit=remote_apply; UPDATE mb_ha_fixture SET acl_revision=3 WHERE id=1" > "$W/waiting" &
writer=$!
wait_sql primary 25432 "SELECT count(*) FROM pg_stat_activity WHERE application_name='mb_barrier' AND wait_event='SyncRep'" 1
wait_sql standby 25433 'SELECT acl_revision FROM mb_ha_fixture WHERE id=1' 3
test "$(sql standby-two 25435 -c 'SELECT acl_revision FROM mb_ha_fixture WHERE id=1')" = 2
probe paused
kill -0 "$writer"
sql standby-two 25435 -c 'SELECT pg_wal_replay_resume()' >/dev/null
wait "$writer"
wait_sql standby-two 25435 'SELECT acl_revision FROM mb_ha_fixture WHERE id=1' 3
probe healthy
echo 'PASS remote_apply held in SyncRep until second standby replay resumed'
run_exact cluster::durability::physical::rolling_cohorts
run_exact cluster::reconcile::tests::physical_pg_offline_reconcile
wait_sql standby 25433 'SELECT head_seq FROM mb_offline_fixture.mb_sync_peers' 3
wait_sql standby 25433 'SELECT count(*) FROM mb_offline_fixture.mb_sync_backups' 1
wait_sql standby 25433 'SELECT completed FROM mb_offline_fixture.mb_sync_jobs' t
echo 'PASS independent physical standby replay of offline catalogue projection and durable receipt cursor'
run_exact cluster::db_policy::tests::physical_pg_copy_policy
for pair in 'standby 25433' 'standby-two 25435';do
 read -r name port <<< "$pair"
 wait_sql "$name" "$port" 'SELECT policy_revision FROM mb_policy_fixture.mb_managed_db_policy' 4
 wait_sql "$name" "$port" 'SELECT desired_total FROM mb_policy_fixture.mb_managed_db_policy' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_policy_fixture.mb_managed_db_policy_audit' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_policy_fixture.mb_managed_db_placement_intents WHERE withdrawn_at IS NOT NULL' 1
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_policy_fixture.mb_managed_db_intent_endorsements' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_policy_fixture.mb_managed_db_endorsement_cursor' 3
done
echo 'PASS desired policy and audit independently replayed on two physical standbys'
run_exact cluster::peer::tests::physical_pg_peer_heartbeat
for pair in 'standby 25433' 'standby-two 25435';do
 read -r name port <<< "$pair"
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_peer_fixture.mb_peer_heartbeat' 2
done
echo 'PASS durable peer replay cursor independently read on two physical standbys'
run_exact cluster::vault_catalog::tests::physical_pg_repair_activation
for pair in 'standby 25433' 'standby-two 25435';do
 read -r name port <<< "$pair"
 wait_sql "$name" "$port" 'SELECT generation FROM mb_vault_fixture.mb_vault_heads WHERE stripe=$$stripe$$' 2
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_generations' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_activation_audit' 1
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reader_leases' 5
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reader_leases WHERE expires_at<=clock_timestamp()' 5
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reader_leases WHERE released' 4
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_retirement_candidates' 1
 wait_sql "$name" "$port" 'SELECT generation FROM mb_vault_fixture.mb_vault_heads WHERE stripe=$$resharded$$' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reshard_batches' 1
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reshard_mapping' 2
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_vault_fixture.mb_shard_wire_cursor' 7
 wait_sql "$name" "$port" 'SELECT legal_hold FROM mb_vault_fixture.mb_vault_retention' t
done
echo 'PASS EC repair catalog head and history independently replayed on two physical standbys'
run_exact cluster::https::tests::physical_pg_https_heartbeat
for pair in 'standby 25433' 'standby-two 25435';do
 read -r name port <<< "$pair"
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_https_fixture.mb_peer_heartbeat' 4
done
echo 'PASS actual HTTPS heartbeat cursor independently replayed on two physical standbys'
for pair in 'standby 25433' 'standby-two 25435';do
 read -r name port <<< "$pair"
 wait_sql "$name" "$port" 'SELECT head_seq FROM mb_https_fixture.mb_sync_peers' 2
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_https_fixture.mb_sync_wire_cursor' 10
 wait_sql "$name" "$port" 'SELECT completed FROM mb_https_fixture.mb_sync_jobs' t
done
echo 'PASS actual HTTPS outbox and wire cursor independently replayed on two physical standbys'
wait_sql standby 25433 'SELECT sequence FROM mb_https_fixture.mb_shard_wire_cursor' 17
wait_sql standby-two 25435 'SELECT sequence FROM mb_https_fixture.mb_shard_wire_cursor' 17
echo 'PASS actual HTTPS shard replay cursor independently read on two physical standbys'
wait_sql standby 25433 'SELECT marker FROM mb_https_fixture.mb_tunnel_wal_proof WHERE id=1' after-reconnect
wait_sql standby-two 25435 'SELECT marker FROM mb_https_fixture.mb_tunnel_wal_proof WHERE id=1' after-reconnect
# This is a MANUAL controlled promotion test after confirmed old primary stop,
# not a distributed election or automatic failover implementation.
"$PG/pg_ctl" -D "$P" -m fast -w stop >/dev/null
"$PG/pg_ctl" -D "$T" -m fast -w stop >/dev/null
test ! -e "$P/postmaster.pid"
if "$PG/pg_ctl" -D "$P" status >/dev/null 2>&1;then echo 'FAIL old primary still running';exit 1;fi
"$PG/pg_ctl" -D "$S" -w promote >/dev/null
test "$(sql standby 25433 -c 'SELECT pg_is_in_recovery()')" = f
test "$(sql standby 25433 -c 'SELECT marker FROM mb_ha_fixture WHERE id=1')" = acknowledged
test "$(sql standby 25433 -c 'SELECT head_seq FROM mb_offline_fixture.mb_sync_peers')" = 3
# Restore the minimum topology of primary + TWO verified synchronous
# replicas before acknowledging a new application write. Never restart
# or erase the stopped old primary or standby data directory.
seed "$R" 25433 mb_replacement 25434 replacement
seed "$R2" 25433 mb_replacement_two 25437 replacement-two
wait_sql standby 25433 "SELECT count(*) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.application_name IN ('mb_replacement','mb_replacement_two') AND r.state='streaming' AND s.ssl" 2
sql standby 25433 -c "ALTER SYSTEM SET synchronous_standby_names='ANY 2 (mb_replacement,mb_replacement_two)'" >/dev/null
sql standby 25433 -c 'SELECT pg_reload_conf()' >/dev/null
wait_sql standby 25433 "SELECT count(*) FROM pg_stat_replication r JOIN pg_stat_ssl s USING(pid) WHERE r.application_name IN ('mb_replacement','mb_replacement_two') AND r.sync_state='quorum' AND r.state='streaming' AND s.ssl" 2
sql standby 25433 -c "SET statement_timeout='30s'; SET synchronous_commit=remote_apply; INSERT INTO mb_ha_fixture VALUES (2,3,'replacement');" >/dev/null
wait_sql replacement 25434 "SELECT string_agg(marker,',' ORDER BY id) FROM mb_ha_fixture" acknowledged,replacement
wait_sql replacement-two 25437 "SELECT string_agg(marker,',' ORDER BY id) FROM mb_ha_fixture" acknowledged,replacement
for pair in 'replacement 25434' 'replacement-two 25437';do
 read -r name port <<< "$pair"
 wait_sql "$name" "$port" 'SELECT acl_revision FROM mb_ha_fixture WHERE id=1' 3
 for cohort in 5 7; do
  wait_sql "$name" "$port" "SELECT epoch FROM mb_cohort_${cohort}.mb_peer_control" 2
  wait_sql "$name" "$port" "SELECT count(*) FROM mb_cohort_${cohort}.mb_peer_heartbeat WHERE epoch=1 AND sequence=2" "$cohort"
  wait_sql "$name" "$port" "SELECT count(*) FROM mb_cohort_${cohort}.mb_peer_heartbeat WHERE epoch=2 AND sequence=1" "$((cohort/2+1))"
 done
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_offline_fixture.mb_sync_events' 3
 wait_sql "$name" "$port" 'SELECT policy_revision FROM mb_policy_fixture.mb_managed_db_policy' 4
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_policy_fixture.mb_managed_db_policy_audit' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_policy_fixture.mb_managed_db_placement_intents WHERE withdrawn_at IS NOT NULL' 1
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_policy_fixture.mb_managed_db_intent_endorsements' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_policy_fixture.mb_managed_db_endorsement_cursor' 3
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_peer_fixture.mb_peer_heartbeat' 2
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_https_fixture.mb_peer_heartbeat' 4
 wait_sql "$name" "$port" 'SELECT head_seq FROM mb_https_fixture.mb_sync_peers' 2
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_https_fixture.mb_sync_wire_cursor' 10
 wait_sql "$name" "$port" 'SELECT completed FROM mb_https_fixture.mb_sync_jobs' t
 wait_sql "$name" "$port" 'SELECT marker FROM mb_https_fixture.mb_tunnel_wal_proof WHERE id=1' after-reconnect
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_https_fixture.mb_shard_wire_cursor' 17
 wait_sql "$name" "$port" 'SELECT generation FROM mb_vault_fixture.mb_vault_heads WHERE stripe=$$stripe$$' 2
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_generations' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_activation_audit' 1
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reader_leases' 5
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reader_leases WHERE expires_at<=clock_timestamp()' 5
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reader_leases WHERE released' 4
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_retirement_candidates' 1
 wait_sql "$name" "$port" 'SELECT generation FROM mb_vault_fixture.mb_vault_heads WHERE stripe=$$resharded$$' 3
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reshard_batches' 1
 wait_sql "$name" "$port" 'SELECT count(*) FROM mb_vault_fixture.mb_vault_reshard_mapping' 2
 wait_sql "$name" "$port" 'SELECT sequence FROM mb_vault_fixture.mb_shard_wire_cursor' 7
 wait_sql "$name" "$port" 'SELECT legal_hold FROM mb_vault_fixture.mb_vault_retention' t
 if sql "$name" "$port" -c "UPDATE mb_ha_fixture SET marker='forbidden' WHERE id=2" >/dev/null 2>&1;then echo 'FAIL replacement standby accepted write';exit 1;fi
done
sql standby 25433 -c "SET statement_timeout='30s'; SET synchronous_commit=remote_apply; UPDATE mb_ha_fixture SET acl_revision=4 WHERE id=2;" >/dev/null
test "$(sql replacement 25434 -c 'SELECT acl_revision FROM mb_ha_fixture WHERE id=2')" = 4
test "$(sql replacement-two 25437 -c 'SELECT acl_revision FROM mb_ha_fixture WHERE id=2')" = 4
test ! -e "$P/postmaster.pid"
if "$PG/pg_ctl" -D "$P" status >/dev/null 2>&1;then echo 'FAIL old primary restarted';exit 1;fi
echo 'PASS controlled PostgreSQL promotion after old writer shutdown, two verified replacement seeds, minimum three-copy topology before acknowledged application writes; automatic distributed failover not qualified'
