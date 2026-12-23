#!/usr/bin/env bash
# Isolated test job only. No external cell, server, credentials or uploads.
set -euo pipefail
umask 077
[[ "${MULTI_BACKUP_TEST_PG_DSN:-}" == postgresql://mb_live:*@127.0.0.1:5432/mb_ci\?sslmode=disable ]] ||
  { echo 'Disposable loopback PG16 fixture required' >&2; exit 2; }
root="$(mktemp -d)"
trap 'rm -rf -- "$root"' EXIT
export MB_HTTPS_ROOT="$root" MULTI_BACKUP_AGENT_UPLOAD_ROOT="$root/server"
mkdir -m 700 "$MULTI_BACKUP_AGENT_UPLOAD_ROOT"
for name in ca other; do
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 \
    -subj "/CN=MB ephemeral $name" -addext 'basicConstraints=critical,CA:TRUE' \
    -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout "$root/$name.key" -out "$root/$name.pem"
done
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
  -subj '/CN=loopback' -keyout "$root/leaf.key" -out "$root/leaf.csr"
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'keyUsage=critical,digitalSignature' \
  'extendedKeyUsage=serverAuth' 'subjectAltName=IP:127.0.0.1' > "$root/leaf.ext"
openssl x509 -req -in "$root/leaf.csr" -CA "$root/ca.pem" -CAkey "$root/ca.key" \
  -CAcreateserial -days 1 -extfile "$root/leaf.ext" -out "$root/leaf.pem"
openssl verify -purpose sslserver -verify_ip 127.0.0.1 -CAfile "$root/ca.pem" "$root/leaf.pem"
openssl x509 -in "$root/leaf.pem" -outform DER -out "$root/leaf.der"
openssl pkcs8 -topk8 -nocrypt -in "$root/leaf.key" -outform DER -out "$root/key.der"

age-keygen -o "$root/identity" 2>"$root/keygen.log"
age-keygen -y "$root/identity" > "$root/recipient"
head -c 42 /dev/urandom > "$root/expected"
age -R "$root/recipient" -o "$root/payload.age" "$root/expected"
cargo test --locked --manifest-path rust/Cargo.toml --bin multi-backup-agent \
  --no-run --message-format=json > "$root/build.jsonl"
MB_AGENT_TEST_BIN="$(jq -ser '[.[] | select(.reason=="compiler-artifact" and
  .target.name=="multi-backup-agent" and .profile.test==true and .executable!=null) |
  .executable] | if length==1 then .[0] else error("Expected one native agent test binary") end' \
  "$root/build.jsonl")"
test -x "$MB_AGENT_TEST_BIN"
export MB_AGENT_TEST_BIN
cargo build --locked --manifest-path rust/Cargo.toml --bin multi-backup-agent
export MB_AGENT_CLI="$PWD/rust/target/debug/multi-backup-agent"
test -x "$MB_AGENT_CLI"
export MULTI_BACKUP_AGENT_RECONCILE_MAX_SECONDS=900
cargo test --locked --manifest-path rust-server/Cargo.toml loopback_https_receipts_and_recovery \
  -- --ignored --test-threads=1 --nocapture | tee "$root/results.log"
grep -Fxq 'HTTPS_COMPARE=lost MATCH=true BOTH_RETAINED=true' "$root/results.log"
grep -Fxq 'HTTPS_COMPARE=lost_push MATCH=true BOTH_RETAINED=true' "$root/results.log"
grep -Fxq 'HTTPS_COMPARE=check_remote MATCH=false BOTH_RETAINED=true' "$root/results.log"
grep -Fxq 'HTTPS_COMPARE=during_lease MATCH=false BOTH_RETAINED=true' "$root/results.log"
grep -Fxq 'HTTPS_COMPARE=check_extended MATCH=true BOTH_RETAINED=true' "$root/results.log"
grep -Fxq 'HTTPS_COMPARE=check_ceiling MATCH=false BOTH_RETAINED=true' "$root/results.log"
for refusal in local_mode local_symlink server_mode server_symlink server_spool; do
  grep -Fxq "HTTPS_COMPARE=check_${refusal} MATCH=false BOTH_RETAINED=true" "$root/results.log"
done
grep -Fxq 'MB_AGENT_TLS_PG16_PASS=34' "$root/results.log"
