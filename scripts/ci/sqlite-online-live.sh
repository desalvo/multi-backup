#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
W=$(mktemp -d)
P=""
cleanup(){
 if test -n "$P";then kill "$P" 2>/dev/null||true;wait "$P" 2>/dev/null||true;fi
 if mountpoint -q "$W/ram";then umount "$W/ram";fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram"
mount -t ramfs -o nodev,nosuid,noexec ramfs "$W/ram"
chmod 700 "$W/ram"
CLI="$(realpath rust/target/debug/multi-backup-native)"
source scripts/ci/signed-task-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_ID=sqlite
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
mb_sign_fixture sqlite rust/target/release/libmulti_backup_plugin_sqlite.so "$W" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
# Keep a real WAL database open with repeated atomic transactions.
python3 - "$W" <<'PY' &
import sqlite3,sys,time,pathlib
w=pathlib.Path(sys.argv[1])
db=sqlite3.connect(w/"source.db")
db.execute("PRAGMA journal_mode=WAL")
db.execute("PRAGMA wal_autocheckpoint=0")
db.execute("CREATE TABLE a(n INTEGER PRIMARY KEY)")
db.execute("CREATE TABLE b(n INTEGER PRIMARY KEY)")
for i in range(500):
    with db:
        db.execute("INSERT INTO a VALUES (?)",(i,))
        db.execute("INSERT INTO b VALUES (?)",(i,))
    if i==19:(w/"ready").touch()
    time.sleep(.02)
time.sleep(180)
PY
P=$!
for i in $(seq 1 100);do test -e "$W/ready"&&break;sleep .1;done
test -s "$W/source.db-wal"
jq -n --arg ram "$W/ram" --arg source "$W/source.db" '{ram_stage:$ram,source:$source}' > "$W/source.json"
jq -n --arg ram "$W/ram" --arg destination "$W/restored.db" '{ram_stage:$ram,destination:$destination}' > "$W/restore.json"
jq --arg root "$W" '.ram_stage=$root' "$W/source.json" > "$W/unsafe.json"
backup(){
 mb_task b-in "$(jq -n --arg profile "$1" --arg recipient "$(age-keygen -y "$W/key")" --arg destination "$W/db.age" '{profile:$profile,recipient:$recipient,destination:$destination}')"
}
if backup "$W/unsafe.json" >/dev/null 2>&1;then echo 'FAIL unsafe disk staging';exit 1;fi
mkdir -m 700 "$W/diagnostics"
MB_TASK_DIAGNOSTICS="$W/diagnostics" backup "$W/source.json" > "$W/bin.json" 2> "$W/diag-stderr"
DIAG_ID=$(sed -n 's/^Diagnostic session: //p' "$W/diag-stderr")
test "${#DIAG_ID}" = 32
"$CLI" diagnostics export --directory "$W/diagnostics" --session "$DIAG_ID" --output "$W/diagnostic.age" --recipient "$(age-keygen -y "$W/key")"
age -d -i "$W/key" "$W/diagnostic.age" | python3 -c '
import json,sys,tarfile,io
with tarfile.open(fileobj=io.BytesIO(sys.stdin.buffer.read()),mode="r:gz") as t:
    payload=t.extractfile("events.jsonl").read()
    rows=[json.loads(line) for line in payload.splitlines()]
    assert any(r["origin"]=="worker" and r["phase"]=="integrity" and r["outcome"]=="success" and r["provider"]=="sqlite" for r in rows)
    assert b"snapshot.db" not in payload and b"source.db" not in payload and b"sha256" not in payload
'

jq -e '.online_backup and .integrity_check' "$W/bin.json"
if backup "$W/source.json" >/dev/null 2>&1;then echo 'FAIL overwrite backup';exit 1;fi
BYTES=$(jq -er .bytes "$W/bin.json");SHA=$(jq -er .sha256 "$W/bin.json")
restore(){
 mb_task r-out "$(jq -n --arg profile "$W/restore.json" --arg archive "$W/db.age" --arg identity "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg confirm "$3" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
CONF="NEW-SQLITE:$W/restored.db"
if restore "$W/wrong-key" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if restore "$W/key" "$(printf '%064d' 0)" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong hash';exit 1;fi
if restore "$W/key" "$SHA" WRONG >/dev/null 2>&1;then echo 'FAIL wrong destination';exit 1;fi
test ! -e "$W/restored.db"
restore "$W/key" "$SHA" "$CONF" > "$W/rout.json"
jq -e '.age_authenticated and .integrity_check and .create_only and .independent_readback' "$W/rout.json"
if restore "$W/key" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL overwrite restore';exit 1;fi
if mb_task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unauthorized role';exit 1;fi
python3 - "$W/restored.db" <<'PY'
import sqlite3,sys
with sqlite3.connect("file:"+sys.argv[1]+"?mode=ro",uri=True) as db:
    assert db.execute("PRAGMA integrity_check").fetchall()==[("ok",)]
    a=db.execute("SELECT n FROM a ORDER BY n").fetchall()
    b=db.execute("SELECT n FROM b ORDER BY n").fetchall()
    assert a==b and len(a)>=20 and a==[(i,) for i in range(len(a))]
PY
test "$(sha256sum "$W/restored.db"|cut -d' ' -f1)" = "$SHA"
test -z "$(find "$W/ram" -mindepth 1 -print -quit)"
echo 'PASS signed SQLite online WAL snapshot, atomic transaction consistency, integrity, encrypted recovery, private RAM staging and no overwrite'
