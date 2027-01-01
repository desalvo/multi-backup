#!/usr/bin/env bash
# Entered with an empty environment from a disposable hosted runner only.
set -Eeuo pipefail
umask 077
[[ $# == 4 && $EUID == 0 && $1 =~ ^[a-z0-9-]+$ && $3 =~ ^[1-9][0-9]*$ && $4 =~ ^[1-9][0-9]*$ ]]
id=$1 root=$2 uid=$3 gid=$4
[[ $root =~ ^/[a-zA-Z0-9._/-]+$ && $root == "$(realpath -e -- "$root")" ]]
[[ $(stat -c '%u:%a' -- "$root") == "$uid:700" ]]
[[ "$(readlink /proc/self/ns/net)" != "$MB_PARENT_NET" && "$(readlink /proc/self/ns/mnt)" != "$MB_PARENT_MNT" ]]
for ns in mnt net; do
    initial=$(readlink "/proc/1/ns/$ns")
    current=$(readlink "/proc/self/ns/$ns")
    [[ -n $initial && -n $current && $initial != "$current" ]]
done
[[ $(awk -F: 'NR>2{gsub(" ","",$1);print $1}' /proc/net/dev) == lo ]]
for path in "$root" /etc/hosts /etc/ssl/certs/ca-certificates.crt /usr/bin /usr/local/bin; do
    [[ $(findmnt -rn -T "$path" -o PROPAGATION) == private ]]
done
ip link set lo up
printf '0\n' >/proc/sys/net/ipv4/ip_unprivileged_port_start
for pair in ca.crt:/etc/ssl/certs/ca-certificates.crt lab-hosts:/etc/hosts; do
    src="$root/${pair%:*}"
    dest="${pair#*:}"
    [[ -f $src && ! -L $src ]]
    mount --bind "$src" "$dest"
    mount -o remount,bind,ro,nosuid,nodev,noexec "$dest"
done
mkdir -- "$root/ram"
mount -t ramfs -o mode=0700,nosuid,nodev,noexec ramfs "$root/ram"
chown "$uid:$gid" "$root/ram"
case "$id" in
    beegfs|daos|dcache|gpfs|orangefs|xrootd|fc|proxmox)
        bash scripts/qualification/storage-mount.sh "$@";;
    afs|icloud|mega|proton-drive|storj-native|github)
        dest=/usr/bin
        case "$id" in
            afs) bash scripts/qualification/expansion-mount.sh "$@"; clients=(fs tokens);;
            icloud) clients=(rclone);;
            mega) clients=(mega-get mega-put);;
            proton-drive) clients=(proton-drive); dest=/usr/local/bin;;
            storj-native) clients=(uplink);;
            github) clients=(git gh);;
        esac
        stage=$root/helpers
        mkdir -- "$stage"
        mount -t tmpfs -o nosuid,nodev,size=1m,mode=0755 mb-clients "$stage"
        for client in "${clients[@]}"; do
            helper=scripts/qualification/expansion-client.py
            if [[ $id == github ]]; then helper="$root/bin/$client"; fi
            [[ -f $helper && ! -L $helper ]]
            install -m 0755 -T -- "$helper" "$stage/$client"
        done
        mount -t overlay -o "ro,nosuid,nodev,lowerdir=$stage:$dest" overlay "$dest";;
esac
exec /usr/bin/setpriv --no-new-privs --bounding-set=-all --inh-caps=-all --ambient-caps=-all \
    --reuid="$uid" --regid="$gid" --clear-groups /usr/bin/env -i HOME="$root" PATH="$PATH" NO_PROXY='*' \
    MB_PARENT_NET="$MB_PARENT_NET" MB_PARENT_MNT="$MB_PARENT_MNT" \
    /usr/bin/python3 -I scripts/qualification/laboratory.py run "$id" "$root"
