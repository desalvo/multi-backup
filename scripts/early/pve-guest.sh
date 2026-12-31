#!/usr/bin/env bash
# ONLY inside the offline VM created by pve-lab.sh.
set -Eeuo pipefail
umask 077
trap 'printf "FAIL PVE guest line %s\\n" "$LINENO" >&2' ERR
# Inspect kernel links, not sysfs directory entries such as bonding_masters.
# No NICs. Only allow the loopback and inactive, unattached kernel defaults.
isolated_links(){
 jq -se '
  length == 1 and (.[0] | type == "array" and
    (length == (map(.ifname) | unique | length)) and
    ([.[] | select(.ifname == "lo" and .link_type == "loopback"
         and (.flags | type == "array" and index("UP") != null))] | length == 1) and
    all(.[];
      (.ifname == "lo" and .link_type == "loopback") or
      (.operstate == "DOWN" and (.flags | type == "array" and index("UP") == null)
       and (has("master") | not) and (has("link_index") | not)
       and ([.ifname,.linkinfo.info_kind] as $dev |
         [["bond0","bond"],["tunl0","ipip"],["ip6tnl0","ip6tnl"],["sit0","sit"],
          ["gre0","gre"],["gretap0","gretap"],["ip6gre0","ip6gre"],
          ["ip6gretap0","ip6gretap"],["erspan0","erspan"],["dummy0","dummy"],
          ["teql0","teql"],["ip_vti0","vti"],["ip6_vti0","vti6"]] | index([$dev]) != null))))' >/dev/null
}
# The parser-only test path never enters the VM workload.
if [[ $1 == --check-links ]]; then isolated_links; exit 0; fi
[[ $EUID == 0 && $1 =~ ^[0-9a-f]{40}$ && $PWD == /opt/mb-pve && $(hostname) == pvelab ]]
vm=$(systemd-detect-virt --vm || true)
printf 'PVE preflight VM %s\n' "$vm"
ip -brief link show
if systemd-detect-virt --quiet --container; then exit 1; fi
[[ $vm =~ ^(kvm|qemu)$ ]]
[[ $(cat /sys/class/dmi/id/sys_vendor) == QEMU ]]
[[ $(cat /sys/class/dmi/id/product_name) == MB-PVE-LAB ]]
[[ $(cat /sys/class/dmi/id/product_serial) == "$1" ]]
grep -Fw "mb.lab=$1" /proc/cmdline >/dev/null
for dev in /sys/class/net/*/device; do [[ ! -e $dev && ! -L $dev ]]; done
ip -j -d link show | isolated_links
ip -j address show | jq -e 'all(.[]; .ifname == "lo" or .addr_info == [])' >/dev/null
for family in -4 -6; do
 ip "$family" -j route show table all | jq -e 'all(.[]; .dev == "lo")' >/dev/null
done
sha=$1
sha256sum -c --strict checksums
ip -4 address show dev lo | grep -F '192.0.2.10/32'
getent -s files hosts pvelab | grep -F '192.0.2.10'
systemctl start pve-cluster
mountpoint -q /etc/pve
pveversion
# A fresh pmxcfs mount is not a configured node. The normal proxy startup
# generates these files, but no web proxy runs on this offline console lab.
[[ ! -e /etc/pve/corosync.conf && ! -e /srv/isolated ]]
install -d -m 0700 /root/.ssh
ssh-keygen -A >/dev/null
test -s /etc/ssh/ssh_host_rsa_key.pub
timeout 100s pvecm updatecerts >/dev/null
mountpoint -q /etc/pve
[[ -d /etc/pve/priv && -d /etc/pve/nodes/pvelab/lxc ]]
test -s /etc/pve/nodes/pvelab/pve-ssl.pem
systemctl start lxcfs
systemctl is-active --quiet pve-cluster
systemctl is-active --quiet lxcfs
echo "PVE standalone node initialized"
modprobe loop
install -d -m 0711 /srv/isolated
pvesm add dir mblab --path /srv/isolated --content rootdir,vztmpl,backup
# Traverse the local directory storage from the unprivileged tar namespace.
# Keep the dump files private and use a dedicated local staging directory.
install -d -m 0700 /srv/isolated/dump
for path in /srv/isolated/{template,template/cache,images,work}; do
 install -d -m 0711 "$path"
done
for attempt in $(seq 1 30); do
 if pvesm status --storage mblab | grep -Eq '^[[:space:]]*mblab[[:space:]]+dir[[:space:]]+active[[:space:]]'; then break; fi
 sleep 1
done
pvesm status --storage mblab
pvesm status --storage mblab | grep -Eq '^[[:space:]]*mblab[[:space:]]+dir[[:space:]]+active[[:space:]]'
# PVE creates /var/lib/lxc/<id>/rootfs and vzdump staging directories
# with the caller's umask. The mapped tar process must traverse their
# parents. Keep the fixture, archive and credentials private.
install -d -m 0711 /var/lib/lxc
lxc-usernsexec -m u:0:100000:65536 -m g:0:100000:65536 -- /usr/bin/test -x /var/lib/lxc
pve_stage() (
 case "$1 $2" in
  'pct create'|'pct restore'|'pct start'|'vzdump 812'|'vzdump 813') ;;
  *) exit 1 ;;
 esac
 umask 022
 "$@"
)
boot(){
 pct config "$1" | grep -Fx 'unprivileged: 1'
 pve_stage pct start "$1"
 for attempt in $(seq 1 90); do
  if pct exec "$1" -- systemctl is-active --quiet multi-user.target; then return; fi
  sleep 1
 done
 pct status "$1"
 return 1
}
for v in 12 13; do
 id=$((800+v))
 clone=$((900+v))
 file="multi-backup-server_0.1.0-rc3-r654-debian${v}_amd64.tar.zst"
 digest=$(sha256sum "$file" | cut -d' ' -f1)
 mv "$file" /srv/isolated/template/cache/
 pve_stage pct create "$id" "mblab:vztmpl/$file" --ostype debian --unprivileged 1 --rootfs mblab:3 \
  --hostname "mb$v" --cores 2 --memory 1024 --swap 0 --features nesting=1 --tags mb-field-fixture
 boot "$id"
 pct push "$id" pve-ct.sh /root/check.sh --perms 0700
 pct push "$id" mb-test.hash /root/mb-test.hash --perms 0600
 pct exec "$id" -- bash /root/check.sh new "$sha" "$v"
 pct shutdown "$id" --timeout 90
 pve_stage vzdump "$id" --mode stop --storage mblab --compress zstd --tmpdir /srv/isolated/work --quiet 1
 dumps=(/srv/isolated/dump/vzdump-lxc-"$id"-*.tar.zst)
 [[ ${#dumps[@]} == 1 && -s ${dumps[0]} ]]
 chmod 0600 "${dumps[0]}"
 pve_stage pct restore "$clone" "${dumps[0]}" --hostname "mb$v" --storage mblab --unprivileged 1
 boot "$clone"
 pct exec "$clone" -- bash /root/check.sh restored "$sha" "$v"
 pct shutdown "$clone" --timeout 90
 echo "PASS PVE $sha $v $digest create start health age vzdump restore"
done
echo "COMPLETE PVE $sha"
