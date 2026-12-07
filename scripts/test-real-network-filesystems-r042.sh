#!/usr/bin/env bash
# Authentic NFS/Samba/GlusterFS filesystem acceptance on disposable hosted CI.
set -euo pipefail
umask 077
MODE="$1"
case "$MODE" in
 nfs|smb|glusterfs) PROTOCOL="$MODE";;
 gpfs-nfs-compat) PROTOCOL=nfs;;
 gpfs-smb-compat) PROTOCOL=smb;;
 *) echo "Unsupported filesystem lab mode" >&2; exit 2;;
esac
PLUGIN="$PROTOCOL"
ACCESS=""
PROBE_FLAGS=()
BACKUP_FLAGS=()
RESTORE_FLAGS=()
if [[ "$MODE" == gpfs-nfs-compat || "$MODE" == gpfs-smb-compat ]];then
 PLUGIN=gpfs
 if [[ "$PROTOCOL" == nfs ]];then ACCESS=ces-nfs; else ACCESS=ces-smb; fi
 PROBE_FLAGS=(--access "$ACCESS")
 BACKUP_FLAGS=(--input-gpfs-access "$ACCESS")
 RESTORE_FLAGS=(--output-gpfs-access "$ACCESS")
fi
test "$RUNNER_ENVIRONMENT" = github-hosted || { echo "Refusing to install lab servers outside hosted CI" >&2; exit 1; }
CLI=rust/target/debug/multi-backup-native
test -x "$CLI"
for bin in jq age-keygen cmp sha256sum mountpoint findmnt openssl; do command -v "$bin" >/dev/null; done
WORK=$(mktemp -d "$HOME/.mb-r042-fs.XXXXXXXX")
ROOT="$WORK/export"; RO="$WORK/ro"; RW="$WORK/rw"; STORE="$WORK/store"; KEY="$WORK/identity"
VOL="mb$(openssl rand -hex 5)"
EXPORTS="/etc/exports.d/$VOL.exports"
mkdir -p "$ROOT/nested" "$RO" "$RW"
cleanup() {
  set +e
  for m in "$RW" "$RO"; do
    if mountpoint -q "$m"; then sudo umount "$m" || sudo umount -l "$m"; fi
  done
  if [ "$PROTOCOL" = nfs ]; then sudo rm -f "$EXPORTS"; sudo exportfs -ra >/dev/null 2>&1; fi
  if [ "$PROTOCOL" = glusterfs ]; then
    sudo gluster --mode=script volume stop "$VOL" force >/dev/null 2>&1
    sudo gluster --mode=script volume delete "$VOL" >/dev/null 2>&1
  fi
  if [ "$PROTOCOL" = smb ] && [ -f "$WORK/smbd.pid" ]; then
    sudo kill "$(cat "$WORK/smbd.pid")" >/dev/null 2>&1
  fi
  sudo rm -rf -- "$WORK"
}
trap cleanup EXIT
printf 'old version\n' > "$ROOT/nested/data.txt"
printf 'deleted later\n' > "$ROOT/delete.txt"
dd if=/dev/urandom of="$ROOT/payload.bin" bs=1M count=3 status=none
HASH=$(sha256sum "$ROOT/payload.bin" | awk '{print $1}')
case "$PROTOCOL" in
nfs)
  sudo modprobe nfsd
  sudo systemctl start rpcbind || true
  sudo systemctl start nfs-server || sudo systemctl start nfs-kernel-server
  sudo mkdir -p /etc/exports.d
  printf '%s 127.0.0.1(rw,sync,no_subtree_check,no_root_squash,insecure)\n' "$ROOT" | sudo tee "$EXPORTS" >/dev/null
  sudo exportfs -ra
  sudo exportfs -v | grep -F "$ROOT" >/dev/null
  mount_ro() { sudo mount -t nfs -o vers=3,proto=tcp,ro "127.0.0.1:$ROOT" "$RO"; }
  mount_rw() { sudo mount -t nfs -o vers=3,proto=tcp,rw "127.0.0.1:$ROOT" "$RW"; }
  expected=nfs
  ;;
smb)
  cat > "$WORK/smb.conf" <<EOF
[global]
  server role = standalone server
  security = user
  map to guest = Never
  passdb backend = tdbsam
  interfaces = lo
  bind interfaces only = yes
  server min protocol = SMB3_00
  smb ports = 445
  pid directory = $WORK
  lock directory = $WORK
  state directory = $WORK
  cache directory = $WORK
  private dir = $WORK
  log file = $WORK/smb-%m.log
  load printers = no
  disable spoolss = yes
