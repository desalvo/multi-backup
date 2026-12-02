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
  MULTI_BACKUP_AGE_IDENTITY_FILE=/etc/multi-backup/secrets/age-identity \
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
test "$(curl --cacert "$cert" -s -o /dev/null -w '%{http_code}' -H 'Origin: https://127.0.0.1:19443' --data-urlencode 'username=ciadmin' --data-urlencode 'password=MB-CI-Only-Password-2026!' "$url/login")" = 303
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
