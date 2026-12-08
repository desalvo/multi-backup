#!/usr/bin/env bash
# Historical raw explorer routes are retired. No ambient transport may run.
set -Eeuo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="$ROOT/rust/target/debug/multi-backup-native"
test -x "$BIN"
W="$(mktemp -d)"
trap 'rm -rf "$W"' EXIT
mkdir -m 700 "$W/bin"
printf '#!/bin/sh\n: > "$MB_RCLONE_SENTINEL"\nexit 97\n' > "$W/bin/rclone"
chmod 700 "$W/bin/rclone"
for id in google-drive onedrive dropbox box icloud owncloud nextcloud;do
 for verb in cloud-list cloud-download cloud-upload cloud-delete cloud-mount cloud-backup-inspect cloud-backup-restore;do
  if PATH="$W/bin:$PATH" MB_RCLONE_SENTINEL="$W/called" "$BIN" plugins "$verb" --provider "$id" --config "$W/missing" --json > "$W/out" 2> "$W/error";then exit 1;fi
  grep -Ei 'static cloud (explorer and mount|DAV|portable recovery) execution retired|static cloud portable recovery retired' "$W/error" >/dev/null
  test ! -e "$W/called"
 done
done
echo 'PASS 49 retired cloud CLI routes deny without invoking rclone'
