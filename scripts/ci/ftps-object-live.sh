#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
CLI="$(realpath rust/target/debug/multi-backup-native)"
W=$(mktemp -d)
P="";Q=""
CA="/usr/local/share/ca-certificates/mb-ftps-$RANDOM-$$.crt"
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 for pid in "$P" "$Q";do if [ -n "$pid" ];then kill "$pid" 2>/dev/null || true;wait "$pid" 2>/dev/null || true;fi;done
 sudo rm -f "$CA";sudo update-ca-certificates >/dev/null 2>&1 || true
 rm -rf "$W"
}
trap cleanup EXIT
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj '/CN=Multi Backup isolated FTPS CA' \
 -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' \
 -keyout "$W/ca-key.pem" -out "$W/ca.pem" >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj '/CN=localhost' \
 -keyout "$W/key.pem" -out "$W/server.csr" >/dev/null 2>&1
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'keyUsage=critical,digitalSignature,keyEncipherment' \
 'extendedKeyUsage=serverAuth' 'subjectAltName=DNS:localhost,IP:127.0.0.1' > "$W/server.ext"
openssl x509 -req -in "$W/server.csr" -CA "$W/ca.pem" -CAkey "$W/ca-key.pem" -CAcreateserial \
 -days 1 -extfile "$W/server.ext" -out "$W/cert.pem" >/dev/null 2>&1
sudo install -m 0644 "$W/ca.pem" "$CA";sudo update-ca-certificates >/dev/null
mkdir "$W/remote"
dd if=/dev/urandom of="$W/remote/source.bin" bs=1M count=3 status=none
jq -n --arg password "$(openssl rand -hex 32)" '{username:"backup",password:$password}' > "$W/credential.json"
jq '.password="wrong-password"' "$W/credential.json" > "$W/wrong.json"
jq -n --arg password "$(openssl rand -hex 32)" '{username:"writer",password:$password}' > "$W/writer.json"
python3 scripts/ci/ftps-object-fixture.py "$W" tls >/dev/null 2>&1 & P=$!
python3 scripts/ci/ftps-object-fixture.py "$W" plain >/dev/null 2>&1 & Q=$!
for i in $(seq 1 50);do test -s "$W/tls.port" && test -s "$W/plain.port" && break;sleep .1;done
TLS=$(cat "$W/tls.port");PLAIN=$(cat "$W/plain.port")
profile(){
 jq -n --arg url "ftp://127.0.0.1:$1/$2" --arg credential_file "$W/$3.json" \
 '{url:$url,mode:"explicit",credential_file:$credential_file}' > "$W/$4.json"
}
profile "$TLS" source.bin credential source
profile "$PLAIN" source.bin credential insecure
profile "$TLS" source.bin wrong bad-auth
age-keygen -o "$W/identity" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
SHA=$(sha256sum "$W/remote/source.bin"|cut -d' ' -f1);BYTES=$(stat -c %s "$W/remote/source.bin")
HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
mkdir -m 700 "$W/incoming" "$W/incoming/ftp-ftps"
cp rust/target/release/libmulti_backup_plugin_ftp_ftps.so "$W/incoming/ftp-ftps/plugin.so"
chmod 600 "$W/incoming/ftp-ftps/plugin.so"
openssl genpkey -algorithm ED25519 -out "$W/test-signer.pem"
PUB=$(openssl pkey -in "$W/test-signer.pem" -pubout -outform DER | tail -c 32 | xxd -p -c 32)
SIGNER=$(printf '%s' "$PUB" | xxd -r -p | sha256sum | cut -d' ' -f1)
DIGEST=$(sha256sum "$W/incoming/ftp-ftps/plugin.so"|cut -d' ' -f1)
ARCH=$(uname -m)
jq -n --arg arch "$ARCH" --arg digest "$DIGEST" '{id:"ftp-ftps",version:"0.1.0",abi:1,os:"linux",arch:$arch,library:"plugin.so",sha256:$digest,roles:["b-in","b-out","r-in","r-out"]}' > "$W/incoming/ftp-ftps/manifest.json"
openssl pkeyutl -sign -inkey "$W/test-signer.pem" -rawin -in "$W/incoming/ftp-ftps/manifest.json" -out "$W/incoming/ftp-ftps/manifest.sig"
rm "$W/test-signer.pem"
jq -n --arg pub "$PUB" --arg signer "$SIGNER" --arg digest "$DIGEST" '{schema:1,keys:[$pub],approved:{"ftp-ftps":{version:"0.1.0",sha256:$digest,signer:$signer,roles:["b-in","b-out","r-in","r-out"]}},revoked_signers:[],revoked_digests:[]}' > "$W/policy.json"
chmod 600 "$W/policy.json" "$W/incoming/ftp-ftps/manifest.json" "$W/incoming/ftp-ftps/manifest.sig"
source scripts/ci/signed-task-fixture.sh
mb_install_fixture ftp-ftps "$W" "$DIGEST" "$HOST"
task(){
 local role="$1" payload="$2" req
 req=$(mktemp "$W/request.XXXXXXXX")
 printf '%s' "$payload" > "$req"
 local rc=0
 "$CLI" plugins dynamic-execute --module-root "$W/modules" --policy "$W/policy.json" --module ftp-ftps --role "$role" --host "$HOST" --request "$req" --timeout-seconds 120 --json || rc=$?
 rm -f "$req"
 return "$rc"
}
backup(){
 task b-in "$(jq -n --arg profile "$W/$1.json" --argjson bytes "$BYTES" --arg sha "$2" --arg recipient "$(age-keygen -y "$W/identity")" --arg destination "$W/source.age" '{profile:$profile,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')"
}
for bad in insecure bad-auth;do
 if backup "$bad" "$SHA" >/dev/null 2>&1;then echo "FAIL $bad accepted";exit 1;fi
 test ! -e "$W/source.age"
