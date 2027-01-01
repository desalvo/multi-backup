#!/usr/bin/env bash
# Dependency bootstrap for disposable GitHub-hosted Rocky Linux 10 x86_64 containers.
# Use the HTTPS base URLs shipped by rocky-repos with the image's own trust anchor.
set -Eeuo pipefail
umask 077
[[ $# == 1 && "$1" =~ ^(agent|desktop)$ ]]
[[ $(id -u) == 0 && $(uname -m) == x86_64 ]]
[[ ${GITHUB_ACTIONS:-} == true && ${RUNNER_ENVIRONMENT:-} == github-hosted && -f /.dockerenv ]]
source /etc/os-release
[[ $ID == rocky && ${VERSION_ID%%.*} == 10 ]]
key=/etc/pki/rpm-gpg/RPM-GPG-KEY-Rocky-10
[[ -s $key && -f $key ]]
owner=$(rpm -q --qf '%{NAME}\n' -f "$key")
[[ $owner == rocky-gpg-keys ]]

packages=(python3 rpm-build gcc gcc-c++ make findutils tar gzip git pkgconf-pkg-config)
case "$1" in
    agent) packages+=(systemd-rpm-macros openssl-devel cmake clang perl);;
    desktop) packages+=(cpio libX11-devel libXi-devel libXcursor-devel libXrandr-devel
                       libXinerama-devel libxkbcommon-devel wayland-devel mesa-libGL-devel fuse3-devel fuse3);;
esac
if ! command -v curl >/dev/null; then packages+=(curl); fi

# A per-invocation reposdir avoids the unavailable metalink and leaves /etc unmodified.
repos=$(mktemp -d /tmp/mb-rocky10.XXXXXXXX)
trap 'rm -rf -- "$repos"' EXIT
for channel in BaseOS AppStream CRB extras; do
    cat >> "$repos/rocky.repo" <<REPO
[${channel,,}]
name=Rocky Linux 10 $channel
baseurl=https://dl.rockylinux.org/pub/rocky/10/$channel/x86_64/os/
enabled=1
gpgkey=file://$key
gpgcheck=1
sslverify=1
skip_if_unavailable=0

REPO
done
dnf --setopt="reposdir=$repos" --refresh -y install "${packages[@]}"
