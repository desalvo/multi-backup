#!/usr/bin/env bash
# Historical r218 route is retired; check absence of a static fallback.
set -Eeuo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="$ROOT/rust/target/debug/multi-backup-native"
test -x "$BIN"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -m 700 "$WORK/bin"
cat > "$WORK/bin/rclone" <<'SH'
#!/bin/sh
: > "$MB_RCLONE_SENTINEL"
exit 97
SH
chmod 700 "$WORK/bin/rclone"
for verb in icloud-import icloud-upload;do
 if PATH="$WORK/bin:$PATH" MB_RCLONE_SENTINEL="$WORK/called" "$BIN" plugins "$verb" --config "$WORK/missing" --json > "$WORK/out" 2> "$WORK/error";then exit 1;fi
 grep -F 'Static iCloud execution retired' "$WORK/error" >/dev/null
 test ! -e "$WORK/called"
done
echo 'PASS historical iCloud no-fallback contract; signed read roles tested separately; no Apple live acceptance'
