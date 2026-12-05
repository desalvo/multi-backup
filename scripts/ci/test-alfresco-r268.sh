#!/usr/bin/env bash
# Genuine disposable Alfresco Community, no mocked REST or DAV endpoint.
set -Eeuo pipefail
umask 077
[[ "$RUNNER_ENVIRONMENT" == github-hosted && "$GITHUB_ACTIONS" == true ]]
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
test -x "$CLI"
W=$(mktemp -d /tmp/mb-alfresco.XXXXXXXX)
NET="mb-alfresco-$(openssl rand -hex 6)"; DB="$NET-db"; ACS="$NET-acs"; MQ="$NET-mq"; TRANSFORM="$NET-transform"
PORT=19122; HTTP=18122; ORIGIN="https://127.0.0.1:$PORT"
DBPASS=$(openssl rand -hex 18); PASS=$(openssl rand -hex 18); MQPASS=$(openssl rand -hex 18)
# ACS accepts the initial admin password as an MD4 hex hash.
ADMIN_HASH=$(printf %s "$PASS" | iconv -f UTF-8 -t UTF-16LE | openssl dgst -provider legacy -md4 | awk '{print $NF}')
cleanup(){
 set +e
 sudo nginx -s stop -c "$W/nginx.conf" -p "$W/" >/dev/null 2>&1 || :
 docker rm -f "$ACS" "$DB" "$MQ" "$TRANSFORM" >/dev/null 2>&1 || :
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
# Official Community 25.2 companion versions. Retain the actual broker
# and transform service rather than disabling startup subsystems. Search
# indexing stays disabled for this document-byte-only lab.
MQIMAGE=alfresco/alfresco-activemq:5.18-jre17-rockylinux8
TRANSIMAGE=alfresco/alfresco-transform-core-aio:5.2.0
docker pull "$MQIMAGE"
docker pull "$TRANSIMAGE"
docker image inspect "$MQIMAGE" "$TRANSIMAGE" --format '{{json .RepoDigests}}' > alfresco-evidence/dependencies.jsonl
docker run -d --name "$MQ" --network "$NET" --network-alias activemq \
 -e ACTIVEMQ_ADMIN_LOGIN=admin -e ACTIVEMQ_ADMIN_PASSWORD="$MQPASS" "$MQIMAGE" >/dev/null
docker run -d --name "$TRANSFORM" --network "$NET" --network-alias transform-core-aio \
 -e JAVA_OPTS="-Xms256m -Xmx768m" "$TRANSIMAGE" >/dev/null
# The official image includes a development metadata keystore. Its public
# fixture passwords are for this throwaway CI container ONLY. Never reuse
# this keystore for production or real user backups.
JAVA_TOOL_OPTIONS="-Dencryption.keystore.type=JCEKS -Dencryption.cipherAlgorithm=DESede/CBC/PKCS5Padding -Dencryption.keyAlgorithm=DESede -Dencryption.keystore.location=/usr/local/tomcat/shared/classes/alfresco/extension/keystore/keystore -Dmetadata-keystore.password=mp6yc0UD9e -Dmetadata-keystore.aliases=metadata -Dmetadata-keystore.metadata.password=oKIWzVdEdA -Dmetadata-keystore.metadata.algorithm=DESede"
JAVA_OPTS="-Xms512m -Xmx2200m -Ddb.driver=org.postgresql.Driver -Ddb.url=jdbc:postgresql://postgres:5432/alfresco -Ddb.username=alfresco -Ddb.password=$DBPASS -Dalfresco_user_store.adminpassword=$ADMIN_HASH -Dindex.subsystem.name=noindex -Dmessaging.broker.url=tcp://activemq:61616 -Dmessaging.broker.username=admin -Dmessaging.broker.password=$MQPASS -DlocalTransform.core-aio.url=http://transform-core-aio:8090/ -Ddeployment.method=DOCKER_COMPOSE -Dalfresco.host=127.0.0.1 -Dalfresco.port=$PORT -Dalfresco.protocol=https"
docker run -d --name "$ACS" --network "$NET" -p "127.0.0.1:$HTTP:8080" \
 -e JAVA_OPTS="$JAVA_OPTS" -e JAVA_TOOL_OPTIONS="$JAVA_TOOL_OPTIONS" "$IMAGE" >/dev/null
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
 # Tomcat may remain alive after the repository context has irreversibly failed.
 if docker logs "$ACS" 2>&1 | grep -Fq "Context [/alfresco] startup failed";then break;fi
 sleep 5
done
if ! "$READY";then
 docker logs "$ACS" 2>&1 | sed -e "s/$DBPASS/[redacted]/g" -e "s/$PASS/[redacted]/g" -e "s/$ADMIN_HASH/[redacted]/g" -e "s/$MQPASS/[redacted]/g" > alfresco-evidence/repository-startup.log
 grep -nE "Context initialization failed|Caused by:|ERROR|SEVERE" alfresco-evidence/repository-startup.log | head -60 >&2 || :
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
# Establish stable actual repository metadata after asynchronous ingestion.
# Never alter expected digest or bypass verification to accommodate the lab.
stable=false
for attempt in $(seq 1 30);do
 curl -fsS -u "admin:$PASS" "$BASE/$SOURCE" | jq -e '.entry|{id,parentId,isFile,modifiedAt,content}' > "$W/meta-before"
 sleep 2
 curl -fsS -u "admin:$PASS" -H 'Accept-Encoding: identity' "$BASE/$SOURCE/content" > "$W/preflight.bin"
 cmp "$W/input.bin" "$W/preflight.bin"
 curl -fsS -u "admin:$PASS" "$BASE/$SOURCE" | jq -e '.entry|{id,parentId,isFile,modifiedAt,content}' > "$W/meta-after"
 if cmp -s "$W/meta-before" "$W/meta-after" && jq -e '.content.sizeInBytes==524288 and .isFile==true' "$W/meta-after" >/dev/null;then stable=true;break;fi
done
"$stable"
echo 'PASS stable Alfresco source metadata and independently verified bytes'
age-keygen -o "$W/key" >/dev/null 2>&1
# Dedicated ephemeral signed package and protected role profiles. The lab
# uses admin only as historical fixture; delegated least privilege is pending.
MB_TASK_ID=alfresco; MB_TASK_ROOT="$W/signed";mkdir -m 700 "$MB_TASK_ROOT"
MB_TASK_DIAGNOSTICS="$W/diagnostics";mkdir -m 700 "$MB_TASK_DIAGNOSTICS"
# Only anonymized enum-based events, never raw worker stderr.
capture_failure(){
 local rc=$?
 if test "$rc" -ne 0;then
  for f in "$MB_TASK_DIAGNOSTICS"/*/events.jsonl;do
   test -f "$f" || continue
   jq -c '{origin,phase,outcome,provider,elapsed_ms,http_status}' "$f" >> alfresco-evidence/anonymous-events.jsonl || :
  done
 fi
 cleanup
 return "$rc"
}
trap capture_failure EXIT
mb_sign_fixture alfresco rust/target/release/libmulti_backup_plugin_alfresco.so "$MB_TASK_ROOT"
for role in backup-read archive-write recovery-read restore-write;do
 jq -n --arg p "$PASS" '{password:$p}' > "$W/$role.credential"
 jq -n --arg o "$ORIGIN" --arg a "$role" --arg c "$W/$role.credential" '{origin:$o,username:"admin",access:$a,credential:$c}' > "$W/$role.json"
done
unset MULTI_BACKUP_ALFRESCO_PASSWORD
# Obsolete direct CLI must not execute. No fallback to generic rclone.
if "$CLI" plugins alfresco-file-backup --config "$W/backup-read.json" --json >/dev/null 2>&1;then echo 'FAIL obsolete direct dispatch';exit 1;fi
# Actual native B-In / B-Out / R-In.
RECIPIENT=$(age-keygen -y "$W/key")
backup(){
 mb_task b-in "$(jq -n --arg p "$W/backup-read.json" --arg n "$SOURCE" --arg f "$PARENT" --arg s "$1" --arg r "$RECIPIENT" --arg d "$W/input.age" '{profile:$p,node:$n,parent:$f,bytes:524288,sha256:$s,recipient:$r,destination:$d}')"
}
if backup "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong B-In SHA';exit 1;fi
test ! -e "$W/input.age"
# A valid role request with a wrong role profile must be denied.
if mb_task b-in "$(jq -n --arg p "$W/restore-write.json" --arg n "$SOURCE" --arg f "$PARENT" --arg s "$SHA" --arg r "$RECIPIENT" --arg d "$W/input.age" '{profile:$p,node:$n,parent:$f,bytes:524288,sha256:$s,recipient:$r,destination:$d}')" >/dev/null 2>&1;then echo 'FAIL cross-role profile accepted';exit 1;fi
test ! -e "$W/input.age"
echo 'Running signed Alfresco B-In positive acceptance'
backup "$SHA" > alfresco-evidence/bin.json
age -d -i "$W/key" "$W/input.age" | cmp "$W/input.bin" -
if backup "$SHA" >/dev/null 2>&1;then echo 'FAIL duplicate B-In';exit 1;fi
CIPHER_SHA=$(sha256sum "$W/input.age" | cut -d' ' -f1)
CIPHER_BYTES=$(stat -c %s "$W/input.age")
ARCHIVE_NAME=archive-ci.age
upload(){
 mb_task b-out "$(jq -n --arg p "$W/archive-write.json" --arg a "$W/input.age" --arg i "$1" --arg f "$PARENT" --arg n "$ARCHIVE_NAME" --arg c "NEW-ALFRESCO-ARCHIVE:$ORIGIN:admin:$PARENT:$ARCHIVE_NAME" --argjson b "$CIPHER_BYTES" --arg s "$CIPHER_SHA" '{profile:$p,archive:$a,identity:$i,parent:$f,name:$n,confirm:$c,bytes:$b,sha256:$s}')"
}
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
if upload "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong B-Out key';exit 1;fi
echo 'Running signed Alfresco B-Out positive acceptance'
upload "$W/key" > alfresco-evidence/bout.json
ARCHIVE_ID=$(jq -er .node_id alfresco-evidence/bout.json)
jq -e '.encrypted and .create_only and .independent_remote_readback' alfresco-evidence/bout.json
curl -fsS -u "admin:$PASS" "$BASE/$ARCHIVE_ID/content" | cmp "$W/input.age" -
if upload "$W/key" >/dev/null 2>&1;then echo 'FAIL duplicate B-Out';exit 1;fi
recover(){
 mb_task r-in "$(jq -n --arg p "$W/recovery-read.json" --arg n "$ARCHIVE_ID" --arg f "$PARENT" --arg i "$1" --argjson b "$CIPHER_BYTES" --arg s "$CIPHER_SHA" --arg d "$W/recovered.age" '{profile:$p,node:$n,parent:$f,identity:$i,bytes:$b,sha256:$s,destination:$d}')"
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong R-In key';exit 1;fi
test ! -e "$W/recovered.age"
echo 'Running signed Alfresco R-In positive acceptance'
recover "$W/key" > alfresco-evidence/rin.json
cmp "$W/input.age" "$W/recovered.age"
age -d -i "$W/key" "$W/recovered.age" | cmp "$W/input.bin" -
if recover "$W/key" >/dev/null 2>&1;then echo 'FAIL duplicate R-In';exit 1;fi
echo 'PASS genuine Alfresco native B-In B-Out R-In age archive and independent content'
NAME=restored-document.bin
restore(){
 mb_task r-out "$(jq -n --arg p "$W/restore-write.json" --arg a "$W/recovered.age" --arg i "$W/key" --arg f "$PARENT" --arg n "$NAME" --arg c "$2" --arg s "$1" '{profile:$p,archive:$a,identity:$i,parent:$f,name:$n,confirm:$c,bytes:524288,sha256:$s}')"
}
CONFIRM="NEW-ALFRESCO:$ORIGIN:admin:$PARENT:$NAME"
if restore "$(printf '%064d' 0)" "$CONFIRM" >/dev/null 2>&1;then echo 'Unsafe digest accepted';exit 1;fi
if restore "$SHA" wrong-confirmation >/dev/null 2>&1;then echo 'Unsafe confirmation accepted';exit 1;fi
echo 'Running signed Alfresco R-Out positive acceptance'
restore "$SHA" "$CONFIRM" > alfresco-evidence/receipt.json
jq -e '.create_only and .independent_remote_readback and .repository_product_verified' alfresco-evidence/receipt.json
ID=$(jq -er .node_id alfresco-evidence/receipt.json)
curl -fsS -u "admin:$PASS" "$BASE/$ID/content" > "$W/restored.bin"
cmp "$W/input.bin" "$W/restored.bin"
if restore "$SHA" "$CONFIRM" >/dev/null 2>&1;then echo 'Unsafe duplicate accepted';exit 1;fi
curl -fsS -u "admin:$PASS" "$BASE/$ID/content" | cmp "$W/input.bin" -
printf '%s\n' "$GITHUB_SHA" > alfresco-evidence/SOURCE_SHA
echo 'PASS genuine signed independent Alfresco Community four-role roundtrip with independent SHA and no overwrite' | tee alfresco-evidence/PASS
