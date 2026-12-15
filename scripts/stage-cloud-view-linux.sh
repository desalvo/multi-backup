#!/usr/bin/env bash
# Build the native Linux cloud view payload on the target distribution.
# Usage: bash scripts/stage-cloud-view-linux.sh STAGE_ROOT
# No mount, installation on host, network credentials or provider activation.
set -euo pipefail
test "$(uname -s)" = Linux
test "$#" = 1
stage=$(realpath -m -- "$1")
test "$stage" != /
test -d "$stage"
root=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
cd "$root"
for tool in cargo cc pkg-config sha256sum; do command -v "$tool" >/dev/null; done
pkg-config --exists fuse3
build=$(mktemp -d)
trap 'rm -rf -- "$build"' EXIT
cargo build --locked --manifest-path rust/Cargo.toml --release \
 --bin multi-backup-cloud-cache-view --bin multi-backup-plugin-host
cc -std=gnu11 -O2 -Wall -Wextra -Werror -fstack-protector-strong \
 -D_FORTIFY_SOURCE=2 -Wl,-z,relro,-z,now rust/native/cloud-lazy-fuse.c \
 $(pkg-config --cflags --libs fuse3) -o "$build/multi-backup-cloud-lazy-fuse"
names=(multi-backup-cloud-cache-view multi-backup-cloud-lazy-fuse multi-backup-plugin-host)
for name in "${names[@]}"; do
 test ! -e "$stage/usr/bin/$name" && test ! -L "$stage/usr/bin/$name"
done
test ! -e "$stage/usr/share/multi-backup/cloud-view/SHA256SUMS"
install -Dpm0755 rust/target/release/multi-backup-cloud-cache-view "$stage/usr/bin/multi-backup-cloud-cache-view"
install -Dpm0755 rust/target/release/multi-backup-plugin-host "$stage/usr/bin/multi-backup-plugin-host"
install -Dpm0755 "$build/multi-backup-cloud-lazy-fuse" "$stage/usr/bin/multi-backup-cloud-lazy-fuse"
install -dm0755 "$stage/usr/share/multi-backup/cloud-view"
(cd "$stage/usr/bin" && sha256sum "${names[@]}") > "$stage/usr/share/multi-backup/cloud-view/SHA256SUMS"
chmod 0644 "$stage/usr/share/multi-backup/cloud-view/SHA256SUMS"
(cd "$stage/usr/bin" && sha256sum -c "$stage/usr/share/multi-backup/cloud-view/SHA256SUMS")
test "$("$stage/usr/bin/multi-backup-cloud-cache-view" --protocol-version)" = MBR2
test "$("$stage/usr/bin/multi-backup-cloud-lazy-fuse" --protocol-version)" = MBR2
# The ABI host must deny an absent module; no native module is installed here.
if "$stage/usr/bin/multi-backup-plugin-host" "$build/no-module"; then
 echo 'FAIL absent plugin host admission' >&2; exit 1
fi
echo 'PASS staged native cloud view protocol MBR2 and payload digests'
