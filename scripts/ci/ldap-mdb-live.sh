#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
# Re-execute in a private network namespace. The native LDAP service can
# then use loopback TCP without depending on distribution-specific UNIX
# socket path permissions. Never disable AppArmor or expose a listener.
if [[ ${1:-} != --isolated-net ]]; then
 exec unshare --net --mount --propagation private -- bash "$0" --isolated-net
fi
ip link set lo up
# Use the distribution's normal AppArmor-allowed locations. Each is
# a unique disposable private subdirectory; never disable confinement.
W=$(mktemp -d /var/lib/ldap/mb-ci.XXXXXXXX)
C=$(mktemp -d /etc/ldap/mb-ci.XXXXXXXX)
install -d -m 755 /run/slapd
R=$(mktemp -d /run/mb-ldap-ci.XXXXXXXX)
# AppArmor permits the distribution runtime paths, not arbitrary nested PID files.
# Bind only in the private mount namespace, without touching host slapd state.
mount --bind "$R" /run/slapd
P=""
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if test -n "$P";then kill "$P" 2>/dev/null||true;wait "$P" 2>/dev/null||true;fi
 if mountpoint -q "$W/ram";then umount "$W/ram";fi
 umount /run/slapd
 rm -rf "$W" "$C" "$R"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram" "$W/source"
mount -t ramfs -o nodev,nosuid,noexec ramfs "$W/ram"
chmod 700 "$W/ram"
CLI="$(realpath rust/target/debug/multi-backup-native)"
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-task-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
MB_TASK_ID=ldap
mb_sign_fixture ldap rust/target/release/libmulti_backup_plugin_ldap.so "$W" '["b-in","r-out"]'
age-keygen -o "$W/key.age-id" >/dev/null 2>&1
age-keygen -o "$W/wrong.age-id" >/dev/null 2>&1
DN=dc=example,dc=org
config(){
 cat > "$1" <<EOF
include /etc/ldap/schema/core.schema
include /etc/ldap/schema/cosine.schema
include /etc/ldap/schema/inetorgperson.schema
modulepath /usr/lib/ldap
moduleload back_mdb
pidfile /run/slapd/slapd.pid
argsfile /run/slapd/slapd.args
database mdb
maxsize 67108864
suffix "$DN"
rootdn "cn=admin,$DN"
directory $2
access to * by * read
EOF
}
config "$W/source.conf" "$W/source"
cat > "$W/source.ldif" <<EOF
dn: $DN
objectClass: top
objectClass: dcObject
objectClass: organization
dc: example
o: Multi Backup fixture

dn: ou=people,$DN
objectClass: organizationalUnit
ou: people

dn: uid=alice,ou=people,$DN
objectClass: inetOrgPerson
cn: Alice Example
sn: Example
uid: alice
mail: alice@example.invalid
userPassword: fixture-only-sensitive-value
EOF
slapadd -f "$W/source.conf" -l "$W/source.ldif"
chmod 600 "$W/source/data.mdb"
SB=$(stat -c %s "$W/source/data.mdb"); SS=$(sha256sum "$W/source/data.mdb"|cut -d' ' -f1)
jq -n --arg ram "$W/ram" --arg snapshot "$W/source/data.mdb" --argjson bytes "$SB" --arg sha "$SS" --arg suffix "$DN" '{ram_stage:$ram,snapshot:$snapshot,snapshot_bytes:$bytes,snapshot_sha256:$sha,suffix:$suffix}' > "$W/source.json"
jq '.snapshot_sha256="0000000000000000000000000000000000000000000000000000000000000000"' "$W/source.json" > "$W/wrong.json"
jq --arg root "$W" '.ram_stage=$root' "$W/source.json" > "$W/unsafe.json"
DEST="$W/restored"
jq -n --arg ram "$W/ram" --arg destination "$DEST" --arg suffix "$DN" '{ram_stage:$ram,destination:$destination,suffix:$suffix}' > "$W/restore.json"
backup(){
 local runner="${2:-mb_task}" archive="${3:-$W/snapshot.age}"
 "$runner" b-in "$(jq -n --arg profile "$1" --arg recipient "$(age-keygen -y "$W/key.age-id")" --arg destination "$archive" '{profile:$profile,recipient:$recipient,destination:$destination}')"
}
if backup "$W/unsafe.json" >/dev/null 2>&1;then echo 'FAIL unsafe staging';exit 1;fi
if backup "$W/wrong.json" >/dev/null 2>&1;then echo 'FAIL wrong MDB digest';exit 1;fi
test ! -e "$W/snapshot.age"
mkdir -m 700 "$W/diagnostics"
MB_TASK_DIAGNOSTICS="$W/diagnostics" backup "$W/source.json" > "$W/cli-bin.json" 2> "$W/diagnostic-stderr"
 # Keep the actual CLI diagnostic positive case, then use an independent
 # archive and the hardened server for the operational roundtrip.
 mb_server_start
 backup "$W/source.json" mb_server_task "$W/server-snapshot.age" > "$W/bin.json"
