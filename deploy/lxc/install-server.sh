#!/usr/bin/env bash
# Run INSIDE an existing Debian 12/13 LXC guest, never on a PVE host.
# Requires a separately trusted SHA256 for the matching-architecture binary.
set -euo pipefail
umask 077
[[ "$(id -u)" == 0 ]] || { echo "Run inside guest as root" >&2; exit 1; }
[[ "$(systemd-detect-virt --container)" == lxc ]] || { echo "Refusing non-LXC system" >&2; exit 1; }
. /etc/os-release
[[ "$ID" == debian && ( "$VERSION_ID" == 12 || "$VERSION_ID" == 13 ) ]] || { echo "Debian 12/13 required" >&2; exit 1; }
[[ $# == 2 && "$2" =~ ^[a-fA-F0-9]{64}$ && -f "$1" && ! -L "$1" ]] || { echo "Usage: install-server.sh BINARY TRUSTED_SHA256" >&2; exit 1; }
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
binary="$(realpath "$1")"
printf '%s  %s\n' "$2" "$binary" | sha256sum --check --strict -
[[ ! -e /usr/bin/multi-backup-server && ! -e /etc/multi-backup/server.env ]] || { echo "Existing installation; no overwrite" >&2; exit 1; }
apt-get update
apt-get install -y --no-install-recommends age ca-certificates
getent group multi-backup >/dev/null || groupadd --system multi-backup
id multi-backup >/dev/null 2>&1 || useradd --system --gid multi-backup --home-dir /var/lib/multi-backup --shell /usr/sbin/nologin multi-backup
install -d -m0700 -o multi-backup -g multi-backup /var/lib/multi-backup /var/log/multi-backup
install -d -m0750 -o root -g multi-backup /etc/multi-backup /etc/multi-backup/secrets
install -m0755 "$binary" /usr/bin/multi-backup-server
/usr/bin/multi-backup-server --version
install -m0644 "$repo/packaging/linux/multi-backup-server.service" /etc/systemd/system/multi-backup-server.service
install -m0600 "$repo/deploy/lxc/server.env.example" /etc/multi-backup/server.env
systemctl daemon-reload
echo "Installed, NOT started or enabled. Configure owner-protected secrets, storage and trusted HTTPS gateway first."
