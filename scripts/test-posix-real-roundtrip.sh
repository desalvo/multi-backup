#!/usr/bin/env bash
# Real Linux signed POSIX full/incremental and parity acceptance.
set -euo pipefail
umask 077
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
test -x "$CLI"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -m 700 "$WORK/source" "$WORK/private" "$WORK/recovery" "$WORK/runtime"
mkdir -p "$WORK/source/sub/one" "$WORK/source/unicodé"
printf 'POSIX full snapshot\n' > "$WORK/source/README.txt"
printf '\x00\xff\x01\x7f' > "$WORK/source/sub/one/binary.dat"
: > "$WORK/source/empty.dat"
printf 'UTF-8\n' > "$WORK/source/unicodé/é.txt"
dd if=/dev/urandom of="$WORK/source/sub/one/random.dat" bs=1M count=10 status=none
KEY="$WORK/private/key"
age-keygen -o "$KEY" 2>/dev/null
RECIPIENT=$(age-keygen -y "$KEY")
"$CLI" storage init --root "$WORK/store" --recipient "$RECIPIENT"
SID=$("$CLI" recovery identify --root "$WORK/store" --identity "$KEY")
MB_TASK_ID=posix;MB_TASK_ROOT="$WORK/runtime"
source scripts/ci/signed-task-fixture.sh
mb_sign_fixture posix "$(realpath rust/target/release/libmulti_backup_plugin_posix.so)" "$MB_TASK_ROOT" '["b-in","r-out"]'
profile(){
 local path="$1" access="$2" out="$3"
 jq -n --arg m "$path" --arg s "$(findmnt -rn -T "$path" -o SOURCE)" --arg t "$(findmnt -rn -T "$path" -o FSTYPE)" --argjson mi "$(findmnt -rn -T "$path" -o ID)" --arg a "$access" '{provider:"posix",mount:$m,source:$s,fs_type:$t,mount_id:$mi,access:$a,snapshot_attested:true,local_directory:true}' > "$out"
}
profile "$WORK/source" backup-read "$WORK/private/source.json"
profile "$WORK/recovery" restore-write "$WORK/private/recovery.json"
MID=$(findmnt -rn -T "$WORK/recovery" -o ID)
BASE=$(jq -n --arg p "$WORK/private/source.json" --arg r "$WORK/store" --arg k "$KEY" --arg sid "$SID" '{operation:"tree-backup-v1",profile:$p,root:$r,identity:$k,storage_id:$sid,label:"signed-posix-full",namespace:"files",top_namespace:"project"}')
mb_task b-in "$BASE" > "$WORK/full.json"
FULL=$(jq -er '.id|select(length==64)' "$WORK/full.json")
jq -e '.entries==5 and .verified and .ordinary_posix_directory' "$WORK/full.json"
"$CLI" storage verify-chain --root "$WORK/store" --identity "$KEY" --id "$FULL"
restore_req(){
 local id="$1" name="$2"
 jq -n --arg p "$WORK/private/recovery.json" --arg r "$WORK/store" --arg k "$KEY" --arg sid "$SID" --arg id "$id" --arg n "$name" --arg c "NEW-TREE:posix:$MID:$id:$name" '{operation:"tree-restore-v1",profile:$p,root:$r,identity:$k,storage_id:$sid,backup_id:$id,filename:$n,confirm:$c,publication:"atomic-rename"}'
}
FULL_REQ=$(restore_req "$FULL" restored-full)
mb_task r-out "$FULL_REQ" > "$WORK/restore-full.json"
for rel in README.txt sub/one/binary.dat sub/one/random.dat empty.dat unicodé/é.txt;do
 cmp "$WORK/source/$rel" "$WORK/recovery/restored-full/project/files/$rel"
