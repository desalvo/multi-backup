#!/usr/bin/env bash
# Arbitrary UID runtime emulation; does NOT claim an actual OpenShift SCC lab.
set -euo pipefail
image="${1:?image required}"
tmp="$(mktemp -d)"
ct=""
cleanup() {
  local rc=$?
  if [[ -n "$ct" ]]; then
    if [[ "$rc" -ne 0 ]]; then
      docker inspect --format 'state={{.State.Status}} exit={{.State.ExitCode}}' "$ct" >&2 || :
      docker logs --tail 40 "$ct" >&2 || :
    fi
    docker rm -f "$ct" >/dev/null 2>&1 || :
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT
chmod 0755 "$tmp"
printf '%s\n' '$argon2id$v=19$m=65536,t=3,p=4$mxzRPI71Fc4HKAuFpBfrFQ$sT2wAmv5Qrsyq8bzBSgkDeGnJCUHYHE5DIhEf/0hjgA' > "$tmp/admin-hash"
gate="$(openssl rand -hex 32)"
printf '%s\n' "$gate" > "$tmp/private-gate"
openssl rand -hex 32 > "$tmp/recovery-secret"
printf 'fixture-not-a-real-age-key\n' > "$tmp/age-identity"
chmod 0440 "$tmp"/{admin-hash,private-gate,recovery-secret,age-identity}
sudo chgrp 0 "$tmp"/{admin-hash,private-gate,recovery-secret,age-identity}
ct="$(docker run -d --user 1001230000:0 --cap-drop ALL --security-opt no-new-privileges --read-only \
  --publish 127.0.0.1::8080 --tmpfs /run/private:rw,noexec,nosuid,mode=0770 \
  --tmpfs /data:rw,noexec,nosuid,mode=0770 --tmpfs /tmp:rw,noexec,nosuid,mode=1777 \
  --mount "type=bind,src=$tmp,dst=/run/input-secrets,readonly" \
  -e MULTI_BACKUP_ADMIN_USER=ciadmin -e MULTI_BACKUP_BIND=0.0.0.0:8080 \
  -e MULTI_BACKUP_PUBLIC_ORIGIN=https://backup.example.org -e MULTI_BACKUP_HARDENED_MODE=true \
  -e MULTI_BACKUP_ADMIN_HASH_FILE=/run/private/credentials/admin-hash \
  -e MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE=/run/private/credentials/private-gate \
  -e MULTI_BACKUP_RECOVERY_SECRET_FILE=/run/private/credentials/recovery-secret \
  -e MULTI_BACKUP_AGE_IDENTITY_FILE=/run/private/credentials/age-identity \
  -e MULTI_BACKUP_AUDIT_LOG=/data/audit/events.jsonl \
  --entrypoint /usr/bin/tini "$image" -- /bin/sh -ec 'umask 077; mkdir -m 0700 /run/private/credentials; for name in admin-hash private-gate recovery-secret age-identity; do cp "/run/input-secrets/$name" "/run/private/credentials/$name"; chmod 0600 "/run/private/credentials/$name"; done; exec /usr/local/bin/multi-backup-server')"
port="$(docker port "$ct" 8080/tcp | head -n1)"
[[ "$port" == 127.0.0.1:* ]]
for _ in {1..40}; do curl -fsS --max-time 2 "http://$port/healthz" && break; sleep 1; done
curl -fsS "http://$port/healthz"
[[ "$(curl -s -o /dev/null -w '%{http_code}' "http://$port/login")" == 404 ]]
[[ "$(curl -s -o /dev/null -w '%{http_code}' -H "X-Multi-Backup-Private-Gate: $gate" "http://$port/login")" == 200 ]]
docker exec "$ct" /bin/sh -ec 'test "$(id -u)" = 1001230000; test "$(stat -c %a /run/private/credentials/admin-hash)" = 600; test "$(stat -c %a /run/private/credentials)" = 700; test "$(stat -c %u /run/private/credentials)" = 1001230000; touch /data/uid-test'
echo 'PASS arbitrary UID OCI security smoke; actual OpenShift SCC remains unverified'
