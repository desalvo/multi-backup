#!/usr/bin/env bash
set -euo pipefail
umask 077
W=$(mktemp -d)
CLI="$(realpath rust/target/debug/multi-backup-native)"
NAME="mb-azurite-${GITHUB_RUN_ID:-local}-$$"
CA="/usr/local/share/ca-certificates/$NAME.crt"
cleanup(){
 docker rm -f "$NAME" >/dev/null 2>&1 || true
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
sudo install -m 0644 "$W/ca.pem" "$CA";sudo update-ca-certificates >/dev/null
openssl rand -base64 64 | tr -d '\n' > "$W/account-key"
# Use generated disposable credentials; no production account or publicly known default key.
docker run -d --name "$NAME" -p 127.0.0.1::10000 \
 --user "$(id -u):$(id -g)" -v "$W:/workspace" \
 -e "AZURITE_ACCOUNTS=mbtestaccount:$(cat "$W/account-key")" \
 mcr.microsoft.com/azure-storage/azurite:3.35.0 azurite-blob \
 --blobHost 0.0.0.0 --location /workspace/azurite --cert /workspace/cert.pem --key /workspace/key.pem \
 --disableTelemetry --disableProductStyleUrl >/dev/null
PORT=$(docker port "$NAME" 10000/tcp | sed 's/.*://')
ORIGIN="https://127.0.0.1:$PORT"
for i in $(seq 1 60);do
 if curl --silent --output /dev/null --cacert "$W/ca.pem" "$ORIGIN/";then break;fi;sleep 1
done
dd if=/dev/urandom of="$W/source.bin" bs=1M count=2 status=none
python3 scripts/ci/azure-object-setup.py "$W" "$ORIGIN"
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
SHA=$(sha256sum "$W/source.bin" | cut -d' ' -f1);BYTES=$(stat -c %s "$W/source.bin")
ETAG=$(cat "$W/source-etag")
backup(){
 "$CLI" plugins native-object-backup --config "$W/source.json" --object data.bin --version "$1" \
 --expected-bytes "$BYTES" --expected-sha256 "$2" --recipient "$(age-keygen -y "$W/key")" --destination "$W/source.age" --json
}
if backup '"wrong"' "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong ETag';exit 1;fi
if backup "$ETAG" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong source SHA';exit 1;fi
test ! -e "$W/source.age"
backup "$ETAG" "$SHA" > "$W/bin.json"
age -d -i "$W/key" "$W/source.age" | cmp "$W/source.bin" -
CSHA=$(sha256sum "$W/source.age" | cut -d' ' -f1);CBYTES=$(stat -c %s "$W/source.age")
upload(){
 "$CLI" plugins native-object-upload --config "$W/archive.json" --object archive/fixture.age \
 --archive "$W/source.age" --identity "$1" --expected-bytes "$CBYTES" --expected-sha256 "$CSHA" \
 --confirm-target NEW-OBJECT:azure-blob:mbtestaccount:archive:archive/fixture.age --json
}
if upload "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong archive key';exit 1;fi
upload "$W/key" > "$W/bout.json"
AV=$(jq -er .version "$W/bout.json")
if upload "$W/key" >/dev/null 2>&1;then echo 'FAIL duplicate B-Out';exit 1;fi
recover(){
 "$CLI" plugins native-object-recover --config "$W/archive.json" --object archive/fixture.age \
 --version "$AV" --expected-bytes "$CBYTES" --expected-sha256 "$CSHA" --identity "$1" --destination "$W/recovered.age" --json
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong R-In key';exit 1;fi
test ! -e "$W/recovered.age"
recover "$W/key" > "$W/rin.json"
cmp "$W/source.age" "$W/recovered.age"
restore(){
 "$CLI" plugins native-object-restore --config "$W/recovery.json" --object "$1" --archive "$W/recovered.age" \
 --identity "$W/key" --expected-bytes "$BYTES" --expected-sha256 "$SHA" \
 --confirm-target "NEW-OBJECT:azure-blob:mbtestaccount:recovery:$1" --json
}
restore restored/data.bin > "$W/rout.json"
if restore restored/data.bin >/dev/null 2>&1;then echo 'FAIL duplicate R-Out';exit 1;fi
# Two concurrent create attempts; exactly one may succeed.
set +e
restore restored/race.bin > "$W/race1.json" 2>/dev/null & A=$!
restore restored/race.bin > "$W/race2.json" 2>/dev/null & B=$!
wait "$A";RA=$?;wait "$B";RB=$?
set -e
test "$(( (RA == 0) + (RB == 0) ))" = 1
# Independent official SDK content readback, not just receipt.
python3 - "$W" "$ORIGIN" <<'PY'
import sys
from pathlib import Path
from azure.storage.blob import BlobServiceClient
w=Path(sys.argv[1]);svc=BlobServiceClient(account_url=sys.argv[2]+"/mbtestaccount",credential=(w/"account-key").read_text(),api_version="2021-12-02",connection_verify=str(w/"ca.pem"))
assert svc.get_blob_client("archive","archive/fixture.age").download_blob().readall()==(w/"source.age").read_bytes()
for name in ("restored/data.bin","restored/race.bin"):
 assert svc.get_blob_client("recovery",name).download_blob().readall()==(w/"source.bin").read_bytes()
PY
echo 'PASS genuine Azurite HTTPS implementation all four roles, independent Azure SDK readback and concurrent no-overwrite; emulator not Azure cloud'