[test]
  path = $ROOT
  read only = no
  guest ok = no
  valid users = $(id -un)
  force user = $(id -un)
EOF
  testparm -s "$WORK/smb.conf" >/dev/null
  SMB_PASSWORD=$(openssl rand -hex 24)
  printf '%s\n%s\n' "$SMB_PASSWORD" "$SMB_PASSWORD" | sudo smbpasswd -a -s -c "$WORK/smb.conf" "$(id -un)" >/dev/null
  printf 'username=%s\npassword=%s\n' "$(id -un)" "$SMB_PASSWORD" > "$WORK/smb-credentials"
  chmod 0600 "$WORK/smb-credentials"
  unset SMB_PASSWORD
  sudo smbd -D -s "$WORK/smb.conf"
  for n in $(seq 1 20); do
    if sudo ss -lnt | grep -q '127.0.0.1:445'; then break; fi
    sleep 1
  done
  mount_ro() { sudo mount -t cifs //127.0.0.1/test "$RO" -o "credentials=$WORK/smb-credentials,vers=3.0,ro,noperm,file_mode=0600,dir_mode=0700,uid="$(id -u)",gid=$(id -g)"; }
  mount_rw() { sudo mount -t cifs //127.0.0.1/test "$RW" -o "credentials=$WORK/smb-credentials,vers=3.0,rw,noperm,file_mode=0600,dir_mode=0700,uid="$(id -u)",gid=$(id -g)"; }
  expected=cifs
  ;;
glusterfs)
  sudo systemctl start glusterd
  sudo mkdir -p "$WORK/brick"
  GLUSTER_HOST=$(hostname -f)
  test -n "$GLUSTER_HOST"
  GLUSTER_ADDR=$(getent ahostsv4 "$GLUSTER_HOST" | awk '$1 !~ /^127\\./ {print $1;exit}')
  if [ -z "$GLUSTER_ADDR" ]; then GLUSTER_ADDR=$(hostname -I | awk '{print $1}'); fi
  test -n "$GLUSTER_ADDR"
  sudo gluster --mode=script volume create "$VOL" "$GLUSTER_HOST:$WORK/brick" force
  sudo gluster --mode=script volume start "$VOL"
  sudo gluster volume status "$VOL"
  # Use an actual non-loopback address: cloud-hosted FQDN resolution varies.
  # Retry only while the newly started brick/volfile server initializes.
  gluster_mount() {
    local opts="$1" target="$2"
    for attempt in $(seq 1 12); do
      if sudo mount -t glusterfs -o "$opts" "$GLUSTER_ADDR:/$VOL" "$target"; then return 0; fi
      sleep 2
    done
    echo "FAIL: genuine GlusterFS $opts mount could not be established" >&2
    return 1
  }
  mount_ro() { gluster_mount ro "$RO"; }
  mount_rw() { gluster_mount rw "$RW"; }
  expected=fuse.glusterfs
  mount_rw
  sudo cp -a "$ROOT/." "$RW/"
  sudo rm -rf "$ROOT"
  ROOT="$RW"
  ;;
esac
mount_ro
test "$(findmnt -rn -T "$RO" -o FSTYPE)" = "$expected"
"$CLI" plugins probe --plugin "$PLUGIN" --mount "$RO" "${PROBE_FLAGS[@]}" --json > "$WORK/mount.json"
test "$(jq -r .fs_type "$WORK/mount.json")" = "$expected"
test "$(jq -r .rw_mount_option "$WORK/mount.json")" = false
# Require actual source readability, not just a plausible fs type.
stat "$RO/nested/data.txt"
head -c 1 "$RO/nested/data.txt" >/dev/null
# Initialize shared fixtures even when the legacy provider dispatcher is retired.
age-keygen -o "$KEY" >/dev/null 2>&1
age-keygen -o "$WORK/wrong-key" >/dev/null 2>&1
RECIPIENT=$(sed -n 's/^# public key: //p' "$KEY" | head -1)
"$CLI" storage init --root "$STORE" --recipient "$RECIPIENT" >/dev/null
if ! mountpoint -q "$RW"; then mount_rw; fi
# Keep existing legacy coverage until each provider has been migrated.
if [[ "$PLUGIN" != gpfs ]];then
# An exact mount, but NO assertion of source consistency, must fail.
if "$CLI" plugins backup --input "$PLUGIN" "${BACKUP_FLAGS[@]}" --output posix --source "$RO" \
  --root "$STORE" --identity "$KEY" --label unsafe >/dev/null 2>&1; then
  echo "FAIL: missing consistency attestation was accepted" >&2; exit 1
fi
"$CLI" plugins backup --input "$PLUGIN" "${BACKUP_FLAGS[@]}" --output posix --source "$RO" \
  --root "$STORE" --identity "$KEY" --label full --namespace files \
  --source-snapshot-attested --json > "$WORK/full.json"
FULL=$(jq -er '.id | select(length==64)' "$WORK/full.json")
"$CLI" storage verify --root "$STORE" --identity "$KEY" --id "$FULL" >/dev/null
# Remount the quiescent test fixture before the next point-in-time view.
sudo umount "$RO"
printf 'new version\n' > "$ROOT/nested/data.txt"
rm "$ROOT/delete.txt"
printf 'new file\n' > "$ROOT/add.txt"
sync
mount_ro
"$CLI" plugins backup --input "$PLUGIN" "${BACKUP_FLAGS[@]}" --output posix --source "$RO" \
  --root "$STORE" --identity "$KEY" --label incremental --namespace files \
  --mode incremental --parent "$FULL" --source-snapshot-attested \
  --json > "$WORK/inc.json"
INC=$(jq -er '.id | select(length==64)' "$WORK/inc.json")
test "$INC" != "$FULL"
"$CLI" storage verify-chain --root "$STORE" --identity "$KEY" --id "$INC" >/dev/null
"$CLI" plugins restore --input posix --output posix --root "$STORE" \
  --identity "$KEY" --id "$FULL" --destination "$WORK/restored-full" >/dev/null
"$CLI" plugins restore --input posix --output posix --root "$STORE" \
  --identity "$KEY" --id "$INC" --destination "$WORK/restored-inc" >/dev/null
cmp <(printf 'old version\n') "$WORK/restored-full/files/nested/data.txt"
cmp <(printf 'new version\n') "$WORK/restored-inc/files/nested/data.txt"
test -e "$WORK/restored-full/files/delete.txt"
test ! -e "$WORK/restored-inc/files/delete.txt"
cmp "$ROOT/add.txt" "$WORK/restored-inc/files/add.txt"
cmp "$ROOT/payload.bin" "$WORK/restored-full/files/payload.bin"
cmp "$ROOT/payload.bin" "$WORK/restored-inc/files/payload.bin"
test "$HASH" = "$(sha256sum "$WORK/restored-inc/files/payload.bin" | awk '{print $1}')"
if "$CLI" storage verify --root "$STORE" --identity "$WORK/wrong-key" --id "$INC" >/dev/null 2>&1; then
  echo "FAIL: unrelated private key accepted" >&2; exit 1
fi
if "$CLI" plugins restore --input posix --output posix --root "$STORE" \
  --identity "$KEY" --id "$INC" --destination "$WORK/restored-inc" >/dev/null 2>&1; then
  echo "FAIL: existing restore target overwritten" >&2; exit 1
fi
# Every supported remote restore, including authenticated SMB3, MUST
# reject read-only inputs and create a NEW directory on an exact RW mount.
if "$CLI" plugins restore --input posix --output "$PLUGIN" "${RESTORE_FLAGS[@]}" --root "$STORE" \
  --identity "$KEY" --id "$INC" --destination "$RO/no-write" >/dev/null 2>&1; then
  echo "FAIL: $MODE restored to read-only mount" >&2; exit 1
fi
if ! mountpoint -q "$RW"; then mount_rw; fi
"$CLI" plugins probe --plugin "$PLUGIN" --mount "$RW" "${PROBE_FLAGS[@]}" --json > "$WORK/rw.json"
test "$(jq -r .rw_mount_option "$WORK/rw.json")" = true
"$CLI" plugins restore --input posix --output "$PLUGIN" "${RESTORE_FLAGS[@]}" --root "$STORE" \
  --identity "$KEY" --id "$INC" --destination "$RW/new-recovery" >/dev/null
cmp "$ROOT/add.txt" "$RW/new-recovery/files/add.txt"
cmp "$ROOT/payload.bin" "$RW/new-recovery/files/payload.bin"
if "$CLI" plugins restore --input posix --output "$PLUGIN" "${RESTORE_FLAGS[@]}" --root "$STORE" \
  --identity "$KEY" --id "$INC" --destination "$RW/new-recovery" >/dev/null 2>&1; then
  echo "FAIL: existing $MODE recovery overwritten" >&2; exit 1
fi
# r179 B-Out: same real NFS/CIFS/GlusterFS (GPFS-NFS/SMB compatibility) server
MOUNT_GPFS_OUT=()
MOUNT_GPFS_IN=()
if [[ "$PLUGIN" == gpfs ]];then
  MOUNT_GPFS_OUT=(--output-gpfs-access "$ACCESS")
  MOUNT_GPFS_IN=(--input-gpfs-access "$ACCESS")
fi
mkdir -p "$WORK/mounted-source/nested"
printf 'real mounted encrypted output r179\n' > "$WORK/mounted-source/nested/plain.txt"
if "$CLI" plugins mounted-backup --output "$PLUGIN" \
  "${MOUNT_GPFS_OUT[@]}" --mount "$RO" --source "$WORK/mounted-source" \
  --filename r179-encrypted.tar.gz.age --recipient "$RECIPIENT" \
  --identity "$KEY" >/dev/null 2>&1;then
  echo "FAIL: B-Out wrote into RO mount" >&2;exit 1
fi
if "$CLI" plugins mounted-backup --output "$PLUGIN" \
  "${MOUNT_GPFS_OUT[@]}" --mount "$WORK/mounted-source" --source "$WORK/mounted-source" \
  --filename r179-encrypted.tar.gz.age --recipient "$RECIPIENT" \
  --identity "$KEY" >/dev/null 2>&1;then
  echo "FAIL: local directory pretended to be network mount" >&2;exit 1
fi
"$CLI" plugins mounted-backup --output "$PLUGIN" "${MOUNT_GPFS_OUT[@]}" \
  --mount "$RW" --source "$WORK/mounted-source" \
  --filename r179-encrypted.tar.gz.age --recipient "$RECIPIENT" \
  --identity "$KEY" --json > "$WORK/bout.json"
test "$(jq -r .verified_members "$WORK/bout.json")" -eq 2
test "$(jq -r .create_only "$WORK/bout.json")" = true
test -f "$RW/r179-encrypted.tar.gz.age"
test -f "$RW/r179-encrypted.tar.gz.age.sha256"
if "$CLI" plugins mounted-backup --output "$PLUGIN" "${MOUNT_GPFS_OUT[@]}" \
  --mount "$RW" --source "$WORK/mounted-source" \
  --filename r179-encrypted.tar.gz.age --recipient "$RECIPIENT" \
  --identity "$KEY" >/dev/null 2>&1;then
  echo "FAIL: B-Out overwrote encrypted archive" >&2;exit 1
fi
"$CLI" plugins mounted-restore --input "$PLUGIN" "${MOUNT_GPFS_IN[@]}" \
  --mount "$RW" --filename r179-encrypted.tar.gz.age \
  --identity "$KEY" --destination "$WORK/mounted-restored" >/dev/null
cmp "$WORK/mounted-source/nested/plain.txt" \
  "$WORK/mounted-restored/multi-backup/mounted-output/nested/plain.txt"
if "$CLI" plugins mounted-restore --input "$PLUGIN" "${MOUNT_GPFS_IN[@]}" \
  --mount "$RW" --filename r179-encrypted.tar.gz.age \
  --identity "$WORK/wrong-key" --destination "$WORK/mounted-wrong-key" >/dev/null 2>&1;then
  echo "FAIL: B-Out accepted wrong age identity" >&2;exit 1
fi
if "$CLI" plugins mounted-restore --input "$PLUGIN" "${MOUNT_GPFS_IN[@]}" \
  --mount "$RW" --filename r179-encrypted.tar.gz.age \
  --identity "$KEY" --destination "$WORK/mounted-restored" >/dev/null 2>&1;then
  echo "FAIL: B-Out overwrote recovered directory" >&2;exit 1
fi
echo "PASS: real $MODE mounted encrypted B-Out, sidecar, age readback and create-only recovery"
echo "PASS: genuine $MODE through $PROTOCOL server+kernel/FUSE, Rust FULL/INC age encrypted verification and byte-identical recovery"
if [[ "$PLUGIN" == gpfs ]];then
 echo "SCOPE: NFS/SMB client protocol only; NO IBM Storage Scale CES/native GPFS qualified"
fi
echo "NOT CERTIFIED: snapshot orchestration, complete ACL/xattr/UID/GID/mtime, network failover or production fencing"
else
 # The retired static GPFS route must be terminal, even with genuine mounts,
 # valid credentials and explicit protocol/consistency flags.
 if "$CLI" plugins backup --input gpfs "${BACKUP_FLAGS[@]}" --output posix --source "$RO" \
   --root "$STORE" --identity "$KEY" --label retired --source-snapshot-attested >"$WORK/retired-b-in.log" 2>&1;then
  echo 'FAIL retired GPFS B-In accepted';exit 1
 fi
 mkdir -m 700 "$WORK/retired-source"
 printf 'must not publish\n' > "$WORK/retired-source/proof"
 if "$CLI" plugins mounted-backup --output gpfs "${RESTORE_FLAGS[@]}" --mount "$RW" --source "$WORK/retired-source" \
   --filename retired.tar.gz.age --recipient "$RECIPIENT" --identity "$KEY" >"$WORK/retired-b-out.log" 2>&1;then
  echo 'FAIL retired GPFS B-Out accepted';exit 1
 fi
 test ! -e "$RW/retired.tar.gz.age"
 test ! -e "$RW/retired.tar.gz.age.sha256"
 echo 'PASS retired static GPFS B-In and B-Out denied on real mounts; signed positives follow'
fi

bash scripts/ci/mounted-family-roundtrip.sh "$PLUGIN" "$RO" "$RW" "$WORK" "$KEY" "$ROOT/payload.bin"


# r396: direct signed full/incremental mounted tree route, not the static dispatcher.
# Same real server and independent RO/RW mounts; no new CI matrix.
source scripts/ci/signed-task-fixture.sh
# Disposable isolated share: only the fixture principal can publish.
if [ "$PROTOCOL" = glusterfs ];then sudo chown "$(id -u):$(id -g)" "$RW";fi
chmod 700 "$RW"
test "$(stat -c %u "$RW")" = "$(id -u)" && test "$(stat -c %a "$RW")" = 700
MB_TASK_ID="$PLUGIN"
TREE="$WORK/tree-private"
mkdir -m 700 "$TREE"
install -m 600 "$KEY" "$TREE/key"
MB_TASK_ROOT="$TREE/signed-tree"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
CLI="$(realpath "$CLI")"
mkdir -m 700 "$MB_TASK_ROOT" "$TREE/store"
mb_sign_fixture "$PLUGIN" "rust/target/release/libmulti_backup_plugin_${PLUGIN}.so" "$MB_TASK_ROOT" '["b-in","b-out","r-in","r-out"]'
"$CLI" storage init --root "$TREE/store" --recipient "$RECIPIENT" --chunk-mib 1 >/dev/null
SID=$("$CLI" recovery identify --root "$TREE/store" --identity "$TREE/key")
tree_profile(){
 local m="$1" a="$2" out="$3"
 jq -n --arg p "$PLUGIN" --arg m "$m" --arg s "$(findmnt -rn --mountpoint "$m" -o SOURCE)" --arg f "$(findmnt -rn --mountpoint "$m" -o FSTYPE)" --argjson mi "$(findmnt -rn --mountpoint "$m" -o ID)" --arg a "$a" '{provider:$p,mount:$m,source:$s,fs_type:$f,mount_id:$mi,access:$a,snapshot_attested:($a=="backup-read")}' > "$out"
}
tree_backup(){
 jq -n --arg p "$1" --arg root "$TREE/store" --arg i "$TREE/key" --arg sid "$SID" --arg parent "${2:-}" '{operation:"tree-backup-v1",profile:$p,root:$root,identity:$i,storage_id:$sid,label:"signed native tree",namespace:"files"}+if $parent=="" then {} else {parent_id:$parent} end'
}
tree_restore(){
 jq -n --arg p "$TREE/rw.json" --arg root "$TREE/store" --arg i "$TREE/key" --arg sid "$SID" --arg b "$1" --arg name "$2" --arg c "NEW-TREE:$PLUGIN:$(findmnt -rn --mountpoint "$RW" -o ID):$1:$2" --arg pub "${3:-atomic-rename}" '{operation:"tree-restore-v1",profile:$p,root:$root,identity:$i,storage_id:$sid,backup_id:$b,filename:$name,confirm:$c,publication:$pub,exclusive_writer_attested:($pub!="atomic-rename")}'
}
# Fresh deterministic generation. Remount to eliminate cached reads.
sudo umount "$RO"
printf 'signed generation one\n' > "$RW/signed-tree-proof.txt"
printf 'signed deleted generation one\n' > "$RW/signed-tree-deleted.txt"
sync
mount_ro
tree_profile "$RO" backup-read "$TREE/ro.json"
tree_profile "$RW" restore-write "$TREE/rw.json"
if mb_task b-in "$(tree_backup "$TREE/rw.json")" >/dev/null 2>&1;then echo 'FAIL signed tree accepted RW source';exit 1;fi
mb_task b-in "$(tree_backup "$TREE/ro.json")" > "$WORK/tree-first.json"
T1=$(jq -er '.id | select(length==64)' "$WORK/tree-first.json")
sudo umount "$RO"
printf 'signed generation two\n' > "$RW/signed-tree-proof.txt"
printf 'signed second only\n' > "$RW/signed-tree-added.txt"
rm "$RW/signed-tree-deleted.txt"
sync
mount_ro
tree_profile "$RO" backup-read "$TREE/ro.json"
mb_task b-in "$(tree_backup "$TREE/ro.json" "$T1")" > "$WORK/tree-second.json"
T2=$(jq -er '.id | select(length==64)' "$WORK/tree-second.json")
test "$T1" != "$T2"
"$CLI" storage verify-chain --root "$TREE/store" --identity "$TREE/key" --id "$T2" >/dev/null
# Independently recover the signed backup locally to verify content, not
# just a receipt or a synthetic filesystem type.
"$CLI" plugins restore --input posix --output posix --root "$TREE/store" --identity "$TREE/key" --id "$T1" --destination "$WORK/tree-first-local" >/dev/null
"$CLI" plugins restore --input posix --output posix --root "$TREE/store" --identity "$TREE/key" --id "$T2" --destination "$WORK/tree-second-local" >/dev/null
printf 'signed generation one\n' | cmp - "$WORK/tree-first-local/files/signed-tree-proof.txt"
printf 'signed generation two\n' | cmp - "$WORK/tree-second-local/files/signed-tree-proof.txt"
test ! -e "$WORK/tree-first-local/files/signed-tree-added.txt"
printf 'signed deleted generation one\n' | cmp - "$WORK/tree-first-local/files/signed-tree-deleted.txt"
test ! -e "$WORK/tree-second-local/files/signed-tree-deleted.txt"
cmp "$RW/signed-tree-added.txt" "$WORK/tree-second-local/files/signed-tree-added.txt"
cmp "$RW/payload.bin" "$WORK/tree-second-local/files/payload.bin"
echo "PASS signed $MODE genuine remote full/incremental tree B-In with independent content recovery"
# Some real filesystem clients do not implement RENAME_NOREPLACE. Probe
# actual kernel semantics on *disposable* empty dirs. Never downgrade to
# overwrite-capable rename, and never label unsupported R-Out as PASS.
atomic=0
python3 - "$RW" <<'PY' || atomic=$?
import ctypes, errno, os, pathlib, sys
p=pathlib.Path(sys.argv[1])
a=p/"mb-rename-probe-a"; b=p/"mb-rename-probe-b"
a.mkdir(); b.mkdir()
try:
    libc=ctypes.CDLL(None,use_errno=True)
    fn=libc.renameat2
    fn.argtypes=[ctypes.c_int,ctypes.c_char_p,ctypes.c_int,ctypes.c_char_p,ctypes.c_uint]
    fn.restype=ctypes.c_int
    def rename():
        ctypes.set_errno(0)
        return fn(-100,os.fsencode(a),-100,os.fsencode(b),1),ctypes.get_errno()
    # A client may reject RENAME_NOREPLACE at either stage, even when
    # it correctly reports EEXIST for the first (occupied) destination.
    # Require both directory identities and contents to remain untouched
    # on every denied operation; never retry with ordinary rename.
    unsupported=(errno.EINVAL,errno.EOPNOTSUPP,errno.ENOSYS)
    ai=a.stat().st_ino; bi=b.stat().st_ino
    def occupied_unchanged():
        return (a.is_dir() and b.is_dir() and a.stat().st_ino==ai
                and b.stat().st_ino==bi and not any(a.iterdir()) and not any(b.iterdir()))
    rc,e=rename()
    if rc==-1 and e in unsupported:
        assert occupied_unchanged(),("unsupported occupied rename altered directories",rc,e)
        print("Native no-replace unavailable for occupied target:",errno.errorcode[e])
        sys.exit(77)
    assert rc==-1 and e==errno.EEXIST and occupied_unchanged(),(rc,e)
    b.rmdir()
    rc,e=rename()
    if rc==-1 and e in unsupported:
        assert a.is_dir() and a.stat().st_ino==ai and not any(a.iterdir()) and not b.exists(),(rc,e)
        print("Native no-replace unavailable for absent target:",errno.errorcode[e])
        sys.exit(77)
    assert rc==0 and b.is_dir() and b.stat().st_ino==ai and not any(b.iterdir()) and not a.exists(),(rc,e)
finally:
    for q in (a,b):
        if q.is_dir(): q.rmdir()
PY
case "$atomic" in
 0|77) ;;
 *) echo 'FAIL unexpected native rename probe';exit 1;;
