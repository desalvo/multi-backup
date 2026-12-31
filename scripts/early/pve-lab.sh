#!/usr/bin/env bash
# No network or host volumes inside the VM. Discard its entire disk on exit.
set -Eeuo pipefail
umask 077
[[ $EUID -ne 0 && $RUNNER_ENVIRONMENT == github-hosted && $GITHUB_ACTIONS == true ]]
[[ $GITHUB_REPOSITORY == desalvo/multi-backup && $(git rev-parse HEAD) == "$GITHUB_SHA" ]]
[[ $GITHUB_SHA =~ ^[0-9a-f]{40}$ && -c /dev/kvm ]]
assets=$(realpath "$1")
work=$(mktemp -d)
scripts=$(realpath scripts/early)
ct=""
cleanup(){
 if [[ -n $ct ]]; then docker rm -f "$ct" >/dev/null || true; fi
 sudo rm -rf -- "$work"
}
trap cleanup EXIT
cd "$work"
[[ $(df -Pk . | awk 'END{print $4}') -ge 11534336 ]]
sudo apt-get update -qq
sudo apt-get install -y --no-install-recommends qemu-system-x86 seabios e2fsprogs acl python3-argon2
sudo setfacl -m "u:$(id -un):rw" /dev/kvm
mkdir root lab
chmod 0755 root
cp "$scripts/pve-build.sh" lab/
curl -q --proto '=https' -fsS --retry 4 --max-time 90 --max-filesize 1048576 \
 https://enterprise.proxmox.com/debian/proxmox-archive-keyring-trixie.gpg -o lab/trixie.gpg
ct=$(docker create --hostname pvelab.lab.invalid --mount "type=bind,src=$work/lab,dst=/lab,readonly" debian:trixie bash /lab/pve-build.sh)
docker start -a "$ct"
[[ $(docker inspect --format '{{.State.ExitCode}}' "$ct") == 0 ]]
docker export "$ct" | sudo tar --numeric-owner -x -C root
docker rm "$ct"
ct=""
# The export becomes a real KVM guest. PID 1 must not inherit Docker markers.
[[ ! -L root/run ]]
sudo rm -f root/.dockerenv root/run/.containerenv
echo pvelab | sudo tee root/etc/hostname >/dev/null
printf '127.0.0.1 localhost\n192.0.2.10 pvelab.lab.invalid pvelab\n::1 localhost ip6-localhost\n' | sudo tee root/etc/hosts >/dev/null
echo '/dev/vda / ext4 defaults 0 1' | sudo tee root/etc/fstab >/dev/null
echo root:100000:65536 | sudo tee root/etc/subuid root/etc/subgid >/dev/null
dir=root/opt/mb-pve
sudo install -d -m 0700 "$dir"
sudo cp "$scripts/pve-guest.sh" "$scripts/pve-ct.sh" "$dir/"
python3 -I -c 'import secrets, argon2;print(argon2.PasswordHasher().hash(secrets.token_hex(32)))' | sudo tee "$dir/mb-test.hash" >/dev/null
for v in 12 13; do
 file="multi-backup-server_0.1.0-rc3-r653-debian${v}_amd64.tar.zst"
 sudo cp "$assets/$file" "$dir/"
 digest=$(sha256sum "$assets/$file" | cut -d' ' -f1)
 echo "$digest  $file" | sudo tee -a "$dir/checksums" >/dev/null
 echo "PASS PVE $GITHUB_SHA $v $digest create start health age vzdump restore" >> expected
done
# Resolve the node on loopback before pmxcfs starts, even on a fresh VM.
sudo tee root/etc/systemd/system/mb-lab-loopback.service >/dev/null <<'NETWORK'
[Unit]
Before=pve-cluster.service
After=network.target
[Service]
Type=oneshot
ExecStart=/usr/sbin/ip link set lo up
ExecStart=/usr/sbin/ip address replace 192.0.2.10/32 dev lo
RemainAfterExit=yes
NETWORK
sudo tee root/etc/systemd/system/mb-pve.service >/dev/null <<UNIT
[Unit]
After=local-fs.target mb-lab-loopback.service pve-cluster.service
Requires=mb-lab-loopback.service
Wants=pve-cluster.service
[Service]
Type=oneshot
WorkingDirectory=/opt/mb-pve
ExecStart=/bin/bash /opt/mb-pve/pve-guest.sh $GITHUB_SHA
ExecStopPost=/bin/systemctl --no-block poweroff
StandardOutput=tty
StandardError=tty
TTYPath=/dev/ttyS0
TimeoutStartSec=22min
UNIT
# The disposable CLI node initializes pmxcfs explicitly. Prevent pveproxy
# from racing this first-run setup or opening a web service in the VM.
sudo ln -s /dev/null root/etc/systemd/system/pveproxy.service
sudo ln -s /dev/null root/etc/systemd/system/spiceproxy.service
# Keep the console reserved for the guest proof.
sudo ln -s /dev/null root/etc/systemd/system/serial-getty@ttyS0.service
sudo mkdir -p root/etc/systemd/system/multi-user.target.wants
sudo ln -s ../mb-pve.service root/etc/systemd/system/multi-user.target.wants/
release=$(sudo cat root/etc/lab-kernel)
[[ $release =~ ^[0-9.-]+-pve$ ]]
sudo cp "root/boot/vmlinuz-$release" kernel
sudo cp "root/boot/initrd.img-$release" initrd
sudo chown "$(id -u)" kernel initrd
chmod 0600 kernel initrd
truncate -s 14G disk
sudo mkfs.ext4 -q -F -d root disk
sudo rm -rf -- "$work/root"
[[ -r kernel && -r initrd && -w disk ]]
timeout --kill-after=20s 28m qemu-system-x86_64 -no-user-config -nodefaults -enable-kvm -cpu host,kvm=on,hypervisor=on \
 -smbios "type=1,manufacturer=QEMU,product=MB-PVE-LAB,serial=$GITHUB_SHA" \
 -smp 2 -m 4096 -device virtio-rng-pci -nic none -display none -monitor none -no-reboot -kernel kernel -initrd initrd \
 -drive file=disk,format=raw,if=virtio -append "root=/dev/vda rw console=ttyS0 panic=1 quiet systemd.show_status=false mb.lab=$GITHUB_SHA" \
 -serial stdio </dev/null | tr -d '\r' | tee console
grep -Fx "COMPLETE PVE $GITHUB_SHA" console
grep '^PASS PVE ' console > proof
cmp expected proof
install -m 0600 proof "$RUNNER_TEMP/RC3-PVE.txt"
