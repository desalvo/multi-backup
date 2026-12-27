#!/usr/bin/env bash
# First-time setup INSIDE a new unprivileged LXC guest. No unattended defaults.
set -euo pipefail
umask 077
[[ "$(id -u)" == 0 && "$(systemd-detect-virt --container)" == lxc ]] || { echo "Run as root inside a new LXC guest." >&2; exit 1; }
export MULTI_BACKUP_AGE_MODE=private-linux
age_base=/usr/lib/multi-backup/age/1.4.0
sha256sum --status --strict -c "$age_base/SHA256SUMS"
keygen="$age_base/bin/age-keygen"
test "$("$keygen" --version)" = v1.4.0
conf=/etc/multi-backup
data=/var/lib/multi-backup/data
# Serialize first-run setup to prevent concurrent credential publication.
exec 9>/run/lock/multi-backup-setup.lock
flock -n 9 || { echo "Another first-run setup is active." >&2; exit 1; }
[[ ! -e "$conf/server.env" && ! -L "$conf/server.env" ]] || { echo "Already configured; refusing to overwrite." >&2; exit 1; }
[[ -d "$conf/secrets" && ! -L "$conf/secrets" && -z "$(ls -A "$conf/secrets")" ]] || { echo "Existing credentials; refusing to overwrite." >&2; exit 1; }
echo "Multi Backup — new appliance setup"
echo "The backend binds only to 127.0.0.1:8080."
echo "HTTPS mode provides direct browser access on port 443, with a network allowlist."
read -r -p 'Mode [https / http / local / hardened] (default https): ' mode
mode="${mode:-https}"
case "$mode" in
  local) origin=http://127.0.0.1:8080; hardened=false ;;
  https|http)
    /usr/sbin/multi-backup-https check
    origin=""
    hardened=true ;;
  hardened)
    read -r -p 'Verified HTTPS origin (https://backup.example.org): ' origin
    [[ "$origin" =~ ^https://[a-zA-Z0-9.-]+(:[0-9]{1,5})?$ ]] || { echo "Invalid HTTPS origin." >&2; exit 1; }
    hardened=true ;;
  *) echo "Invalid mode." >&2; exit 1 ;;
esac
read -r -p 'Storage [new / recover] (default new): ' storage_mode
storage_mode="${storage_mode:-new}"
case "$storage_mode" in
  new)
    [[ ! -e "$data" && ! -L "$data" ]] || { echo "Existing storage; select recover instead of initializing." >&2; exit 1; }
    echo "Generate a NEW encryption identity and initialize a NEW empty store."
    read -r -p 'Type INITIALIZE to continue: ' confirm
    [[ "$confirm" == INITIALIZE ]] || exit 1 ;;
  recover)
    echo "Reattach existing filesystems first; use ORIGINAL age identity and off-host registry."
    read -r -p 'Original age identity file: ' recovery_key
    read -r -p 'Original storage registry JSON: ' recovery_registry
    [[ -f "$recovery_key" && ! -L "$recovery_key" && -f "$recovery_registry" && ! -L "$recovery_registry" ]] || exit 1
    read -r -p 'Confirm old VM/CT is fenced and cannot write (type FENCED): ' confirm
    [[ "$confirm" == FENCED ]] || exit 1 ;;
  *) exit 1 ;;
esac
stage="$(mktemp -d "$conf/.first-run.XXXXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
if [[ "$mode" == https || "$mode" == http ]]; then
  # Read configuration before creating irreversible storage/credentials.
  /usr/sbin/multi-backup-https prepare "$stage/https" "$mode"
  origin="$(cat "$stage/https/origin")"
fi
# The hash-password command reads a password securely from the console.
# Capture only the PHC output in a private file; never expose the password.
 /usr/bin/multi-backup-server hash-password > "$stage/admin-hash"
grep -q '^\$argon2id\$' "$stage/admin-hash"
if [[ "$storage_mode" == recover ]]; then
  install -m0600 "$recovery_key" "$stage/age-identity"
  install -m0600 "$recovery_registry" "$stage/storage-registry.json"
  # Preflight with the actual service account BEFORE publishing irreversible
  # credentials. The stage remains root-owned and only traversable by its group.
  chgrp multi-backup "$stage"
  chmod 0710 "$stage"
  chown multi-backup:multi-backup "$stage/age-identity" "$stage/storage-registry.json"
  recover_native() { runuser -u multi-backup -- /usr/bin/env MULTI_BACKUP_AGE_MODE=private-linux /usr/bin/multi-backup-native recovery "$@" --registry "$stage/storage-registry.json" --identity "$stage/age-identity"; }
  recover_native discover
  data="$(recover_native resolve-root)"
  recover_native resolve-stores > "$stage/store-paths"
  [[ "$data" =~ ^/[a-zA-Z0-9._/-]+$ && "$data" != / ]] || { echo "Use a simple absolute mount path for systemd." >&2; exit 1; }
  # Validate all writable store paths before publishing any credentials.
  while IFS= read -r path; do
    [[ "$path" =~ ^/[a-zA-Z0-9._/-]+$ && "$path" != / ]] || { echo "Unsupported systemd mount path." >&2; exit 1; }
  done < "$stage/store-paths"
  echo "Reusing authenticated store at $data"
