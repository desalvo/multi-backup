#!/usr/bin/env bash
# Disposable GitHub-hosted CI; no external MongoDB endpoint or real credentials.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
W=$(mktemp -d)
CID=""
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if test -n "$CID";then docker rm -f "$CID" >/dev/null 2>&1 || true;fi
 if mountpoint -q "$W/ram";then sudo umount "$W/ram";fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram" "$W/tls" "$W/db"
sudo mount -t tmpfs -o "size=48m,noswap,nodev,nosuid,noexec,uid=$(id -u),gid=$(id -g),mode=0700" tmpfs "$W/ram"
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=MB-Mongo-Lab-CA -keyout "$W/ca.key" -out "$W/tls/ca.pem" >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj /CN=localhost -keyout "$W/server.key" -out "$W/server.csr" >/dev/null 2>&1
printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\n' > "$W/ext"
openssl x509 -req -in "$W/server.csr" -CA "$W/tls/ca.pem" -CAkey "$W/ca.key" -CAcreateserial -days 1 -extfile "$W/ext" -out "$W/server.crt" >/dev/null 2>&1
cat "$W/server.key" "$W/server.crt" > "$W/tls/server.pem"
rm "$W/ca.key" "$W/server.key"
# Exact lab version; no externally accessible endpoint.
docker pull mongo:8.0.4 >/dev/null
CID=$(docker run --rm -d --user "$(id -u):$(id -g)" --env HOME=/tmp -p 127.0.0.1::27017 -v "$W/tls:/tls:ro" -v "$W/db:/data/db" --entrypoint mongod mongo:8.0.4 --dbpath /data/db --bind_ip_all --auth --tlsMode requireTLS --tlsCertificateKeyFile /tls/server.pem --tlsCAFile /tls/ca.pem --tlsAllowConnectionsWithoutCertificates)
PORT=$(docker port "$CID" 27017/tcp | sed -n 's/^127\.0\.0\.1://p')
[[ "$PORT" =~ ^[0-9]+$ ]]
shell(){
 docker exec "$CID" mongosh --norc --quiet --host localhost --tls --tlsCAFile /tls/ca.pem "$@"
}
for _ in $(seq 1 60);do if shell --eval 'db.adminCommand({ping:1}).ok' >/dev/null 2>&1;then break;fi;sleep 1;done
shell --eval 'if(db.adminCommand({ping:1}).ok!==1)quit(1)' >/dev/null
ADMIN=$(openssl rand -hex 24); READER=$(openssl rand -hex 24)
printf '%s' "$READER" > "$W/reader-password"
printf 'password: "%s"\n' "$ADMIN" > "$W/restore-config.yaml"
cat > "$W/tls/setup.js" <<EOF
const a=db.getSiblingDB("admin");
a.createUser({user:"fixture_admin",pwd:"$ADMIN",roles:["root"]});
if(!a.auth("fixture_admin","$ADMIN"))quit(1);
a.createUser({user:"fixture_reader",pwd:"$READER",roles:[{role:"read",db:"app"}]});
const app=db.getSiblingDB("app");
app.proof.insertMany([{_id:1,value:"first"},{_id:2,value:"second"}]);
app.proof.createIndex({value:1});
EOF
shell --file /tls/setup.js >/dev/null
cat > "$W/tls/reader.js" <<EOF
const a=db.getSiblingDB("admin");
if(!a.auth("fixture_reader","$READER"))quit(1);
const app=db.getSiblingDB("app");if(app.proof.countDocuments({})!==2)quit(1);
let denied=false;try{app.proof.insertOne({_id:3});}catch(e){denied=true;}if(!denied)quit(1);
EOF
shell --file /tls/reader.js >/dev/null
docker cp "$CID:/usr/bin/mongodump" "$W/mongodump"
docker cp "$CID:/usr/bin/mongorestore" "$W/mongorestore"
sudo install -m 0755 "$W/mongodump" /usr/bin/mongodump
chmod 700 "$W/mongorestore"
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_ROOT="$W"; MB_TASK_ID=mongodb; MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-media-fixture.sh
mb_sign_fixture mongodb rust/target/release/libmulti_backup_plugin_mongodb.so "$W" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
jq -n --arg ram "$W/ram" --argjson port "$PORT" --arg pw "$W/reader-password" --arg ca "$W/tls/ca.pem" '{ram_stage:$ram,host:"localhost",port:$port,database:"app",auth_database:"admin",username:"fixture_reader",password_file:$pw,ca_file:$ca,quiesced:true}' > "$W/source.json"
jq '.quiesced=false' "$W/source.json" > "$W/not-quiesced.json"
jq '.database="admin"' "$W/source.json" > "$W/admin-source.json"
printf 'bad-password' > "$W/bad-password"
jq --arg pw "$W/bad-password" '.password_file=$pw' "$W/source.json" > "$W/bad-auth.json"
backup(){
 local runner="$1" profile="$2" dest="$3"
 "$runner" b-in "$(jq -n --arg p "$profile" --arg r "$RECIPIENT" --arg d "$dest" '{profile:$p,recipient:$r,destination:$d}')"
}
for bad in not-quiesced admin-source bad-auth;do
 if backup mb_task "$W/$bad.json" "$W/forbidden.age" >/dev/null 2>&1;then echo "FAIL invalid source accepted";exit 1;fi
 test ! -e "$W/forbidden.age"
