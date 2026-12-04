#!/usr/bin/env bash
# Disposable CI. ClickHouse real TLS server; forge format fixtures are
# synthetic and must NEVER be used as evidence of service-level qualification.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
KIND="${1:?provider}"
case "$KIND" in clickhouse|gitea|gitlab) ;; *) exit 2;; esac
W=$(mktemp -d)
CID=""
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if test -n "$CID";then docker rm -f "$CID" >/dev/null 2>&1 || true;fi
 if mountpoint -q "$W/ram";then sudo umount "$W/ram";fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram"
sudo mount -t tmpfs -o "size=48m,noswap,nodev,nosuid,noexec,uid=$(id -u),gid=$(id -g),mode=0700" tmpfs "$W/ram"
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_ROOT="$W"; MB_TASK_ID="$KIND"; MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-media-fixture.sh
mb_sign_fixture "$KIND" "rust/target/release/libmulti_backup_plugin_${KIND}.so" "$W" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
if [ "$KIND" = clickhouse ];then
 EXT=native;CONF_PREFIX=NEW-CLICKHOUSE-NATIVE
 mkdir -m 755 "$W/tls"
 openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=MB-ClickHouse-CA -keyout "$W/ca.key" -out "$W/ca.pem" >/dev/null 2>&1
 openssl req -new -newkey rsa:2048 -nodes -subj /CN=localhost -keyout "$W/tls/server.key" -out "$W/server.csr" >/dev/null 2>&1
 printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\n' > "$W/ext"
 openssl x509 -req -in "$W/server.csr" -CA "$W/ca.pem" -CAkey "$W/ca.key" -CAcreateserial -days 1 -extfile "$W/ext" -out "$W/tls/server.crt" >/dev/null 2>&1
 rm "$W/ca.key"
 sudo chown 101:101 "$W/tls/server.key"; chmod 644 "$W/tls/server.crt"
 cat > "$W/tls-config.xml" <<'XML'
<clickhouse>
 <https_port>8443</https_port>
 <openSSL><server>
 <certificateFile>/mb-tls/server.crt</certificateFile>
 <privateKeyFile>/mb-tls/server.key</privateKeyFile>
 <verificationMode>none</verificationMode>
 <disableProtocols>sslv2,sslv3,tlsv1,tlsv1_1</disableProtocols>
 </server></openSSL>
</clickhouse>
XML
 chmod 644 "$W/tls-config.xml"
 CID=$(docker run --rm -d -e CLICKHOUSE_SKIP_USER_SETUP=1 -p 127.0.0.1::8443 -v "$W/tls:/mb-tls:ro" -v "$W/tls-config.xml:/etc/clickhouse-server/config.d/mb-tls.xml:ro" clickhouse/clickhouse-server:25.8)
 PORT=$(docker port "$CID" 8443/tcp|sed -n 's/^127\.0\.0\.1://p')
 [[ "$PORT" =~ ^[0-9]+$ ]]
 ch(){ docker exec -i "$CID" clickhouse-client "$@"; }
 for _ in $(seq 1 60);do if ch --query 'SELECT 1' >/dev/null 2>&1;then break;fi;sleep 1;done
 ch --query 'SELECT 1' >/dev/null
 PW=$(openssl rand -hex 24); printf '%s' "$PW" > "$W/password"
 ch --multiquery <<SQL
CREATE DATABASE app;
CREATE TABLE app.proof (id UInt64, value String) ENGINE=Memory;
INSERT INTO app.proof VALUES (1,'first'),(2,'second');
CREATE USER fixture_reader IDENTIFIED WITH sha256_password BY '$PW';
GRANT SELECT ON app.proof TO fixture_reader;
SQL
 printf 'user = "fixture_reader:%s"\n' "$PW" > "$W/reader-config";unset PW
 query(){
   curl --disable --silent --show-error --fail --noproxy '*' --cacert "$W/ca.pem" --config "$W/reader-config" --data-binary "$1" "https://localhost:$PORT/?wait_end_of_query=1"
 }
 query 'SELECT * FROM app.proof FORMAT Native' > "$W/reference.$EXT"
 if query "INSERT INTO app.proof VALUES (3,'denied')" >/dev/null 2>&1;then echo 'FAIL read-only identity accepted write';exit 1;fi
 jq -n --argjson port "$PORT" --arg pw "$W/password" --arg ca "$W/ca.pem" --arg ram "$W/ram" '{host:"localhost",port:$port,database:"app",table:"proof",username:"fixture_reader",password_file:$pw,ca_file:$ca,ram_stage:$ram,quiesced:true}' > "$W/source.json"
 jq '.table="proof;DROP"' "$W/source.json" > "$W/invalid.json"
else
 # Deliberately synthetic, representative layouts only. No actual service
 # backup claim. Test structural rejection, exact digest and age handoff.
 if [ "$KIND" = gitea ];then EXT=zip;CONF_PREFIX=NEW-GITEA-ARCHIVE;else EXT=tar;CONF_PREFIX=NEW-GITLAB-ARCHIVE;fi
 python3 - "$KIND" "$W" <<'PY'
import gzip,io,sys,tarfile,zipfile
from pathlib import Path
kind=sys.argv[1]; root=Path(sys.argv[2])
if kind=="gitea":
    for name,bad in (("reference",False),("invalid",True)):
        with zipfile.ZipFile(root/(name+".zip"),"w",zipfile.ZIP_DEFLATED) as z:
            z.writestr("gitea-db.sql","CREATE TABLE proof(id int);")
            z.writestr("repos/demo/test.git/HEAD","ref: refs/heads/main\n")
            if bad:z.writestr("../escape","bad")
