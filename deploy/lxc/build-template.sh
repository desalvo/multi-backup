#!/usr/bin/env bash
# Build on disposable CI Linux with root privileges, never directly on a PVE host.
set -euo pipefail
umask 022
[[ "$(id -u)" == 0 && $# == 4 ]] || { echo "Usage: sudo build-template.sh bookworm|trixie BIN_DIR OUT_DIR SOURCE_SHA" >&2; exit 1; }
suite="$1"; bins="$(realpath "$2")"; out="$(realpath "$3")"; sha="$4"
case "$suite" in bookworm) version=12;; trixie) version=13;; *) exit 1;; esac
[[ "$sha" =~ ^[0-9a-f]{40}$ && "$(dpkg --print-architecture)" == amd64 ]] || exit 1
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
[[ -f "$bins/multi-backup-server" && -f "$bins/multi-backup-native" ]] || exit 1
name="multi-backup-server_0.1.0-rc2-r649-debian${version}_amd64.tar.zst"
[[ -d "$out" && ! -e "$out/$name" ]] || exit 1
tmp="$(mktemp -d)"
root="$tmp/root"
cleanup() {
  # Never recursively remove a rootfs that still contains a mount.
  if findmnt -rn -o TARGET | grep -F "$root/" >/dev/null; then
    echo "Unexpected mount remains; preserving disposable build tree" >&2
    return
  fi
  rm -rf -- "$tmp"
}
trap cleanup EXIT
mkdir "$root"
debootstrap --arch=amd64 --variant=minbase \
  --force-check-gpg --keyring="$bins/debian-archive-keyring.gpg" \
  --include=systemd-sysv,dbus,age,ca-certificates,iproute2,ifupdown,iputils-ping,netbase,passwd,locales,procps,openssl,curl,libgcc-s1 \
  "$suite" "$root" https://deb.debian.org/debian
# Keep Debian security updates configured; Proxmox will assign hostname/network.
cat > "$root/etc/apt/sources.list" <<EOF
deb https://deb.debian.org/debian $suite main
deb https://deb.debian.org/debian $suite-updates main
deb https://security.debian.org/debian-security $suite-security main
EOF
# Apply current signed security updates before sealing the template. Prevent
# package maintainer scripts from starting services in the build environment.
printf '#!/bin/sh\nexit 101\n' > "$root/usr/sbin/policy-rc.d"
chmod 0755 "$root/usr/sbin/policy-rc.d"
chroot "$root" apt-get update -qq
chroot "$root" /usr/bin/env DEBIAN_FRONTEND=noninteractive apt-get -y --no-install-recommends upgrade
# Optional administration tunnel: install but do not enable SSH.
chroot "$root" /usr/bin/env DEBIAN_FRONTEND=noninteractive apt-get -y --no-install-recommends install openssh-server nginx
# Keep Debian age for existing tools. Only the appliance selects the private pair.
[[ -f "$bins/private-age.deb" && ! -L "$bins/private-age.deb" ]]
test "$(dpkg-deb -f "$bins/private-age.deb" Package)" = multi-backup-age-helper
test "$(dpkg-deb -f "$bins/private-age.deb" Version)" = '1.4.0~candidate2'
test "$(dpkg-deb -f "$bins/private-age.deb" Architecture)" = amd64
install -m0600 "$bins/private-age.deb" "$root/tmp/private-age.deb"
chroot "$root" dpkg -i /tmp/private-age.deb
rm "$root/tmp/private-age.deb"
age_base=/usr/lib/multi-backup/age/1.4.0
chroot "$root" sha256sum "$age_base/bin/age" "$age_base/bin/age-keygen" "$age_base/provenance.json" > "$root$age_base/SHA256SUMS"
systemctl --root="$root" disable nginx.service
rm -f "$root/etc/nginx/sites-enabled/default"
systemctl --root="$root" disable ssh.service
if [[ -f "$root/lib/systemd/system/ssh.socket" || -f "$root/usr/lib/systemd/system/ssh.socket" ]]; then
  systemctl --root="$root" disable ssh.socket
