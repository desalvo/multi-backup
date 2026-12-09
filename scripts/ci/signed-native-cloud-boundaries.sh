#!/usr/bin/env bash
# No network or real accounts: signed broker/profile/role rejection tests.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
printf 'synthetic-not-a-live-token' > "$W/token"
for id in google-drive onedrive dropbox box;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/signed-$id";mkdir -m 700 "$MB_TASK_ROOT"
 lib="${id//-/_}"
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$lib.so" "$MB_TASK_ROOT"
 jq -n --arg p "$id" --arg k "$W/token" '{provider:$p,principal_id:"fixture",parent_id:"folder",token_file:$k}' > "$W/config"
 jq -n --arg p "$id" --arg c "$W/config" '{provider:$p,access:"archive-write",config:$c}' > "$W/profile"
 for role in b-in b-out r-in r-out;do
  if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL empty request $id $role";exit 1;fi
 done
 # Real signed alias invokes the same exact role, not an ambient rclone fallback.
 printf '%s' '{}' > "$W/request"
 digest=$(jq -er --arg id "$id" '.approved[$id].sha256' "$MB_TASK_ROOT/policy.json")
 alias_args=(--provider "$id" --module-root "$MB_TASK_ROOT/modules" --policy "$MB_TASK_ROOT/policy.json" --host "$MB_TASK_HOST" --module-digest "$digest" --signed-request "$W/request" --timeout-seconds 10 --json)
 for verb in cloud-file-import cloud-file-upload cloud-file-recover cloud-file-restore;do
  if "$CLI" plugins "$verb" "${alias_args[@]}" >/dev/null 2>&1;then echo "FAIL empty signed alias $id $verb";exit 1;fi
  if "$CLI" plugins "$verb" --provider "$id" --signed-request "$W/request" --config "$W/config" >/dev/null 2>&1;then echo "FAIL mixed static/signed alias $id $verb";exit 1;fi
 done
 jq -n --arg p "$W/profile" '{profile:$p,operation:"reserve-id",confirm:"wrong"}' > "$W/request"
 if "$CLI" plugins cloud-file-upload "${alias_args[@]}" > "$W/alias-out" 2> "$W/alias-error";then echo "FAIL reservation via transfer alias $id";exit 1;fi
 grep -F 'exact-object transfer requests' "$W/alias-error" >/dev/null
 if "$CLI" plugins cloud-file-upload --provider icloud --signed-request "$W/request" > "$W/alias-out" 2> "$W/alias-error";then echo 'FAIL unadmitted iCloud write alias';exit 1;fi
 grep -F 'iCloud signed write roles are not admitted' "$W/alias-error" >/dev/null
 printf '%s' '{}' > "$W/request"
 if "$CLI" plugins cloud-file-import --provider hdfs --signed-request "$W/request" >/dev/null 2>&1;then echo 'FAIL cross-family alias';exit 1;fi
 payload=$(jq -n --arg p "$W/profile" --arg d "$W/never.age" '{profile:$p,id:"fixture",version:"1",bytes:1,sha256:"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",recipient:"age1fixture",destination:$d}')
 if mb_task b-in "$payload" >/dev/null 2>&1;then echo "FAIL crossed role $id";exit 1;fi
 test ! -e "$W/never.age"
 for role in b-in r-in r-out;do
  if mb_task "$role" "$(jq -n --arg p "$W/profile" '{profile:$p,operation:"reserve-id",confirm:"wrong"}')" >/dev/null 2>&1;then echo "FAIL reservation role $id $role";exit 1;fi
 done
 if mb_task b-out "$(jq -n --arg p "$W/profile" '{profile:$p,operation:"wrong",confirm:"wrong"}')" >/dev/null 2>&1;then echo "FAIL unsupported operation $id";exit 1;fi
 if test "$id" != google-drive;then
  if mb_task b-out "$(jq -n --arg p "$W/profile" '{profile:$p,operation:"reserve-id",confirm:"wrong"}')" >/dev/null 2>&1;then echo "FAIL cross-provider reservation $id";exit 1;fi
 fi
