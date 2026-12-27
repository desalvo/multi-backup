#!/usr/bin/env bash
# Real HTTPS gateway + hardened Rust backend inside disposable extracted rootfs.
set -euo pipefail
root="$1"; uid="$2"; gid="$3"
backend=""; proxy=""
cleanup() {
  if [[ -n "$proxy" ]]; then kill "$proxy" 2>/dev/null || :; wait "$proxy" 2>/dev/null || :; fi
  if [[ -n "$backend" ]]; then kill "$backend" 2>/dev/null || :; wait "$backend" 2>/dev/null || :; fi
}
trap cleanup EXIT
gate="$(openssl rand -hex 32)"; recovery="$(openssl rand -hex 32)"
printf '%s\n' "$gate" > "$root/etc/multi-backup/secrets/private-gate"
printf '%s\n' "$recovery" > "$root/etc/multi-backup/secrets/recovery-secret"
chown "$uid:$gid" "$root/etc/multi-backup/secrets/"*
chmod 0600 "$root/etc/multi-backup/secrets/"*
# Use fixture loopback address, trust only the generated certificate.
printf '127.0.0.1\n127.0.0.1/32\nself-signed\n' | chroot "$root" /usr/sbin/multi-backup-https prepare /etc/multi-backup/test-https
chroot "$root" /usr/sbin/multi-backup-https render /etc/multi-backup/test-https
# Test on an unprivileged high port, backend isolated from other test processes.
sed -i 's/listen 443 ssl default_server;/listen 127.0.0.1:19443 ssl default_server;/; /listen \[::\]:443 ssl default_server;/d' "$root/etc/multi-backup/test-https/site.conf"
cat > "$root/etc/nginx/test-appliance.conf" <<'EOF'
pid /run/nginx-test-appliance.pid;
error_log /var/log/nginx/error.log;
daemon off;
events {}
http { include /etc/multi-backup/test-https/site.conf; }
EOF
chroot --userspec="$uid:$gid" "$root" /usr/bin/env -i PATH=/usr/bin:/bin \
  MULTI_BACKUP_ADMIN_USER=ciadmin MULTI_BACKUP_BIND=127.0.0.1:8080 \
  MULTI_BACKUP_PUBLIC_ORIGIN=https://127.0.0.1:19443 MULTI_BACKUP_HARDENED_MODE=true MULTI_BACKUP_LXC_APPLIANCE=true \
  MULTI_BACKUP_ADMIN_HASH_FILE=/etc/multi-backup/secrets/admin-hash \
  MULTI_BACKUP_AGE_MODE=private-linux MULTI_BACKUP_AGE_IDENTITY_FILE=/etc/multi-backup/secrets/age-identity \
  MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE=/etc/multi-backup/secrets/private-gate \
  MULTI_BACKUP_RECOVERY_SECRET_FILE=/etc/multi-backup/secrets/recovery-secret \
  MULTI_BACKUP_DATA_ROOT=/var/lib/multi-backup/data \
  MULTI_BACKUP_EXPORT_ROOT=/var/lib/multi-backup/exports \
  MULTI_BACKUP_AUDIT_LOG=/var/log/multi-backup/audit.jsonl /usr/bin/multi-backup-server &
backend=$!
chroot "$root" nginx -t -c /etc/nginx/test-appliance.conf
chroot "$root" nginx -c /etc/nginx/test-appliance.conf &
proxy=$!
cert="$root/etc/multi-backup/test-https/tls.crt"; url=https://127.0.0.1:19443
for _ in {1..30}; do
  if curl --cacert "$cert" -fsS --max-time 2 "$url/login" >/dev/null; then break; fi
  kill -0 "$backend" "$proxy"; sleep 1
done
page="$(curl --cacert "$cert" -fsS "$url/login")"
grep -q multi-backup-setup <<< "$page"
grep -q multi-backup-enable-ssh <<< "$page"
test "$(curl --cacert "$cert" -s -o /dev/null -w '%{http_code}' -H 'X-Multi-Backup-Private-Gate: attacker' "$url/login")" = 200
test "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/login)" = 404
test "$(curl --cacert "$cert" -s -o /dev/null -w '%{http_code}' "$url/healthz")" = 404
test "$(curl --cacert "$cert" -s -o /dev/null -w '%{http_code}' -H 'Host: wrong.example' "$url/login")" = 421
headers="$(mktemp)"
trap 'rm -f "$headers"; cleanup' EXIT
test "$(curl --cacert "$cert" -s -D "$headers" -o /dev/null -w '%{http_code}' -H 'Origin: https://127.0.0.1:19443' --data-urlencode 'username=ciadmin' --data-urlencode 'password=MB-CI-Only-Password-2026!' "$url/login")" = 303
token="$(sed -nE 's/^[Ss]et-[Cc]ookie:[[:space:]]*mb_session=([[:xdigit:]]{64}).*/\1/p' "$headers" | tr -d '\r' | head -n1)"
[[ "$token" =~ ^[[:xdigit:]]{64}$ ]]
grep -qi '^set-cookie:.*; Secure' "$headers"
csrf="$(curl --cacert "$cert" -fsS -H "Cookie: mb_session=$token" "$url/" | sed -nE 's/.*name="csrf-token" content="([[:xdigit:]]{64})".*/\1/p' | head -n1)"
[[ "$csrf" =~ ^[[:xdigit:]]{64}$ ]]
export_probe() {
  curl --cacert "$cert" -sS -H "Cookie: mb_session=$token" -H "x-csrf-token: $csrf" \
    -H "Origin: $url" -H 'Content-Type: application/json' \
    --data '{"backup_id":"nonexistent","selections":[]}' "$@" "$url/api/export"
}
# The proxy must never manufacture an offline recovery authorization.
grep -q recovery_approval_required <<< "$(export_probe)"
grep -q recovery_approval_required <<< "$(export_probe -H 'X-Multi-Backup-Recovery-Authorization: wrong')"
grep -q restore_failed_integrity_or_selection <<< "$(export_probe -H "X-Multi-Backup-Recovery-Authorization: $recovery")"
# Client source denial, independent of any spoofed forwarded header.
printf 'deny all;\n' > "$root/etc/multi-backup/test-https/access.conf"
kill -HUP "$proxy"
for _ in {1..20}; do
  status="$(curl --cacert "$cert" -s -o /dev/null -w '%{http_code}' -H 'X-Forwarded-For: 127.0.0.1' "$url/login")"
  [[ "$status" == 403 ]] && break
  sleep 1
