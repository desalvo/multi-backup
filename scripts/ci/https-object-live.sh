#!/usr/bin/env bash
set -euo pipefail
umask 077
CLI="$(realpath "${1:-rust/target/debug/multi-backup-native}")"
W=$(mktemp -d)
P=""
CA=/usr/local/share/ca-certificates/mb-https-"${GITHUB_RUN_ID:-local}"-"$$".crt
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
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
# Dynamic-only acceptance; no compiled adapter path.
  HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
  mkdir -m 700 "$W/incoming" "$W/incoming/http"
  cp rust/target/release/libmulti_backup_plugin_http.so "$W/incoming/http/plugin.so"
  chmod 600 "$W/incoming/http/plugin.so"
  openssl genpkey -algorithm ED25519 -out "$W/test-signer.pem"
  PUB=$(openssl pkey -in "$W/test-signer.pem" -pubout -outform DER | tail -c 32 | xxd -p -c 32)
  SIGNER=$(printf '%s' "$PUB" | xxd -r -p | sha256sum | cut -d' ' -f1)
  DIGEST=$(sha256sum "$W/incoming/http/plugin.so"|cut -d' ' -f1)
  ARCH=$(uname -m)
  jq -n --arg arch "$ARCH" --arg digest "$DIGEST" '{id:"http",version:"0.1.0",abi:1,os:"linux",arch:$arch,library:"plugin.so",sha256:$digest,roles:["b-in","r-in"]}' > "$W/incoming/http/manifest.json"
  openssl pkeyutl -sign -inkey "$W/test-signer.pem" -rawin -in "$W/incoming/http/manifest.json" -out "$W/incoming/http/manifest.sig"
  rm "$W/test-signer.pem"
  jq -n --arg pub "$PUB" --arg signer "$SIGNER" --arg digest "$DIGEST" '{schema:1,keys:[$pub],approved:{http:{version:"0.1.0",sha256:$digest,signer:$signer,roles:["b-in","r-in"]}},revoked_signers:[],revoked_digests:[]}' > "$W/policy.json"
  chmod 600 "$W/policy.json" "$W/incoming/http/manifest.json" "$W/incoming/http/manifest.sig"
  source scripts/ci/signed-task-fixture.sh
  mb_install_fixture http "$W" "$DIGEST" "$HOST"
if "$CLI" plugins https-object-backup --json >/dev/null 2>&1;then
 echo 'FAIL obsolete direct provider entry point accepted';exit 1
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
  task b-in "$(jq -n --arg profile "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg recipient "$RECIPIENT" --arg destination "$W/sealed.age" '{profile:$profile,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')"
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
  task r-in "$(jq -n --arg profile "$W/archive.json" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$1" --arg destination "$W/recovered.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')"
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
test ! -e "$W/recovered.age"
recover "$W/identity" > "$W/recover-receipt.json"
cmp "$W/sealed.age" "$W/recovered.age"
if recover "$W/identity" >/dev/null 2>&1;then echo 'FAIL duplicate recovery';exit 1;fi
age -d -i "$W/identity" "$W/recovered.age" | cmp "$W/source.bin" -
 if task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unauthorized write role';exit 1;fi
 echo 'PASS signed independent native HTTP plugin and unauthorized write denial'
echo 'PASS authenticated HTTPS 12 MiB streaming B-In/R-In, real TLS, ETag, wrong key/hash, no redirects/partial/overwrite'

# Independently exercise both roles through the hardened admin API.
MB_TASK_ROOT="$W"; MB_TASK_ID=http; MB_TASK_HOST="$HOST"
source scripts/ci/signed-admin-media-fixture.sh
mb_server_start
mb_media_task b-in "$(jq -n --arg profile "$W/source.json" --argjson bytes "$BYTES" --arg sha "$SHA" --arg recipient "$RECIPIENT" --arg destination "$W/admin-source.age" '{profile:$profile,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')" > "$W/admin-bin.json"
age -d -i "$W/identity" "$W/admin-source.age" | cmp "$W/source.bin" -
mb_media_task r-in "$(jq -n --arg profile "$W/archive.json" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$W/identity" --arg destination "$W/admin-recovered.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')" > "$W/admin-rin.json"
cmp "$W/sealed.age" "$W/admin-recovered.age"
age -d -i "$W/identity" "$W/admin-recovered.age" | cmp "$W/source.bin" -
mb_server_stop