done
if "$CLI" plugins google-drive-reserve-id --config "$W/config" --confirm-parent wrong --json >/dev/null 2>&1;then echo 'FAIL obsolete direct reservation';exit 1;fi
if "$CLI" plugins cloud-native-restore --config "$W/config" --json >/dev/null 2>&1;then echo 'FAIL obsolete direct restore';exit 1;fi
echo 'PASS signed native cloud negative boundaries; no live account qualification'

# The independent cloud family uses the actual signed package lifecycle.
for id in seafile pcloud;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/signed-$id";mkdir -m 700 "$MB_TASK_ROOT"
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$id.so" "$MB_TASK_ROOT"
 jq -n --arg p "$id" --arg c "$W/config" --arg k "$W/token" '{provider:$p,access:"archive-write",config:$c,token_file:$k}' > "$W/profile"
 for role in b-in b-out r-in r-out;do
  if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL empty request $id $role";exit 1;fi
 done
 payload=$(jq -n --arg p "$W/profile" --arg d "$W/never.age" '{profile:$p,name:"fixture.bin",id:"1",version:"1",bytes:1,sha256:"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",recipient:"age1fixture",destination:$d}')
 if mb_task b-in "$payload" >/dev/null 2>&1;then echo "FAIL crossed role $id";exit 1;fi
 jq '.access="backup-read"' "$W/profile" > "$W/read-profile"
 payload=$(jq --arg p "$W/read-profile" '.profile=$p' <<< "$payload")
 if test "$id" = pcloud;then
  printf '%s\n' '{"region":"evil.invalid","user_id":1,"folder_id":2,"write_privilege_attested":false}' > "$W/config"
 else
  printf '%s\n' '{"origin":"http://seafile.example.invalid","repo_id":"12345678-1234-1234-1234-123456789abc","directory":"/backup"}' > "$W/config"
 fi
 if mb_task b-in "$payload" >/dev/null 2>&1;then echo "FAIL unsafe origin $id";exit 1;fi
 test ! -e "$W/never.age"
done
echo 'PASS signed Seafile/pCloud offline boundaries; real service acceptance pending'

# Read-only iCloud package remains valid; isolated writes require extra local approval.
MB_TASK_ID=icloud; MB_TASK_ROOT="$W/signed-icloud";mkdir -m 700 "$MB_TASK_ROOT"
mb_sign_fixture icloud rust/target/release/libmulti_backup_plugin_icloud.so "$MB_TASK_ROOT" '["b-in","r-in"]'
printf '%s' '{}' > "$W/request"
digest=$(jq -er '.approved.icloud.sha256' "$MB_TASK_ROOT/policy.json")
args=(--provider icloud --module-root "$MB_TASK_ROOT/modules" --policy "$MB_TASK_ROOT/policy.json" --host "$MB_TASK_HOST" --module-digest "$digest" --signed-request "$W/request" --timeout-seconds 10 --json)
for verb in cloud-file-import cloud-file-recover;do
 if "$CLI" plugins "$verb" "${args[@]}" >/dev/null 2>&1;then echo "FAIL empty iCloud read alias";exit 1;fi
done
for verb in cloud-file-upload cloud-file-restore;do
 if "$CLI" plugins "$verb" "${args[@]}" > "$W/alias-out" 2> "$W/alias-error";then echo "FAIL unadmitted iCloud write";exit 1;fi
 grep -F 'iCloud signed write roles are not admitted' "$W/alias-error" >/dev/null
