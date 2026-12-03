#!/usr/bin/env bash
set -euo pipefail
umask 077
CLI="$(realpath "${1:-rust/target/debug/multi-backup-native}")"
W=$(mktemp -d)
P=""
CA=/usr/local/share/ca-certificates/mb-https-"${GITHUB_RUN_ID:-local}"-"$$".crt
cleanup(){
 if [ -n "$P" ];then kill "$P" 2>/dev/null || true;wait "$P" 2>/dev/null || true;fi
 sudo rm -f "$CA";sudo update-ca-certificates >/dev/null 2>&1 || true
 rm -rf "$W"
}
trap cleanup EXIT
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj '/CN=Multi Backup isolated CI CA' \
 -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' \
 -keyout "$W/ca-key.pem" -out "$W/ca.pem" >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj '/CN=localhost' \
 -keyout "$W/key.pem" -out "$W/server.csr" >/dev/null 2>&1
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'keyUsage=critical,digitalSignature,keyEncipherment' \
 'extendedKeyUsage=serverAuth' 'subjectAltName=DNS:localhost,IP:127.0.0.1' > "$W/server.ext"
openssl x509 -req -in "$W/server.csr" -CA "$W/ca.pem" -CAkey "$W/ca-key.pem" -CAcreateserial \
 -days 1 -extfile "$W/server.ext" -out "$W/cert.pem" >/dev/null 2>&1
sudo install -m 0644 "$W/ca.pem" "$CA"
sudo update-ca-certificates >/dev/null
dd if=/dev/urandom of="$W/source.bin" bs=1M count=12 status=none
openssl rand -hex 32 > "$W/token"
age-keygen -o "$W/identity" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/identity")
SHA=$(sha256sum "$W/source.bin" | cut -d' ' -f1);BYTES=$(stat -c %s "$W/source.bin")
python3 scripts/ci/https-object-fixture.py "$W" &
P=$!
for i in $(seq 1 50);do test -s "$W/port" && break;sleep .1;done
URL="https://127.0.0.1:$(cat "$W/port")"
profile(){
 jq -n --arg url "$URL/$1" --arg token "$W/token" --arg etag "\"$2\"" \
 '{url:$url,token_file:$token,etag:$etag}' > "$W/$3.json"
}
profile source.bin "$SHA" source
DYNAMIC="${MB_HTTP_DYNAMIC:-0}"
if test "$DYNAMIC" = 1;then
  HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
  mkdir -m 700 "$W/modules" "$W/modules/http"
  cp rust/target/release/libmulti_backup_plugin_http.so "$W/modules/http/plugin.so"
  chmod 600 "$W/modules/http/plugin.so"
  openssl genpkey -algorithm ED25519 -out "$W/test-signer.pem"
  PUB=$(openssl pkey -in "$W/test-signer.pem" -pubout -outform DER | tail -c 32 | xxd -p -c 32)
  SIGNER=$(printf '%s' "$PUB" | xxd -r -p | sha256sum | cut -d' ' -f1)
  DIGEST=$(sha256sum "$W/modules/http/plugin.so"|cut -d' ' -f1)
  ARCH=$(uname -m)
  jq -n --arg arch "$ARCH" --arg digest "$DIGEST" '{id:"http",version:"0.1.0",abi:1,os:"linux",arch:$arch,library:"plugin.so",sha256:$digest,roles:["b-in","r-in"]}' > "$W/modules/http/manifest.json"
  openssl pkeyutl -sign -inkey "$W/test-signer.pem" -rawin -in "$W/modules/http/manifest.json" -out "$W/modules/http/manifest.sig"
  rm "$W/test-signer.pem"
  jq -n --arg pub "$PUB" --arg signer "$SIGNER" --arg digest "$DIGEST" '{schema:1,keys:[$pub],approved:{http:{version:"0.1.0",sha256:$digest,signer:$signer,roles:["b-in","r-in"]}},revoked_signers:[],revoked_digests:[]}' > "$W/policy.json"
fi
task(){
 local role="$1" payload="$2" req
 req=$(mktemp "$W/request.XXXXXXXX")
 printf '%s' "$payload" > "$req"
 local rc=0
 "$CLI" plugins dynamic-execute --module-root "$W/modules" --policy "$W/policy.json" --module http --role "$role" --host "$HOST" --request "$req" --timeout-seconds 120 --json || rc=$?
 rm -f "$req"
 return "$rc"
}
backup(){
 if test "$DYNAMIC" = 1;then
  task b-in "$(jq -n --arg profile "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg recipient "$RECIPIENT" --arg destination "$W/sealed.age" '{profile:$profile,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')";return
 fi
 "$CLI" plugins https-object-backup --config "$1" --expected-bytes "$BYTES" --expected-sha256 "$2" \
 --recipient "$RECIPIENT" --destination "$W/sealed.age" --json
}
if backup "$W/source.json" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
test ! -e "$W/sealed.age"
for bad in redirect partial encoded;do
 profile "$bad" "$SHA" "$bad"
 if backup "$W/$bad.json" "$SHA" >/dev/null 2>&1;then echo "FAIL $bad accepted";exit 1;fi
 test ! -e "$W/sealed.age"
done
profile source.bin "$(printf '%064d' 0)" badetag
if backup "$W/badetag.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong ETag';exit 1;fi
backup "$W/source.json" "$SHA" > "$W/backup-receipt.json"
age -d -i "$W/identity" "$W/sealed.age" | cmp "$W/source.bin" -
if backup "$W/source.json" "$SHA" >/dev/null 2>&1;then echo 'FAIL duplicate B-In';exit 1;fi
CSHA=$(sha256sum "$W/sealed.age" | cut -d' ' -f1);CBYTES=$(stat -c %s "$W/sealed.age")
profile sealed.age "$CSHA" archive
recover(){
 if test "$DYNAMIC" = 1;then
  task r-in "$(jq -n --arg profile "$W/archive.json" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$1" --arg destination "$W/recovered.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')";return
 fi
 "$CLI" plugins https-archive-recover --config "$W/archive.json" --expected-bytes "$CBYTES" \
 --expected-sha256 "$CSHA" --identity "$1" --destination "$W/recovered.age" --json
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
test ! -e "$W/recovered.age"
recover "$W/identity" > "$W/recover-receipt.json"
cmp "$W/sealed.age" "$W/recovered.age"
if recover "$W/identity" >/dev/null 2>&1;then echo 'FAIL duplicate recovery';exit 1;fi
age -d -i "$W/identity" "$W/recovered.age" | cmp "$W/source.bin" -
if test "$DYNAMIC" = 1;then
 if task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unauthorized write role';exit 1;fi
 echo 'PASS signed independent native HTTP plugin and unauthorized write denial'
fi
echo 'PASS authenticated HTTPS 12 MiB streaming B-In/R-In, real TLS, ETag, wrong key/hash, no redirects/partial/overwrite'
