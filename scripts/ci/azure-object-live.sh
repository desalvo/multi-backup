#!/usr/bin/env bash
set -euo pipefail
umask 077
W=$(mktemp -d)
CLI="$(realpath rust/target/debug/multi-backup-native)"
NAME="mb-azurite-${GITHUB_RUN_ID:-local}-$$"
CA="/usr/local/share/ca-certificates/$NAME.crt"
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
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
source scripts/ci/signed-task-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_ID=azure-blob
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
mb_sign_fixture azure-blob rust/target/release/libmulti_backup_plugin_azure_blob.so "$W"
backup(){
 mb_task b-in "$(jq -n --arg profile "$W/source.json" --arg version "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg recipient "$(age-keygen -y "$W/key")" --arg destination "$W/source.age" '{profile:$profile,object:"data.bin",version:$version,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')"
}
if backup '"wrong"' "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong ETag';exit 1;fi
if backup "$ETAG" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong source SHA';exit 1;fi
test ! -e "$W/source.age"
backup "$ETAG" "$SHA" > "$W/bin.json"
age -d -i "$W/key" "$W/source.age" | cmp "$W/source.bin" -
CSHA=$(sha256sum "$W/source.age" | cut -d' ' -f1);CBYTES=$(stat -c %s "$W/source.age")
upload(){
 mb_task b-out "$(jq -n --arg profile "$W/archive.json" --arg archive "$W/source.age" --arg identity "$1" --argjson bytes "$CBYTES" --arg sha "$CSHA" '{profile:$profile,object:"archive/fixture.age",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:"NEW-OBJECT:azure-blob:mbtestaccount:archive:archive/fixture.age"}')"
}
if upload "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong archive key';exit 1;fi
upload "$W/key" > "$W/bout.json"
AV=$(jq -er .version "$W/bout.json")
if upload "$W/key" >/dev/null 2>&1;then echo 'FAIL duplicate B-Out';exit 1;fi
recover(){
 mb_task r-in "$(jq -n --arg profile "$W/archive.json" --arg version "$AV" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$1" --arg destination "$W/recovered.age" '{profile:$profile,object:"archive/fixture.age",version:$version,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')"
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong R-In key';exit 1;fi
test ! -e "$W/recovered.age"
recover "$W/key" > "$W/rin.json"
cmp "$W/source.age" "$W/recovered.age"
restore(){
 mb_task r-out "$(jq -n --arg profile "$W/recovery.json" --arg object "$1" --arg archive "$W/recovered.age" --arg identity "$W/key" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "NEW-OBJECT:azure-blob:mbtestaccount:recovery:$1" '{profile:$profile,object:$object,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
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

# Repeat all four roles via the protected admin API, with new object names.
source scripts/ci/signed-admin-media-fixture.sh
mb_server_start
mb_media_task b-in "$(jq -n --arg profile "$W/source.json" --arg version "$ETAG" --argjson bytes "$BYTES" --arg sha "$SHA" --arg recipient "$(age-keygen -y "$W/key")" --arg destination "$W/admin-source.age" '{profile:$profile,object:"data.bin",version:$version,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')" > "$W/admin-bin.json"
age -d -i "$W/key" "$W/admin-source.age" | cmp "$W/source.bin" -
ACSHA=$(sha256sum "$W/admin-source.age"|cut -d' ' -f1); ACBYTES=$(stat -c %s "$W/admin-source.age")
mb_media_task b-out "$(jq -n --arg profile "$W/archive.json" --arg archive "$W/admin-source.age" --arg identity "$W/key" --argjson bytes "$ACBYTES" --arg sha "$ACSHA" '{profile:$profile,object:"archive/admin.age",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:"NEW-OBJECT:azure-blob:mbtestaccount:archive:archive/admin.age"}')" > "$W/admin-bout.json"
AAV=$(jq -er .version "$W/admin-bout.json")
mb_media_task r-in "$(jq -n --arg profile "$W/archive.json" --arg version "$AAV" --argjson bytes "$ACBYTES" --arg sha "$ACSHA" --arg identity "$W/key" --arg destination "$W/admin-recovered.age" '{profile:$profile,object:"archive/admin.age",version:$version,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')" > "$W/admin-rin.json"
cmp "$W/admin-source.age" "$W/admin-recovered.age"
mb_media_task r-out "$(jq -n --arg profile "$W/recovery.json" --arg archive "$W/admin-recovered.age" --arg identity "$W/key" --argjson bytes "$BYTES" --arg sha "$SHA" '{profile:$profile,object:"restored/admin.bin",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:"NEW-OBJECT:azure-blob:mbtestaccount:recovery:restored/admin.bin"}')" > "$W/admin-rout.json"
python3 - "$W" "$ORIGIN" <<'PY'
import sys
from pathlib import Path
from azure.storage.blob import BlobServiceClient
w=Path(sys.argv[1]);svc=BlobServiceClient(account_url=sys.argv[2]+"/mbtestaccount",credential=(w/"account-key").read_text(),api_version="2021-12-02",connection_verify=str(w/"ca.pem"))
assert svc.get_blob_client("archive","archive/admin.age").download_blob().readall()==(w/"admin-source.age").read_bytes()
assert svc.get_blob_client("recovery","restored/admin.bin").download_blob().readall()==(w/"source.bin").read_bytes()
PY
mb_server_stop
