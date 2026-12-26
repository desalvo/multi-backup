#!/usr/bin/env bash
# Disposable CI-only Linux real RAM and FUSE fixture. No remote accounts.
set -Eeuo pipefail
umask 077
die(){ echo "RAM/FUSE preflight: $*" >&2;exit 1; }
test "$(id -u)" != 0 || die 'non-root test user required'
test "$MB_CLOUD_RAM_LAB_APPROVAL" = DISPOSABLE-RAM-FUSE-LAB || die 'disposable lab approval missing'
uname -r
if test "$(wc -l < /proc/swaps)" != 1;then
 die 'active swap; prepare a dedicated disposable no-swap runner before starting this lab'
fi
command -v bindfs >/dev/null || die 'bindfs unavailable'
command -v fusermount3 >/dev/null || die 'fusermount3 unavailable'
test -c /dev/fuse || die '/dev/fuse unavailable'
echo 'RAM/FUSE preflight passed'
W=$(mktemp -d /tmp/mb-cloud-ram-lab.XXXXXXXX)
RAM="$W/ram"
VIEW="$W/view"
mkdir -m 700 "$RAM" "$VIEW"
PID=
# Read kernel mountinfo, not stat on a potentially disconnected FUSE mount.
# Fixture paths are generated safe ASCII paths without whitespace.
mounted_view(){
 awk -v target="$VIEW" '$5==target {found=1} END{exit !found}' /proc/self/mountinfo
}
cleanup(){
 local rc=$?
 trap - EXIT
 if test "$rc" != 0 && test -f "$W/fuse.log";then
  cat "$W/fuse.log" >&2
  awk -v target="$VIEW" '$5==target' /proc/self/mountinfo >&2
 fi
 if test -n "$PID";then
  kill -TERM "$PID" 2>/dev/null || true
  for i in $(seq 1 150);do kill -0 "$PID" 2>/dev/null || break;sleep 0.1;done
  kill -KILL "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true
 fi
 if mounted_view;then
  timeout 10s fusermount3 -u "$VIEW" || { echo 'FUSE unmount failed; preserve disposable fixture' >&2;exit 1; }
  if mounted_view;then echo "FUSE mount still present; preserve fixture" >&2;exit 1;fi
 fi
 # Never recursively traverse a live or disconnected FUSE filesystem left by
 # a timed-out ignored test. Preserve the disposable workspace for diagnosis.
 if awk -v root="$W/" -v ram="$RAM" 'index($5,root)==1 && $5!=ram {print;found=1} END{exit !found}' /proc/self/mountinfo >&2;then
  echo 'Nested fixture mount still present; preserve disposable fixture' >&2
  exit 1
 fi
 if mountpoint -q "$RAM";then
  sudo umount "$RAM" || { echo 'RAM unmount failed; preserve disposable fixture' >&2;exit 1; }
 fi
 rm -rf -- "$W"
 exit "$rc"
}
trap cleanup EXIT
sudo mount -t tmpfs -o "size=64m,noswap,mode=0700,uid=$(id -u),gid=$(id -g),nodev,nosuid,noexec" tmpfs "$RAM"
findmnt -n -T "$RAM" -o FSTYPE,OPTIONS | grep -E '^tmpfs .*noswap'
export MB_CLOUD_RAM_TEST_ROOT="$RAM"
export MB_CLOUD_LAB_WORK_ROOT="$W"
# Each ignored case executes in a separate bounded process group. Never turn
# a timeout into a skipped or passing test; print the exact stage and kernel state.
run_case(){
 local name=$1;shift
 echo "BEGIN RAM/FUSE case: $name"
 local rc=0
 timeout --signal=TERM --kill-after=10s 180s "$@" || rc=$?
 if test "$rc" != 0;then
  echo "FAIL RAM/FUSE case: $name (exit $rc)" >&2
  awk -v root="$W/" 'index($5,root)==1' /proc/self/mountinfo >&2
  return "$rc"
 fi
 echo "PASS RAM/FUSE case: $name"
}
cargo test --locked --manifest-path rust/Cargo.toml -p multi-backup-plugin-box \
 real_ram_cache_publication_and_fencing -- --ignored --test-threads=1
cargo test --locked --manifest-path rust/Cargo.toml -p multi-backup-plugin-icloud \
 real_ram_cache_publication_and_fencing -- --ignored --test-threads=1
for name in dropbox google-drive onedrive; do
 cargo test --locked --manifest-path rust/Cargo.toml -p "multi-backup-plugin-$name" \
  real_ram_cache_publication_and_fencing -- --ignored --test-threads=1 | tee "$W/$name.log"
 grep -q '^test result: ok. 1 passed; 0 failed;' "$W/$name.log"
done
# Exercise the actual native cache view, not a direct bindfs command.
cargo test --locked --manifest-path rust/Cargo.toml --bin multi-backup-cloud-cache-view
cargo test --locked --manifest-path rust/Cargo.toml --bin multi-backup-cloud-cache-view \
 real_ram_acquisition_coordinator_with_synthetic_dispatch -- --ignored --test-threads=1
