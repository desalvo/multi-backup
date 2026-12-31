#!/usr/bin/env bash
# ONLY inside the offline VM created by pve-lab.sh.
set -Eeuo pipefail
umask 077
trap 'printf "FAIL PVE guest line %s\\n" "$LINENO" >&2' ERR
[[ $1 =~ ^[0-9a-f]{40}$ && $PWD == /opt/mb-pve && $(hostname) == pvelab ]]
[[ $(systemd-detect-virt --vm) =~ ^(kvm|qemu)$ && $(ls /sys/class/net) == lo ]]
if systemd-detect-virt --quiet --container; then exit 1; fi
grep -Fw "mb.lab=$1" /proc/cmdline >/dev/null
sha=$1
sha256sum -c --strict checksums
ip -4 address show dev lo | grep -F '192.0.2.10/32'
getent -s files hosts pvelab | grep -F '192.0.2.10'
systemctl start pve-cluster
mountpoint -q /etc/pve
pveversion
modprobe loop
install -d -m 0711 /srv/isolated
pvesm add dir mblab --path /srv/isolated --content rootdir,vztmpl,backup
# Traverse the local directory storage from the unprivileged tar namespace.
# Keep the dump files private and use local, sticky temporary storage.
for path in /srv/isolated/{template,template/cache,dump,images}; do
 install -d -m 0711 "$path"
done
for attempt in $(seq 1 30); do
 if pvesm status --storage mblab | grep -Eq '^mblab[[:space:]]+dir[[:space:]]+active[[:space:]]'; then break; fi
 sleep 1
done
pvesm status --storage mblab | grep -Eq '^mblab[[:space:]]+dir[[:space:]]+active[[:space:]]'
boot(){
 pct config "$1" | grep -Fx 'unprivileged: 1'
 pct start "$1"
 for attempt in $(seq 1 90); do
  if pct exec "$1" -- systemctl is-active --quiet multi-user.target; then return; fi
  sleep 1
 done
 return 1
}
for v in 12 13; do
 id=$((800+v))
 clone=$((900+v))
 file="multi-backup-server_0.1.0-rc3-r651-debian${v}_amd64.tar.zst"
 digest=$(sha256sum "$file" | cut -d' ' -f1)
 mv "$file" /srv/isolated/template/cache/
 pct create "$id" "mblab:vztmpl/$file" --ostype debian --unprivileged 1 --rootfs mblab:3 \
  --hostname "mb$v" --cores 2 --memory 1024 --swap 0 --features nesting=1 --tags mb-field-fixture
 boot "$id"
 pct push "$id" pve-ct.sh /root/check.sh --perms 0700
 pct push "$id" mb-test.hash /root/mb-test.hash --perms 0600
 pct exec "$id" -- bash /root/check.sh new "$sha" "$v"
 pct shutdown "$id" --timeout 90
 vzdump "$id" --mode stop --storage mblab --compress zstd --tmpdir /var/tmp --quiet 1
 dumps=(/srv/isolated/dump/vzdump-lxc-"$id"-*.tar.zst)
 [[ ${#dumps[@]} == 1 && -s ${dumps[0]} ]]
 pct restore "$clone" "${dumps[0]}" --hostname "mb$v" --storage mblab --unprivileged 1
 boot "$clone"
 pct exec "$clone" -- bash /root/check.sh restored "$sha" "$v"
 pct shutdown "$clone" --timeout 90
 echo "PASS PVE $sha $v $digest create start health age vzdump restore"
done
echo "COMPLETE PVE $sha"
