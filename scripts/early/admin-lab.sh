#!/usr/bin/env bash
# Run only on a fresh hosted machine without signing or release credentials.
set -Eeuo pipefail
umask 077
[[ "$RUNNER_ENVIRONMENT" == github-hosted && "$GITHUB_ACTIONS" == true ]]
work=$(mktemp -d)
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-media-fixture.sh
trap 'mb_server_stop; rm -rf "$work"' EXIT
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
# The profile is authoritative for membership. Reject any discrepancy with
# the roles reconciled from both independently built workflow matrices.
jq -er '.providers | to_entries[] | select(.value.lab_only|length>0) | [.key,(.value.lab_qualified|tojson),(.value.lab_only|join(" "))]|@tsv' "$1" > "$work/roles"
stage=$(dirname "$(dirname "$3")")
: > "$stage/role-success"
total=0
local_only=0
offline=0
offline_recovery(){
 local base="$MB_TASK_ROOT/offline" path source store key dest snap json
 if [[ $id == fc ]]; then
   path=fc/0x2000000000000002/lun_7.raw
 else
   path=$(python3 -I -c 'import runpy,sys; print(runpy.run_path("scripts/ci/lab-generations.py")["MEDIA"][sys.argv[1]])' "$id")
 fi
 source="$base/source"; store="$base/store"; key="$base/identity"; dest="$base/restored"
 mkdir -p "$source/$(dirname "${path#*/}")"
 head -c 65536 /dev/urandom > "$source/${path#*/}"
 age-keygen -o "$key" >/dev/null 2>&1
 "$CLI" storage init --root "$store" --recipient "$(age-keygen -y "$key")" --chunk-mib 1 >/dev/null
 jq -n --arg ns "${path%%/*}" --arg src "$source" '[{namespace:$ns,directory:$src}]' > "$base/spec"
 snap=$("$CLI" storage backup --root "$store" --identity "$key" --label "$id" --sources-json "$base/spec" --mode full | jq -er .id)
 local prefix=NEW-VIRTUAL-RECOVERY
 if [[ $id == fc ]]; then prefix=NEW-BLOCK-IMAGE; fi
 json=$(jq -n --arg r "$store" --arg k "$key" --arg s "$snap" --arg d "$dest" --arg c "$prefix:$id:$dest" '{root:$r,identity:$k,id:$s,destination:$d,confirm:$c}')
 if [[ $id == fc ]]; then
   mb_media_task r-out "$json" | jq -e '.verified and .create_only and .offline_image_only and (.block_device_written==false)'
 else
   mb_media_task r-out "$json" | jq -e '.verified and .create_only and .offline_only and (.guest_boot_certified==false)'
 fi
 cmp "$source/${path#*/}" "$dest/$path"
 if mb_task r-out "$json" >/dev/null 2>&1; then echo "Unexpected second restore" >&2; exit 1; fi
 cmp "$source/${path#*/}" "$dest/$path"
 echo "$id r-out offline-media" >> "$stage/role-success"
 offline=$((offline+1))
}
while IFS=$'\t' read -r id roles pending; do
 [[ "$id" =~ ^[a-z0-9-]+$ ]]
 MB_TASK_ID=$id
 MB_TASK_ROOT="$work/$id"
 mkdir "$MB_TASK_ROOT"
 # AFS/iCloud manifests require local isolated capabilities to install.
 # The service must still reject all four writes before invoking any worker.
 approval=$roles
 if [[ "$id" =~ ^(afs|icloud)$ ]]; then
   approval=$(jq -ce 'if index("b-out") and index("r-out") then . + ["b-out-isolated","r-out-isolated"] else error("Missing isolated roles") end' <<< "$roles")
 fi
 mb_sign_fixture "$id" "$2/$id.so" "$MB_TASK_ROOT" "$roles" "$approval"
 mb_server_start
 for role in $pending; do
   req="$MB_SERVER_DIR/request.json"
   printf '{}\n' > "$req"
   jq -n --arg p "$id" --arg r "$role" --arg d "$MB_SERVER_DIGEST" --arg q "$req" --arg h "$(sha256sum "$req"|cut -d' ' -f1)"     '{schema:1,tasks:{proof:{plugin:$p,role:$r,digest:$d,request:$q,request_sha256:$h,timeout_seconds:30}}}' > "$MB_SERVER_DIR/tasks.json"
   mb_server_expect 200 -H "@$MB_SERVER_DIR/auth-headers" "$MB_SERVER_ENDPOINT"
   rev=$(jq -er --arg p "$id" --arg r "$role" '.tasks[0]|select(.plugin==$p and .role==$r)|.revision' "$MB_SERVER_DIR/response")
   jq -n --arg c "RUN:proof:$rev" '{confirm:$c}' > "$MB_SERVER_DIR/proof"
   url="$MB_SERVER_ENDPOINT/proof/run"
   mb_server_expect 403 -H "@$MB_SERVER_DIR/csrf-headers" --data-binary "@$MB_SERVER_DIR/proof" "$url"
   mb_server_expect 422 -H "@$MB_SERVER_DIR/approved-headers" --data '{"confirm":"wrong"}' "$url"
   status=422
   if [[ "$id" =~ ^(afs|icloud)$ && "$role" == *-out ]]; then
     status=403
     local_only=$((local_only+1))
   fi
   # Only an inert malformed request, never a provider write.
   mb_server_expect "$status" -H "@$MB_SERVER_DIR/approved-headers" --data-binary "@$MB_SERVER_DIR/proof" "$url"
   printf '%s %s %s %s\n' "$id" "$role" "$MB_SERVER_DIGEST" "$status" >> "$work/results"
   total=$((total+1))
 done
 case "$id" in ovirt|pbs|proxmox|fc) offline_recovery;; esac
 mb_server_stop
done < "$work/roles"
[[ $total == 118 && $offline == 4 && $local_only == 4 && $(wc -l < "$work/roles") == 35 ]]
install -m 600 "$work/results" "$3"
python3 -I scripts/early/role-proofs.py "$stage" "$work"