esac
if [ "$atomic" = 77 ];then
 if mb_task r-out "$(tree_restore "$T2" restored-atomic-only)" >/dev/null 2>&1;then echo 'FAIL strict atomic request silently downgraded';exit 1;fi
 test ! -e "$RW/restored-atomic-only"
 if find "$RW" -mindepth 1 -maxdepth 1 -name '.mb-tree-*' -print -quit | grep -q .;then
  echo 'FAIL strict atomic rejection abandoned cleartext staging';exit 1
 fi
 EXPECT=reserved-directory-v1
else EXPECT=atomic-rename;fi
# Explicit opt-in; absence of attestation must never downgrade.
if mb_task r-out "$(tree_restore "$T2" restored-no-attestation auto | jq '.exclusive_writer_attested=false')" >/dev/null 2>&1;then echo 'FAIL missing exclusive writer attestation';exit 1;fi
test ! -e "$RW/restored-no-attestation"
mb_task r-out "$(tree_restore "$T2" restored-signed-tree auto)" > "$WORK/tree-remote.json"
jq -e --arg p "$EXPECT" '.verified and .create_only and .publication==$p and (.atomic_directory_visibility==($p=="atomic-rename"))' "$WORK/tree-remote.json"
cmp "$RW/signed-tree-proof.txt" "$RW/restored-signed-tree/files/signed-tree-proof.txt"
cmp "$RW/payload.bin" "$RW/restored-signed-tree/files/payload.bin"
if [ "$EXPECT" = reserved-directory-v1 ];then test -d "$RW/restored-signed-tree/.multi-backup-complete";else test ! -e "$RW/restored-signed-tree/.multi-backup-complete";fi
# Force the alternative even on a native rename-capable client.
mb_task r-out "$(tree_restore "$T1" restored-reserved-tree reserved-directory-v1)" > "$WORK/tree-reserved.json"
jq -e '.verified and .create_only and (.atomic_directory_visibility|not) and .publication=="reserved-directory-v1" and .completion_marker==".multi-backup-complete"' "$WORK/tree-reserved.json"
test -d "$RW/restored-reserved-tree/.multi-backup-complete"
cmp "$WORK/tree-first-local/files/signed-tree-proof.txt" "$RW/restored-reserved-tree/files/signed-tree-proof.txt"
cmp "$RW/payload.bin" "$RW/restored-reserved-tree/files/payload.bin"
test ! -e "$RW/restored-reserved-tree/files/signed-tree-added.txt"
# Existing empty and populated targets, wrong identity, and simultaneous
# requests for one absent destination must not replace any existing data.
mkdir "$RW/restored-signed-empty"
EMPTY_INO=$(stat -c %i "$RW/restored-signed-empty")
if mb_task r-out "$(tree_restore "$T2" restored-signed-empty reserved-directory-v1)" >/dev/null 2>&1;then echo 'FAIL existing empty dir overwritten';exit 1;fi
test -z "$(ls -A "$RW/restored-signed-empty")"
test "$(stat -c %i "$RW/restored-signed-empty")" = "$EMPTY_INO"
if mb_task r-out "$(tree_restore "$T2" restored-reserved-tree reserved-directory-v1)" >/dev/null 2>&1;then echo 'FAIL duplicate reserved tree overwritten';exit 1;fi
cmp "$WORK/tree-first-local/files/signed-tree-proof.txt" "$RW/restored-reserved-tree/files/signed-tree-proof.txt"
age-keygen -o "$TREE/wrong-key" >/dev/null 2>&1
if mb_task r-out "$(tree_restore "$T2" restored-wrong-key reserved-directory-v1 | jq --arg k "$TREE/wrong-key" '.identity=$k')" >/dev/null 2>&1;then echo 'FAIL wrong age key accepted';exit 1;fi
test ! -e "$RW/restored-wrong-key"
REQ=$(tree_restore "$T2" restored-race reserved-directory-v1)
mb_task r-out "$REQ" > "$WORK/race-a.json" 2>"$WORK/race-a.err" & A=$!
mb_task r-out "$REQ" > "$WORK/race-b.json" 2>"$WORK/race-b.err" & B=$!
RA=0;RB=0;wait "$A" || RA=$?;wait "$B" || RB=$?
if { [ "$RA" = 0 ] && [ "$RB" = 0 ]; } || { [ "$RA" != 0 ] && [ "$RB" != 0 ]; };then echo "FAIL concurrent exclusive reservation $RA/$RB";exit 1;fi
test -d "$RW/restored-race/.multi-backup-complete"
cmp "$RW/payload.bin" "$RW/restored-race/files/payload.bin"
cmp "$RW/signed-tree-proof.txt" "$RW/restored-race/files/signed-tree-proof.txt"
if find "$RW" -mindepth 1 -maxdepth 1 -name '.mb-tree-*' -print -quit | grep -q .;then
 echo 'FAIL abandoned cleartext staging';exit 1