cargo test --locked --manifest-path rust/Cargo.toml --bin multi-backup-cloud-cache-view \
 real_ram_sparse_windows_lru_with_synthetic_dispatch -- --ignored --test-threads=1
# Build and extract a real disposable Debian package using the SAME native
# staging contract as the desktop installers. This is a lab package, not a
# published installer. Test the actual packaged binaries, not a debug helper.
mkdir -p "$W/stage/DEBIAN" "$W/extracted"
chmod 0755 "$W/stage" "$W/stage/DEBIAN"
bash scripts/stage-cloud-view-linux.sh "$W/stage"
cat > "$W/stage/DEBIAN/control" <<EOF
Package: multi-backup-cloud-view-lab
Version: 0.1.0
Architecture: $(dpkg --print-architecture)
Maintainer: Multi Backup CI <ci@example.invalid>
Depends: fuse3, util-linux
Description: Disposable exact-source cloud view laboratory payload
EOF
chmod 0644 "$W/stage/DEBIAN/control"
dpkg-deb --build --root-owner-group "$W/stage" "$W/cloud-view-lab.deb"
dpkg-deb -x "$W/cloud-view-lab.deb" "$W/extracted"
(cd "$W/extracted/usr/bin" && sha256sum -c "$W/extracted/usr/share/multi-backup/cloud-view/SHA256SUMS")
test "$("$W/extracted/usr/bin/multi-backup-cloud-cache-view" --protocol-version)" = MBR2
export MB_CLOUD_LAZY_FRONTEND="$W/extracted/usr/bin/multi-backup-cloud-lazy-fuse"
test "$("$MB_CLOUD_LAZY_FRONTEND" --protocol-version)" = MBR2
run_case real_lazy_fuse_with_synthetic_dispatch cargo test --locked --manifest-path rust/Cargo.toml --bin multi-backup-cloud-cache-view \
 real_lazy_fuse_with_synthetic_dispatch -- --ignored --test-threads=1 --nocapture
run_case real_lazy_tree_with_synthetic_dispatch cargo test --locked --manifest-path rust/Cargo.toml --bin multi-backup-cloud-cache-view \
 real_lazy_tree_with_synthetic_dispatch -- --ignored --test-threads=1 --nocapture
run_case discovery_paginates_and_checks_child_binding_with_synthetic_dispatch cargo test --locked --manifest-path rust/Cargo.toml --bin multi-backup-cloud-cache-view \
 discovery_paginates_and_checks_child_binding_with_synthetic_dispatch -- --ignored --test-threads=1 --nocapture
run_case independent_reference_tree_generation cargo test --locked --manifest-path rust/Cargo.toml --bin multi-backup-cloud-cache-view \
 independent_reference_tree_generation -- --ignored --test-threads=1 --nocapture
BIN="$W/extracted/usr/bin/multi-backup-cloud-cache-view"
mkdir -m 700 "$RAM/source" "$RAM/segments"
# Assemble two independently pinned 6 MiB segments, without any disk spool.
dd if=/dev/zero of="$RAM/segments/first" bs=1M count=6 status=none
dd if=/dev/zero of="$RAM/segments/second" bs=1M count=6 status=none
printf 'large-file-tail' | dd of="$RAM/segments/second" bs=1 seek=6291434 conv=notrunc status=none
chmod 400 "$RAM/segments/"*
FIRST_SHA=$(sha256sum "$RAM/segments/first"|cut -d' ' -f1)
SECOND_SHA=$(sha256sum "$RAM/segments/second"|cut -d' ' -f1)
LARGE_SHA=$(cat "$RAM/segments/first" "$RAM/segments/second"|sha256sum|cut -d' ' -f1)
LARGE_BYTES=12582912
jq -n --arg src "$RAM/segments" --arg dst "$RAM/source/large.bin" --arg sha "$LARGE_SHA" \
 --arg first "$FIRST_SHA" --arg second "$SECOND_SHA" \
 '{schema:1,source:$src,destination:$dst,bytes:12582912,sha256:$sha,segments:[
 {name:"first",offset:0,bytes:6291456,sha256:$first},
 {name:"second",offset:6291456,bytes:6291456,sha256:$second}]}' > "$W/assembly.json"
