#!/usr/bin/env bash
# Only in throwaway Rook-created Ubuntu client pod, real CephFS mount required.
set -Eeuo pipefail
umask 077
for bin in ceph-fuse ceph age-keygen sha256sum findmnt mountpoint jq;do command -v "$bin";done
test -c /dev/fuse || { echo 'FAIL no /dev/fuse in genuine client' >&2;exit 1; }
# The 20.2.4 client is necessary for aes256k; do not leak private keyring
# contents from Ceph parser diagnostics into public CI logs on failure.
test "$(ceph --version | sed -n 's/^ceph version \([0-9]*\).*/\1/p')" = 20 || {
  echo 'FAIL: CephFS client must match pinned Ceph v20 cluster' >&2; exit 1;
}
RW=/mnt/mb-cephfs-rw
RO=/mnt/mb-cephfs-ro
LOCAL=/tmp/mb-cephfs-local
mkdir -p "$RW" "$RO" "$LOCAL"
if ! ceph fs status mb-ci-fs >"$LOCAL/fs-status.txt" 2>"$LOCAL/ceph-error.log"; then
  echo 'FAIL: real CephFS client authentication or MDS status failed; details retained inside disposable pod' >&2
  exit 1
fi
cleanup(){
  set +e
  fusermount -u "$RO" 2>/dev/null || umount "$RO" 2>/dev/null || :
  fusermount -u "$RW" 2>/dev/null || umount "$RW" 2>/dev/null || :
}
trap cleanup EXIT
if ! ceph-fuse --client_fs mb-ci-fs "$RW" >"$LOCAL/ceph-fuse-rw.log" 2>&1; then
  echo 'FAIL: genuine CephFS RW FUSE mount failed; sensitive diagnostics retained only inside disposable pod' >&2
  exit 1
fi
findmnt -rn -T "$RW" -o FSTYPE | grep -Eq '^(fuse.ceph-fuse|ceph)$'
mkdir -p "$RW/source/nested"
printf 'real cephfs source before update\n' >"$RW/source/nested/original.txt"
dd if=/dev/urandom of="$RW/source/payload.bin" bs=1M count=2 status=none
HASH="$(sha256sum "$RW/source/payload.bin" | awk '{print $1}')"
# This is a quiesced fixture, NOT an attested CephFS native snapshot.
if ! ceph-fuse --client_fs mb-ci-fs -o ro "$RO" >"$LOCAL/ceph-fuse-ro.log" 2>&1; then
  echo 'FAIL: genuine CephFS RO FUSE mount failed; sensitive diagnostics retained only inside disposable pod' >&2
  exit 1
fi
findmnt -rn -T "$RO" -o OPTIONS | grep -Eq '(^|,)ro(,|$)'
test "$(cat "$RO/source/nested/original.txt")" = 'real cephfs source before update'
age-keygen -o "$LOCAL/identity" >/dev/null 2>&1
RECIPIENT="$(age-keygen -y "$LOCAL/identity")"
CLI=/usr/local/bin/multi-backup-native
chmod 0755 "$CLI"
"$CLI" storage init --root "$LOCAL/store" --recipient "$RECIPIENT" >/dev/null
"$CLI" plugins probe --plugin cephfs --mount "$RO" --json |
  jq -e '.rw_mount_option == false and (.fs_type=="fuse.ceph-fuse" or .fs_type=="ceph")'
# Signed-only is mandatory on this exact branch; no legacy success path.
test "${MB_SIGNED_CEPHFS_TREE_LAB:-0}" = 1
deny_static(){
 local label="$1";shift
 if "$CLI" "$@" >"$LOCAL/$label.log" 2>&1;then echo "FAIL retired CephFS $label";exit 1;fi
 grep -qi 'static mounted.*retired' "$LOCAL/$label.log"
}
deny_static retired-b-in plugins backup --input cephfs --output posix --source "$RO" \
 --root "$LOCAL/store" --identity "$LOCAL/identity" --label retired --source-snapshot-attested
mkdir -m 700 "$LOCAL/retired-input"
printf 'must not publish\n' > "$LOCAL/retired-input/proof"
deny_static retired-b-out plugins mounted-backup --output cephfs --mount "$RW" \
 --source "$LOCAL/retired-input" --filename retired.tar.gz.age --recipient "$RECIPIENT" --identity "$LOCAL/identity"
test ! -e "$RW/retired.tar.gz.age"
test ! -e "$RW/retired.tar.gz.age.sha256"
chmod 700 "$RW"
chmod 755 /usr/local/bin/multi-backup-plugin-host
MB_DISPOSABLE_MOUNTED_LAB=YES_ISOLATED_HOSTED_FIXTURE bash /tmp/signed-mounted-remote-tree.sh cephfs "$RO" "$RW" "$LOCAL" source/payload.bin "$CLI" /usr/local/bin/multi-backup-plugin-host /tmp/libmulti_backup_plugin_cephfs.so /tmp/signed-task-fixture.sh
test "$HASH" = "$(sha256sum "$RW/restored-signed-cephfs/files/source/payload.bin" | awk '{print $1}')"
echo 'PASS real CephFS signed-only tree and full archive recovery, no legacy fallback'
