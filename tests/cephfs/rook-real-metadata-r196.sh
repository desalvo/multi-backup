#!/usr/bin/env bash
# Real CephFS immutable .snap subtree while concurrent writes continue
# against the live working tree. bsdtar PAX captures ACL + xattrs.
set -Eeuo pipefail
umask 077
for b in ceph-fuse ceph bsdtar setfacl getfacl setfattr getfattr sha256sum jq; do
  command -v "$b" >/dev/null || { echo "FAIL: CephFS metadata lab lacks genuine $b" >&2; exit 1; }
done
CLI=/usr/local/bin/multi-backup-native
RW=/mnt/mb-cephfs-rw-r196
SNAP=/mnt/mb-cephfs-snapshot-r196
D=$(mktemp -d /tmp/mb-fsmeta-r196.XXXXXXXX)
WRITER=""
cleanup(){
  set +e
  if [ -n "$WRITER" ];then kill "$WRITER" >/dev/null 2>&1 || :;wait "$WRITER" 2>/dev/null || :;fi
  mountpoint -q "$SNAP" && (fusermount -u "$SNAP" || umount "$SNAP")
  mountpoint -q "$RW" && (fusermount -u "$RW" || umount "$RW")
  rm -rf -- "$D"
}
trap cleanup EXIT
# The preceding functional CephFS test correctly unmounted its own RW
# client at exit. This advanced test must create a SEPARATE genuine mount,
# never silently treat an ordinary local directory as CephFS.
# CephFS FUSE ACLs require both explicit client_acl_type=posix_acl
# and FUSE-side permission checking disabled; without these,
# setfacl returns EOPNOTSUPP despite genuine RADOS/XATTR support.
# This is an ephemeral lab cluster, not a production client setting.
ceph config set client client_acl_type posix_acl
ceph config set client fuse_default_permissions false
test "$(ceph config get client client_acl_type)" = posix_acl
mkdir -p "$RW" "$SNAP"
if ! ceph-fuse --client_fs mb-ci-fs "$RW" >"$D/ceph-fuse-rw.log" 2>&1;then
  echo 'FAIL: independent real CephFS RW mount for ACL/xattr test failed' >&2
  exit 1
fi
FSTYPE="$(findmnt -rn -T "$RW" -o FSTYPE)"
case "$FSTYPE" in fuse.ceph-fuse|ceph) ;; *)
 echo "FAIL: metadata test source is not genuine mounted CephFS ($FSTYPE)" >&2;exit 1;; esac
ceph fs set mb-ci-fs allow_new_snaps true >/dev/null
mkdir -p "$RW/r196-source/nested"
printf 'stable snapshot version\n' > "$RW/r196-source/nested/data.txt"
dd if=/dev/urandom of="$RW/r196-source/nested/payload.bin" bs=1M count=2 status=none
SOURCE_SHA=$(sha256sum "$RW/r196-source/nested/payload.bin" | awk '{print $1}')
chmod 0750 "$RW/r196-source/nested"
setfattr -n user.mb_ci_r196 -v 'genuine-cephfs-metadata' "$RW/r196-source/nested/data.txt"
setfacl -m u:1001:r-- "$RW/r196-source/nested/data.txt"
setfacl -m d:u:1001:r-x "$RW/r196-source/nested"
sync
mkdir "$RW/r196-source/.snap/frozen-r196"
test -r "$RW/r196-source/.snap/frozen-r196/nested/data.txt"
# CephFS may reject the .snap hidden subtree as a new client root.
# First try an independent RO fuse mount, then a Linux RO bind mount
# directly from the genuine immutable snapshot on the existing CephFS FUSE.
# Both routes must expose the actual CephFS snapshot, never local POSIX data.
if ! ceph-fuse --client_fs mb-ci-fs -r /r196-source/.snap/frozen-r196 \
  -o ro "$SNAP" >"$D/mount.log" 2>&1;then
  echo 'INFO: snapshot subtree fuse -r rejected; trying genuine RO bind of immutable CephFS .snap' >&2
  tail -8 "$D/mount.log" >&2 || :
  mount --bind "$RW/r196-source/.snap/frozen-r196" "$SNAP" ||
   { echo 'FAIL: cannot bind genuine native CephFS snapshot' >&2; exit 1; }
  mount -o remount,bind,ro "$SNAP" ||
   { echo 'FAIL: cannot enforce Linux VFS read-only snapshot bind mount' >&2; exit 1; }
fi
case "$(findmnt -rn -T "$SNAP" -o FSTYPE)" in fuse.ceph-fuse|ceph) ;; *)
 echo 'FAIL: snapshot was not mounted from authentic CephFS' >&2;exit 1;; esac
findmnt -rn -T "$SNAP" -o OPTIONS | grep -Eq '(^|,)ro(,|$)'
# Mutations on the live source do not affect the distinct immutable snapshot.
(
  for i in $(seq 1 80);do
    printf 'concurrent-write-%s\n' "$i" > "$RW/r196-source/nested/data.txt"
    sleep 0.03
  done
) &
WRITER=$!
age-keygen -o "$D/identity" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$D/identity")
"$CLI" storage init --root "$D/store" --recipient "$RECIPIENT" >/dev/null
# Sign/install the exact compiled module in this disposable lab.
MB_TASK_HOST=/usr/local/bin/multi-backup-plugin-host
MB_TASK_ID=cephfs
MB_TASK_ROOT="$D/runtime"
mkdir -m 700 "$MB_TASK_ROOT"
source /tmp/signed-task-fixture.sh
mb_sign_fixture cephfs /tmp/libmulti_backup_plugin_cephfs.so "$MB_TASK_ROOT" '["b-in","r-out"]'
SID=$("$CLI" recovery identify --root "$D/store" --identity "$D/identity")
profile(){
 local m="$1" access="$2" out="$3"
 jq -n --arg p cephfs --arg m "$m" --arg s "$(findmnt -rn --mountpoint "$m" -o SOURCE)" --arg t "$(findmnt -rn --mountpoint "$m" -o FSTYPE)" --argjson mi "$(findmnt -rn --mountpoint "$m" -o ID)" --arg a "$access" '{provider:$p,mount:$m,source:$s,fs_type:$t,mount_id:$mi,access:$a,snapshot_attested:($a=="backup-read")}' > "$out"
}
if "$CLI" plugins metadata-snapshot-backup --input cephfs --source "$SNAP" \
 --root "$D/store" --identity "$D/identity" --label retired --source-snapshot-attested >"$D/retired-in.log" 2>&1;then echo 'FAIL static PAX B-In';exit 1;fi