done
# Verify the actual four-role signed package is admitted only by separate
# local approval. Keep the legacy cloud aliases blocked for candidate writes.
mkdir -m 700 "$W/icloud-forbidden"
if mb_sign_fixture icloud rust/target/release/libmulti_backup_plugin_icloud.so "$W/icloud-forbidden" '["b-in","b-out","r-in","r-out"]' > "$W/out" 2> "$W/error";then exit 1;fi
MB_TASK_ROOT="$W/icloud-isolated";mkdir -m 700 "$MB_TASK_ROOT"
mb_sign_fixture icloud rust/target/release/libmulti_backup_plugin_icloud.so "$MB_TASK_ROOT" '["b-in","b-out","r-in","r-out"]' '["b-in","b-out","r-in","r-out","b-out-isolated","r-out-isolated"]'
for role in b-out r-out;do
 if mb_task "$role" '{}' > "$W/out" 2> "$W/error";then echo 'FAIL incomplete iCloud candidate';exit 1;fi
 if grep -E 'Incompatible module manifest|Isolated candidate write role requires separate|Explicit local isolated candidate write authority required|Dynamic module role is not approved' "$W/error";then exit 1;fi
done
cp "$MB_TASK_ROOT/policy.json" "$W/icloud-full-policy"
jq '.approved.icloud.roles |= map(select(.!="b-out-isolated"))' "$W/icloud-full-policy" > "$MB_TASK_ROOT/policy.json"
if mb_task b-out '{}' > "$W/out" 2> "$W/error";then exit 1;fi
grep -F 'Isolated candidate write role requires separate explicit local approval' "$W/error"
echo 'PASS four-role local iCloud candidate admission and explicit revocation; no live Apple qualification'

# Recursive Dropbox request is a separate B-In operation, never an upload or
# recovery alias. Invalid request must not connect or create destination.
MB_TASK_ID=dropbox;MB_TASK_ROOT="$W/signed-dropbox"
for role in b-out r-in r-out;do
 if mb_task "$role" '{"operation":"dropbox-tree-backup-v1"}' >/dev/null 2>&1;then echo "FAIL recursive Dropbox crossed role";exit 1;fi
done
if mb_task b-in '{"operation":"dropbox-tree-backup-v1"}' >/dev/null 2>&1;then echo 'FAIL incomplete recursive Dropbox request';exit 1;fi

# Historical archive transfer operations have independent read/write roles.
for op in dropbox-archive-upload-v1 dropbox-archive-recover-v1;do
 for role in b-in b-out r-in r-out;do
  if mb_task "$role" "$(jq -n --arg op "$op" '{operation:$op}')" >/dev/null 2>&1;then echo "FAIL incomplete Dropbox archive request";exit 1;fi
 done
done

# Historical aliases deny without signed provision before opening any archive,
# even with ambient credentials present. No real token is used.
for verb in dropbox-upload dropbox-backup dropbox-restore-pinned;do
 case "$verb" in
   dropbox-upload) old=(--archive "$W/missing.tar.gz.age" --remote-path /approved/new.tar.gz.age);;
   dropbox-backup) old=(--source "$W/missing" --remote-path /approved/new.tar.gz.age --recipient age1fixture);;
   dropbox-restore-pinned) jq -n '{id:"id:fixture",rev:"abc123",bytes:1,sha256:("a"*64),content_hash:("b"*64)}' > "$W/pin"; old=(--receipt "$W/pin" --identity "$W/missing-key" --destination "$W/never-restored");;
 esac
 if env -u MULTI_BACKUP_DROPBOX_ARCHIVE_WRITER_CONFIG -u MULTI_BACKUP_DROPBOX_ARCHIVE_RECOVERY_CONFIG MULTI_BACKUP_DROPBOX_TOKEN=synthetic-not-a-token "$CLI" plugins "$verb" "${old[@]}" > "$W/alias-out" 2> "$W/alias-error";then echo "FAIL legacy Dropbox fallback $verb";exit 1;fi
 grep -F 'Signed Dropbox archive provision required' "$W/alias-error" >/dev/null
done

