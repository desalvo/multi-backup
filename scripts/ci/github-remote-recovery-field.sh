#!/usr/bin/env bash
# The isolated lab drives the same signed requests as the protected manual job.
set +x
set -Eeuo pipefail
umask 077
export LC_ALL=C
die(){ echo "FAIL GitHub recovery trial: $1" >&2; exit 1; }
[[ $# == 1 ]] || die 'explicit mode required'
mode=$1
case "$mode" in
 --live)
  [[ ${GITHUB_ACTIONS:-} == true && ${RUNNER_ENVIRONMENT:-} == github-hosted &&
     ${GITHUB_EVENT_NAME:-} == workflow_dispatch && ${GITHUB_ACTOR:-} == desalvo &&
     ${GITHUB_TRIGGERING_ACTOR:-} == desalvo && ${GITHUB_REPOSITORY:-} == desalvo/multi-backup &&
     ${GITHUB_REF:-} == refs/heads/feature/r423-independent-virtual-storage &&
     ${MB_EXPECTED_SHA:-} =~ ^[0-9a-f]{40}$ && ${GITHUB_SHA:-} == "$MB_EXPECTED_SHA" &&
     ${MB_CONFIRM:-} == CREATE-PRIVATE-GITHUB-RECOVERY-FIXTURE ]] || die 'approval missing'
  ;;
 --offline)
  [[ -n ${MB_GH_LAB:-} && -z ${MB_READ_TOKEN:-} && -z ${MB_WRITE_TOKEN:-} ]] || die 'isolated lab required'
  ;;
 *) die 'unknown mode';;
esac
# Keep tokens out of child environments except for the explicit gh/git calls.
read_value=${MB_READ_TOKEN:-}
write_value=${MB_WRITE_TOKEN:-}
unset MB_READ_TOKEN MB_WRITE_TOKEN GH_TOKEN GITHUB_TOKEN
if [[ $mode == --offline ]]; then
 [[ $(awk -F: 'NR>2{gsub(/ /,"",$1);print $1}' /proc/net/dev) == lo ]]
 cmp "$MB_GH_LAB/git" /usr/bin/git
 cmp "$MB_GH_LAB/gh" /usr/bin/gh
 read_value=$(<"$MB_GH_LAB/read")
 write_value=$(<"$MB_GH_LAB/write")
 target_dir="$MB_GH_LAB/target"
else
 [[ $(git rev-parse HEAD) == "$MB_EXPECTED_SHA" ]]
 target_dir=rust/target