done
test "$(stat -c %s "$WORK/recovery/restored-full/project/files/sub/one/random.dat")" = 10485760
test "$(stat -c %s "$WORK/recovery/restored-full/project/files/empty.dat")" = 0
if mb_task r-out "$FULL_REQ" >/dev/null 2>&1;then echo 'FAIL existing directory overwritten';exit 1;fi
SELECT=$(restore_req "$FULL" restored-select | jq '.selections=["project/files/sub/one/binary.dat"]')
mb_task r-out "$SELECT" >/dev/null
cmp "$WORK/source/sub/one/binary.dat" "$WORK/recovery/restored-select/project/files/sub/one/binary.dat"
test ! -e "$WORK/recovery/restored-select/project/files/README.txt"
MISSING=$(restore_req "$FULL" restored-missing | jq '.selections=["project/files/never-exists"]')
if mb_task r-out "$MISSING" >/dev/null 2>&1;then echo 'FAIL missing selection';exit 1;fi
test ! -e "$WORK/recovery/restored-missing"
printf 'POSIX incremented\n' > "$WORK/source/README.txt"
printf 'created after baseline\n' > "$WORK/source/sub/one/new.dat"
rm "$WORK/source/sub/one/binary.dat"
INC_REQ=$(jq --arg b "$FULL" '.parent_id=$b|.label="signed-posix-incremental"' <<<"$BASE")
mb_task b-in "$INC_REQ" > "$WORK/inc.json"
INC=$(jq -er '.id|select(length==64)' "$WORK/inc.json")
"$CLI" storage info --root "$WORK/store" --identity "$KEY" --id "$INC" --json > "$WORK/inc-info.json"
jq -e --arg b "$FULL" '.kind=="incremental" and .previous_increment_id==$b' "$WORK/inc-info.json"
"$CLI" storage verify-chain --root "$WORK/store" --identity "$KEY" --id "$INC" --json
mb_task r-out "$(restore_req "$INC" restored-inc)" >/dev/null
cmp "$WORK/source/README.txt" "$WORK/recovery/restored-inc/project/files/README.txt"
cmp "$WORK/source/sub/one/new.dat" "$WORK/recovery/restored-inc/project/files/sub/one/new.dat"
test ! -e "$WORK/recovery/restored-inc/project/files/sub/one/binary.dat"
if mb_task b-in "$(jq '.top_namespace="other"' <<<"$INC_REQ")" >/dev/null 2>&1;then echo 'FAIL cross-namespace incremental';exit 1;fi
BEFORE=$("$CLI" storage list --root "$WORK/store" --identity "$KEY" --json | jq length)
ln -s /etc/passwd "$WORK/source/host-file-link"
if mb_task b-in "$BASE" >/dev/null 2>&1;then echo 'FAIL symlink';exit 1;fi
rm "$WORK/source/host-file-link"
mkfifo "$WORK/source/unsafe-fifo"
if mb_task b-in "$BASE" >/dev/null 2>&1;then echo 'FAIL FIFO';exit 1;fi
rm "$WORK/source/unsafe-fifo"
test "$BEFORE" = "$("$CLI" storage list --root "$WORK/store" --identity "$KEY" --json | jq length)"
age-keygen -o "$WORK/private/wrong" 2>/dev/null
if mb_task r-out "$(restore_req "$FULL" restored-wrong | jq --arg k "$WORK/private/wrong" '.identity=$k')" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
test ! -e "$WORK/recovery/restored-wrong"
# Independently decrypt the already authenticated manifest to select a
# specific ciphertext for corruption; no plaintext source is staged.
age -d -i "$KEY" "$WORK/store/.multi-backup-v1/manifests/$FULL.json.age" > "$WORK/full-manifest.json"
FIRST=$(jq -er '.entries[]|select(.path=="project/files/sub/one/random.dat")|.chunks[0].id|select(length==64)' "$WORK/full-manifest.json")
ENC="$WORK/store/.multi-backup-v1/chunks/${FIRST:0:2}/${FIRST:2:2}/$FIRST.age"
python3 - "$ENC" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); b=bytearray(p.read_bytes())
assert len(b)>256
b[len(b)//2] ^= 0x51
p.write_bytes(b)
PY
PARITY=$(restore_req "$FULL" restored-parity)
if mb_task r-out "$PARITY" >/dev/null 2>&1;then echo 'FAIL implicit repair of corrupted chunk';exit 1;fi
test ! -e "$WORK/recovery/restored-parity"
mb_task r-out "$(jq '.repair_before_restore=true' <<<"$PARITY")" >/dev/null
cmp "$WORK/source/sub/one/random.dat" "$WORK/recovery/restored-parity/project/files/sub/one/random.dat"
"$CLI" storage verify --root "$WORK/store" --identity "$KEY" --id "$FULL"
echo "PASS signed POSIX E2E: full + incremental, 10MiB binary/zero/UTF-8, selection, explicit parity repair, blocked overwrite/symlink/FIFO/wrong key"
