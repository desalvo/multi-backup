#!/usr/bin/env bash
# Genuine disposable Alfresco Community, no mocked REST or DAV endpoint.
set -Eeuo pipefail
umask 077
[[ "$RUNNER_ENVIRONMENT" == github-hosted && "$GITHUB_ACTIONS" == true ]]
CLI=rust/target/debug/multi-backup-native
test -x "$CLI"
W=$(mktemp -d /tmp/mb-alfresco.XXXXXXXX)
NET="mb-alfresco-$$"; DB="$NET-db"; ACS="$NET-acs"
PORT=19122; HTTP=18122; ORIGIN="https://127.0.0.1:$PORT"
DBPASS=$(openssl rand -hex 18); PASS=$(openssl rand -hex 18)
# ACS accepts the initial admin password as an MD4 hex hash.
ADMIN_HASH=$(printf %s "$PASS" | iconv -f UTF-8 -t UTF-16LE | openssl dgst -provider legacy -md4 | awk '{print $NF}')
cleanup(){
 set +e
 sudo nginx -s stop -c "$W/nginx.conf" -p "$W/" >/dev/null 2>&1 || :
 docker rm -f "$ACS" "$DB" >/dev/null 2>&1 || :
 docker network rm "$NET" >/dev/null 2>&1 || :
 sudo rm -f /usr/local/share/ca-certificates/mb-alfresco-ci.crt
 sudo update-ca-certificates >/dev/null 2>&1 || :
 sudo rm -rf -- "$W"
}
trap cleanup EXIT
mkdir -p alfresco-evidence
docker network create "$NET" >/dev/null
IMAGE=alfresco/alfresco-content-repository-community:25.2.0
docker pull "$IMAGE"
docker image inspect "$IMAGE" --format '{{json .RepoDigests}}' > alfresco-evidence/acs-image.json
docker run -d --name "$DB" --network "$NET" --network-alias postgres -e POSTGRES_DB=alfresco \
 -e POSTGRES_USER=alfresco -e POSTGRES_PASSWORD="$DBPASS" postgres:16 >/dev/null
for _ in $(seq 1 60);do docker exec "$DB" pg_isready -U alfresco -d alfresco >/dev/null 2>&1 && break; sleep 2;done
docker exec "$DB" pg_isready -U alfresco -d alfresco
# Repository only: no Share/search/transform/ActiveMQ required for content bytes.
JAVA_OPTS="-Xms512m -Xmx2200m -Ddb.driver=org.postgresql.Driver -Ddb.url=jdbc:postgresql://postgres:5432/alfresco -Ddb.username=alfresco -Ddb.password=$DBPASS -Dalfresco_user_store.adminpassword=$ADMIN_HASH -Dindex.subsystem.name=noindex -Dmessaging.subsystem.autoStart=false -Dlocal.transform.service.enabled=false -Dtransform.service.enabled=false -Dalfresco.host=127.0.0.1 -Dalfresco.port=$PORT -Dalfresco.protocol=https"
docker run -d --name "$ACS" --network "$NET" -p "127.0.0.1:$HTTP:8080" \
 -e JAVA_OPTS="$JAVA_OPTS" "$IMAGE" >/dev/null
openssl req -x509 -newkey rsa:3072 -nodes -sha256 -days 2 -subj '/CN=Disposable Alfresco CA' \
 -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' \
 -keyout "$W/ca.key" -out "$W/ca.crt" >/dev/null 2>&1
openssl req -newkey rsa:2048 -nodes -sha256 -subj /CN=localhost -keyout "$W/leaf.key" -out "$W/leaf.csr" >/dev/null 2>&1
cat > "$W/leaf.ext" <<'CERT'
subjectAltName=DNS:localhost,IP:127.0.0.1
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
CERT
openssl x509 -req -in "$W/leaf.csr" -CA "$W/ca.crt" -CAkey "$W/ca.key" -CAcreateserial -sha256 -days 1 -extfile "$W/leaf.ext" -out "$W/leaf.crt" >/dev/null 2>&1
sudo install -m 0644 "$W/ca.crt" /usr/local/share/ca-certificates/mb-alfresco-ci.crt
sudo update-ca-certificates >/dev/null
cat > "$W/nginx.conf" <<EOF
worker_processes 1;
pid $W/nginx.pid;
error_log $W/nginx.error warn;
events { worker_connections 128; }
http {
 client_max_body_size 16m;
 server {
  listen 127.0.0.1:$PORT ssl;
  ssl_certificate $W/leaf.crt;
  ssl_certificate_key $W/leaf.key;
  ssl_protocols TLSv1.2 TLSv1.3;
  location / {
   proxy_pass http://127.0.0.1:$HTTP;
   proxy_http_version 1.1;
   proxy_set_header Host 127.0.0.1:$PORT;
   proxy_set_header X-Forwarded-Proto https;
   proxy_request_buffering off;
   proxy_read_timeout 180s;
  }
 }
}
EOF
sudo nginx -c "$W/nginx.conf" -p "$W/"
READY=false
for _ in $(seq 1 120);do
 if curl -fsS --max-time 8 -u "admin:$PASS" "$ORIGIN/alfresco/api/discovery" > "$W/discovery.json" 2>/dev/null &&
    jq -e '.entry.repository.edition and .entry.repository.version.display' "$W/discovery.json" >/dev/null;then READY=true;break;fi
 test "$(docker inspect -f '{{.State.Running}}' "$ACS")" = true || break
 sleep 5
