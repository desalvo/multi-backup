#!/usr/bin/env bash
# Real GitHub API and genuine git --mirror/LFS; never creates remote repositories.
set -Eeuo pipefail
umask 077
test "$RUNNER_ENVIRONMENT" = github-hosted
test "$GITHUB_REPOSITORY" = desalvo/multi-backup
test -n "$GH_TOKEN"
# The fixture is a small public repo, not every ref in the actively changing development repo.
FIXTURE=octocat/Hello-World
CLI=rust/target/debug/multi-backup-native
test -x "$CLI"
for tool in git gh age age-keygen jq;do command -v "$tool" >/dev/null;done
W=$(mktemp -d /tmp/mb-github-source.XXXXXXXX)
trap 'rm -rf -- "$W"' EXIT
age-keygen -o "$W/agekey" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/agekey")
gh api "/repos/$FIXTURE" | jq -c '[.id,.owner.id,.full_name,.private,.visibility]' > "$W/remote-id"
jq -e '.==[1296269,583231,"octocat/Hello-World",false,"public"]' "$W/remote-id" >/dev/null
printf '%s' "$GH_TOKEN" > "$W/token"
unset GH_TOKEN
source scripts/ci/signed-task-fixture.sh
MB_TASK_ID=github
MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
MB_TASK_ROOT="$W/signed"
mkdir -m 700 "$MB_TASK_ROOT"
library=rust/target/release/libmulti_backup_plugin_github.so
# Verify the unmodified release binary before signing. Keep the broker's
# existing size limit and fail here with an actionable diagnostic.
if ! test -s "$library" || test "$(stat -c %s "$library")" -gt 16777216;then
 echo "FAIL missing or oversized $MB_TASK_ID release module (16 MiB limit)" >&2;exit 1
fi
mb_sign_fixture github "$library" "$MB_TASK_ROOT" '["b-in"]'
jq -n --arg token "$W/token" --arg repo "$FIXTURE" \
 '{token_file:$token,repository:$repo,repository_id:1296269,owner_id:583231}' > "$W/config"
jq -n --arg c "$W/config" '{provider:"github",access:"public-backup-read",config:$c}' > "$W/profile"
payload=$(jq -n --arg p "$W/profile" --arg k "$W/agekey" --arg r "$RECIPIENT" \
 --arg d "$W/private" --arg repo "$FIXTURE" \
 '{operation:"github-public-backup-v1",profile:$p,output:$d,identity:$k,recipient:$r,repository:$repo,repository_id:1296269}')
for invalid in '.repository_id=1' 'del(.operation)' '.repository="octocat/other"';do
 if mb_task b-in "$(jq "$invalid" <<< "$payload")" >/dev/null 2>&1;then
  echo 'FAIL public source accepted the wrong scope' >&2;exit 1
 fi
 test ! -e "$W/private"
done
mb_task b-in "$payload" > "$W/receipt.json"
jq -e '.plugin=="github" and .direction=="b-in" and .operation=="github-public-backup-v1" and
 .repository_id==1296269 and .verified and .encrypted and .remote_modified==false and
 .git_members>0 and .metadata_members>=2 and (.fingerprint_sha256|test("^[0-9a-f]{64}$"))' "$W/receipt.json"
hash=$(jq -er .fingerprint_sha256 "$W/receipt.json")
ARCHIVE="$W/private/repositories/$FIXTURE/native-snapshots/$hash.tar.gz.age"
shopt -s nullglob
metadata=("$W/private/metadata/repositories/$FIXTURE/$hash"-*-metadata.tar.gz.age)
test "${#metadata[@]}" = 1
META=${metadata[0]}
test -s "$ARCHIVE" && test -s "$META"
test -s "$ARCHIVE.sha256" && test -s "$META.sha256"
"$CLI" plugins github-repository-restore-offline \
 --repository "$FIXTURE" --archive "$ARCHIVE" \
 --identity "$W/agekey" --destination "$W/restored-new" --json > "$W/restored.json"
jq -e '.provider=="github" and .full_git_fsck and
 .create_only_local_restore and .remote_repository_recreated==false and
 .restored_members>0' "$W/restored.json"
MIRROR="$W/restored-new/multi-backup/repositories/octocat/Hello-World/git/Hello-World.git"
test -d "$MIRROR"
git -C "$MIRROR" fsck --full
git -C "$MIRROR" show-ref --verify refs/heads/master
# Decrypt metadata into a pipe; list only member NAMES to private scratch.
# grep -q directly in a pipe can issue SIGPIPE to upstream gzip/tar and
# spuriously fail an otherwise valid archive under pipefail.
age -d -i "$W/agekey" "$META" | gzip -dc | tar tf - > "$W/meta-member-list.txt"
grep -q 'repository.json' "$W/meta-member-list.txt"
grep -q 'references.txt' "$W/meta-member-list.txt"
echo 'PASS real GitHub remote mirror and separately encrypted metadata archive contents'
if "$CLI" plugins github-repository-restore-offline \
 --repository "$FIXTURE" --archive "$ARCHIVE" \
 --identity "$W/agekey" --destination "$W/restored-new" >/dev/null 2>&1;then
 echo 'FAIL GitHub offline restore overwrote an existing directory' >&2;exit 1
fi
age-keygen -o "$W/wrong" >/dev/null 2>&1
if "$CLI" plugins github-repository-restore-offline \
 --repository "$FIXTURE" --archive "$ARCHIVE" \
 --identity "$W/wrong" --destination "$W/unauthorized" >/dev/null 2>&1;then
 echo 'FAIL GitHub encrypted archive accepted unrelated age key' >&2;exit 1
fi
test ! -e "$W/unauthorized"
# Signed publication is create-only. Check reuse inside the provider separately.
if mb_task b-in "$payload" >/dev/null 2>&1;then
 echo 'FAIL signed backup replaced an existing snapshot' >&2;exit 1
fi
MB_PUBLIC_LAB="$W" MB_RECIPIENT="$RECIPIENT" cargo test --locked --offline \
 --manifest-path rust/Cargo.toml -p multi-backup-plugin-github \
 github_native::public_tests::public_reuse -- --ignored --exact > "$W/reuse.log"
grep -q 'test result: ok. 1 passed' "$W/reuse.log"
echo 'PASS actual GitHub remote API and git --mirror (LFS command executed; this public fixture does not establish nonempty LFS coverage), encrypted full Git and metadata B-In, offline new mirror fsck, age/overwrite negative tests'
echo 'NOT CERTIFIED all-account settings, organization policy/secrets, full historical Actions artifacts or create-new remote GitHub repo'