done
if backup source "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
backup source "$SHA" > "$W/bin.json"
age -d -i "$W/identity" "$W/source.age" | cmp "$W/remote/source.bin" -
if backup source "$SHA" >/dev/null 2>&1;then echo 'FAIL duplicate B-In';exit 1;fi
cp "$W/source.age" "$W/remote/sealed.age"
profile "$TLS" sealed.age credential archive
CSHA=$(sha256sum "$W/source.age"|cut -d' ' -f1);CBYTES=$(stat -c %s "$W/source.age")
recover(){
 task r-in "$(jq -n --arg profile "$W/archive.json" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$1" --arg destination "$W/recovered.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')"
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
test ! -e "$W/recovered.age"
recover "$W/identity" > "$W/rin.json"
cmp "$W/source.age" "$W/recovered.age"
if recover "$W/identity" >/dev/null 2>&1;then echo 'FAIL duplicate R-In';exit 1;fi
echo 'PASS genuine explicit FTPS TLS control and data, B-In/R-In, plaintext FTP downgrade refused, wrong auth/hash/key and duplicate refusal'

# Explicit FTPS STOU uses a server-created unique filename, not a fixed STOR.
profile "$TLS" archive-fixture.age writer upload
profile "$PLAIN" archive-fixture.age writer plain-upload
profile "$TLS" archive-fixture.age credential forbidden-write
CONF="NEW-FTPS-UNIQUE:127.0.0.1:$TLS:/:archive-fixture.age"
upload(){
 task b-out "$(jq -n --arg profile "$W/$1.json" --arg archive "$W/source.age" --arg identity "$2" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg confirm "$3" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
PCONF="NEW-FTPS-UNIQUE:127.0.0.1:$PLAIN:/:archive-fixture.age"
if upload plain-upload "$W/identity" "$PCONF" >/dev/null 2>&1;then echo 'FAIL plaintext unique output';exit 1;fi
if upload forbidden-write "$W/identity" "$CONF" >/dev/null 2>&1;then echo 'FAIL readonly account';exit 1;fi
if upload upload "$W/wrong-key" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if upload upload "$W/identity" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
# A sentinel with the exact prefix must never change.
printf 'must not overwrite\n' > "$W/remote/archive-fixture.age"
upload upload "$W/identity" "$CONF" > "$W/bout.json"
AP=$(jq -er .remote_path "$W/bout.json")
[[ "$AP" == /archive-fixture.age* && "$AP" != /archive-fixture.age ]]
cmp "$W/source.age" "$W/remote$AP"
test "$(cat "$W/remote/archive-fixture.age")" = 'must not overwrite'
profile "$TLS" "$(basename "$AP")" credential remote-archive
task r-in "$(jq -n --arg profile "$W/remote-archive.json" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$W/identity" --arg destination "$W/remote-recovered.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')" > "$W/remote-rin.json"
cmp "$W/source.age" "$W/remote-recovered.age"
profile "$TLS" restored-fixture.bin writer restore
RCONF="NEW-FTPS-UNIQUE:127.0.0.1:$TLS:/:restored-fixture.bin"
restore(){
 task r-out "$(jq -n --arg profile "$W/restore.json" --arg archive "$W/remote-recovered.age" --arg identity "$W/identity" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "$RCONF" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
restore > "$W/rout.json"
RP=$(jq -er .remote_path "$W/rout.json")
cmp "$W/remote/source.bin" "$W/remote$RP"
restore > "$W/race1.json" & A=$!
restore > "$W/race2.json" & B=$!
wait "$A";wait "$B"
R1=$(jq -er .remote_path "$W/race1.json");R2=$(jq -er .remote_path "$W/race2.json")
test "$R1" != "$R2" && test "$R1" != "$RP" && test "$R2" != "$RP"
cmp "$W/remote/source.bin" "$W/remote$R1";cmp "$W/remote/source.bin" "$W/remote$R2"
cmp "$W/remote/source.bin" "$W/remote$RP"
echo 'PASS genuine explicit FTPS all four roles with STOU server-assigned distinct concurrent names, sentinel preserved and independent readback'


MB_TASK_ROOT="$W"; MB_TASK_ID=ftp-ftps; MB_TASK_HOST="$HOST"
source scripts/ci/signed-admin-media-fixture.sh
mb_server_start
mb_media_task b-in "$(jq -n --arg profile "$W/source.json" --argjson bytes "$BYTES" --arg sha "$SHA" --arg recipient "$(age-keygen -y "$W/identity")" --arg destination "$W/admin-source.age" '{profile:$profile,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')" > "$W/admin-bin.json"
age -d -i "$W/identity" "$W/admin-source.age" | cmp "$W/remote/source.bin" -
ACSHA=$(sha256sum "$W/admin-source.age"|cut -d' ' -f1); ACBYTES=$(stat -c %s "$W/admin-source.age")
mb_media_task b-out "$(jq -n --arg profile "$W/upload.json" --arg archive "$W/admin-source.age" --arg identity "$W/identity" --argjson bytes "$ACBYTES" --arg sha "$ACSHA" --arg confirm "$CONF" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')" > "$W/admin-bout.json"
AAP=$(jq -er .remote_path "$W/admin-bout.json")
[[ "$AAP" == /archive-fixture.age* && "$AAP" != /archive-fixture.age && "$AAP" != "$AP" ]]
cmp "$W/admin-source.age" "$W/remote$AAP"
profile "$TLS" "$(basename "$AAP")" credential admin-archive
mb_media_task r-in "$(jq -n --arg profile "$W/admin-archive.json" --argjson bytes "$ACBYTES" --arg sha "$ACSHA" --arg identity "$W/identity" --arg destination "$W/admin-recovered.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')" > "$W/admin-rin.json"
cmp "$W/admin-source.age" "$W/admin-recovered.age"
mb_media_task r-out "$(jq -n --arg profile "$W/restore.json" --arg archive "$W/admin-recovered.age" --arg identity "$W/identity" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "$RCONF" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')" > "$W/admin-rout.json"
ARP=$(jq -er .remote_path "$W/admin-rout.json")
[[ "$ARP" == /restored-fixture.bin* && "$ARP" != "$RP" && "$ARP" != "$R1" && "$ARP" != "$R2" ]]
cmp "$W/remote/source.bin" "$W/remote$ARP"
test "$(cat "$W/remote/archive-fixture.age")" = 'must not overwrite'
mb_server_stop

jq '.approved["ftp-ftps"].roles=["b-in"]' "$W/policy.json" > "$W/deny.json"
mv "$W/deny.json" "$W/policy.json"
if restore >/dev/null 2>&1;then echo 'FAIL unauthorized FTPS restore';exit 1;fi
echo 'PASS signed FTPS receipt and role denial'