done
if ! "$READY";then
 docker logs --tail 100 "$ACS" 2>&1 | sed -e "s/$DBPASS/[redacted]/g" -e "s/$PASS/[redacted]/g" -e "s/$ADMIN_HASH/[redacted]/g" | tail -60 >&2
 echo 'Actual Alfresco repository startup/authentication failed' >&2;exit 1
fi
jq '.entry.repository|{edition,version}' "$W/discovery.json" > alfresco-evidence/product.json
BASE="$ORIGIN/alfresco/api/-default-/public/alfresco/versions/1/nodes"
curl -fsS -u "admin:$PASS" -H 'Content-Type: application/json' \
 --data '{"name":"mb-ci-isolated-restore","nodeType":"cm:folder"}' "$BASE/-root-/children" > "$W/folder.json"
PARENT=$(jq -er .entry.id "$W/folder.json")
dd if=/dev/urandom of="$W/input.bin" bs=1024 count=512 status=none
curl -fsS -u "admin:$PASS" -F "filedata=@$W/input.bin" -F name=original.bin -F nodeType=cm:content \
 -F autoRename=false -F overwrite=false "$BASE/$PARENT/children" > "$W/source.json"
SOURCE=$(jq -er .entry.id "$W/source.json")
curl -fsS -u "admin:$PASS" "$BASE/$SOURCE/content" > "$W/readback.bin"
cmp "$W/input.bin" "$W/readback.bin"
SHA=$(sha256sum "$W/readback.bin" | cut -d' ' -f1)
age-keygen -o "$W/key" >/dev/null 2>&1
age -r "$(age-keygen -y "$W/key")" -o "$W/input.age" "$W/readback.bin"
chmod 0600 "$W/input.age"
jq -n --arg origin "$ORIGIN" '{origin:$origin,username:"admin"}' > "$W/profile.json"
export MULTI_BACKUP_ALFRESCO_PASSWORD="$PASS"
NAME=restored-document.bin
restore(){
 "$CLI" plugins alfresco-file-restore --config "$W/profile.json" --archive "$W/input.age" \
 --identity "$W/key" --expected-bytes 524288 --expected-sha256 "$1" --parent "$PARENT" \
 --name "$NAME" --confirm-target "$2" --json
}
CONFIRM="NEW-ALFRESCO:$ORIGIN:admin:$PARENT:$NAME"
if restore "$(printf '%064d' 0)" "$CONFIRM" >/dev/null 2>&1;then echo 'Unsafe digest accepted';exit 1;fi
if restore "$SHA" wrong-confirmation >/dev/null 2>&1;then echo 'Unsafe confirmation accepted';exit 1;fi
restore "$SHA" "$CONFIRM" > alfresco-evidence/receipt.json
jq -e '.create_only and .independent_remote_readback and .repository_product_verified' alfresco-evidence/receipt.json
ID=$(jq -er .node_id alfresco-evidence/receipt.json)
curl -fsS -u "admin:$PASS" "$BASE/$ID/content" > "$W/restored.bin"
cmp "$W/input.bin" "$W/restored.bin"
if restore "$SHA" "$CONFIRM" >/dev/null 2>&1;then echo 'Unsafe duplicate accepted';exit 1;fi
curl -fsS -u "admin:$PASS" "$BASE/$ID/content" | cmp "$W/input.bin" -
printf '%s\n' "$GITHUB_SHA" > alfresco-evidence/SOURCE_SHA
echo 'PASS genuine Alfresco Community REST document R-Out with independent SHA and no overwrite' | tee alfresco-evidence/PASS