fi
[[ ${#read_value} -ge 16 && ${#read_value} -le 16000 && ${#write_value} -ge 16 && ${#write_value} -le 16000 &&
   "$read_value" != "$write_value" && "$read_value" =~ ^[[:graph:]]+$ &&
   "$write_value" =~ ^[[:graph:]]+$ ]] || die 'distinct dedicated authorities required'
check(){ python3 -I scripts/ci/github-recovery-check.py "$@"; }
check validate "$MB_TEST_ACCOUNT" "$MB_TEST_ACCOUNT_ID" "$MB_TEST_SOURCE" "$MB_TEST_SOURCE_ID" \
 "$GITHUB_RUN_ID" "$GITHUB_RUN_ATTEMPT"
W=$(mktemp -d /tmp/mb-gh-field.XXXXXXXX)
trap 'rm -rf -- "$W"' EXIT
printf '%s' "$read_value" > "$W/read"
printf '%s' "$write_value" > "$W/write"
unset read_value write_value
CLI=$(realpath "$target_dir/debug/multi-backup-native")
MB_TASK_HOST=$(realpath "$target_dir/debug/multi-backup-plugin-host")
library="$target_dir/release/libmulti_backup_plugin_github.so"
[[ -s $library && $(stat -c %s "$library") -le 16777216 ]]
source scripts/ci/signed-task-fixture.sh
MB_TASK_ID=github
MB_TASK_ROOT="$W/signed"
mkdir -m 700 "$MB_TASK_ROOT" "$W/home"
mb_sign_fixture github "$library" "$MB_TASK_ROOT" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
recipient=$(age-keygen -y "$W/key")
profile(){
 jq -n --arg token "$W/$1" --argjson id "$MB_TEST_ACCOUNT_ID" \
  '{token_file:$token,user_id:$id}' > "$W/$1-config"
 jq -n --arg config "$W/$1-config" --arg access "$2" \
  '{provider:"github",config:$config,access:$access}' > "$W/$1-profile"
}
profile read backup-read
profile write restore-write
name="restored-field-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
target="$MB_TEST_ACCOUNT/$name"
confirmation="NEW-GITHUB-PRIVATE:$MB_TEST_ACCOUNT:$MB_TEST_ACCOUNT_ID:$name"
# No token in argv, configured remote, repository-local credential helper or output.
query(){
 local role=$1
 shift
 (
  cd "$W/home"
  export HOME="$W/home" GH_CONFIG_DIR="$W/home" GH_HOST=github.com GH_PROMPT_DISABLED=1
  export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_TERMINAL_PROMPT=0 GIT_ALLOW_PROTOCOL=https
  export GH_TOKEN
  GH_TOKEN=$(<"$W/$role")
  "$@"
 ) 2>"$W/helper-error"
}
api(){ query "$1" /usr/bin/gh api --hostname github.com --method GET "$2"; }
for grant in read write; do
 api "$grant" /user | jq -e --arg owner "$MB_TEST_ACCOUNT" --argjson id "$MB_TEST_ACCOUNT_ID" \
  '.type=="User" and .id==$id and .login==$owner' >/dev/null
done
repository(){
 api "$1" "/repos/$2" | jq -e --arg repo "$2" --argjson id "$3" --argjson uid "$MB_TEST_ACCOUNT_ID" \
  '.id==$id and .owner.id==$uid and .owner.type=="User" and .full_name==$repo and
   .private==true and .visibility=="private"' >/dev/null
}
fresh(){
 local rc=0
 query write /usr/bin/gh api --hostname github.com --method GET "/repos/$target" --include > "$W/status" || rc=$?
 [[ $rc == 1 ]] && head -n 1 "$W/status" | grep -Eq '^HTTP/[0-9.]+ 404([[:space:]]|$)' ||
  die 'new target unavailable or identity uncertain'
}
remote_refs(){
 query "$1" /usr/bin/git -c credential.helper= -c 'credential.helper=!gh auth git-credential' \
  -c http.followRedirects=false -c core.hooksPath= ls-remote --refs "https://github.com/$2.git" > "$3"
}
denied(){
 local rc=0
 mb_task "$1" "$2" > "$W/denied-out" 2> "$W/denied-error" || rc=$?
 [[ $rc == 2 && ! -s "$W/denied-out" ]] &&
  grep -Fxq "Multi Backup native archive error: $3" "$W/denied-error" || die 'unrecognized refusal'
}
worker='Dynamic plugin task failed or interrupted'
repository read "$MB_TEST_SOURCE" "$MB_TEST_SOURCE_ID"
fresh
remote_refs read "$MB_TEST_SOURCE" "$W/source.refs"
backup=$(jq -n --arg p "$W/read-profile" --arg k "$W/key" --arg r "$recipient" \
 --arg d "$W/backup" --arg repo "$MB_TEST_SOURCE" --argjson id "$MB_TEST_SOURCE_ID" \
 '{profile:$p,output:$d,identity:$k,recipient:$r,repository:$repo,repository_id:$id}')
if [[ $mode == --offline ]]; then
 denied b-in "$(jq --arg p "$W/write-profile" '.profile=$p' <<< "$backup")" "$worker"
 test ! -e "$W/backup"
fi
mb_task b-in "$backup" > "$W/backup.json"
jq -e --argjson id "$MB_TEST_SOURCE_ID" '.plugin=="github" and .direction=="b-in" and
 .repository_id==$id and .verified==true and .encrypted==true and .remote_modified==false and
 .git_members>0 and .metadata_members>=2' "$W/backup.json" >/dev/null
check archive "$W/backup" "$MB_TEST_SOURCE" > "$W/pin"
IFS=$'\t' read -r archive digest < "$W/pin"
"$CLI" plugins github-repository-restore-offline --repository "$MB_TEST_SOURCE" \
 --archive "$archive" --identity "$W/key" --destination "$W/mirror" --json > "$W/restore.json"
jq -e '.full_git_fsck==true and .remote_repository_recreated==false and .create_only_local_restore==true' \
 "$W/restore.json" >/dev/null
mirror="$W/mirror/multi-backup/repositories/$MB_TEST_SOURCE/git/${MB_TEST_SOURCE#*/}.git"
git -C "$mirror" for-each-ref --format='%(objectname)%09%(refname)' refs/heads refs/tags > "$W/mirror.refs"
check compare "$W/source.refs" "$W/mirror.refs"
restore=$(jq -n --arg p "$W/write-profile" --arg k "$W/key" --arg a "$archive" --arg hash "$digest" \
 --arg source "$MB_TEST_SOURCE" --arg target "$target" --arg confirm "$confirmation" \
 '{profile:$p,archive:$a,archive_sha256:$hash,identity:$k,source:$source,target:$target,confirm:$confirm}')
if [[ $mode == --offline ]]; then
 denied r-out "$(jq '.confirm="wrong"' <<< "$restore")" "$worker"
 denied r-out "$(jq --arg p "$W/read-profile" '.profile=$p' <<< "$restore")" "$worker"
 denied r-out "$(jq '.archive_sha256=("0"*64)' <<< "$restore")" "$worker"
 policy="$MB_TASK_ROOT/policy.json"
 cp "$policy" "$W/approved"
 jq '.revoked_digests=[.approved.github.sha256]' "$W/approved" > "$policy"
 denied r-out "$restore" 'Module or signer revoked'
 mv "$W/approved" "$policy"
fi
repository read "$MB_TEST_SOURCE" "$MB_TEST_SOURCE_ID"
fresh
mb_task r-out "$restore" > "$W/result.json"
jq -e --arg source "$MB_TEST_SOURCE" --arg target "$target" --arg hash "$digest" --argjson old "$MB_TEST_SOURCE_ID" \
 '.plugin=="github" and .direction=="r-out" and .source==$source and .target==$target and
  .archive_sha256==$hash and .repository_id!=$old and .private==true and .actions_disabled==true and
  .independent_ref_readback==true and .create_only==true and .metadata_lfs_restored==false' \
 "$W/result.json" >/dev/null
new_id=$(jq -er .repository_id "$W/result.json")
[[ $new_id =~ ^[1-9][0-9]{0,15}$ && $new_id -lt 9007199254740992 ]]
readback(){
 repository write "$target" "$new_id"
 api write "/repos/$target/actions/permissions" | jq -e '.enabled==false' >/dev/null
 remote_refs write "$target" "$W/target.refs"
 check compare "$W/source.refs" "$W/target.refs"
}
readback
# Repeat the identical successful signed request. The worker deliberately
# redacts the precise provider error. Independently recheck identity and refs.
denied r-out "$restore" "$worker"
readback
repository read "$MB_TEST_SOURCE" "$MB_TEST_SOURCE_ID"
remote_refs read "$MB_TEST_SOURCE" "$W/source-after.refs"
check compare "$W/source-after.refs" "$W/mirror.refs"
if [[ $mode == --offline ]]; then
 echo 'PASS isolated Git fixture with signed B-In and R-Out, encrypted mirror and unchanged refs'
else
 echo 'PASS isolated personal GitHub trial. Private target retained for operator review. Git history only.'
fi
