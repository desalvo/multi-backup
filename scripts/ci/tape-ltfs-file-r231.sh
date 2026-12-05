#!/usr/bin/env bash
# Real reference LTFS + FUSE file-backed virtual cartridges; not a fake mount.
set -Eeuo pipefail
umask 077
if [[ "$GITHUB_ACTIONS" != true || "$RUNNER_ENVIRONMENT" != github-hosted ]]; then
  echo "REFUSED: disposable GitHub-hosted VM only" >&2; exit 3
fi
root="$(pwd)"
test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
cli="$root/rust/target/debug/multi-backup-native"
test -x "$cli"
evidence="$root/tape-evidence/ltfs"
mkdir -p "$evidence"
work="$(mktemp -d)"
pin=41b843fb1b5cebb2f3d38a0566dbd9320543fb85
mount="$work/mount"
pid=""
unmount(){
  if mountpoint -q "$mount"; then fusermount -u "$mount"; fi
  if [[ -n "$pid" ]]; then wait "$pid"; pid=""; fi
}
cleanup(){
  code=$?
  set +e
  if (( code != 0 )); then
    echo "LTFS runtime failure: last logs"
    for log in "$evidence"/*.log; do
      [[ -f "$log" ]] && { echo "=== $log ==="; tail -n 100 "$log"; }
    done
  fi
  if mountpoint -q "$mount"; then fusermount -u "$mount"; fi
  if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; fi
  rm -rf -- "$work"
  exit "$code"
}
trap cleanup EXIT
sudo modprobe fuse
test -c /dev/fuse
git init -q "$work/ltfs"
git -C "$work/ltfs" fetch --depth 1 https://github.com/LinearTapeFileSystem/ltfs.git "$pin"
git -C "$work/ltfs" checkout -q --detach FETCH_HEAD
test "$(git -C "$work/ltfs" rev-parse HEAD)" = "$pin"
printf '%s\n' "$pin" > "$evidence/ltfs-sha"
# The upstream gitlink is pinned by the LTFS commit; never follow a floating
# dependency branch or replace the library with an unverified system header.
uthash_pin=2031adfd8cd6f8f498e0f4a9055648b19496f12e
test "$(git -C "$work/ltfs" ls-tree HEAD src/libltfs/uthash_submodule | awk '{print $3}')" = "$uthash_pin"
git -C "$work/ltfs" submodule update --init --recursive --depth 1
test "$(git -C "$work/ltfs/src/libltfs/uthash_submodule" rev-parse HEAD)" = "$uthash_pin"
test -s "$work/ltfs/src/libltfs/uthash_submodule/src/uthash.h"
git -C "$work/ltfs" submodule status --recursive > "$evidence/ltfs-submodules.txt"
# On Linux arch_open passes its fourth parameter as the POSIX create mode.
# Upstream filedebug_write used SHARE_FLAG_DENYWR (0220), leaving data records
# write-only, then searched EOD with O_RDWR on a later process. Correct that
# one virtual-backend create call; do not modify physical drivers or run as root.
patch="$root/scripts/ci/patches/ltfs-filedebug-owner-rw-r236.patch"
git -C "$work/ltfs" apply --check "$patch"
git -C "$work/ltfs" apply "$patch"
git -C "$work/ltfs" diff --check
git -C "$work/ltfs" diff -- src/tape_drivers/generic/file/filedebug_tc.c > "$evidence/ltfs-filedebug-patch.diff"
sha256sum "$patch" > "$evidence/ltfs-filedebug-patch.sha256"
(
  # Keep private archive fixtures at umask 077; upstream installation
  # copies a public, credential-free config using cp rather than install.
  umask 022
  cd "$work/ltfs"
  ./autogen.sh
  ./configure --disable-snmp --prefix=/usr/local
  make -j2
  sudo make install
) 2>&1 | tee "$evidence/ltfs-build.log"
# Explicitly install the upstream public local config as readable by
# the unprivileged FUSE process; do not broaden fixture/key permissions.
sudo install -d -m 0755 /usr/local/etc
sudo install -o root -g root -m 0644 "$work/ltfs/conf/ltfs.conf.local" /usr/local/etc/ltfs.conf.local
sudo chmod 0644 /usr/local/etc/ltfs.conf
test -r /usr/local/etc/ltfs.conf.local
test -r /usr/local/etc/ltfs.conf
stat -c '%a %U %n' /usr/local/etc/ltfs.conf /usr/local/etc/ltfs.conf.local > "$evidence/ltfs-config-permissions.txt"
sudo ldconfig
command -v ltfs
command -v mkltfs
mkdir -p "$mount" "$work/MB0001" "$work/MB0002" "$work/cache" "$work/source" "$work/parts"
# Explicit virtual cartridge geometry and real I/O, not dummy_io.
for volume in MB0001 MB0002; do
  cp "$work/ltfs/docs/filedebug_tc_conf.xml" "$work/$volume/filedebug_tc_conf.xml"
  mkltfs -e file -d "$work/$volume" -s "$volume" -n "$volume" > "$evidence/format-$volume.log" 2>&1
  grep -F 'Medium formatted successfully' "$evidence/format-$volume.log"
  python3 - "$work/$volume" <<'PY'
from pathlib import Path
import os, re, stat, sys
root = Path(sys.argv[1])
records = [p for p in root.iterdir() if re.fullmatch(r"[01]_[0-9]+_R", p.name)]
assert records, "No actual data records created"
for p in records:
    assert p.is_file() and not p.is_symlink()
    assert p.stat().st_uid == os.getuid()
    assert stat.S_IMODE(p.stat().st_mode) == 0o600, (p, oct(p.stat().st_mode))
    with p.open("r+b") as f:
        assert f.read(1), "Empty data record"
print(f"Verified {len(records)} actual owner-only readable/writable tape records")
PY
  find "$work/$volume" -maxdepth 1 -type f -printf '%m %s %f\n' | sort > "$evidence/records-$volume.txt"
done
mount_tape(){
  local volume="$1" label="$2"
  test -z "$pid"
  ! mountpoint -q "$mount"
  ltfs -f -o subtype=ltfs -o tape_backend=file -o "devname=$work/$volume" \
    -o "work_directory=$work/cache" "$mount" > "$evidence/mount-$label.log" 2>&1 &
  pid=$!
  for attempt in $(seq 1 60); do
    if mountpoint -q "$mount"; then break; fi
    kill -0 "$pid"
    sleep 1
  done
  test "$(findmnt -rn -M "$mount" -o FSTYPE)" = fuse.ltfs
  kill -0 "$pid"
  # The underlying reference emulator must be using the correct real image.
  test -s "$work/$volume/filedebug_tc_conf.xml"
  findmnt -rn -M "$mount" -o FSTYPE,OPTIONS > "$evidence/mount-$label.txt"
}
fail_if_success(){
  if "$@" > "$evidence/negative-last.log" 2>&1; then
    echo "Expected rejection: $*" >&2; exit 1
  fi
}
dd if=/dev/urandom of="$work/source/payload.bin" bs=64K count=16 status=none
printf 'reference LTFS restore\n' > "$work/source/proof.txt"
age-keygen -o "$work/key" 2>/dev/null
recipient="$(age-keygen -y "$work/key")"
mkdir -m 700 "$work/signed"
bash "$root/scripts/ci/tape-dynamic-call.sh" "$work/signed" setup
tape_task(){ bash "$root/scripts/ci/tape-dynamic-call.sh" "$work/signed" "$@"; }
archive="$work/original.tar.gz.age"
"$cli" archive create --source "$work/source" --output "$archive" --recipient "$recipient" --prefix fixture
"$cli" archive verify --archive "$archive" --identity "$work/key"
size="$(stat -c %s "$archive")"
tape_task tape-span-plan --archive "$archive" --identity "$work/key" --recipient "$recipient" \
  --volumes MB0001,MB0002 --max-part-bytes "$(( (size+1)/2 ))" --plan "$work/plan.age"
printf 'MB0001\n' > "$mount/.multi-backup-volume-id"
fail_if_success tape_task tape-list --mount "$mount" --volume MB0001 --confirm-volume MB0001
rm "$mount/.multi-backup-volume-id"
mount_tape MB0001 write1
printf 'MB0001\n' > "$mount/.multi-backup-volume-id"
tape_task tape-write --mount "$mount" --volume MB0001 --confirm-volume MB0001 \
  --filename fixture.tar.gz.age --archive "$archive" --identity "$work/key"
fail_if_success tape_task tape-write --mount "$mount" --volume MB0001 --confirm-volume MB0001 \
  --filename fixture.tar.gz.age --archive "$archive" --identity "$work/key"
tape_task tape-list --mount "$mount" --volume MB0001 --confirm-volume MB0001
tape_task tape-span-write --mount "$mount" --volume MB0001 --confirm-volume MB0001 \
  --plan "$work/plan.age" --archive "$archive" --identity "$work/key"
unmount
mount_tape MB0002 write2
printf 'MB0002\n' > "$mount/.multi-backup-volume-id"
fail_if_success tape_task tape-span-write --mount "$mount" --volume MB0001 --confirm-volume MB0001 \
  --plan "$work/plan.age" --archive "$archive" --identity "$work/key"
tape_task tape-span-write --mount "$mount" --volume MB0002 --confirm-volume MB0002 \
  --plan "$work/plan.age" --archive "$archive" --identity "$work/key"
unmount
mount_tape MB0002 read2
tape_task tape-span-read --mount "$mount" --volume MB0002 --confirm-volume MB0002 \
  --plan "$work/plan.age" --parts-dir "$work/parts" --identity "$work/key"
unmount
fail_if_success tape_task tape-span-assemble --plan "$work/plan.age" --parts-dir "$work/parts" \
  --identity "$work/key" --archive "$work/missing.tar.gz.age"
test ! -e "$work/missing.tar.gz.age"
mount_tape MB0001 read1
tape_task tape-read --mount "$mount" --volume MB0001 --confirm-volume MB0001 \
  --filename fixture.tar.gz.age --archive "$work/single.tar.gz.age" --identity "$work/key"
cmp "$archive" "$work/single.tar.gz.age"
tape_task tape-span-read --mount "$mount" --volume MB0001 --confirm-volume MB0001 \
  --plan "$work/plan.age" --parts-dir "$work/parts" --identity "$work/key"
unmount
# Reference file backend supports physical-style write-protect simulation.
python3 - "$work/MB0001/filedebug_tc_conf.xml" <<'PY'
import sys,xml.etree.ElementTree as ET
p=sys.argv[1]
tree=ET.parse(p)
root=tree.getroot()
assert root.find("dummy_io").text.strip().lower()=="false"
root.find("emulate_readonly").text="true"
tree.write(p,encoding="UTF-8",xml_declaration=True)
PY
mount_tape MB0001 protected
fail_if_success tape_task tape-write --mount "$mount" --volume MB0001 --confirm-volume MB0001 \
  --filename protected.tar.gz.age --archive "$archive" --identity "$work/key"
test ! -e "$mount/protected.tar.gz.age.complete.json"
unmount
tape_task tape-span-assemble --plan "$work/plan.age" --parts-dir "$work/parts" \
  --identity "$work/key" --archive "$work/recovered.tar.gz.age"
cmp "$archive" "$work/recovered.tar.gz.age"
"$cli" archive extract --archive "$work/recovered.tar.gz.age" --identity "$work/key" --destination "$work/restored"
cmp "$work/source/payload.bin" "$work/restored/fixture/payload.bin"
cmp "$work/source/proof.txt" "$work/restored/fixture/proof.txt"
fail_if_success tape_task tape-span-assemble --plan "$work/plan.age" --parts-dir "$work/parts" \
  --identity "$work/key" --archive "$work/recovered.tar.gz.age"
part="$(find "$work/parts" -maxdepth 1 -type f -name 'mb-span-*.bin' | sort | head -1)"
test -n "$part"
printf X >> "$part"
fail_if_success tape_task tape-span-assemble --plan "$work/plan.age" --parts-dir "$work/parts" \
  --identity "$work/key" --archive "$work/corrupt.tar.gz.age"
test ! -e "$work/corrupt.tar.gz.age"
printf '%s\n' "$GITHUB_SHA" > "$evidence/SOURCE_SHA"
printf 'PASS: real LTFS FUSE file backend, signed dynamic single and multivolume tape plugin, reopen, wrong volume, write-protect, missing/corrupt part and no-clobber; no physical tape\n' | tee "$evidence/PASS"
cat "$evidence/PASS" >> "$GITHUB_STEP_SUMMARY"