# Retired exact-file aliases must deny before even opening a legacy config or
# invoking rclone. A sentinel executable detects any accidental fallback.
mkdir -m 700 "$W/no-fallback-bin"
cat > "$W/no-fallback-bin/rclone" <<'SH'
#!/bin/sh
: > "$MB_RCLONE_SENTINEL"
exit 97
SH
chmod 700 "$W/no-fallback-bin/rclone"
for id in google-drive onedrive dropbox box icloud;do
 for verb in cloud-file-import cloud-file-upload cloud-file-recover;do
  if PATH="$W/no-fallback-bin:$PATH" MB_RCLONE_SENTINEL="$W/rclone-called" "$CLI" plugins "$verb" --provider "$id" --config "$W/never-config" --expected-sha256 "$(printf '%064d' 0)" --json > "$W/alias-out" 2> "$W/alias-error";then echo "FAIL retired exact-file fallback $id $verb";exit 1;fi
  grep -F 'Static cloud exact-file execution retired' "$W/alias-error" >/dev/null
  test ! -e "$W/rclone-called"
 done
done
echo 'PASS retired static exact-file aliases for five providers'

# Historical iCloud verb family must not bypass read-only signed admission.
for verb in icloud-import icloud-upload;do
 if PATH="$W/no-fallback-bin:$PATH" MB_RCLONE_SENTINEL="$W/rclone-called" "$CLI" plugins "$verb" --config "$W/never-config" --json > "$W/alias-out" 2> "$W/alias-error";then echo "FAIL retired iCloud verb $verb";exit 1;fi
 grep -F 'Static iCloud execution retired' "$W/alias-error" >/dev/null
 test ! -e "$W/rclone-called"
done

# Historical raw explorer and portable gateway must not invoke any transport.
bash scripts/ci/test-cloud-explorer-r218.sh

# Historical plaintext payload restore is now signed-only as well.
MB_TASK_ID=dropbox;MB_TASK_ROOT="$W/signed-dropbox"
for role in b-in b-out r-in r-out;do
 if mb_task "$role" '{"operation":"dropbox-payload-restore-v1"}' >/dev/null 2>&1;then echo 'FAIL incomplete signed payload restore';exit 1;fi
done
if env -u MULTI_BACKUP_DROPBOX_PAYLOAD_RESTORE_SIGNED_CONFIG MULTI_BACKUP_DROPBOX_WRITE_TOKEN=synthetic-not-a-token "$CLI" restore dropbox --archive "$W/missing.tar.gz.age" --identity "$W/missing-key" --path /new/payload --confirm CREATE-NEW > "$W/alias-out" 2> "$W/alias-error";then echo 'FAIL ambient Dropbox restore fallback';exit 1;fi
grep -F 'Signed Dropbox payload restore provision required' "$W/alias-error" >/dev/null

# Read-only explorer metadata operation must not cross roles or use an
# existing archive-write profile. No remote account or live claim.
for id in google-drive onedrive dropbox box;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/signed-$id"
 for role in b-out r-in r-out;do
  if mb_task "$role" '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":40,"confirm":"wrong"}' >/dev/null 2>&1;then exit 1;fi
 done
 if mb_task b-in '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":41,"confirm":"wrong"}' >/dev/null 2>&1;then exit 1;fi
 if mb_task b-in '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":40,"confirm":"wrong","cursor":"https://untrusted.invalid"}' >/dev/null 2>&1;then exit 1;fi
 if mb_task b-in '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":40,"offset":1,"confirm":"wrong"}' >/dev/null 2>&1;then exit 1;fi
 if mb_task b-in '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":40,"offset":4097,"confirm":"wrong"}' >/dev/null 2>&1;then exit 1;fi
 if mb_task b-in '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":40,"offset":1,"snapshot_sha256":"bad","confirm":"wrong"}' >/dev/null 2>&1;then exit 1;fi
done
echo 'PASS signed cloud browse role, bounds and arbitrary continuation denial; no live account claim'
echo 'PASS signed native cloud snapshot pin and offset negative dispatch; no live account claim'

# iCloud uses the previously installed read-only package, never the
# separately revoked isolated-write policy. Page offsets require a pin.
MB_TASK_ID=icloud;MB_TASK_ROOT="$W/signed-icloud"
for role in b-out r-in r-out;do
 if mb_task "$role" '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":40,"confirm":"wrong"}' >/dev/null 2>&1;then exit 1;fi
