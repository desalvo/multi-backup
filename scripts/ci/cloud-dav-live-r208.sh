#!/usr/bin/env bash
# Real ownCloud Classic 10.16.7 OR Nextcloud Apache 32 HTTPS WebDAV lab.
# Dedicated disposable Docker server and TLS CA. NO generic rclone stand-in.
set -Eeuo pipefail
umask 077
test "$RUNNER_ENVIRONMENT" = github-hosted
PROVIDER="$1"
case "$PROVIDER" in
 owncloud) IMAGE=owncloud/server:11.1.0; PORT=19120; HTTP=18120; ACCOUNT=mbci;;
 nextcloud) IMAGE=nextcloud:32-apache; PORT=19121; HTTP=18121; ACCOUNT=ci;;
 *) echo 'Only genuine owncloud|nextcloud Docker provider accepted' >&2;exit 1;;
esac
CLI=rust/target/debug/multi-backup-native
test -x "$CLI"
W=$(mktemp -d /tmp/mb-cloud-dav.XXXXXXXX)
NAME="mb-$PROVIDER-$(openssl rand -hex 5)"
PASSWORD=$(openssl rand -hex 18)
cleanup(){
 set +e
 sudo nginx -s stop -c "$W/nginx.conf" -p "$W/" >/dev/null 2>&1 || :
 docker rm -f "$NAME" >/dev/null 2>&1 || :
 sudo rm -rf -- "$W"
}
trap cleanup EXIT
mkdir -p "$W/source/nested"
printf 'Real %s authenticated DAV ciphertext\n' "$PROVIDER" > "$W/source/nested/message.txt"
dd if=/dev/urandom of="$W/source/blob.bin" bs=1024 count=512 status=none
openssl req -x509 -newkey rsa:3072 -nodes -sha256 -days 2 \
 -subj '/CN=Multi Backup disposable cloud DAV CA' \
 -addext 'basicConstraints=critical,CA:TRUE' \
 -addext 'keyUsage=critical,keyCertSign,cRLSign' \
 -keyout "$W/ca.key" -out "$W/ca.crt" >/dev/null 2>&1
openssl req -newkey rsa:2048 -nodes -sha256 -subj /CN=localhost \
 -keyout "$W/leaf.key" -out "$W/leaf.csr" >/dev/null 2>&1
cat > "$W/leaf.ext" <<'CERT'
subjectAltName=DNS:localhost,IP:127.0.0.1
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
CERT
openssl x509 -req -in "$W/leaf.csr" -CA "$W/ca.crt" \
 -CAkey "$W/ca.key" -CAcreateserial -sha256 -days 1 \
 -extfile "$W/leaf.ext" -out "$W/leaf.crt" >/dev/null 2>&1
openssl verify -purpose sslserver -CAfile "$W/ca.crt" "$W/leaf.crt"
sudo install -m 0644 "$W/ca.crt" "/usr/local/share/ca-certificates/mb-cloud-$PROVIDER.crt"
sudo update-ca-certificates >/dev/null
cat > "$W/nginx.conf" <<EOF
worker_processes 1;
pid $W/nginx.pid;
error_log $W/nginx.error warn;
events { worker_connections 128; }
http {
  client_max_body_size 120m;
  server {
    listen 127.0.0.1:$PORT ssl;
    server_name 127.0.0.1;
    ssl_certificate $W/leaf.crt;
    ssl_certificate_key $W/leaf.key;
    ssl_protocols TLSv1.2 TLSv1.3;
    location / {
      proxy_pass http://127.0.0.1:$HTTP;
      proxy_http_version 1.1;
      proxy_set_header Host 127.0.0.1:$PORT;
      proxy_set_header X-Forwarded-Proto https;
      proxy_set_header X-Real-IP 127.0.0.1;
      proxy_request_buffering off;
      proxy_read_timeout 180s;
    }
  }
}
EOF
sudo nginx -c "$W/nginx.conf" -p "$W/"
if test "$PROVIDER" = owncloud;then
 docker run -d --name "$NAME" -p "127.0.0.1:$HTTP:8080" \
  -e OWNCLOUD_DOMAIN="127.0.0.1:$PORT" \
  -e OWNCLOUD_TRUSTED_DOMAINS="127.0.0.1,localhost" \
  -e OWNCLOUD_DB_TYPE=sqlite \
  -e OWNCLOUD_ADMIN_USERNAME="$ACCOUNT" -e OWNCLOUD_ADMIN_PASSWORD="$PASSWORD" \
  "$IMAGE" >/dev/null
 DAV="https://127.0.0.1:$PORT/remote.php/webdav/"