done
backup mb_task "$W/source.json" "$W/native.age" > "$W/bin.json"
BYTES=$(jq -er .bytes "$W/bin.json"); SHA=$(jq -er .sha256 "$W/bin.json")
age -d -i "$W/key" "$W/native.age" > "$W/ram/native.archive"
test "$(sha256sum "$W/ram/native.archive"|cut -d' ' -f1)" = "$SHA"
target(){
 jq -n --arg ram "$W/ram" --arg d "$1" '{ram_stage:$ram,destination:$d}' > "$2"
}
restore(){
 local runner="$1" profile="$2" archive="$3" identity="$4" bytes="$5" sha="$6" confirm="$7"
 "$runner" r-out "$(jq -n --arg p "$profile" --arg a "$archive" --arg i "$identity" --argjson b "$bytes" --arg s "$sha" --arg c "$confirm" '{profile:$p,archive:$a,identity:$i,bytes:$b,sha256:$s,confirm:$c}')"
}
target "$W/native-recovered.archive" "$W/target.json"
CONF="NEW-MONGODB-ARCHIVE:$W/native-recovered.archive"
if restore mb_task "$W/target.json" "$W/native.age" "$W/wrong-key" "$BYTES" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$BYTES" "$SHA" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$BYTES" "$SHA" "$CONF" > "$W/rout.json"
cmp "$W/ram/native.archive" "$W/native-recovered.archive"
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$BYTES" "$SHA" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
# Independent native operator restoration, isolated namespace, no --drop.
restore_native(){
 "$W/mongorestore" --config "$W/restore-config.yaml" --uri "mongodb://localhost:$PORT/?directConnection=true&tls=true&authSource=admin" --username fixture_admin --sslCAFile "$W/tls/ca.pem" --archive="$1" --nsInclude 'app.*' --nsFrom 'app.*' --nsTo "$2.*" --stopOnError >/dev/null 2>&1
}
restore_native "$W/native-recovered.archive" recovered_native
mb_server_start
backup mb_media_task "$W/source.json" "$W/admin.age" > "$W/admin-bin.json"
ABYTES=$(jq -er .bytes "$W/admin-bin.json");ASHA=$(jq -er .sha256 "$W/admin-bin.json")
target "$W/admin-recovered.archive" "$W/admin-target.json"
restore mb_media_task "$W/admin-target.json" "$W/admin.age" "$W/key" "$ABYTES" "$ASHA" "NEW-MONGODB-ARCHIVE:$W/admin-recovered.archive" > "$W/admin-rout.json"
age -d -i "$W/key" "$W/admin.age" | cmp "$W/admin-recovered.archive" -
restore_native "$W/admin-recovered.archive" recovered_admin
cat > "$W/tls/verify.js" <<EOF
const a=db.getSiblingDB("admin");if(!a.auth("fixture_admin","$ADMIN"))quit(1);
for(const n of ["app","recovered_native","recovered_admin"]){
 const c=db.getSiblingDB(n).proof;
 const docs=c.find().sort({_id:1}).toArray();
 if(docs.length!==2||docs[0]._id!==1||docs[0].value!=="first"||docs[1]._id!==2||docs[1].value!=="second")quit(1);
 if(!c.getIndexes().some(x=>x.key.value===1))quit(1);
}
EOF
shell --file /tls/verify.js >/dev/null
mb_server_stop
unset ADMIN READER
echo 'PASS native MongoDB TLS single quiesced database archive, signed B-In/R-Out and independent mongorestore data/index fidelity; live plugin database writes unqualified'