test "$(sha256sum "$W/source/data.mdb"|cut -d' ' -f1)" = "$SS"
if backup "$W/source.json" >/dev/null 2>&1;then echo 'FAIL overwrite backup';exit 1;fi
BYTES=$(jq -er .bytes "$W/bin.json");SHA=$(jq -er .sha256 "$W/bin.json")
restore(){
 local runner="${4:-mb_task}"
 "$runner" r-out "$(jq -n --arg profile "$W/restore.json" --arg archive "$W/server-snapshot.age" --arg identity "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg confirm "$3" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
CONF="NEW-LDAP-MDB:$DEST:$DN"
if restore "$W/wrong.age-id" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
if restore "$W/key.age-id" "$(printf '%064d' 0)" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong LDIF digest';exit 1;fi
if restore "$W/key.age-id" "$SHA" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "$DEST"
restore "$W/key.age-id" "$SHA" "$CONF" mb_server_task > "$W/rout.json"
jq -e '.age_authenticated and .native_ldif_import and .entry_count_verified and .create_only' "$W/rout.json"
if restore "$W/key.age-id" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL overwrite restore';exit 1;fi
if mb_task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unauthorized role';exit 1;fi
test -z "$(find "$W/ram" -mindepth 1 -print -quit)"
config "$C/restore.conf" "$DEST"
# Only loopback in the isolated network namespace; no external listener.
URI="ldap://127.0.0.1:1389"
# Independent configuration validation and foreground service startup.
# Log output is confined to this synthetic CI fixture, never user diagnostics.
slaptest -u -f "$C/restore.conf"
slapd -f "$C/restore.conf" -h "$URI" -d 256 > "$W/slapd.log" 2>&1 & P=$!
ready=0
for i in $(seq 1 100);do
 if ldapsearch -x -H "$URI" -b "$DN" -s base dn >/dev/null 2>&1;then ready=1;break;fi
 if ! kill -0 "$P" 2>/dev/null;then break;fi
 sleep .2
done
if test "$ready" != 1;then
 echo 'FAIL isolated slapd readiness (synthetic fixture only)'
 tail -n 40 "$W/slapd.log"
 exit 1
fi
ldapsearch -x -LLL -H "$URI" -b "$DN" '(uid=alice)' uid mail cn > "$W/readback"
grep -Fx 'uid: alice' "$W/readback"
grep -Fx 'mail: alice@example.invalid' "$W/readback"
grep -Fx 'cn: Alice Example' "$W/readback"
test "$(ldapsearch -x -LLL -H "$URI" -b "$DN" '(objectClass=*)' dn|grep -c '^dn:')" = 3
ID=$(sed -n 's/^Diagnostic session: //p' "$W/diagnostic-stderr")
test "${#ID}" = 32
"$CLI" diagnostics export --directory "$W/diagnostics" --session "$ID" --output "$W/diag.tar.gz"
python3 - "$W/diag.tar.gz" <<'PY'
import json,sys,tarfile
with tarfile.open(sys.argv[1]) as t:
    payload=t.extractfile("events.jsonl").read()
    assert any(r["origin"]=="worker" and r["provider"]=="ldap" for r in map(json.loads,payload.splitlines()))
    for forbidden in (b"fixture-only-sensitive-value",b"alice",b"data.mdb",b"example.org"):
        assert forbidden not in payload
PY
echo 'PASS signed OpenLDAP MDB offline LDIF backup and independent isolated LDAP search; not live config replication or 389 DS qualification'
