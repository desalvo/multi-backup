#!/usr/bin/env bash
# Run only in fresh, offline disposable Rocky container on native CPU.
# /verified is a read-only extraction of this same job's Sigsum-verified DEB.
set -euo pipefail
umask 077
test "$#" = 1 || test "$#" = 2
mode=${2:-full}
case "$mode" in helper-only|full) ;; *) exit 2;; esac
case "$1:$(uname -m)" in amd64:x86_64|arm64:aarch64) ;; *) exit 2 ;; esac
arch=$1
. /etc/os-release
test "$ID" = rocky
test "${VERSION_ID%%.*}" = 10
test "$(id -u)" = 0
test ! -e /usr/lib/multi-backup/age/1.4.0
! rpm -q multi-backup-age-helper >/dev/null 2>&1
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
helper=/usr/lib/multi-backup/age/1.4.0/bin
doc=/usr/share/doc/multi-backup-age-helper
receipt=/usr/lib/multi-backup/age/1.4.0/provenance.json

# Validate the actual verified payload again before copying or executing.
# The receipt is trusted only because it is from the same runner's successful
# upstream Sigsum verification; this container never downloads executables.
verify_payload() {
  python3 - "$1" "$arch" <<'PY'
import hashlib, json, pathlib, stat, sys
root = pathlib.Path(sys.argv[1])
helper = root / 'usr/lib/multi-backup/age/1.4.0/bin'
doc = root / 'usr/share/doc/multi-backup-age-helper'
receipt_path = helper.parent / 'provenance.json'
assert stat.S_ISREG(receipt_path.lstat().st_mode) and not receipt_path.is_symlink()
assert not (doc / 'provenance.json').exists()
receipt = json.loads(receipt_path.read_text())
assert receipt['upstream_release'] == 'v1.4.0'
assert receipt['architecture'] == sys.argv[2]
assert receipt['sigsum_policy'] == 'sigsum-generic-2025-1'
assert receipt['sigsum_verifier']['version'] == 'v0.13.1'
assert receipt['scope'] == 'verified upstream bytes; unsigned local candidate package'
assert set(receipt['helpers']) == {'age', 'age-keygen'}
for name, digest in receipt['helpers'].items():
    p = helper / name
    assert stat.S_ISREG(p.lstat().st_mode) and not p.is_symlink()
    with p.open('rb') as f:
        assert hashlib.file_digest(f, 'sha256').hexdigest() == digest
for filename in ('copyright', 'age-sigsum-key.pub'):
    p = doc / filename
    assert stat.S_ISREG(p.lstat().st_mode) and not p.is_symlink()
assert hashlib.sha256((doc / 'age-sigsum-key.pub').read_bytes()).hexdigest() == receipt['upstream_keys_sha256']
PY
}
stock_receipt() {
  for p in /usr/bin/age /usr/bin/age-keygen; do
    if test -e "$p" || test -L "$p"; then sha256sum -- "$p"; else printf 'ABSENT %s\n' "$p"; fi
  done
}
stock_receipt > "$work/stock.before"
verify_payload /verified
cmp /verified"$doc/copyright" /spec/LICENSE.age
cmp /verified"$doc/age-sigsum-key.pub" /spec/age-sigsum-key.pub
mkdir -p "$work/rpmbuild/"{BUILD,RPMS,SOURCES,SPECS,SRPMS}
install -m0755 /verified"$helper/age" /verified"$helper/age-keygen" "$work/rpmbuild/SOURCES/"
install -m0644 /verified"$doc/copyright" /verified"$receipt" /verified"$doc/age-sigsum-key.pub" "$work/rpmbuild/SOURCES/"
rpmbuild -bb /spec/multi-backup-age-helper.spec --define "_topdir $work/rpmbuild"
pkg="$work/rpmbuild/RPMS/$(uname -m)/multi-backup-age-helper-1.4.0-0.2.candidate.$(uname -m).rpm"
test -f "$pkg"
test "$(rpm -qp --queryformat '%{NAME} %{VERSION} %{RELEASE} %{ARCH}' "$pkg")" = "multi-backup-age-helper 1.4.0 0.2.candidate $(uname -m)"
test -z "$(rpm -qp --scripts "$pkg")"
# Verify exact file list: no global binary or service path, no scriptlet.
cat > "$work/expected" <<'PATHS'
/usr/lib/multi-backup
/usr/lib/multi-backup/age
/usr/lib/multi-backup/age/1.4.0
/usr/lib/multi-backup/age/1.4.0/bin
/usr/lib/multi-backup/age/1.4.0/bin/age
/usr/lib/multi-backup/age/1.4.0/bin/age-keygen
/usr/share/doc/multi-backup-age-helper
/usr/share/doc/multi-backup-age-helper/age-sigsum-key.pub
/usr/share/doc/multi-backup-age-helper/copyright
/usr/lib/multi-backup/age/1.4.0/provenance.json
PATHS
rpm -qpl "$pkg" | LC_ALL=C sort > "$work/actual"
LC_ALL=C sort "$work/expected" -o "$work/expected"
diff -u "$work/expected" "$work/actual"
rpm -Uvh "$pkg"
verify_installed() {
  verify_payload /
  test "$(stat -c '%u:%a' "$receipt")" = 0:644
  cmp "/verified$receipt" "$receipt"
  for name in age age-keygen; do
    test "$(stat -c '%u:%a' "$helper/$name")" = 0:755
    test "$("$helper/$name" --version)" = v1.4.0
    cmp "/verified$helper/$name" "$helper/$name"
  done
  stock_receipt > "$work/stock.after"
  cmp "$work/stock.before" "$work/stock.after"
}
verify_installed
# Actual offline cryptographic roundtrip using the installed helper binaries.
# Classic is a fixture only, not a downgrade/fallback. Never print identities.
printf 'RPM development candidate\0restore fixture\n' > "$work/plain"
"$helper/age-keygen" -o "$work/hybrid.key" >/dev/null 2>&1
hybrid=$("$helper/age-keygen" -y "$work/hybrid.key")
case "$hybrid" in age1pq1*) ;; *) exit 3 ;; esac
"$helper/age-keygen" -pq=false -o "$work/classic.key" >/dev/null 2>&1
classic=$("$helper/age-keygen" -y "$work/classic.key")
case "$classic" in age1pq1*) exit 3 ;; age1*) ;; *) exit 3 ;; esac
for type in hybrid classic; do
  recipient=${!type}
  "$helper/age" -r "$recipient" -o "$work/$type.age" "$work/plain"
  "$helper/age" -d -i "$work/$type.key" -o "$work/$type.restored" "$work/$type.age"
  cmp "$work/plain" "$work/$type.restored"