APIN=$(sha256sum "$W/assembly.json"|cut -d' ' -f1)
jq '.sha256=("a"*64)' "$W/assembly.json" > "$W/assembly-bad.json"
BADPIN=$(sha256sum "$W/assembly-bad.json"|cut -d' ' -f1)
if "$BIN" assemble "$W/assembly-bad.json" "$BADPIN";then echo 'FAIL wrong whole-object hash';exit 1;fi
test ! -e "$RAM/source/large.bin"
jq '.segments[1].offset+=1' "$W/assembly.json" > "$W/assembly-gap.json"
GAPPIN=$(sha256sum "$W/assembly-gap.json"|cut -d' ' -f1)
if "$BIN" assemble "$W/assembly-gap.json" "$GAPPIN";then echo 'FAIL gap';exit 1;fi
test ! -e "$RAM/source/large.bin"
"$BIN" assemble "$W/assembly.json" "$APIN" | jq -e '.whole_object_verified==true and .segments==2'
if "$BIN" assemble "$W/assembly.json" "$APIN";then echo 'FAIL repeat assembly';exit 1;fi
test "$(sha256sum "$RAM/source/large.bin"|cut -d' ' -f1)" = "$LARGE_SHA"
test "$(stat -c %a "$RAM/source/large.bin")" = 400
test "$(sha256sum "$RAM/segments/first"|cut -d' ' -f1)" = "$FIRST_SHA"
test "$(sha256sum "$RAM/segments/second"|cut -d' ' -f1)" = "$SECOND_SHA"
# Explicit cache eviction requires the entire independently pinned membership.
jq '{schema,source,files:[.segments[]|{name,bytes,sha256}]}' "$W/assembly.json" > "$W/evict.json"
EPIN=$(sha256sum "$W/evict.json"|cut -d' ' -f1)
jq '.files[0].sha256=("b"*64)' "$W/evict.json" > "$W/evict-bad.json"
EBAD=$(sha256sum "$W/evict-bad.json"|cut -d' ' -f1)
if "$BIN" evict "$W/evict-bad.json" "$EBAD";then echo 'FAIL eviction digest bypass';exit 1;fi
test -f "$RAM/segments/first" && test -f "$RAM/segments/second"
(
 flock -s 9
 if "$BIN" evict "$W/evict.json" "$EPIN";then echo 'FAIL eviction lease bypass';exit 1;fi
) 9< "$RAM/segments"
test -f "$RAM/segments/first" && test -f "$RAM/segments/second"
"$BIN" evict "$W/evict.json" "$EPIN" | jq -e '.cache_empty==true and .files==2 and .bytes==12582912 and .remote_modified==false'
test -z "$(ls -A "$RAM/segments")"
test "$(sha256sum "$RAM/source/large.bin"|cut -d' ' -f1)" = "$LARGE_SHA"
printf '%s' 'independent RAM FUSE fixture' > "$RAM/source/object"
chmod 400 "$RAM/source/object"
EXPECTED=$(sha256sum "$RAM/source/object"|cut -d' ' -f1)
BYTES=$(stat -c %s "$RAM/source/object")
printf '{"schema":1,"source":"%s","mountpoint":"%s","files":[{"name":"object","bytes":%s,"sha256":"%s"},{"name":"large.bin","bytes":%s,"sha256":"%s"}]}\n' "$RAM/source" "$VIEW" "$BYTES" "$EXPECTED" "$LARGE_BYTES" "$LARGE_SHA" > "$W/manifest.json"
PIN=$(sha256sum "$W/manifest.json"|cut -d' ' -f1)
if "$BIN" mount "$W/manifest.json" "$(printf '%064d' 0)" 30;then echo 'FAIL manifest pin bypass';exit 1;fi
printf x > "$RAM/source/unexpected";chmod 400 "$RAM/source/unexpected"
if "$BIN" mount "$W/manifest.json" "$PIN" 30;then echo 'FAIL unexpected source file';exit 1;fi
rm "$RAM/source/unexpected"
"$BIN" mount "$W/manifest.json" "$PIN" 60 > "$W/fuse.log" 2>&1 &
PID=$!
for i in $(seq 1 50);do
 if grep -q "mounted read-only" "$W/fuse.log" && mounted_view;then break;fi
 kill -0 "$PID" || { cat "$W/fuse.log";exit 1; }
 sleep 0.1
done
mounted_view
grep -q "mounted read-only" "$W/fuse.log"
if flock -xn "$RAM/source" true;then echo "FAIL shared view lease";exit 1;fi
opts=$(findmnt -n -M "$VIEW" -o OPTIONS)
for opt in ro nodev nosuid noexec;do
 case ",$opts," in *",$opt,"*) ;; *) echo "Missing mount protection $opt";exit 1;;esac
done
case ",$opts," in *,allow_other,*|*,allow_root,*) exit 1;;esac
test "$(sha256sum "$VIEW/object"|cut -d' ' -f1)" = "$EXPECTED"
test "$(sha256sum "$VIEW/large.bin"|cut -d' ' -f1)" = "$LARGE_SHA"
test "$(dd if="$VIEW/large.bin" bs=1 skip=12582890 count=15 status=none)" = large-file-tail

if printf x > "$VIEW/object";then echo 'FAIL overwrite';exit 1;fi
if touch "$VIEW/new";then echo 'FAIL create';exit 1;fi
if rm "$VIEW/object";then echo 'FAIL unlink';exit 1;fi
if mv "$VIEW/object" "$VIEW/renamed";then echo 'FAIL rename';exit 1;fi
test "$(sha256sum "$RAM/source/object"|cut -d' ' -f1)" = "$EXPECTED"
test ! -e "$RAM/source/new" && test ! -e "$RAM/source/renamed"
kill -TERM "$PID"
wait "$PID";PID=
! mounted_view
grep -q "source unchanged" "$W/fuse.log"
flock -xn "$RAM/source" true
echo 'PASS packaged native cloud view, genuine RAM cache publication and owner-only FUSE lab; no live provider mount certification'
