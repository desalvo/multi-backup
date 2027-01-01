#!/usr/bin/env bash
# Called once in a disposable, loopback-only namespace before dropping privileges.
# No loop devices, real SAN endpoints, changes to /usr, or helper replacements.
set -Eeuo pipefail
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
umask 077
[[ $# == 4 && $EUID == 0 ]]
provider=$1 root=$2 uid=$3 gid=$4
[[ $root =~ ^/[a-zA-Z0-9._/-]+$ && $root == "$(realpath -e -- "$root")" ]]
[[ $uid =~ ^[1-9][0-9]*$ && $gid =~ ^[1-9][0-9]*$ ]]
[[ -d $root && $(stat -c '%u:%a' -- "$root") == "$uid:700" ]]
for ns in mnt net; do
    initial=$(readlink "/proc/1/ns/$ns")
    current=$(readlink "/proc/self/ns/$ns")
    [[ -n $initial && -n $current && $initial != "$current" ]]
done
[[ $(awk -F: 'NR>2{gsub(" ","",$1);print $1}' /proc/net/dev) == lo ]]
for path in "$root" /usr/bin /usr/sbin; do
    [[ $(findmnt -rn -T "$path" -o PROPAGATION) == private ]]
done
case $provider in
    beegfs|daos|dcache|gpfs|orangefs|xrootd|fc)
        mkdir -- "$root/writer" "$root/reader"
        mount -t tmpfs -o "nosuid,nodev,noexec,size=16m,mode=0700,uid=$uid,gid=$gid" \
            "mb-qualification-$provider" "$root/writer"
        mount --bind "$root/writer" "$root/reader"
        mount -o remount,bind,ro,nosuid,nodev,noexec "$root/reader"
        ;;
    proxmox)
        # Read-only overlay. Both commands exist only for this namespace's lifetime.
        [[ ! -e /usr/bin/pvesh && ! -L /usr/bin/pvesh ]]
        [[ ! -e /usr/sbin/pvesm && ! -L /usr/sbin/pvesm ]]
        overlay=$root/pve-helpers
        mkdir -- "$overlay"
        mount -t tmpfs -o nosuid,nodev,size=1m,mode=0755 mb-pve-helpers "$overlay"
        # Each helper is visible only at the fixed pathname used by the provider.
        mkdir -m 0755 "$overlay/bin" "$overlay/sbin"
        for cmd in bin/pvesh sbin/pvesm; do
            sed "s|@@LAB@@|$root|" "$(dirname "$0")/storage-pve.py" > "$overlay/$cmd"
            chmod 0755 "$overlay/$cmd"
        done
        if [[ /usr/sbin -ef /usr/bin ]]; then
            mount -t overlay -o "ro,nosuid,nodev,lowerdir=$overlay/bin:$overlay/sbin:/usr/bin" overlay /usr/bin
        else
            mount -t overlay -o "ro,nosuid,nodev,lowerdir=$overlay/bin:/usr/bin" overlay /usr/bin
            mount -t overlay -o "ro,nosuid,nodev,lowerdir=$overlay/sbin:/usr/sbin" overlay /usr/sbin
        fi
        ;;
    *) exit 2 ;;
esac
