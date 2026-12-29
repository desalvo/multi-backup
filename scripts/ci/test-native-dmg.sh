#!/usr/bin/env bash
set -euo pipefail
old="multi-backup-rust-preview-macos-$MAC_ARCH.dmg"
new="multi-backup-r217-rc-preview-macos-$MAC_ARCH.dmg"
test -f "$old" && test -s "$old" && test ! -L "$old" || exit 1
test ! -e "$new" && test ! -L "$new" || exit 1
mv -n "$old" "$new"
test ! -e "$old"
test -f "$new" && test -s "$new" && test ! -L "$new" || exit 1
work="$(mktemp -d)"
mkdir -p "$work/mount" "$work/Applications"
cleanup(){ hdiutil detach "$work/mount" -quiet || true;rm -rf "$work"; }
trap cleanup EXIT
hdiutil attach "$new" -readonly -nobrowse -mountpoint "$work/mount" -quiet
ditto "$work/mount/Multi Backup Rust Preview.app" "$work/Applications/Multi Backup Rust Preview.app"
app="$work/Applications/Multi Backup Rust Preview.app"
codesign --verify --deep --strict --verbose=2 "$app"
"$app/Contents/MacOS/Multi Backup" --self-test
"$app/Contents/MacOS/Multi Backup" --smoke
"$app/Contents/Resources/bin/multi-backup-native" --version
"$app/Contents/Resources/bin/age" --version
helper="$app/Contents/Resources/bin"
python3 scripts/ci/stage-macos-helpers.py --arch "$MAC_ARCH" --installed "$helper"
for license in age gh git-lfs; do test -s "$app/Contents/Resources/licenses/LICENSE.$license"; done
PATH="$helper:$PATH" MULTI_BACKUP_REQUIRE_AGE_PQ=1 \
  MULTI_BACKUP_TEST_INSTALLED_CLI="$helper/multi-backup-native" \
  MULTI_BACKUP_TEST_AGE_BIN_DIR="$helper" \
  cargo test --locked --manifest-path rust/Cargo.toml --test native_cli_restore_matrix -- --nocapture
shasum -a 256 "$new" > "$new.sha256"
printf '%s\n' "$GITHUB_SHA" > "SOURCE_SHA-mac-$MAC_ARCH.txt"
python3 scripts/ci/native-payload-inventory.py --platform "macos-$MAC_ARCH" --package "$new" --installed "$app" --out native-payload.json
echo 'Verified installed ad-hoc signed Rust DMG; NOT Apple-notarized' >> "$GITHUB_STEP_SUMMARY"