else
 docker run -d --name "$NAME" -p "127.0.0.1:$HTTP:80" \
  -e NEXTCLOUD_ADMIN_USER="$ACCOUNT" -e NEXTCLOUD_ADMIN_PASSWORD="$PASSWORD" \
  -e SQLITE_DATABASE=nextcloud \
  -e NEXTCLOUD_TRUSTED_DOMAINS="127.0.0.1 localhost" \
  "$IMAGE" >/dev/null
 DAV="https://127.0.0.1:$PORT/remote.php/dav/files/$ACCOUNT/"
fi
STATUS="https://127.0.0.1:$PORT/status.php"
READY=0
for i in $(seq 1 90);do
 if curl -fsS --connect-timeout 4 --max-time 8 "$STATUS" \
    >"$W/status.json" 2>/dev/null &&
    jq -e --arg provider "$PROVIDER" \
     '.installed==true and .maintenance!=true and (.productname|ascii_downcase)==$provider' \
     "$W/status.json" >/dev/null 2>&1;then READY=1;break;fi
 if test "$(docker inspect -f '{{.State.Running}}' "$NAME")" != true;then
  echo 'FAIL: cloud provider container exited during initialization' >&2
  docker inspect -f 'exit={{.State.ExitCode}} oom={{.State.OOMKilled}}' "$NAME" >&2 || :
  docker logs --tail 35 "$NAME" 2>&1 | sed -e "s/$PASSWORD/[redacted]/g" | tail -30 >&2 || :
  exit 1
 fi
 sleep 5
done
if test "$READY" != 1;then
 echo 'FAIL: genuine cloud provider did not publish expected healthy status.php' >&2
 jq -r '{installed,productname,maintenance}' "$W/status.json" 2>/dev/null || :
 docker logs --tail 20 "$NAME" 2>&1 | grep -Ei '(ERROR|FAIL|fatal|database)' | tail -8 >&2 || :
 exit 1
fi
# Probe actual provider-authenticated DAV user collection (not plain WebDAV mock).
curl -fsS -u "$ACCOUNT:$PASSWORD" -X PROPFIND -H 'Depth: 0' \
 --output "$W/dav-prop.xml" "$DAV" >/dev/null
grep -Eiq 'multistatus|propstat' "$W/dav-prop.xml"
if curl -fsS -X PROPFIND -H 'Depth: 0' "$DAV" >/dev/null 2>&1;then
 echo 'FAIL: unauthenticated provider account exposed DAV files' >&2;exit 1
fi
jq -n --arg provider "$PROVIDER" --arg endpoint "$DAV" \
 --arg status "$STATUS" --arg user "$ACCOUNT" \
 '{provider:$provider,endpoint:$endpoint,status_url:$status,username:$user}' >"$W/owner.json"
export MULTI_BACKUP_WEBDAV_PASSWORD="$PASSWORD"
age-keygen -o "$W/key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
"$CLI" plugins cloud-dav-backup --config "$W/owner.json" \
 --source "$W/source" --filename "cloud-r208.tar.gz.age" \
 --recipient "$RECIPIENT" --identity "$W/key" --max-transfer-bps 10485760 --json > "$W/backup.json"
jq -e --arg provider "$PROVIDER" \
 '.provider==$provider and .vendor_status_verified and .encrypted and .create_only and .independent_remote_readback' \
 "$W/backup.json"
