#!/usr/bin/env bash
# Disposable key material never leaves the test directory.
set -euo pipefail
tmp="$(mktemp -d)"
pid=""
trap 'if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || :; fi; rm -rf "$tmp"' EXIT
umask 077
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=MB-test-CA -keyout "$tmp/ca.key" -out "$tmp/ca.crt" -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj /CN=localhost -keyout "$tmp/server.key" -out "$tmp/server.csr" >/dev/null 2>&1
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'keyUsage=critical,digitalSignature,keyEncipherment' 'extendedKeyUsage=serverAuth' 'subjectAltName=DNS:localhost' > "$tmp/ext"
openssl x509 -req -in "$tmp/server.csr" -CA "$tmp/ca.crt" -CAkey "$tmp/ca.key" -CAcreateserial -days 1 -extfile "$tmp/ext" -out "$tmp/server.crt" >/dev/null 2>&1
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=MB-other-test-CA -keyout "$tmp/other.key" -out "$tmp/other.crt" -addext 'basicConstraints=critical,CA:TRUE' >/dev/null 2>&1
port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')"
openssl s_server -accept "127.0.0.1:$port" -cert "$tmp/server.crt" -key "$tmp/server.key" -www -quiet > "$tmp/server.log" 2>&1 &
pid=$!
for _ in {1..30}; do
  if curl --fail --silent --cacert "$tmp/ca.crt" --max-time 2 "https://localhost:$port/" >/dev/null; then break; fi
  sleep 1
done
curl --fail --silent --cacert "$tmp/ca.crt" --max-time 3 "https://localhost:$port/" >/dev/null
env -u SSL_CERT_DIR SSL_CERT_FILE="$tmp/ca.crt" MB_TEST_TLS_PORT="$port" MB_TEST_TLS_TRUSTED=yes cargo test --locked --manifest-path rust/Cargo.toml --test native_ca_contract -- --ignored
env -u SSL_CERT_DIR SSL_CERT_FILE="$tmp/other.crt" MB_TEST_TLS_PORT="$port" MB_TEST_TLS_TRUSTED=no cargo test --locked --manifest-path rust/Cargo.toml --test native_ca_contract -- --ignored
