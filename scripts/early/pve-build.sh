#!/usr/bin/env bash
# Build the temporary VM root in an ordinary disposable Debian container.
set -Eeuo pipefail
[[ -f /.dockerenv && $(dpkg --print-architecture) == amd64 && $(cat /etc/debian_version) == 13* ]]
echo '136673be77aba35dcce385b28737689ad64fd785a797e57897589aed08db6e45  /lab/trixie.gpg' | sha256sum --strict -c -
export DEBIAN_FRONTEND=noninteractive
printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d
chmod 755 /usr/sbin/policy-rc.d
# pve-manager consumes the appliance catalog from its doc directory at
# configure time. Preserve that package path even if image defaults change.
echo 'path-include=/usr/share/doc/pve-manager/*' > /etc/dpkg/dpkg.cfg.d/zz-mb-pve
apt-get -o APT::Update::Error-Mode=any update
apt-get install -y --no-install-recommends ca-certificates initramfs-tools systemd-sysv dbus udev
key=/usr/share/keyrings/proxmox-archive-keyring.gpg
install -m 0644 /lab/trixie.gpg "$key"
echo "deb [signed-by=$key] http://download.proxmox.com/debian/pve trixie pve-no-subscription" > /etc/apt/sources.list.d/pve-lab.list
apt-get -o APT::Update::Error-Mode=any -o Acquire::Retries=4 update
apt-get install -y --no-install-recommends age jq python3 proxmox-default-kernel \
 pve-manager pve-container lxc-pve pve-cluster apparmor uidmap libpam-systemd zstd \
 procps iproute2 openssl openssh-client curl kmod xz-utils e2fsprogs fuse3
test -s /usr/share/doc/pve-manager/aplinfo.dat
for pkg in pve-manager pve-container pve-cluster lxc-pve; do
 [[ $(dpkg-query -W -f='${Status}' "$pkg") == "install ok installed" ]]
done
kernel=$(ls /boot/vmlinuz-*-pve | sort -V | tail -1)
release=$(basename "$kernel" | cut -d- -f2-)
printf 'virtio_pci\nvirtio_blk\next4\n' >> /etc/initramfs-tools/modules
update-initramfs -u -k "$release"
test -s "/boot/initrd.img-$release"
printf '%s\n' "$release" > /etc/lab-kernel
apt-get clean
rm -rf /var/lib/apt/lists/*
rm -f /usr/sbin/policy-rc.d
: > /etc/machine-id
