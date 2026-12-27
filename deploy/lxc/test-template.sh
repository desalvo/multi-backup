#!/usr/bin/env bash
# Archive extraction and genuine server/CLI chroot smoke; NOT a real LXC boot.
set -euo pipefail
[[ "$(id -u)" == 0 && $# == 3 ]] || exit 1
archive="$(realpath "$1")"; version="$2"; sha="$3"
tmp="$(mktemp -d)"
pid=""
cleanup() {
  if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || :; wait "$pid" 2>/dev/null || :; fi
  rm -rf -- "$tmp"
}
trap cleanup EXIT
root="$tmp/root"
mkdir "$root"
zstd -tq "$archive"
zstd -dc "$archive" | tar --numeric-owner --xattrs --acls -xf - -C "$root"
grep -qx "VERSION_ID=\"$version\"" "$root/etc/os-release"
test "$(cat "$root/usr/share/doc/multi-backup/SOURCE_SHA")" = "$sha"
test -x "$root/usr/sbin/multi-backup-setup"
test ! -s "$root/etc/machine-id"
test -z "$(ls -A "$root/etc/multi-backup/secrets")"
test ! -e "$root/etc/multi-backup/server.env"
test ! -e "$root/var/lib/multi-backup/data"
test ! -e "$root/etc/systemd/system/multi-user.target.wants/multi-backup-server.service"
test ! -e "$root/etc/systemd/system/multi-user.target.wants/ssh.service"
test ! -e "$root/etc/systemd/system/multi-user.target.wants/nginx.service"
test ! -e "$root/etc/nginx/sites-enabled/default"
test -x "$root/usr/sbin/multi-backup-https"
grep -q multi-backup-setup "$root/etc/motd"
grep -q multi-backup-enable-ssh "$root/etc/motd"
test -x "$root/etc/update-motd.d/90-multi-backup"
test ! -e "$root/etc/systemd/system/sockets.target.wants/ssh.socket"
test -z "$(find "$root/etc/ssh" -maxdepth 1 -name 'ssh_host_*' -print)"
test ! -e "$root/root/.ssh/authorized_keys"
test -x "$root/usr/sbin/multi-backup-enable-ssh"
grep -qx 'PasswordAuthentication no' "$root/etc/ssh/sshd_config.d/00-multi-backup-appliance.conf"
grep -Eq '^root:[!*]' "$root/etc/shadow"
uid="$(chroot "$root" id -u multi-backup)"; gid="$(chroot "$root" id -g multi-backup)"
[[ "$uid" != 0 && "$gid" != 0 ]]
chroot "$root" /usr/bin/multi-backup-server --version
chroot "$root" /usr/bin/multi-backup-native --version
# Chroot has no runtime-created device nodes; temporarily provide only the
# devices required by the fixture, after validating the shipped archive.
mknod -m 0666 "$root/dev/null" c 1 3
mknod -m 0666 "$root/dev/urandom" c 1 9
mknod -m 0666 "$root/dev/random" c 1 8
# Validate installed OpenSSH configuration with fresh throwaway host keys;
# no SSH daemon is started by the chroot test.
mkdir -p "$root/run/sshd"
chroot "$root" ssh-keygen -A
chroot "$root" /usr/sbin/sshd -t
sshd_effective="$(chroot "$root" /usr/sbin/sshd -T)"
grep -qx 'passwordauthentication no' <<< "$sshd_effective"
grep -qx 'kbdinteractiveauthentication no' <<< "$sshd_effective"
grep -qx 'allowtcpforwarding local' <<< "$sshd_effective"
grep -qx 'permitopen 127.0.0.1:8080' <<< "$sshd_effective"
printf '%s\n' '$argon2id$v=19$m=65536,t=3,p=4$T3BlbkFJLU1CLUNJLXIwNDA$l6bp51sbsLonNBWiZD8ckafdxSbf/+nP19GSR0Tmzgc' > "$root/etc/multi-backup/secrets/admin-hash"
age_base=/usr/lib/multi-backup/age/1.4.0
chroot "$root" sha256sum --status --strict -c "$age_base/SHA256SUMS"
keygen="$age_base/bin/age-keygen"
for tool in age age-keygen; do
  test "$(chroot "$root" "$age_base/bin/$tool" --version)" = v1.4.0
done
# Read ciphertext produced by the actual Debian helper using the new reader.
chroot "$root" /usr/bin/age-keygen -o /tmp/classic.key >/dev/null 2>&1
old_recipient="$(chroot "$root" /usr/bin/age-keygen -y /tmp/classic.key)"
test "$(printf 'old store' | chroot "$root" /usr/bin/age -r "$old_recipient" | chroot "$root" "$age_base/bin/age" -d -i /tmp/classic.key)" = 'old store'
rm "$root/tmp/classic.key"
chroot "$root" "$keygen" -o /etc/multi-backup/secrets/age-identity >/dev/null 2>&1
chown "$uid:$gid" "$root/etc/multi-backup/secrets/"*
chmod 0600 "$root/etc/multi-backup/secrets/"*
recipient="$(chroot "$root" "$keygen" -y /etc/multi-backup/secrets/age-identity)"
[[ "$recipient" == age1pq1* ]]
chroot --userspec="$uid:$gid" "$root" /usr/bin/env MULTI_BACKUP_AGE_MODE=private-linux /usr/bin/multi-backup-native storage init --root /var/lib/multi-backup/data --recipient "$recipient"
chroot --userspec="$uid:$gid" "$root" /usr/bin/env -i PATH=/usr/bin:/bin \
  MULTI_BACKUP_ADMIN_USER=ciadmin MULTI_BACKUP_BIND=127.0.0.1:18921 \
  MULTI_BACKUP_PUBLIC_ORIGIN=http://127.0.0.1:8080 MULTI_BACKUP_HARDENED_MODE=false \
  MULTI_BACKUP_ADMIN_HASH_FILE=/etc/multi-backup/secrets/admin-hash \
  MULTI_BACKUP_AGE_MODE=private-linux MULTI_BACKUP_AGE_IDENTITY_FILE=/etc/multi-backup/secrets/age-identity \
  MULTI_BACKUP_DATA_ROOT=/var/lib/multi-backup/data \
  MULTI_BACKUP_EXPORT_ROOT=/var/lib/multi-backup/exports \
  MULTI_BACKUP_AUDIT_LOG=/var/log/multi-backup/audit.jsonl \
  /usr/bin/multi-backup-server > "$tmp/server.log" 2>&1 &
pid=$!
for _ in {1..30}; do
  if curl -fsS --max-time 2 http://127.0.0.1:18921/healthz >/dev/null; then break; fi
  kill -0 "$pid" || { cat "$tmp/server.log"; exit 1; }
  sleep 1
done
curl -fsS http://127.0.0.1:18921/readyz
curl -fsS http://127.0.0.1:18921/login >/dev/null
test "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:18921/api/backups)" = 401
# Confirm actual authenticated login and listing on the seeded empty age store.
login="$(curl -sS -D "$tmp/headers" -o /dev/null -w '%{http_code}' \
  -H 'Origin: http://127.0.0.1:8080' \
  --data-urlencode 'username=ciadmin' \
  --data-urlencode 'password=MB-CI-Only-Password-2026!' \
  http://127.0.0.1:18921/login)"
test "$login" = 303
token="$(sed -nE 's/^[Ss]et-[Cc]ookie:[[:space:]]*mb_session=([[:xdigit:]]{64}).*/\1/p' "$tmp/headers" | tr -d '\r' | head -n1)"
[[ "$token" =~ ^[[:xdigit:]]{64}$ ]]
curl -fsS -H "Cookie: mb_session=$token" http://127.0.0.1:18921/api/backups >/dev/null
# Exercise genuine age store relocation and recovery from a different path.
bash deploy/lxc/test-recovery.sh "$root" "$uid" "$gid"
# Stop the local test and exercise the real HTTPS proxy against a hardened backend.
kill "$pid"; wait "$pid" || :; pid=""
bash deploy/lxc/test-https.sh "$root" "$uid" "$gid"
echo "PASS Debian $version rootfs archive, native binary execution, age store init, HTTP smoke as non-root; no PVE boot claim."