fi
echo "PASS signed $MODE genuine remote tree R-Out, auto=$EXPECT and exclusive reserved publication; independent content and collision checks"
echo 'SCOPE: reserved mode is not atomic whole-tree visibility; marker required, incomplete targets retained; no unsafe rename fallback'

# Exercise full signed ciphertext archives on all genuine mounted protocols.
# GPFS remains a CES-client protocol compatibility fixture, not native IBM.
(
 mkdir -m 700 "$TREE/archive-source" "$TREE/cipher-stage" "$TREE/recovery"
 mkdir -m 700 "$TREE/archive-source/nested"
 printf 'signed %s full archive\n' "$PLUGIN" > "$TREE/archive-source/nested/proof"
 tree_profile "$RW" archive-write "$TREE/archive-write.json"
 MOUNT_ID=$(findmnt -rn --mountpoint "$RW" -o ID)
 ARCHIVE="$PLUGIN-signed-full.tar.gz.age"
 REQ=$(jq -n --arg p "$TREE/archive-write.json" --arg s "$TREE/archive-source" --arg k "$TREE/key" --arg stage "$TREE/cipher-stage" --arg a "$ARCHIVE" --arg r "$RECIPIENT" --arg c "NEW-MOUNT-ARCHIVE:$PLUGIN:$MOUNT_ID:$ARCHIVE" '{operation:"archive-backup-v1",profile:$p,source:$s,identity:$k,stage_root:$stage,filename:$a,recipient:$r,confirm:$c,source_snapshot_attested:true,exclusive_writer_attested:true}')
 if mb_task b-out "$(jq '.exclusive_writer_attested=false' <<<"$REQ")" >/dev/null 2>&1;then
  echo 'FAIL unsigned exclusive-writer attestation accepted';exit 1
 fi
 test ! -e "$RW/$ARCHIVE"
 mb_task b-out "$REQ" > "$WORK/signed-archive.json"
 jq -e '.encrypted and .verified and .create_only and .verified_members==2' "$WORK/signed-archive.json"
 SHA=$(sha256sum "$RW/$ARCHIVE"|cut -d' ' -f1);BYTES=$(stat -c %s "$RW/$ARCHIVE")
 test "$SHA" = "$(jq -er .sha256 "$WORK/signed-archive.json")"
 test "$SHA" = "$(cut -d' ' -f1 "$RW/$ARCHIVE.sha256")"
 if mb_task b-out "$REQ" >/dev/null 2>&1;then echo 'FAIL signed archive overwrite';exit 1;fi
 sudo umount "$RO";sync;mount_ro
 tree_profile "$RO" recovery-read "$TREE/archive-read.tmp"
 jq '.snapshot_attested=true' "$TREE/archive-read.tmp" > "$TREE/archive-read.json"
 READ_ID=$(findmnt -rn --mountpoint "$RO" -o ID)
 recover_signed_archive(){
  local target="$1" key="$2" digest="$3"
  jq -n --arg p "$TREE/archive-read.json" --arg k "$key" --arg stage "$TREE/cipher-stage" --arg a "$ARCHIVE" --arg d "$target" --arg sha "$digest" --arg c "NEW-MOUNT-RECOVERY:$PLUGIN:$READ_ID:$target" --argjson bytes "$BYTES" '{operation:"archive-recover-v1",profile:$p,identity:$k,stage_root:$stage,destination:$d,filename:$a,expected_sha256:$sha,expected_bytes:$bytes,confirm:$c}'
 }
 DEST="$TREE/recovery/new"
 mb_task r-in "$(recover_signed_archive "$DEST" "$TREE/key" "$SHA")" > "$WORK/signed-recovery.json"
 cmp "$TREE/archive-source/nested/proof" "$DEST/multi-backup/mounted-output/nested/proof"
 if mb_task r-in "$(recover_signed_archive "$DEST" "$TREE/key" "$SHA")" >/dev/null 2>&1;then echo 'FAIL signed duplicate recovery';exit 1;fi
 if mb_task r-in "$(recover_signed_archive "$TREE/recovery/wrong" "$WORK/wrong-key" "$SHA")" >/dev/null 2>&1;then echo 'FAIL signed wrong key';exit 1;fi
 test ! -e "$TREE/recovery/wrong"
 if mb_task r-in "$(recover_signed_archive "$TREE/recovery/bad" "$TREE/key" "$(printf '%064d' 0)")" >/dev/null 2>&1;then echo 'FAIL signed wrong digest';exit 1;fi
 test ! -e "$TREE/recovery/bad"
 echo "PASS signed $MODE full archive roundtrip, checksum/bytes and duplicate/wrong-key/wrong-digest denial"
 if [[ "$PLUGIN" == gpfs ]];then echo 'SCOPE: CES-protocol compatibility, no IBM native claim';fi
)
