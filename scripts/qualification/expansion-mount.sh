#!/usr/bin/env bash
# Private fixture for the separate, non-distributable AFS lab build only.
set -Eeuo pipefail
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
[[ $# == 4 && $1 == afs && $3 =~ ^[1-9][0-9]*$ && $4 =~ ^[1-9][0-9]*$ ]]
[[ $2 == "$(realpath -e -- "$2")" && $(stat -c '%u:%a' -- "$2") == "$3:700" ]]
for ns in mnt net; do
    initial=$(readlink "/proc/1/ns/$ns")
    current=$(readlink "/proc/self/ns/$ns")
    [[ -n $initial && -n $current && $initial != "$current" ]]
done
[[ $(awk -F: 'NR>2{gsub(" ","",$1);print $1}' /proc/net/dev) == lo ]]
[[ "$(findmnt -rn -o PROPAGATION -T /mnt)" == private ]]
[[ "$(findmnt -rn -o FSTYPE -T "$2/ram")" == ramfs ]]
mount -t ramfs -o nodev,nosuid,noexec,mode=0755 ramfs /mnt
rw=/mnt/afs/.qualification.invalid/fixture
ro=/mnt/afs/qualification.invalid/fixture
umask 022
mkdir -p "$rw" "$ro"
chmod 0700 "$rw"
chown "$3:$4" "$rw"
mount --bind "$rw" "$ro"
mount -o remount,bind,ro,nodev,nosuid,noexec "$ro"
