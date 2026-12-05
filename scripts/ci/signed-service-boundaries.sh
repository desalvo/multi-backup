#!/usr/bin/env bash
# No real infrastructure or tokens. Validate broker role and request boundaries.
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
for id in github kubernetes anti-ransomware-vault icloud hdfs afs;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/signed-$id";mkdir -m 700 "$MB_TASK_ROOT"
 roles='["b-in","r-out"]'
 if test "$id" = anti-ransomware-vault;then roles='["b-out","r-in"]';fi
 if test "$id" = icloud || test "$id" = hdfs || test "$id" = afs;then roles='["b-in","r-in"]';fi
 lib="${id//-/_}"
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$lib.so" "$MB_TASK_ROOT" "$roles"
 for role in b-in b-out r-in r-out;do
  if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL empty request $id $role";exit 1;fi
 done
done
echo 'PASS signed service boundaries; actual provider acceptance remains pending'

MB_TASK_ID=hdfs;MB_TASK_ROOT="$W/signed-hdfs"
# HDFS negative inputs must fail before invoking KDC or NameNode.
jq -n --arg p "$W/cache" --arg s "$W/ram" '{provider:"hdfs",access:"backup-read",namenode:"nn.example.invalid",port:8020,realm:"EXAMPLE.INVALID",kdc:"kdc.example.invalid",principal:"backup@EXAMPLE.INVALID",cache:$p,cache_sha256:"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",ram_stage:$s}' > "$W/hdfs-profile"
printf 'synthetic-not-a-ticket' > "$W/cache"
payload=$(jq -n --arg p "$W/hdfs-profile" --arg d "$W/never.age" '{profile:$p,remote:"hdfs:backup/file",bytes:1,sha256:"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",destination:$d,recipient:"age1fixture"}')
if mb_task b-in "$payload" >/dev/null 2>&1;then echo 'FAIL HDFS invalid credential cache accepted';exit 1;fi
test ! -e "$W/never.age"

MB_TASK_ID=afs;MB_TASK_ROOT="$W/signed-afs"
mkdir -m 700 "$W/fake-volume"
jq -n --arg m "$W/fake-volume" --argjson u "$(id -u)" '{provider:"afs",access:"backup-read",cell:"example.invalid",volume:"backup",volume_id:123,mount:$m,afs_id:123,worker_uid:$u,identity_isolated_attested:true,protected_transport_attested:true,snapshot_attested:true}' > "$W/afs-profile"
payload=$(jq -n --arg p "$W/afs-profile" --arg d "$W/never.age" '{profile:$p,filename:"file.bin",vnode:4,unique:5,bytes:1,sha256:"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",destination:$d,recipient:"age1fixture"}')
if mb_task b-in "$payload" >/dev/null 2>&1;then echo 'FAIL ordinary directory accepted as AFS';exit 1;fi
test ! -e "$W/never.age"
