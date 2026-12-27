#!/usr/bin/env bash
# Positive and negative tests of the release module. No GitHub credentials,
# network or changes to the host helper files. Mounts die with the namespace.
set -Eeuo pipefail
umask 077
[[ -z ${GH_TOKEN:-} && -z ${GITHUB_TOKEN:-} && -z ${MB_READ_TOKEN:-} && -z ${MB_WRITE_TOKEN:-} ]]
[[ $EUID != 0 && $# == 0 ]]
lab=$(mktemp -d /tmp/mb-gh-lab.XXXXXXXX)
trap 'rm -rf -- "$lab"' EXIT
build=rust/target
profile=release
if [[ ${GITHUB_ACTIONS:-} == true ]]; then
 [[ ${RUNNER_ENVIRONMENT:-} == github-hosted && $GITHUB_REPOSITORY == desalvo/multi-backup ]]
 ns=(sudo -n /usr/bin/unshare --mount --net --propagation private)
else
 # Run locally without sudo. A shared cargo build may be used for development.
 ns=(unshare --user --map-current-user --keep-caps --mount --net --propagation private)
 build=${CARGO_TARGET_DIR:-$build}
 profile=${MB_GH_LAB_PROFILE:-release}
 [[ $profile == debug || $profile == release ]]
fi
mkdir "$lab/bin" "$lab/target" "$lab/target/debug" "$lab/target/release"
cp "$build/debug/multi-backup-native" "$build/debug/multi-backup-plugin-host" "$lab/target/debug"
cp "$build/$profile/libmulti_backup_plugin_github.so" "$lab/target/release/"
cp scripts/ci/github-recovery-fixture.py "$lab/fixture.py"
for tool in age age-keygen; do cp "$(command -v "$tool")" "$lab/bin/$tool"; done
for helper in git gh; do
 printf '#!/bin/sh\nexec /usr/bin/python3 -I "%s/fixture.py" "%s" "$@"\n' "$lab" "$helper" > "$lab/$helper"
 chmod 700 "$lab/$helper"
done
test -x /usr/lib/git-core/git
for role in read write; do openssl rand -hex 24 > "$lab/$role"; done
# Create a disposable two-ref source without the operator's Git configuration.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_ALLOW_PROTOCOL=file
git init -q --template= --initial-branch=main "$lab/source"
printf 'sample\n' > "$lab/source/example.txt"
git -C "$lab/source" add example.txt
git -C "$lab/source" -c user.name=Lab -c user.email=lab@example.invalid commit -qm fixture
git -C "$lab/source" tag example
git clone -q --bare --no-local "$lab/source" "$lab/source.git"
# Use a private, non-propagating mount namespace and drop ALL capabilities
# before handing execution to the lab. Only temporary read-only overlays.
"${ns[@]}" /usr/bin/env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin /bin/bash -s -- \
 "$lab" "$(id -u)" "$(id -g)" "$(readlink /proc/self/ns/net)" "$(readlink /proc/self/ns/mnt)" <<'ISOLATED'
set -Eeuo pipefail
lab=$1
[[ $(readlink /proc/self/ns/net) != "$4" && $(readlink /proc/self/ns/mnt) != "$5" ]]
[[ $(awk -F: 'NR>2{gsub(/ /,"",$1);print $1}' /proc/net/dev) == lo ]]
overlay(){
 mount --bind "$1" "$2"
 mount -o remount,bind,ro "$2"
}
overlay "$lab/git" /usr/bin/git
overlay "$lab/gh" /usr/bin/gh
# The broker clears PATH. Provide the same age binaries in its private view.
overlay "$lab/bin" /usr/sbin
drop=(--no-new-privs --bounding-set=-all --inh-caps=-all --ambient-caps=-all)
if (( EUID == 0 )); then drop+=(--reuid="$2" --regid="$3" --clear-groups); fi
export MB_GH_LAB="$lab" HOME="$lab" MB_TEST_ACCOUNT=mb-fixture MB_TEST_ACCOUNT_ID=401
export MB_TEST_SOURCE=mb-fixture/mb-field-source MB_TEST_SOURCE_ID=511 GITHUB_RUN_ID=631 GITHUB_RUN_ATTEMPT=1
exec setpriv "${drop[@]}" /bin/bash scripts/ci/github-remote-recovery-field.sh --offline
ISOLATED
for marker in disabled pushed duplicate; do test -f "$lab/$marker"; done
git --git-dir="$lab/target.git" fsck --full
git --git-dir="$lab/target.git" show-ref | cmp - <(git --git-dir="$lab/source.git" show-ref)
echo 'PASS offline-only, Actions disabled before one atomic push, duplicate refused, exact refs verified'
