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
  mount_ro() { sudo mount -t cifs //127.0.0.1/test "$RO" -o "credentials=$WORK/smb-credentials,vers=3.0,ro,noperm,file_mode=0644,dir_mode=0755,uid="$(id -u)",gid=$(id -g)"; }
  mount_rw() { sudo mount -t cifs //127.0.0.1/test "$RW" -o "credentials=$WORK/smb-credentials,vers=3.0,rw,noperm,file_mode=0644,dir_mode=0755,uid="$(id -u)",gid=$(id -g)"; }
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
# An exact mount, but NO assertion of source consistency, must fail.
if "$CLI" plugins backup --input "$PLUGIN" "${BACKUP_FLAGS[@]}" --output posix --source "$RO" \
  --root "$STORE" --identity "$KEY" --label unsafe >/dev/null 2>&1; then
  echo "FAIL: missing consistency attestation was accepted" >&2; exit 1
fi
age-keygen -o "$KEY" >/dev/null 2>&1
RECIPIENT=$(sed -n 's/^# public key: //p' "$KEY" | head -1)
"$CLI" storage init --root "$STORE" --recipient "$RECIPIENT" >/dev/null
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
age-keygen -o "$WORK/wrong-key" >/dev/null 2>&1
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

if [[ "$PLUGIN" != gpfs ]];then
  bash scripts/ci/mounted-family-roundtrip.sh "$PLUGIN" "$RO" "$RW" "$WORK" "$KEY" "$ROOT/payload.bin"
fi