else:
    for name,bad in (("reference",False),("invalid",True)):
        with tarfile.open(root/(name+".tar"),"w") as t:
            for path,data in [("backup_information.yml",b"gitlab_version: fixture\n"),("db/database.sql.gz",gzip.compress(b"CREATE TABLE proof(id int);"))]:
                i=tarfile.TarInfo(path);i.size=len(data);t.addfile(i,io.BytesIO(data))
            if bad:
                i=tarfile.TarInfo("unsafe");i.type=tarfile.SYMTYPE;i.linkname="/etc/passwd";t.addfile(i)
PY
 chmod 600 "$W/reference.$EXT" "$W/invalid.$EXT"
 make_profile(){
   jq -n --arg source "$1" --arg ram "$W/ram" --argjson bytes "$(stat -c %s "$1")" --arg sha "$(sha256sum "$1"|cut -d' ' -f1)" '{source:$source,ram_stage:$ram,bytes:$bytes,sha256:$sha,quiesced:true}' > "$2"
 }
 make_profile "$W/reference.$EXT" "$W/source.json"
 make_profile "$W/invalid.$EXT" "$W/invalid.json"
fi
BYTES=$(stat -c %s "$W/reference.$EXT");SHA=$(sha256sum "$W/reference.$EXT"|cut -d' ' -f1)
backup(){
 local runner="$1" profile="$2" dest="$3" sha="$4" payload
 if [ "$KIND" = clickhouse ];then
   payload=$(jq -n --arg p "$profile" --arg r "$RECIPIENT" --arg d "$dest" --argjson b "$BYTES" --arg s "$sha" '{profile:$p,recipient:$r,destination:$d,bytes:$b,sha256:$s}')
 else
   payload=$(jq -n --arg p "$profile" --arg r "$RECIPIENT" --arg d "$dest" '{profile:$p,recipient:$r,destination:$d}')
 fi
 "$runner" b-in "$payload"
}
if backup mb_task "$W/invalid.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL invalid input';exit 1;fi
test ! -e "$W/forbidden.age"
jq '.quiesced=false' "$W/source.json" > "$W/not-quiesced.json"
if backup mb_task "$W/not-quiesced.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL unquiesced profile';exit 1;fi
if [ "$KIND" = clickhouse ];then
 if backup mb_task "$W/source.json" "$W/forbidden.age" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
else
 jq '.sha256="0000000000000000000000000000000000000000000000000000000000000000"' "$W/source.json" > "$W/wrong-digest.json"
 if backup mb_task "$W/wrong-digest.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
fi
test ! -e "$W/forbidden.age"
backup mb_task "$W/source.json" "$W/native.age" "$SHA" > "$W/bin.json"
age -d -i "$W/key" "$W/native.age" | cmp "$W/reference.$EXT" -
target(){
 jq -n --arg ram "$W/ram" --arg d "$1" '{ram_stage:$ram,destination:$d}' > "$2"
}
restore(){
 local runner="$1" profile="$2" archive="$3" key="$4" confirm="$5"
 "$runner" r-out "$(jq -n --arg p "$profile" --arg a "$archive" --arg i "$key" --argjson b "$BYTES" --arg s "$SHA" --arg c "$confirm" '{profile:$p,archive:$a,identity:$i,bytes:$b,sha256:$s,confirm:$c}')"
}
target "$W/recovered.$EXT" "$W/target.json"
CONF="$CONF_PREFIX:$W/recovered.$EXT"
if restore mb_task "$W/target.json" "$W/native.age" "$W/wrong-key" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" > "$W/rout.json"
cmp "$W/reference.$EXT" "$W/recovered.$EXT"
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
mb_server_start
backup mb_media_task "$W/source.json" "$W/admin.age" "$SHA" > "$W/admin-bin.json"
target "$W/admin-recovered.$EXT" "$W/admin-target.json"
restore mb_media_task "$W/admin-target.json" "$W/admin.age" "$W/key" "$CONF_PREFIX:$W/admin-recovered.$EXT" > "$W/admin-rout.json"
cmp "$W/reference.$EXT" "$W/admin-recovered.$EXT"
mb_server_stop
if [ "$KIND" = clickhouse ];then
 ch --multiquery <<'SQL'
CREATE TABLE app.recovered_native AS app.proof ENGINE=Memory;
CREATE TABLE app.recovered_admin AS app.proof ENGINE=Memory;
SQL
 ch --query 'INSERT INTO app.recovered_native FORMAT Native' < "$W/recovered.native"
 ch --query 'INSERT INTO app.recovered_admin FORMAT Native' < "$W/admin-recovered.native"
 for table in proof recovered_native recovered_admin;do
   test "$(ch --query "SELECT id,value FROM app.$table ORDER BY id FORMAT TSV")" = "$(printf '1\tfirst\n2\tsecond')"
 done
 echo 'PASS real ClickHouse HTTPS native single-table data export, read-only identity, exact hash and independent Native import; not full native BACKUP or automatic restore'
else
 echo "PASS synthetic $KIND archive layout, signed handoff, protected route and negative structural tests; NO genuine forge service qualification"
fi