done
test "$status" = 403
echo "PASS TLS SAN, direct HTTPS login, MOTD, header sanitation, backend gate and CIDR deny."

# Exercise the HTTP listener behind a simulated external TLS terminator.
kill "$proxy"; wait "$proxy" || :; proxy=""
if printf '127.0.0.1\nANY\n' | chroot "$root" /usr/sbin/multi-backup-https prepare /etc/multi-backup/test-http-denied http; then
  echo "HTTP ANY unexpectedly accepted" >&2; exit 1
fi
printf '127.0.0.1\n127.0.0.1-127.0.0.3, 10.10.0.0/24 fd00::5 fd00::10-fd00::1f\n' | chroot "$root" /usr/sbin/multi-backup-https prepare /etc/multi-backup/test-http http
grep -qx 'allow 127.0.0.1/32;' "$root/etc/multi-backup/test-http/access.conf"
grep -qx 'allow 127.0.0.2/31;' "$root/etc/multi-backup/test-http/access.conf"
grep -qx 'allow 10.10.0.0/24;' "$root/etc/multi-backup/test-http/access.conf"
grep -qx 'allow fd00::5/128;' "$root/etc/multi-backup/test-http/access.conf"
grep -qx 'allow fd00::10/124;' "$root/etc/multi-backup/test-http/access.conf"
test ! -e "$root/etc/multi-backup/test-http/tls.key"
chroot "$root" /usr/sbin/multi-backup-https render /etc/multi-backup/test-http
sed -i 's/listen 80 default_server;/listen 127.0.0.1:19080 default_server;/; /listen \[::\]:80 default_server;/d' "$root/etc/multi-backup/test-http/site.conf"
sed -i 's|test-https/site.conf|test-http/site.conf|' "$root/etc/nginx/test-appliance.conf"
chroot "$root" nginx -t -c /etc/nginx/test-appliance.conf
chroot "$root" nginx -c /etc/nginx/test-appliance.conf &
proxy=$!
http=http://127.0.0.1:19080
for _ in {1..20}; do
  if curl -fsS -H 'X-Forwarded-Proto: https' "$http/login" >/dev/null; then break; fi
  kill -0 "$proxy"; sleep 1
done
curl -fsS -H 'X-Forwarded-Proto: https' "$http/login" >/dev/null
for ip in 127.0.0.2 127.0.0.3; do
  curl --interface "$ip" -fsS -H 'X-Forwarded-Proto: https' "$http/login" >/dev/null
done
test "$(curl --interface 127.0.0.4 -s -o /dev/null -w '%{http_code}' -H 'X-Forwarded-Proto: https' -H 'X-Forwarded-For: 127.0.0.2' "$http/login")" = 403
test "$(curl -s -o /dev/null -w '%{http_code}' "$http/login")" = 403
test "$(curl -s -o /dev/null -w '%{http_code}' -H 'X-Forwarded-Proto: http' "$http/login")" = 403
test "$(curl -s -o /dev/null -w '%{http_code}' -H 'X-Forwarded-Proto: https' -H 'Host: wrong.example' "$http/login")" = 421
test "$(curl -s -o /dev/null -w '%{http_code}' -H 'X-Forwarded-Proto: https' -H "Origin: $url" --data-urlencode 'username=ciadmin' --data-urlencode 'password=MB-CI-Only-Password-2026!' "$http/login")" = 303
# Spoofing forwarded headers cannot bypass the actual peer IP allowlist.
printf 'deny all;\n' > "$root/etc/multi-backup/test-http/access.conf"
kill -HUP "$proxy"
for _ in {1..20}; do
  status="$(curl -s -o /dev/null -w '%{http_code}' -H 'X-Forwarded-Proto: https' -H 'X-Forwarded-For: 127.0.0.1' "$http/login")"
  [[ "$status" == 403 ]] && break
  sleep 1
done
test "$status" = 403
echo "PASS trusted HTTP proxy, external HTTPS origin, denial of missing TLS header and disallowed source."
