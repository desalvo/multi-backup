#!/usr/bin/env bash
# Genuine signed broker, no AFS mount, no privileged runner or live account.
set -Eeuo pipefail
umask 077
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
CLI="$ROOT/rust/target/debug/multi-backup-native"
MB_TASK_HOST="$ROOT/rust/target/debug/multi-backup-plugin-host"
W=$(mktemp -d /tmp/mb-afs-boundary.XXXXXXXX)
trap 'rm -rf -- "$W"' EXIT
MB_TASK_ROOT="$W/signed"
MB_TASK_ID=afs
mkdir -m 700 "$MB_TASK_ROOT" "$W/bin"
source scripts/ci/signed-task-fixture.sh
mb_sign_fixture afs "$ROOT/rust/target/release/libmulti_backup_plugin_afs.so" "$MB_TASK_ROOT" '["b-in","r-in"]'
for role in b-in b-out r-in r-out;do
 for op in afs-volume-dump-v1 afs-agent-dump-v1 afs-archive-recover-v1 afs-volume-restore-v1;do
  if mb_task "$role" "{\"operation\":\"$op\"}" >/dev/null 2>&1;then
   echo "FAIL incomplete AFS task admitted: $role $op";exit 1
  fi
 done
done
# Deny static aliases BEFORE any provider helper, even if PATH is poisoned.
printf '#!/bin/sh\n: > "$MB_AFS_SENTINEL"\nexit 97\n' > "$W/bin/vos"
cp "$W/bin/vos" "$W/bin/ssh"
chmod 700 "$W/bin/"*
export PATH="$W/bin:$PATH" MB_AFS_SENTINEL="$W/called"
unset MULTI_BACKUP_AFS_VOLUME_SIGNED_CONFIG MULTI_BACKUP_AFS_RESTORE_SIGNED_CONFIG
jq -n '{id:"test",cell:"example.org",volume:"sample",auth:{type:"existing_token"},execution:{type:"local"},mode:{kind:"full"}}' > "$W/job.json"
jq -n '{cell:"example.org",volume:"restored.test",server:"192.0.2.1",partition:"/vicepa",auth:{type:"existing_token"}}' > "$W/target.json"
if "$CLI" plugins afs-backup --job-json "$W/job.json" --root "$W/missing" --identity "$W/key" --label denied --json > "$W/out" 2> "$W/error";then exit 1;fi
grep -F 'Signed AFS volume provision required' "$W/error"
if "$CLI" plugins afs-restore-new --target-json "$W/target.json" --root "$W/missing" --identity "$W/key" --id "$(printf '%064d' 0)" --confirm-target example.org:192.0.2.1:/vicepa:restored.test --json > "$W/out" 2> "$W/error";then exit 1;fi
grep -F 'Signed AFS restore provision required' "$W/error"
if "$CLI" plugins afs-archive-backup --config "$W/missing" --json > "$W/out" 2> "$W/error";then exit 1;fi
grep -F 'Static AFS archive upload retired' "$W/error"
test ! -e "$W/called"
# Ordinary signature/role approval is insufficient for isolated candidate writes.
mkdir -m 700 "$W/forbidden"
if mb_sign_fixture afs "$ROOT/rust/target/release/libmulti_backup_plugin_afs.so" "$W/forbidden" '["b-in","b-out","r-in","r-out"]' > "$W/write-out" 2> "$W/write-error";then
 echo 'FAIL signed package with unadmitted AFS write roles installed';exit 1
fi
test ! -e "$W/forbidden/modules/afs"
# Explicitly approved full ABI manifest installs through real package lifecycle.
MB_TASK_ROOT="$W/isolated";mkdir -m 700 "$MB_TASK_ROOT"
mb_sign_fixture afs "$ROOT/rust/target/release/libmulti_backup_plugin_afs.so" "$MB_TASK_ROOT" '["b-in","b-out","r-in","r-out"]' '["b-in","b-out","r-in","r-out","b-out-isolated","r-out-isolated"]'
for role in b-out r-out;do
 if mb_task "$role" '{}' > "$W/out" 2> "$W/error";then echo 'FAIL incomplete candidate write';exit 1;fi
 # Explicit role approval must reach worker validation, not a catalog denial.
 if grep -E 'Incompatible module manifest|Isolated candidate write role requires separate|Explicit local isolated candidate write authority required|Dynamic module role is not approved' "$W/error";then exit 1;fi
done
# Missing one extra capability revokes package execution immediately.
cp "$MB_TASK_ROOT/policy.json" "$W/full-policy"
jq '.approved.afs.roles |= map(select(.!="r-out-isolated"))' "$W/full-policy" > "$MB_TASK_ROOT/policy.json"
if mb_task r-out '{}' > "$W/out" 2> "$W/error";then exit 1;fi
grep -F 'Isolated candidate write role requires separate explicit local approval' "$W/error"
test ! -e "$W/called"
echo 'PASS genuine signed AFS four-role candidate admission, extra-capability revocation and static denial; no live cell claim'