else
  "$keygen" -o "$stage/age-identity" >/dev/null 2>&1
fi
recipient="$("$keygen" -y "$stage/age-identity")"
[[ "$recipient" =~ ^age1[0-9a-z]+$ ]]
if [[ "$storage_mode" == new ]]; then [[ "$recipient" == age1pq1* ]]; fi
if [[ "$hardened" == true ]]; then
  openssl rand -hex 32 > "$stage/private-gate"
  openssl rand -hex 32 > "$stage/recovery-secret"
  if cmp -s "$stage/private-gate" "$stage/recovery-secret"; then exit 1; fi
fi
# Publish each credential create-only; preserve all keys if initialization fails.
for name in admin-hash age-identity; do
  chown multi-backup:multi-backup "$stage/$name"
  chmod 0600 "$stage/$name"
  ln "$stage/$name" "$conf/secrets/$name"
done
if [[ "$hardened" == true ]]; then
  for name in private-gate recovery-secret; do
    chown multi-backup:multi-backup "$stage/$name"
    chmod 0600 "$stage/$name"
    ln "$stage/$name" "$conf/secrets/$name"
  done
fi
if [[ "$storage_mode" == new ]]; then
  runuser -u multi-backup -- /usr/bin/env MULTI_BACKUP_AGE_MODE=private-linux /usr/bin/multi-backup-native storage init --root "$data" --recipient "$recipient"
  /usr/bin/multi-backup-native recovery create-registry --root "$data" --identity "$conf/secrets/age-identity" --registry "$stage/storage-registry.json"
fi
chown multi-backup:multi-backup "$stage/storage-registry.json"
chmod 0600 "$stage/storage-registry.json"
ln "$stage/storage-registry.json" "$conf/secrets/storage-registry.json"
runuser -u multi-backup -- /usr/bin/env MULTI_BACKUP_AGE_MODE=private-linux /usr/bin/multi-backup-native recovery discover --registry "$conf/secrets/storage-registry.json" --identity "$conf/secrets/age-identity"
if [[ "$storage_mode" == recover ]]; then
  # Only authenticated store roots are added to the hardened sandbox.
  install -d -m0755 /etc/systemd/system/multi-backup-server.service.d
  {
    printf '[Unit]\n'
    while IFS= read -r path; do printf 'RequiresMountsFor=%s\n' "$path"; done < "$stage/store-paths"
    printf '[Service]\n'
    while IFS= read -r path; do printf 'ReadWritePaths=%s\n' "$path"; done < "$stage/store-paths"
  } > /etc/systemd/system/multi-backup-server.service.d/30-recovered-store.conf
fi
sed -e "s|^MULTI_BACKUP_PUBLIC_ORIGIN=.*|MULTI_BACKUP_PUBLIC_ORIGIN=$origin|" \
    -e "s|^MULTI_BACKUP_HARDENED_MODE=.*|MULTI_BACKUP_HARDENED_MODE=$hardened|" \
    -e "s|^MULTI_BACKUP_DATA_ROOT=.*|MULTI_BACKUP_DATA_ROOT=$data|" \
    -e '/^MULTI_BACKUP_AGE_MODE=/d' \
    "$conf/server.env.example" > "$stage/server.env"
if [[ "$hardened" == false ]]; then
  sed -i '/^MULTI_BACKUP_PRIVATE_GATE_SECRET_FILE=/d; /^MULTI_BACKUP_RECOVERY_SECRET_FILE=/d' "$stage/server.env"
fi
chmod 0600 "$stage/server.env"
printf '\nMULTI_BACKUP_LXC_APPLIANCE=true\nMULTI_BACKUP_AGE_MODE=private-linux\nMULTI_BACKUP_LOCAL_RECOVERY_REGISTRY=/etc/multi-backup/secrets/storage-registry.json\n' >> "$stage/server.env"
ln "$stage/server.env" "$conf/server.env"
systemctl daemon-reload
systemctl enable --now multi-backup-server.service
systemctl is-active --quiet multi-backup-server.service
for _ in {1..20}; do
  if curl -fsS --max-time 2 http://127.0.0.1:8080/healthz >/dev/null; then
    echo "Multi Backup server health: OK"
    echo "Back up $conf/secrets/age-identity AND $conf/secrets/storage-registry.json securely OFF this CT before storing data."
    if [[ "$mode" == https || "$mode" == http ]]; then
      /usr/sbin/multi-backup-https activate "$stage/https"
      if [[ "$mode" == https ]]; then
        echo "Direct browser access: $origin (port 443); no SSH tunnel required."
      else
        echo "External TLS termination: $origin via your trusted proxy to CT port 80."
      fi
    elif [[ "$hardened" == true ]]; then
      echo "Configure a trusted HTTPS/mTLS gateway inside the guest and keep the recovery credential offline."
    else
      echo "Local mode only. Optional key-only SSH: install root authorized_keys, then multi-backup-enable-ssh."
      echo "Use an authenticated SSH tunnel to port 8080; do not expose the HTTP backend."
    fi
    exit 0
  fi
  sleep 1
done
echo "Service health check failed. Existing keys/storage preserved. Inspect journalctl -u multi-backup-server." >&2
exit 1