fi
rm -f "$root/usr/sbin/policy-rc.d"
chroot "$root" groupadd --system multi-backup
chroot "$root" useradd --system --gid multi-backup --home-dir /var/lib/multi-backup --shell /usr/sbin/nologin multi-backup
chroot "$root" passwd -l root
uid="$(chroot "$root" id -u multi-backup)"
gid="$(chroot "$root" id -g multi-backup)"
install -d -m0700 -o "$uid" -g "$gid" "$root/var/lib/multi-backup" "$root/var/log/multi-backup"
install -d -m0750 -o 0 -g "$gid" "$root/etc/multi-backup" "$root/etc/multi-backup/secrets"
install -m0755 "$bins/multi-backup-server" "$root/usr/bin/multi-backup-server"
install -m0755 "$bins/multi-backup-native" "$root/usr/bin/multi-backup-native"
install -m0755 "$bins/multi-backup-net-allowlist" "$root/usr/bin/multi-backup-net-allowlist"
install -m0755 "$repo/deploy/lxc/setup-server.sh" "$root/usr/sbin/multi-backup-setup"
install -m0755 "$repo/deploy/lxc/enable-ssh.sh" "$root/usr/sbin/multi-backup-enable-ssh"
install -m0755 "$repo/deploy/lxc/https.sh" "$root/usr/sbin/multi-backup-https"
install -m0644 "$repo/deploy/lxc/motd" "$root/etc/motd"
install -m0755 "$repo/deploy/lxc/motd-status.sh" "$root/etc/update-motd.d/90-multi-backup"
install -d -m0700 "$root/root/.ssh"
install -d -m0755 "$root/etc/ssh/sshd_config.d"
install -m0644 "$repo/deploy/lxc/sshd-appliance.conf" "$root/etc/ssh/sshd_config.d/00-multi-backup-appliance.conf"
install -m0644 "$repo/packaging/linux/multi-backup-server.service" "$root/etc/systemd/system/multi-backup-server.service"
install -m0600 "$repo/deploy/lxc/server.env.example" "$root/etc/multi-backup/server.env.example"
install -d "$root/usr/share/doc/multi-backup"
install -m0644 "$repo/docs/LXC_TEMPLATES_R221.md" "$root/usr/share/doc/multi-backup/README.md"
python3 "$repo/scripts/early/pillow_rc.py" "debian$version-amd64" "$root/usr/share/multi-backup-server/offline"
install -m0644 "$repo/LICENSE" "$root/usr/share/doc/multi-backup/LICENSE"
printf '%s\n' "$sha" > "$root/usr/share/doc/multi-backup/SOURCE_SHA"
chroot "$root" /usr/bin/multi-backup-server --version
chroot "$root" /usr/bin/multi-backup-native --version
# Do not clone machine identity, resolver addresses, random seed or SSH host keys.
: > "$root/etc/machine-id"
rm -f "$root/var/lib/dbus/machine-id" "$root/var/lib/systemd/random-seed"
ln -s /etc/machine-id "$root/var/lib/dbus/machine-id"
rm -f "$root/etc/resolv.conf"
: > "$root/etc/resolv.conf"
rm -f "$root"/etc/ssh/ssh_host_* "$root"/var/cache/apt/archives/*.deb
rm -f "$root/root/.ssh/authorized_keys"
rm -rf "$root/var/lib/apt/lists/"* "$root/tmp/"* "$root/var/tmp/"*
# Debootstrap must leave no host mounts. Refuse before touching /dev.
if findmnt -rn -o TARGET | grep -F "$root/" >/dev/null; then echo "Unexpected mount beneath rootfs" >&2; exit 1; fi
# The container runtime supplies /dev, /proc and /sys, not the template.
find "$root/dev" -mindepth 1 -delete
chroot "$root" dpkg-query -W > "$root/usr/share/doc/multi-backup/DEBIAN_PACKAGES"
tar --numeric-owner --xattrs --acls -C "$root" -cf - . | zstd -T0 -10 -q -o "$tmp/$name"
install -m0644 "$tmp/$name" "$out/$name"