"$CLI" plugins cloud-dav-restore --config "$W/owner.json" \
 --filename cloud-r208.tar.gz.age --identity "$W/key" \
 --destination "$W/restored" --json > "$W/restore.json"
jq -e --arg provider "$PROVIDER" \
 '.provider==$provider and .age_verified and .create_only_local_restore and .restored_members>0' \
 "$W/restore.json"
cmp "$W/source/blob.bin" "$W/restored/multi-backup/webdav-native/blob.bin"
cmp "$W/source/nested/message.txt" "$W/restored/multi-backup/webdav-native/nested/message.txt"
if "$CLI" plugins cloud-dav-backup --config "$W/owner.json" \
 --source "$W/source" --filename cloud-r208.tar.gz.age \
 --recipient "$RECIPIENT" --identity "$W/key" >/dev/null 2>&1;then
 echo 'FAIL: vendor WebDAV ciphertext overwritten' >&2;exit 1
fi
age-keygen -o "$W/wrongkey" >/dev/null 2>&1
if "$CLI" plugins cloud-dav-restore --config "$W/owner.json" \
 --filename cloud-r208.tar.gz.age --identity "$W/wrongkey" \
 --destination "$W/wrongrestore" >/dev/null 2>&1;then
 echo 'FAIL: unrelated age identity restored provider ciphertext' >&2;exit 1
