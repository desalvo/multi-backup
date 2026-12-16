#!/usr/bin/env bash
# Real HTTPS IdP and real hardened route handlers in a test-only Rust process.
set -Eeuo pipefail
umask 077
if [[ "${GITHUB_ACTIONS:-}" != true || "${RUNNER_ENVIRONMENT:-}" != github-hosted || "$EUID" -eq 0 ]];then
    echo 'REFUSED: disposable OIDC acceptance requires unprivileged GitHub-hosted CI' >&2
    exit 3
fi
root="$(mktemp -d)"
trap 'rm -rf -- "$root"' EXIT
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -sha256     -subj '/CN=Multi Backup ephemeral CI CA'     -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign'     -keyout "$root/ca.key" -out "$root/ca.pem" >"$root/openssl.log" 2>&1
openssl req -new -newkey rsa:2048 -nodes -sha256 -subj '/CN=127.0.0.1'     -keyout "$root/leaf.key" -out "$root/leaf.csr" >>"$root/openssl.log" 2>&1
cat > "$root/leaf.ext" <<'EXT'
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
subjectAltName=IP:127.0.0.1
EXT
openssl x509 -req -in "$root/leaf.csr" -CA "$root/ca.pem" -CAkey "$root/ca.key"     -CAcreateserial -days 1 -sha256 -extfile "$root/leaf.ext" -out "$root/leaf.pem" >>"$root/openssl.log" 2>&1
openssl verify -CAfile "$root/ca.pem" -verify_ip 127.0.0.1 "$root/leaf.pem" >/dev/null
for name in gate recovery oidc-secret;do openssl rand -hex 32 > "$root/$name";done
export MULTI_BACKUP_OIDC_TEST_FIXTURE_ROOT="$root"
export MULTI_BACKUP_HARDENED_MODE=true
export MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE="$root/gate"
export MULTI_BACKUP_RECOVERY_SECRET_FILE="$root/recovery"
export MULTI_BACKUP_AUTHORIZED_READERS=oidc:subject-1
export NO_PROXY=127.0.0.1,localhost
export no_proxy="$NO_PROXY"
# CA, keys, credentials, response bodies and logs remain private and temporary.
# Do not print a failing test log: it could contain HTTP values from diagnostics.
if ! cargo test --locked --manifest-path rust-server/Cargo.toml     oidc::https_acceptance::live_https_idp_through_hardened_routes -- --exact --ignored --nocapture >"$root/test.log" 2>&1;then
    echo 'FAIL: OIDC HTTPS route acceptance (private log not published)' >&2
    # Compiler error codes are safe; no arbitrary source lines or token data.
    grep -E '^error\[E[0-9]{4}\]:' "$root/test.log" | sed -E 's/^(error\[E[0-9]{4}\]):.*/\1/' | sort -u >&2 || true
    grep -oE 'OIDC_HTTPS_STAGE=[A-Z_]+' "$root/test.log" | sort -u >&2 || true
    exit 1
fi
grep -Fq 'OIDC_HTTPS_ACCEPTANCE=PASS_SINGLE_NODE_HARDENED_ROUTES' "$root/test.log"
grep -Eq '^test result: ok\. 1 passed; 0 failed;' "$root/test.log"
echo 'OIDC_HTTPS_ACCEPTANCE=PASS_SINGLE_NODE_HARDENED_ROUTES'
