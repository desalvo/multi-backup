#!/usr/bin/env bash
# Run only against pre-mounted disposable hosted CI fixtures.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
ID="$1"; RO="$2"; RW="$3"; WORK="$4"; KEY="$5"; SOURCE="$6"
case "$ID" in posix|nfs|smb|glusterfs|gpfs) ;; *) exit 2;; esac
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
MB_TASK_ID="$ID"; MB_TASK_ROOT="$WORK/signed-$ID";mkdir -m 700 "$MB_TASK_ROOT"
mb_sign_fixture "$ID" "rust/target/release/libmulti_backup_plugin_${ID//-/_}.so" "$MB_TASK_ROOT"
R="$MB_TASK_ROOT"; RECIPIENT=$(age-keygen -y "$KEY")
age-keygen -o "$R/wrong-key" >/dev/null 2>&1
SHA=$(sha256sum "$SOURCE"|cut -d' ' -f1); BYTES=$(stat -c %s "$SOURCE")
name=$(basename "$SOURCE")
profile(){ jq -n --arg p "$ID" --arg m "$1" --arg s "$(findmnt -rn --mountpoint "$1" -o SOURCE)" --arg f "$(findmnt -rn --mountpoint "$1" -o FSTYPE)" '{provider:$p,mount:$m,source:$s,fs_type:$f,snapshot_attested:true}' > "$2"; }
profile "$RO" "$R/ro.json";profile "$RW" "$R/rw.json"
jq '.source="wrong-pinned-source"' "$R/ro.json" > "$R/wrong-source.json"
jq '.provider="beegfs"' "$R/ro.json" > "$R/wrong-provider.json"
jq '.snapshot_attested=false' "$R/ro.json" > "$R/unattested.json"
import(){ mb_task b-in "$(jq -n --arg p "$1" --arg f "$2" --arg d "$R/import.age" --argjson b "$BYTES" --arg s "$SHA" --arg r "$RECIPIENT" '{profile:$p,filename:$f,destination:$d,bytes:$b,sha256:$s,recipient:$r}')"; }
for p in rw wrong-source wrong-provider unattested;do
 if import "$R/$p.json" "$name" >/dev/null 2>&1;then echo "FAIL invalid mount $p";exit 1;fi
done
if import "$R/ro.json" "../$name" >/dev/null 2>&1;then echo 'FAIL traversal';exit 1;fi
test ! -e "$R/import.age"
import "$R/ro.json" "$name"|jq -e --arg p "$ID" '.plugin==$p and .read_only and .encrypted'
age -d -i "$KEY" "$R/import.age"|cmp "$SOURCE" -
if import "$R/ro.json" "$name" >/dev/null 2>&1;then echo 'FAIL overwrite';exit 1;fi
CBYTES=$(stat -c %s "$R/import.age");CSHA=$(sha256sum "$R/import.age"|cut -d' ' -f1)
MID=$(findmnt -rn --mountpoint "$RW" -o ID)
write(){ mb_task "$1" "$(jq -n --arg p "$2" --arg f "$3" --arg a "$R/import.age" --arg i "$4" --argjson b "$5" --arg s "$6" --arg c "$7" '{profile:$p,filename:$f,archive:$a,identity:$i,bytes:$b,sha256:$s,confirm:$c}')"; }
CONF="NEW-MOUNT:$ID:$MID:archive-test.age"
if write b-out "$R/ro.json" archive-test.age "$KEY" "$CBYTES" "$CSHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL RO output';exit 1;fi
if write b-out "$R/rw.json" archive-test.age "$R/wrong-key" "$CBYTES" "$CSHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if write b-out "$R/rw.json" archive-test.age "$KEY" "$CBYTES" "$CSHA" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "$RW/archive-test.age"
write b-out "$R/rw.json" archive-test.age "$KEY" "$CBYTES" "$CSHA" "$CONF"|jq -e '.encrypted and .create_only and .readback_verified'
cmp "$R/import.age" "$RW/archive-test.age"
if write b-out "$R/rw.json" archive-test.age "$KEY" "$CBYTES" "$CSHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate output';exit 1;fi
recover(){ mb_task r-in "$(jq -n --arg p "$R/ro.json" --arg d "$R/recovered.age" --arg i "$1" --argjson b "$CBYTES" --arg s "$CSHA" '{profile:$p,filename:"archive-test.age",destination:$d,identity:$i,bytes:$b,sha256:$s}')"; }
if recover "$R/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong recovery key';exit 1;fi
recover "$KEY"|jq -e '.age_authenticated and .read_only'
cmp "$R/import.age" "$R/recovered.age"
CONF="NEW-MOUNT:$ID:$MID:restored-test.bin"
write r-out "$R/rw.json" restored-test.bin "$KEY" "$BYTES" "$SHA" "$CONF"|jq -e '.create_only and .readback_verified and (.encrypted|not)'
cmp "$SOURCE" "$RW/restored-test.bin"
if write r-out "$R/rw.json" restored-test.bin "$KEY" "$BYTES" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
echo "PASS signed $ID four bounded exact-file roles; pinned mount, byte-identical readback and negative checks"

# Repeat all four operations through the server on the same approved client,
# using fresh objects. A generic NFS/SMB service cannot attest IBM's backend.
if [[ "$ID" == gpfs ]]; then
 source scripts/ci/signed-admin-media-fixture.sh
 trap mb_server_stop EXIT
 mb_server_start
 mb_media_task b-in "$(jq -n --arg p "$R/ro.json" --arg f "$name" --arg d "$R/server.age" --argjson b "$BYTES" --arg s "$SHA" --arg r "$RECIPIENT" '{profile:$p,filename:$f,destination:$d,bytes:$b,sha256:$s,recipient:$r}')" |
   jq -e '.encrypted and .read_only'
 age -d -i "$KEY" "$R/server.age" | cmp "$SOURCE" -
 server_write(){
   mb_media_task "$1" "$(jq -n --arg p "$R/rw.json" --arg f "$2" --arg a "$3" --arg i "$KEY" --argjson b "$4" --arg s "$5" --arg c "NEW-MOUNT:gpfs:$MID:$2" '{profile:$p,filename:$f,archive:$a,identity:$i,bytes:$b,sha256:$s,confirm:$c}')"
 }
 bytes=$(stat -c %s "$R/server.age")
 hash=$(sha256sum "$R/server.age" | cut -d' ' -f1)
 server_write b-out archive-server-test.age "$R/server.age" "$bytes" "$hash" | jq -e '.encrypted and .create_only and .readback_verified'
 cmp "$R/server.age" "$RW/archive-server-test.age"
 mb_media_task r-in "$(jq -n --arg p "$R/ro.json" --arg d "$R/server-read.age" --arg i "$KEY" --argjson b "$bytes" --arg s "$hash" '{profile:$p,filename:"archive-server-test.age",destination:$d,identity:$i,bytes:$b,sha256:$s}')" |
   jq -e '.age_authenticated and .read_only'
 cmp "$R/server.age" "$R/server-read.age"
 server_write r-out restored-server-test.bin "$R/server-read.age" "$BYTES" "$SHA" | jq -e '.create_only and .readback_verified and (.encrypted|not)'
 cmp "$SOURCE" "$RW/restored-server-test.bin"
 echo "PASS hardened GPFS CES protocol compatibility only (no IBM or native GPFS claim)"
fi
