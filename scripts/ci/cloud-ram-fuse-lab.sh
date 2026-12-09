#!/usr/bin/env bash
# Disposable CI-only Linux real RAM and FUSE fixture. No remote accounts.
set -Eeuo pipefail
umask 077
test "$(id -u)" != 0
test "$MB_CLOUD_RAM_LAB_APPROVAL" = DISPOSABLE-RAM-FUSE-LAB
test "$(wc -l < /proc/swaps)" = 1
command -v bindfs >/dev/null
command -v fusermount3 >/dev/null
test -c /dev/fuse
W=$(mktemp -d /tmp/mb-cloud-ram-lab.XXXXXXXX)
RAM="$W/ram"
VIEW="$W/view"
mkdir -m 700 "$RAM" "$VIEW"
PID=
cleanup(){
 local rc=$?
 trap - EXIT
 if mountpoint -q "$VIEW";then
  fusermount3 -u "$VIEW" || { echo 'FUSE unmount failed; preserve disposable fixture' >&2;exit 1; }
 fi
 if test -n "$PID";then kill "$PID" 2>/dev/null || true;wait "$PID" 2>/dev/null || true;fi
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
cargo test --locked --manifest-path rust/Cargo.toml -p multi-backup-plugin-box \
 real_ram_cache_publication_and_fencing -- --ignored --test-threads=1
cargo test --locked --manifest-path rust/Cargo.toml -p multi-backup-plugin-icloud \
 real_ram_cache_publication_and_fencing -- --ignored --test-threads=1
# Real FUSE transport fixture, not a remote provider or an application mount.
mkdir -m 700 "$RAM/source"
printf '%s' 'independent RAM FUSE fixture' > "$RAM/source/object"
chmod 400 "$RAM/source/object"
EXPECTED=$(sha256sum "$RAM/source/object"|cut -d' ' -f1)
bindfs -f -r --no-allow-other -o nodev,nosuid,noexec "$RAM/source" "$VIEW" > "$W/fuse.log" 2>&1 &
PID=$!
for i in $(seq 1 50);do
 if mountpoint -q "$VIEW";then break;fi
 kill -0 "$PID" || { cat "$W/fuse.log";exit 1; }
 sleep 0.1
done
mountpoint -q "$VIEW"
opts=$(findmnt -n -M "$VIEW" -o OPTIONS)
for opt in ro nodev nosuid noexec;do
 case ",$opts," in *",$opt,"*) ;; *) echo "Missing mount protection $opt";exit 1;;esac
done
case ",$opts," in *,allow_other,*|*,allow_root,*) exit 1;;esac
test "$(sha256sum "$VIEW/object"|cut -d' ' -f1)" = "$EXPECTED"
if printf x > "$VIEW/object";then echo 'FAIL overwrite';exit 1;fi
if touch "$VIEW/new";then echo 'FAIL create';exit 1;fi
if rm "$VIEW/object";then echo 'FAIL unlink';exit 1;fi
if mv "$VIEW/object" "$VIEW/renamed";then echo 'FAIL rename';exit 1;fi
test "$(sha256sum "$RAM/source/object"|cut -d' ' -f1)" = "$EXPECTED"
test ! -e "$RAM/source/new" && test ! -e "$RAM/source/renamed"
fusermount3 -u "$VIEW"
wait "$PID";PID=
! mountpoint -q "$VIEW"
echo 'PASS genuine RAM cache publication and genuine owner-only read-only FUSE transport fixture; no remote mount certification'