done
if "$helper/age" -d -i "$work/classic.key" -o "$work/wrong" "$work/hybrid.age" >/dev/null 2>&1; then
  exit 3
fi
test ! -s "$work/wrong"
# Actual native Rust CLI uses the private RPM without adding it to PATH.
# It is compiled on the same-architecture Ubuntu runner from the exact source;
# this is an additional Rocky container runtime test, not a Rocky native build.
if test "$mode" = full; then
  test -x /native-cli
  mkdir -m700 "$work/decoy" "$work/source"
  cat > "$work/decoy/age" <<'SH'
#!/bin/sh
printf 'unexpected PATH helper invocation\n' > "$MB_AGE_PATH_TRAP"
exit 42
SH
  cp "$work/decoy/age" "$work/decoy/age-keygen"
  chmod 0700 "$work/decoy/"{age,age-keygen}
  export PATH="$work/decoy:$PATH"
  export MB_AGE_PATH_TRAP="$work/path-helper-invoked"
  export MULTI_BACKUP_AGE_MODE=private-linux
  cp "$work/plain" "$work/source/payload"
  # The recipient is public; no private key material in process arguments/output.
  # Restore both hybrid and classic through the real compiled archive CLI.
  for type in hybrid classic; do
    recipient=${!type}
    /native-cli archive create --source "$work/source" --output "$work/native-$type.tar.gz.age" --recipient "$recipient" --prefix fixture
    /native-cli archive verify --archive "$work/native-$type.tar.gz.age" --identity "$work/$type.key"
    /native-cli archive extract --archive "$work/native-$type.tar.gz.age" --identity "$work/$type.key" --destination "$work/native-$type"
    cmp "$work/plain" "$work/native-$type/fixture/payload"
  done
  test ! -e "$MB_AGE_PATH_TRAP"
fi
rpm -Uvh --replacepkgs "$pkg"
verify_installed
rpm -e multi-backup-age-helper
test ! -e "$helper/age" && test ! -e "$helper/age-keygen" && test ! -e "$receipt"
if test "$mode" = full; then
  if /native-cli archive verify --archive "$work/native-hybrid.tar.gz.age" --identity "$work/hybrid.key" >/dev/null 2>&1; then
    exit 3
  fi
  test ! -e "$MB_AGE_PATH_TRAP"
fi
stock_receipt > "$work/stock.after"
cmp "$work/stock.before" "$work/stock.after"
if test "$mode" = helper-only; then
  echo "PASS private RPM baseline Rocky 10 $arch real offline hybrid/classic helper restore, wrong-key rejection, reinstall/remove, stock paths unchanged"
else
  echo "PASS private RPM real offline Rocky 10 $arch hybrid/classic helper and Rust CLI restore, wrong-key rejection, strict no-fallback after removal, reinstall/remove, stock paths unchanged; unsigned development candidate"
fi
