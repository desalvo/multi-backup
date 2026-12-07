#!/usr/bin/env bash
# Real Lustre QEMU guest only, with actual kernel, MDS/OST and client mounts.
# CI provides digest-pinned CLI, dynamic host/module and fixtures over the disposable bridge.
set -Eeuo pipefail
umask 077
: "$MB_LUSTRE_HTTP_PORT"
test -n "$MB_LUSTRE_HTTP_PORT"
command -v lfs && command -v findmnt && command -v curl
lsmod | grep -q '^lustre '
CLIENT="$(findmnt -rn -t lustre -o TARGET | head -1)"
test -n "$CLIENT"
findmnt -rn -T "$CLIENT" -o FSTYPE | grep -qx lustre
GATEWAY="$(ip -4 route show default | awk '{print $3;exit}')"
test -n "$GATEWAY" || { echo 'FAIL: guest cannot reach disposable runner gateway';exit 1; }
WORK="$(mktemp -d)"
RO=/mnt/mb-rust-lustre-ro
mkdir -p "$RO"
cleanup(){
  set +e
  mountpoint -q "$RO" && umount "$RO"
  rm -rf -- "$WORK"
}
trap cleanup EXIT
test -n "${MB_LUSTRE_SHA_LIST:-}"
for bin in multi-backup-native multi-backup-plugin-host libmulti_backup_plugin_lustre.so age age-keygen signed-task-fixture.sh signed-mounted-remote-tree.sh;do
  curl --fail --silent --show-error --retry 4 \
    "http://$GATEWAY:$MB_LUSTRE_HTTP_PORT/$bin" -o "$WORK/$bin"
  chmod 0755 "$WORK/$bin"
done
printf '%s' "$MB_LUSTRE_SHA_LIST" | base64 -d > "$WORK/artifacts.sha256"
(cd "$WORK" && sha256sum -c artifacts.sha256)
# Worker PATH is sanitized: put the independently pinned age tools in its
# allowed /usr/bin on this ephemeral guest only; refuse any pre-existing
# nonidentical executable rather than overwrite it.
for bin in age age-keygen;do
 if test -e "/usr/bin/$bin";then cmp "$WORK/$bin" "/usr/bin/$bin"
 else install -m 755 "$WORK/$bin" "/usr/bin/$bin";fi
done
for bin in jq openssl;do command -v "$bin" >/dev/null || dnf -y install "$bin";done
for bin in multi-backup-native multi-backup-plugin-host libmulti_backup_plugin_lustre.so;do
 ldd "$WORK/$bin" | tee "$WORK/$bin.ldd"
 if grep -q 'not found' "$WORK/$bin.ldd";then exit 1;fi
done
export PATH="$WORK:$PATH"
CLI="$WORK/multi-backup-native"
"$CLI" --version
source="$(findmnt -rn -T "$CLIENT" -o SOURCE)"
test -n "$source"
TESTDIR="$CLIENT/mb-rust-ci-$RANDOM-$RANDOM"
mkdir -p "$TESTDIR/nested"
printf 'genuine Lustre Rust full backup\n' > "$TESTDIR/nested/source.txt"
lfs setstripe -c 2 -S 1M "$TESTDIR/stripe.bin"
dd if=/dev/urandom of="$TESTDIR/stripe.bin" bs=1M count=2 status=none
test "$(lfs getstripe -c "$TESTDIR/stripe.bin")" -eq 2
HASH="$(sha256sum "$TESTDIR/stripe.bin" | awk '{print $1}')"
mount -t lustre -o ro "$source" "$RO"
findmnt -rn -T "$RO" -o FSTYPE,OPTIONS | grep -Eq '^lustre .*ro'
test -f "$RO/$(basename "$TESTDIR")/nested/source.txt"
age-keygen -o "$WORK/identity" >/dev/null 2>&1
RECIPIENT="$(age-keygen -y "$WORK/identity")"
"$CLI" storage init --root "$WORK/store" --recipient "$RECIPIENT"
# Retired routes must fail on actual Lustre mounts and valid credentials.
deny_static(){
 local label="$1";shift
 if "$CLI" "$@" >"$WORK/$label.log" 2>&1;then echo "FAIL retired Lustre $label";exit 1;fi
 grep -qi 'static mounted.*retired' "$WORK/$label.log"
}
deny_static retired-b-in plugins backup --input lustre --output posix --source "$RO" \
 --root "$WORK/store" --identity "$WORK/identity" --label retired --source-snapshot-attested
deny_static retired-pax-in plugins metadata-snapshot-backup --input lustre --source "$RO" \
 --root "$WORK/store" --identity "$WORK/identity" --label retired --source-snapshot-attested
mkdir -m 700 "$WORK/retired-source"
printf 'must not publish\n' > "$WORK/retired-source/proof"
deny_static retired-b-out plugins mounted-backup --output lustre --mount "$CLIENT" \
 --source "$WORK/retired-source" --filename retired.tar.gz.age --recipient "$RECIPIENT" --identity "$WORK/identity"
test ! -e "$CLIENT/retired.tar.gz.age"
test ! -e "$CLIENT/retired.tar.gz.age.sha256"
# Dedicated QEMU scratch filesystem only: reserve private target parent.
chmod 700 "$CLIENT"
PROOF="$(basename "$TESTDIR")/stripe.bin"
MB_DISPOSABLE_MOUNTED_LAB=YES_ISOLATED_HOSTED_FIXTURE bash "$WORK/signed-mounted-remote-tree.sh" lustre "$RO" "$CLIENT" "$WORK" "$PROOF" "$CLI" "$WORK/multi-backup-plugin-host" "$WORK/libmulti_backup_plugin_lustre.so" "$WORK/signed-task-fixture.sh"
test "$HASH" = "$(sha256sum "$CLIENT/restored-signed-lustre/files/$PROOF" | awk '{print $1}')"
echo 'PASS genuine Lustre signed-only four-role byte recovery; source stripe count independently verified'
echo 'NOT CERTIFIED Lustre MDT/OST snapshot consistency or stripe/xattrs/mode preservation on restored target'
