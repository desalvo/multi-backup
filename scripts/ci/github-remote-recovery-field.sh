#!/usr/bin/env bash
# Manual, environment-protected disposable personal GitHub account only.
set -euo pipefail
umask 077
: "${GH_TOKEN:?Dedicated test token required}"
: "${MB_TEST_ACCOUNT:?Dedicated account login required}"
: "${MB_TEST_ACCOUNT_ID:?Dedicated numeric account ID required}"
: "${MB_TEST_SOURCE:?Dedicated source fixture required}"
[[ "$MB_TEST_ACCOUNT" =~ ^[A-Za-z0-9-]+$ && "$MB_TEST_ACCOUNT_ID" =~ ^[0-9]+$ ]]
[[ "$MB_TEST_ACCOUNT" != desalvo && "$MB_TEST_SOURCE" == "$MB_TEST_ACCOUNT/mb-field-"* ]]
[[ "$(gh api --hostname github.com /user --jq .login)" == "$MB_TEST_ACCOUNT" ]]
[[ "$(gh api --hostname github.com /user --jq .id)" == "$MB_TEST_ACCOUNT_ID" ]]
CLI=rust/target/debug/multi-backup-native
W=$(mktemp -d)
trap 'rm -rf -- "$W"' EXIT
age-keygen -o "$W/key" >/dev/null 2>&1
"$CLI" plugins github-repository-backup --repository "$MB_TEST_SOURCE" --output-dir "$W/backup" \
 --recipient "$(age-keygen -y "$W/key")" --identity "$W/key" --json > "$W/backup.json"
ARCHIVE=$(jq -er .git_archive "$W/backup.json")
NAME="restored-field-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
TARGET="$MB_TEST_ACCOUNT/$NAME"
restore(){
 "$CLI" plugins github-repository-restore-remote --repository "$MB_TEST_SOURCE" --archive "$ARCHIVE" \
 --identity "$W/key" --target-repository "$TARGET" --expected-user-id "$MB_TEST_ACCOUNT_ID" \
 --confirm-target "$1" --json
}
if restore wrong >/dev/null 2>&1;then echo 'FAIL unsafe GitHub confirmation';exit 1;fi
restore "NEW-GITHUB-PRIVATE:$MB_TEST_ACCOUNT:$MB_TEST_ACCOUNT_ID:$NAME" > "$W/receipt.json"
jq -e '.private and .actions_disabled and .independent_ref_readback and .create_only' "$W/receipt.json"
test "$(gh api --hostname github.com "/repos/$TARGET" --jq .private)" = true
test "$(gh api --hostname github.com "/repos/$TARGET/actions/permissions" --jq .enabled)" = false
# Independent real Git reference comparison, not solely the CLI receipt.
git -c credential.helper= -c 'credential.helper=!gh auth git-credential' ls-remote --refs "https://github.com/$MB_TEST_SOURCE.git" \
 | grep -E $'\trefs/(heads|tags)/' | sort > "$W/source.refs"
git -c credential.helper= -c 'credential.helper=!gh auth git-credential' ls-remote --refs "https://github.com/$TARGET.git" \
 | sort > "$W/target.refs"
cmp "$W/source.refs" "$W/target.refs"
if restore "NEW-GITHUB-PRIVATE:$MB_TEST_ACCOUNT:$MB_TEST_ACCOUNT_ID:$NAME" >/dev/null 2>&1;then echo 'FAIL duplicate remote repository';exit 1;fi
git -c credential.helper= -c 'credential.helper=!gh auth git-credential' ls-remote --refs "https://github.com/$TARGET.git" | sort | cmp "$W/target.refs" -
echo "PASS genuine GitHub private new repository, Actions disabled, exact heads/tags and duplicate refusal"
echo "New disposable repository retained for operator inspection: $TARGET"
