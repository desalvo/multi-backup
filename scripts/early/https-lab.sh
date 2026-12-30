#!/usr/bin/env bash
# Separate, loopback-only network and trust store, no account credentials.
set -Eeuo pipefail
umask 077
[[ $RUNNER_ENVIRONMENT == github-hosted && $GITHUB_ACTIONS == true && $EUID -ne 0 && $1 =~ ^(sia|seafile)$ ]]
lab=$(mktemp -d)
trap 'rm -rf -- "$lab"' EXIT
source scripts/ci/signed-task-fixture.sh
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
mb_sign_fixture "$1" "rust/target/release/libmulti_backup_plugin_$1.so" "$lab"
age-keygen -o "$lab/owner" >/dev/null 2>&1
(
 cd "$lab"
 openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj '/CN=Disposable RC3 loopback CA' \
   -addext "basicConstraints=critical,CA:TRUE" -keyout ca.key -out ca.crt 2>/dev/null
 openssl req -newkey rsa:2048 -nodes -subj /CN=127.0.0.1 -keyout local.key -out local.csr 2>/dev/null
 printf '%s\n' 'subjectAltName=IP:127.0.0.1' 'basicConstraints=critical,CA:FALSE' 'extendedKeyUsage=serverAuth' > ext
 openssl x509 -req -in local.csr -CA ca.crt -CAkey ca.key -CAcreateserial -out local.crt -days 1 -extfile ext
 rm ca.key
)
sudo -n unshare --mount --net --propagation private /usr/bin/env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin \
 /bin/bash -s -- "$lab" "$1" "$(id -u)" "$(id -g)" "$(readlink /proc/self/ns/net)" "$(readlink /proc/self/ns/mnt)" <<'NS'
set -Eeuo pipefail
umask 077
[[ $(readlink /proc/self/ns/net) != "$5" && $(readlink /proc/self/ns/mnt) != "$6" ]]
[[ $(awk -F: 'NR>2{gsub(" ","",$1); print $1}' /proc/net/dev) == lo ]]
ip link set lo up
mount --bind "$1/ca.crt" /etc/ssl/certs/ca-certificates.crt
mount -o remount,bind,ro /etc/ssl/certs/ca-certificates.crt
export HOME=$1 NO_PROXY=127.0.0.1
exec setpriv --no-new-privs --bounding-set=-all --inh-caps=-all --ambient-caps=-all \
 --reuid="$3" --regid="$4" --clear-groups python3 -I scripts/early/https-fixture.py "$1" "$2"
NS
