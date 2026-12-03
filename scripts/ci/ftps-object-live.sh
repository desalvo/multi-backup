#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
CLI="$(realpath rust/target/debug/multi-backup-native)"
W=$(mktemp -d)
P="";Q=""
CA="/usr/local/share/ca-certificates/mb-ftps-$RANDOM-$$.crt"
cleanup(){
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
backup(){
 "$CLI" plugins ftps-object-backup --config "$W/$1.json" --expected-bytes "$BYTES" \
 --expected-sha256 "$2" --recipient "$(age-keygen -y "$W/identity")" --destination "$W/source.age" --json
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
 "$CLI" plugins ftps-archive-recover --config "$W/archive.json" --expected-bytes "$CBYTES" \
 --expected-sha256 "$CSHA" --identity "$1" --destination "$W/recovered.age" --json
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
test ! -e "$W/recovered.age"
recover "$W/identity" > "$W/rin.json"
cmp "$W/source.age" "$W/recovered.age"
if recover "$W/identity" >/dev/null 2>&1;then echo 'FAIL duplicate R-In';exit 1;fi
echo 'PASS genuine explicit FTPS TLS control and data, B-In/R-In, plaintext FTP downgrade refused, wrong auth/hash/key and duplicate refusal'

# Explicit FTPS STOU uses a server-created unique filename, not a fixed STOR.
profile "$TLS" archive-fixture.age writer upload
profile "$TLS" archive-fixture.age credential forbidden-write
CONF="NEW-FTPS-UNIQUE:127.0.0.1:$TLS:/:archive-fixture.age"
upload(){
 "$CLI" plugins ftps-archive-upload --config "$W/$1.json" --archive "$W/source.age" --identity "$2" \
 --expected-bytes "$CBYTES" --expected-sha256 "$CSHA" --confirm-target "$3" --json
}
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
"$CLI" plugins ftps-archive-recover --config "$W/remote-archive.json" --expected-bytes "$CBYTES" \
 --expected-sha256 "$CSHA" --identity "$W/identity" --destination "$W/remote-recovered.age" --json > "$W/remote-rin.json"
cmp "$W/source.age" "$W/remote-recovered.age"
profile "$TLS" restored-fixture.bin writer restore
RCONF="NEW-FTPS-UNIQUE:127.0.0.1:$TLS:/:restored-fixture.bin"
restore(){
 "$CLI" plugins ftps-object-restore --config "$W/restore.json" --archive "$W/remote-recovered.age" \
 --identity "$W/identity" --expected-bytes "$BYTES" --expected-sha256 "$SHA" --confirm-target "$RCONF" --json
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
