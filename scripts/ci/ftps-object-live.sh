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