grep -qi 'static mounted.*retired' "$D/retired-in.log"
profile "$SNAP" backup-read "$D/ro.json"
chmod 700 "$RW"
profile "$RW" restore-write "$D/rw.json"
REQ=$(jq -n --arg p "$D/ro.json" --arg r "$D/store" --arg i "$D/identity" --arg sid "$SID" '{operation:"metadata-backup-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,label:"cephfs-real-snapshot-acl-xattr"}')
echo 'CephFS PAX phase: independently verify real snapshot and native libarchive'
test "$(cat "$SNAP/nested/data.txt")" = 'stable snapshot version'
/usr/bin/timeout --foreground --kill-after=5s 90s /usr/bin/bsdtar --acls --xattrs --fflags --numeric-owner --one-file-system -cf /dev/null -C "$SNAP" .
echo 'CephFS PAX phase: signed snapshot backup'
mb_task b-in "$REQ" > "$D/snapshot.json"
echo 'CephFS PAX phase: signed snapshot receipt verified'
ID=$(jq -er .backup_id "$D/snapshot.json")
jq -e '.provider=="cephfs" and .encrypted==true and .restores_acl_xattr==true' "$D/snapshot.json" >/dev/null
"$CLI" storage verify-chain --root "$D/store" --identity "$D/identity" --id "$ID" >/dev/null
if "$CLI" plugins metadata-snapshot-restore --output cephfs --root "$D/store" --identity "$D/identity" --id "$ID" --destination "$RW/r196-retired" >"$D/retired-out.log" 2>&1;then echo 'FAIL static PAX R-Out';exit 1;fi
grep -qi 'static mounted.*retired' "$D/retired-out.log"
test ! -e "$RW/r196-retired"
RESTORE_REQ=$(jq -n --arg p "$D/rw.json" --arg r "$D/store" --arg i "$D/identity" --arg sid "$SID" --arg b "$ID" --arg n restored-r196-new --arg c "NEW-METADATA:cephfs:$(findmnt -rn --mountpoint "$RW" -o ID):$ID:restored-r196-new" '{operation:"metadata-restore-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,backup_id:$b,filename:$n,confirm:$c,publication:"reserved-directory-v1",exclusive_writer_attested:true}')
echo 'CephFS PAX phase: independent native archive extraction on same RW filesystem'
mkdir -m 700 "$RW/r196-independent-pax"
set -o pipefail
/usr/bin/timeout --foreground --kill-after=5s 90s /usr/bin/bsdtar --acls --xattrs --fflags --numeric-owner --one-file-system -cf - -C "$SNAP" . |
 /usr/bin/timeout --foreground --kill-after=5s 90s /usr/bin/bsdtar --safe-writes --acls --xattrs --fflags --numeric-owner --same-owner -xpf - -C "$RW/r196-independent-pax"
test "$(cat "$RW/r196-independent-pax/nested/data.txt")" = 'stable snapshot version'
getfacl -cp "$RW/r196-independent-pax/nested/data.txt" | grep -Eq '^user:1001:r--$'
test "$(getfattr --only-values -n user.mb_ci_r196 "$RW/r196-independent-pax/nested/data.txt" 2>/dev/null)" = genuine-cephfs-metadata
echo 'CephFS PAX phase: signed snapshot recovery with exclusive reserved-directory publication'
mb_task r-out "$RESTORE_REQ" > "$D/recovery.json"
echo 'CephFS PAX phase: signed recovery receipt verified'
jq -e '.verified and .create_only and .publication=="reserved-directory-v1" and (.atomic_directory_visibility|not)' "$D/recovery.json"
test -d "$RW/restored-r196-new.multi-backup-complete"
jq -e '.provider=="cephfs" and .restores_acl_xattr==true' "$D/recovery.json" >/dev/null
wait "$WRITER"
WRITER=""
test "$(cat "$RW/restored-r196-new/nested/data.txt")" = 'stable snapshot version'
test "$SOURCE_SHA" = "$(sha256sum "$RW/restored-r196-new/nested/payload.bin" | awk '{print $1}')"
test "$(getfattr --only-values -n user.mb_ci_r196 "$RW/restored-r196-new/nested/data.txt" 2>/dev/null)" = "genuine-cephfs-metadata"
getfacl -cp "$RW/restored-r196-new/nested/data.txt" | grep -Eq '^user:1001:r--$'
getfacl -cp "$RW/restored-r196-new/nested" | grep -Eq '^default:user:1001:r-x$'
if mb_task r-out "$RESTORE_REQ" >/dev/null 2>&1;then
  echo 'FAIL: ACL/xattr restore overwrote existing target' >&2;exit 1
fi
echo 'PASS genuine concurrently mutated CephFS .snap, immutable PAX ACL+xattr encrypted Rust backup, create-only restore and independent metadata readback'