fi
other=nextcloud; test "$PROVIDER" != nextcloud || other=owncloud
jq --arg provider "$other" '.provider=$provider' "$W/owner.json" > "$W/wrong-provider.json"
if "$CLI" plugins cloud-dav-backup --config "$W/wrong-provider.json" --source "$W/source" --filename wrong-product.tar.gz.age --recipient "$RECIPIENT" --identity "$W/key";then echo 'FAIL wrong provider';exit 1;fi
# New r259 source qualification: independent vendor HTTPS upload, then native
# read-only pinned B-In -> encrypted store -> independent new-directory restore.
SOURCE_NAME=mb-source-r259.bin
SOURCE_SHA=$(sha256sum "$W/source/blob.bin" | cut -d' ' -f1)
SOURCE_BYTES=$(stat -c %s "$W/source/blob.bin")
curl -fsS -u "$ACCOUNT:$PASSWORD" -H 'If-None-Match: *' -T "$W/source/blob.bin" "$DAV$SOURCE_NAME" >/dev/null
"$CLI" storage init --root "$W/source-store" --recipient "$RECIPIENT"
source_backup(){
 "$CLI" plugins cloud-dav-source-backup --config "$1" --filename "$2" \
   --expected-bytes "$3" --expected-sha256 "$4" --root "$W/source-store" \
   --identity "$W/key" --label CLOUD_SOURCE --max-transfer-bps 10485760 --json
}
source_backup "$W/owner.json" "$SOURCE_NAME" "$SOURCE_BYTES" "$SOURCE_SHA" > "$W/source-receipt.json"
SOURCE_ID=$(jq -er '.id | select(type=="string" and length>0)' "$W/source-receipt.json")
"$CLI" storage verify --root "$W/source-store" --identity "$W/key" --id "$SOURCE_ID"
"$CLI" storage restore --root "$W/source-store" --identity "$W/key" --id "$SOURCE_ID" --destination "$W/source-recovered"
cmp "$W/source/blob.bin" "$W/source-recovered/cloud-dav/$PROVIDER/$SOURCE_NAME"
"$CLI" storage list --root "$W/source-store" --identity "$W/key" --json > "$W/source-before.json"
if source_backup "$W/owner.json" "$SOURCE_NAME" "$SOURCE_BYTES" "$(printf '%064d' 0)";then echo 'FAIL wrong digest';exit 1;fi
if source_backup "$W/owner.json" "$SOURCE_NAME" "$((SOURCE_BYTES-1))" "$SOURCE_SHA";then echo 'FAIL wrong size';exit 1;fi
if source_backup "$W/owner.json" "../$SOURCE_NAME" "$SOURCE_BYTES" "$SOURCE_SHA";then echo 'FAIL traversal';exit 1;fi
if source_backup "$W/owner.json" missing-source.bin "$SOURCE_BYTES" "$SOURCE_SHA";then echo 'FAIL missing source';exit 1;fi
if source_backup "$W/wrong-provider.json" "$SOURCE_NAME" "$SOURCE_BYTES" "$SOURCE_SHA";then echo 'FAIL wrong product';exit 1;fi
if MULTI_BACKUP_WEBDAV_PASSWORD=invalid source_backup "$W/owner.json" "$SOURCE_NAME" "$SOURCE_BYTES" "$SOURCE_SHA";then echo 'FAIL wrong password';exit 1;fi
"$CLI" storage list --root "$W/source-store" --identity "$W/key" --json > "$W/source-after.json"
cmp "$W/source-before.json" "$W/source-after.json"
curl -fsS -u "$ACCOUNT:$PASSWORD" "$DAV$SOURCE_NAME" > "$W/source-independent-readback"
cmp "$W/source/blob.bin" "$W/source-independent-readback"
# Explicit plaintext remote recovery, distinct target, full digest readback.
TARGET_NAME=mb-recovered-r259.bin
restore_source(){
 "$CLI" plugins cloud-dav-source-restore --config "$W/owner.json" --filename "$SOURCE_NAME" \
   --new-filename "$TARGET_NAME" --expected-bytes "$SOURCE_BYTES" --expected-sha256 "$1" \
   --root "$W/source-store" --identity "$2" --id "$SOURCE_ID" --confirm-target "$3" \
   --max-transfer-bps 10485760 --json
}
CONFIRM="NEW-DAV:$PROVIDER:$ACCOUNT:$TARGET_NAME"
if restore_source "$SOURCE_SHA" "$W/key" INVALID;then echo 'FAIL wrong confirmation';exit 1;fi
if restore_source "$(printf '%064d' 0)" "$W/key" "$CONFIRM";then echo 'FAIL wrong recovery digest';exit 1;fi
if restore_source "$SOURCE_SHA" "$W/wrongkey" "$CONFIRM";then echo 'FAIL wrong recovery key';exit 1;fi
if curl -fsS -u "$ACCOUNT:$PASSWORD" "$DAV$TARGET_NAME" >/dev/null 2>&1;then echo 'FAIL target exists after negatives';exit 1;fi
restore_source "$SOURCE_SHA" "$W/key" "$CONFIRM" > "$W/remote-restore.json"
jq -e '.create_only and .independent_https_readback and .plaintext_remote_restore and (.plaintext_spool|not)' "$W/remote-restore.json"
curl -fsS -u "$ACCOUNT:$PASSWORD" "$DAV$TARGET_NAME" > "$W/remote-restore-independent"
cmp "$W/source/blob.bin" "$W/remote-restore-independent"
if restore_source "$SOURCE_SHA" "$W/key" "$CONFIRM";then echo 'FAIL remote overwrite';exit 1;fi
curl -fsS -u "$ACCOUNT:$PASSWORD" "$DAV$TARGET_NAME" > "$W/remote-restore-after"
cmp "$W/source/blob.bin" "$W/remote-restore-after"
echo "PASS genuine $PROVIDER bounded create-only plaintext remote restore, negative key/hash/confirmation and overwrite"
echo "PASS genuine $PROVIDER pinned read-only source, age chunks, independent byte recovery and negative source tests"
echo "PASS real $PROVIDER Docker HTTP backend through strict HTTPS CA-verified reverse proxy, native Rust age ciphertext PUT/GET, SHA, no overwrite, independent local decrypt/restore"
echo "NOT CERTIFIED provider source file revisions/shares/ACL, calendar/contact app metadata, enterprise HA or distributed transaction snapshots"