done
if mb_task b-in '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":40,"offset":1,"confirm":"wrong"}' >/dev/null 2>&1;then exit 1;fi
if mb_task b-in '{"operation":"cloud-folder-browse-v1","profile":"/missing","limit":41,"confirm":"wrong"}' >/dev/null 2>&1;then exit 1;fi
echo 'PASS signed iCloud bounded browse and snapshot-pin denial; no live Apple claim'


# No ordinary B-In or pinned service approval can expose plaintext. With the
# explicit extra capability, malformed requests still fail inside the worker.
for id in google-drive onedrive dropbox box icloud;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/signed-$id"
 payload='{"operation":"cloud-file-ram-read-v1"}'
 if mb_task b-in "$payload" > "$W/out" 2> "$W/error";then exit 1;fi
 grep -F 'Explicit local cloud RAM-read authority required' "$W/error"
 cp "$MB_TASK_ROOT/policy.json" "$W/ram-original"
 jq --arg id "$id" '.approved[$id].roles += ["b-in-ram-read"]' "$W/ram-original" > "$MB_TASK_ROOT/policy.json"
 if mb_task b-in "$payload" > "$W/out" 2> "$W/error";then exit 1;fi
 if grep -F 'Explicit local cloud RAM-read authority required' "$W/error";then exit 1;fi
 if mb_task r-in "$payload" > "$W/out" 2> "$W/error";then exit 1;fi
 grep -F 'Explicit local cloud RAM-read authority required' "$W/error"
 cp "$W/ram-original" "$MB_TASK_ROOT/policy.json"
 if mb_task b-in "$payload" > "$W/out" 2> "$W/error";then exit 1;fi
 grep -F 'Explicit local cloud RAM-read authority required' "$W/error"
done
echo 'PASS five signed RAM-read capability and malformed request denial; no positive provider or mount claim'


# Signed range operation must not inherit ordinary B-In or service authority.
# Invalid size/offset/hash or arbitrary URL must fail before remote access.
for id in google-drive onedrive dropbox box icloud;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/signed-$id"
 payload='{"operation":"cloud-file-ram-range-v1"}'
 if mb_task b-in "$payload" > "$W/out" 2> "$W/error";then exit 1;fi
 if test "$id" = icloud;then
  grep -F 'Native range provider not admitted' "$W/error"
 else
  grep -F 'Explicit local cloud RAM-read authority required' "$W/error"
 fi
 cp "$MB_TASK_ROOT/policy.json" "$W/range-original"
 jq --arg id "$id" '.approved[$id].roles += ["b-in-ram-read"]' "$W/range-original" > "$MB_TASK_ROOT/policy.json"
 if mb_task b-in "$payload" > "$W/out" 2> "$W/error";then exit 1;fi
 if test "$id" = icloud;then
  grep -F 'Native range provider not admitted' "$W/error"
 else
  if grep -F 'Explicit local cloud RAM-read authority required' "$W/error";then exit 1;fi
  for role in b-out r-in r-out;do
   if mb_task "$role" "$payload" > "$W/out" 2> "$W/error";then exit 1;fi
   grep -F 'Explicit local cloud RAM-read authority required' "$W/error"
  done
  for offset in 100 101;do
   invalid=$(jq -n --arg p "$W/missing" --arg d "$W/never-range" --argjson o "$offset" \
     '{operation:"cloud-file-ram-range-v1",profile:$p,id:"123",version:"1",object_bytes:100,offset:$o,bytes:1,sha256:("a"*64),destination:$d,confirm:"wrong"}')
   if mb_task b-in "$invalid" > "$W/out" 2> "$W/error";then exit 1;fi
   test ! -e "$W/never-range"
  done
 fi
 cp "$W/range-original" "$MB_TASK_ROOT/policy.json"
done
echo 'PASS signed native range authority, unsupported provider and bounds denial; no positive provider claim'
