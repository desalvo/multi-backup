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
CLI="$(realpath "$CLI")"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
MB_TASK_ID="$PROVIDER";MB_TASK_ROOT="$W/runtime"
mkdir -m 700 "$MB_TASK_ROOT" "$W/recovery" "$W/source-store"
source scripts/ci/signed-task-fixture.sh
mb_sign_fixture "$PROVIDER" "$(realpath rust/target/release/libmulti_backup_plugin_$PROVIDER.so)" "$MB_TASK_ROOT" '["b-in","b-out","r-in","r-out"]'
jq -n --arg password "$PASSWORD" '{password:$password}' > "$W/credential.json"
jq -n '{password:"invalid-fixture"}' > "$W/wrong-credential.json"
for access in backup-read archive-write recovery-read restore-write;do
 jq -n --arg provider "$PROVIDER" --arg config "$W/owner.json" --arg credential "$W/credential.json" --arg access "$access" '{provider:$provider,config:$config,credential:$credential,access:$access}' > "$W/$access.json"
done
other=nextcloud; test "$PROVIDER" != nextcloud || other=owncloud
jq --arg provider "$other" '.provider=$provider' "$W/owner.json" > "$W/wrong-provider.json"
jq --arg cfg "$W/wrong-provider.json" '.config=$cfg' "$W/backup-read.json" > "$W/wrong-product-profile.json"
jq --arg c "$W/wrong-credential.json" '.credential=$c' "$W/backup-read.json" > "$W/wrong-password-profile.json"
unset MULTI_BACKUP_WEBDAV_PASSWORD
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrongkey" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
ARCHIVE=cloud-signed-r474.tar.gz.age
BOUT=$(jq -n --arg p "$W/archive-write.json" --arg s "$W/source" --arg key "$W/key" --arg r "$RECIPIENT" --arg n "$ARCHIVE" --arg c "NEW-DAV-ARCHIVE:$DAV:$ACCOUNT:$ARCHIVE" '{operation:"dav-directory-backup-v1",profile:$p,source:$s,identity:$key,recipient:$r,filename:$n,confirm:$c,source_snapshot_attested:true}')
if mb_task b-out "$(jq '.source_snapshot_attested=false' <<<"$BOUT")" >/dev/null 2>&1;then echo 'FAIL absent source attestation';exit 1;fi
mb_task b-out "$BOUT" > "$W/backup.json"
jq -e --arg p "$PROVIDER" '.provider==$p and .vendor_status_verified and .encrypted and .create_only and .independent_https_readback' "$W/backup.json"
curl -fsS -u "$ACCOUNT:$PASSWORD" "$DAV$ARCHIVE" -o "$W/independent.age"
SHA=$(sha256sum "$W/independent.age"|cut -d' ' -f1);BYTES=$(stat -c %s "$W/independent.age")
test "$SHA" = "$(jq -er .sha256 "$W/backup.json")"
test "$BYTES" = "$(jq -er .bytes "$W/backup.json")"
if mb_task b-out "$BOUT" >/dev/null 2>&1;then echo 'FAIL archive overwrite';exit 1;fi
DEST="$W/recovery/restored"
RIN=$(jq -n --arg p "$W/recovery-read.json" --arg n "$ARCHIVE" --arg k "$W/key" --arg d "$DEST" --arg c "NEW-DAV-RECOVERY:$DAV:$ACCOUNT:$ARCHIVE:$DEST" --arg sha "$SHA" --argjson bytes "$BYTES" '{operation:"dav-directory-recover-v1",profile:$p,filename:$n,identity:$k,destination:$d,confirm:$c,expected_sha256:$sha,expected_bytes:$bytes}')
if mb_task r-in "$(jq --arg k "$W/wrongkey" '.identity=$k' <<<"$RIN")" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
test ! -e "$DEST"
if mb_task r-in "$(jq --arg sha "$(printf '%064d' 0)" '.expected_sha256=$sha' <<<"$RIN")" >/dev/null 2>&1;then echo 'FAIL wrong archive digest';exit 1;fi
test ! -e "$DEST"
mb_task r-in "$RIN" > "$W/restore.json"
jq -e '.age_verified and .create_only and .vendor_status_verified and .restored_members>0' "$W/restore.json"
cmp "$W/source/blob.bin" "$DEST/multi-backup/webdav-native/blob.bin"
cmp "$W/source/nested/message.txt" "$DEST/multi-backup/webdav-native/nested/message.txt"
if mb_task r-in "$RIN" >/dev/null 2>&1;then echo 'FAIL local overwrite';exit 1;fi
SOURCE_NAME=mb-source-r474.bin
SOURCE_SHA=$(sha256sum "$W/source/blob.bin"|cut -d' ' -f1);SOURCE_BYTES=$(stat -c %s "$W/source/blob.bin")
curl -fsS -u "$ACCOUNT:$PASSWORD" -H 'If-None-Match: *' -T "$W/source/blob.bin" "$DAV$SOURCE_NAME" >/dev/null
"$CLI" storage init --root "$W/source-store" --recipient "$RECIPIENT"
SID=$("$CLI" recovery identify --root "$W/source-store" --identity "$W/key")
BIN=$(jq -n --arg p "$W/backup-read.json" --arg n "$SOURCE_NAME" --arg sha "$SOURCE_SHA" --argjson bytes "$SOURCE_BYTES" --arg r "$W/source-store" --arg k "$W/key" --arg sid "$SID" '{operation:"dav-chunk-backup-v1",profile:$p,filename:$n,expected_bytes:$bytes,expected_sha256:$sha,root:$r,identity:$k,storage_id:$sid,label:"signed-vendor-source"}')
mb_task b-in "$BIN" > "$W/source-receipt.json"
SOURCE_ID=$(jq -er '.id | select(length==64)' "$W/source-receipt.json")
"$CLI" storage verify-chain --root "$W/source-store" --identity "$W/key" --id "$SOURCE_ID"
"$CLI" storage restore --root "$W/source-store" --identity "$W/key" --id "$SOURCE_ID" --destination "$W/source-recovered"
cmp "$W/source/blob.bin" "$W/source-recovered/cloud-dav/$PROVIDER/$SOURCE_NAME"
"$CLI" storage list --root "$W/source-store" --identity "$W/key" --json > "$W/source-before.json"
for bad in "$(jq --arg sha "$(printf '%064d' 0)" '.expected_sha256=$sha' <<<"$BIN")" "$(jq '.expected_bytes-=1' <<<"$BIN")" "$(jq '.filename="../escape"' <<<"$BIN")" "$(jq '.filename="missing.bin"' <<<"$BIN")" "$(jq --arg p "$W/wrong-product-profile.json" '.profile=$p' <<<"$BIN")" "$(jq --arg p "$W/wrong-password-profile.json" '.profile=$p' <<<"$BIN")" "$(jq --arg sid "$(printf '%064d' 0)" '.storage_id=$sid' <<<"$BIN")";do
 if mb_task b-in "$bad" >/dev/null 2>&1;then echo 'FAIL invalid signed chunk source';exit 1;fi
done
"$CLI" storage list --root "$W/source-store" --identity "$W/key" --json > "$W/source-after.json"
cmp "$W/source-before.json" "$W/source-after.json"
TARGET_NAME=mb-recovered-r474.bin
ROUT=$(jq -n --arg p "$W/restore-write.json" --arg n "$SOURCE_NAME" --arg t "$TARGET_NAME" --arg sha "$SOURCE_SHA" --argjson bytes "$SOURCE_BYTES" --arg r "$W/source-store" --arg k "$W/key" --arg sid "$SID" --arg b "$SOURCE_ID" --arg c "NEW-DAV:$PROVIDER:$DAV:$ACCOUNT:$TARGET_NAME" '{operation:"dav-chunk-restore-v1",profile:$p,filename:$n,new_filename:$t,expected_bytes:$bytes,expected_sha256:$sha,root:$r,identity:$k,storage_id:$sid,backup_id:$b,confirm:$c}')
for bad in "$(jq '.confirm="INVALID"' <<<"$ROUT")" "$(jq --arg sha "$(printf '%064d' 0)" '.expected_sha256=$sha' <<<"$ROUT")" "$(jq --arg k "$W/wrongkey" '.identity=$k' <<<"$ROUT")";do
 if mb_task r-out "$bad" >/dev/null 2>&1;then echo 'FAIL invalid remote restore';exit 1;fi
done
if curl -fsS -u "$ACCOUNT:$PASSWORD" "$DAV$TARGET_NAME" >/dev/null 2>&1;then echo 'FAIL target exists after negatives';exit 1;fi
mb_task r-out "$ROUT" > "$W/remote-restore.json"
jq -e '.create_only and .independent_https_readback and .plaintext_remote_restore and (.plaintext_spool|not)' "$W/remote-restore.json"
curl -fsS -u "$ACCOUNT:$PASSWORD" "$DAV$TARGET_NAME" > "$W/remote-independent"
cmp "$W/source/blob.bin" "$W/remote-independent"
if mb_task r-out "$ROUT" >/dev/null 2>&1;then echo 'FAIL remote overwrite';exit 1;fi
curl -fsS -u "$ACCOUNT:$PASSWORD" "$DAV$SOURCE_NAME" > "$W/source-independent"
cmp "$W/source/blob.bin" "$W/source-independent"
echo "PASS genuine $PROVIDER all four signed DAV directory/chunk roles, authenticated store and independent HTTPS readback"
# Genuine vendor portable ZIP64 recovery without rclone or ambient password.
"$CLI" storage export-zip --root "$W/source-store" --identity "$W/key" --id "$SOURCE_ID" --destination "$W/portable" --volume-mib 8
curl -fsS -u "$ACCOUNT:$PASSWORD" -X MKCOL "${DAV}portable-r476/" >/dev/null
for f in "$W/portable/"*;do curl -fsS -u "$ACCOUNT:$PASSWORD" -H 'If-None-Match: *' -T "$f" "${DAV}portable-r476/$(basename "$f")" >/dev/null;done
INDEX=$(sha256sum "$W/portable/bundle.index.age"|cut -d' ' -f1)
mkdir -m 700 "$W/portable-work" "$W/portable-out"
INSPECT=$(jq -n --arg p "$W/recovery-read.json" --arg k "$W/key" --arg w "$W/portable-work" --arg b "$SOURCE_ID" --arg sha "$INDEX" '{operation:"dav-portable-inspect-v1",profile:$p,directory:"portable-r476",identity:$k,workspace:$w,backup_id:$b,index_sha256:$sha,max_bytes:16777216}')
mb_task r-in "$INSPECT" > "$W/portable-index.json"
jq -e --arg b "$SOURCE_ID" --arg sha "$INDEX" '.age_authenticated and .sha256_verified and .remote_index_revalidated and (.remote_version_atomic|not) and .backup_id==$b and .remote_index_sha256==$sha' "$W/portable-index.json"
OUT="$W/portable-out/restored"
REC=$(jq --arg d "$OUT" --arg s "cloud-dav/$PROVIDER/$SOURCE_NAME" --arg c "NEW-DAV-PORTABLE:$DAV:$ACCOUNT:portable-r476:$SOURCE_ID:$OUT" '.operation="dav-portable-restore-v1"|.destination=$d|.selections=[$s]|.confirm=$c' <<<"$INSPECT")
for bad in "$(jq --arg sha "$(printf '%064d' 0)" '.index_sha256=$sha' <<<"$REC")" "$(jq --arg k "$W/wrongkey" '.identity=$k' <<<"$REC")" "$(jq '.confirm="wrong"' <<<"$REC")" "$(jq '.max_bytes=1' <<<"$REC")";do
 if mb_task r-in "$bad" >/dev/null 2>&1;then echo 'FAIL invalid portable pin/key/confirmation/budget';exit 1;fi
done
test ! -e "$OUT"
mb_task r-in "$REC" > "$W/portable-restored.json"
jq -e '.create_only and .restored_files==1' "$W/portable-restored.json"
cmp "$W/source/blob.bin" "$OUT/cloud-dav/$PROVIDER/$SOURCE_NAME"
if mb_task r-in "$REC" >/dev/null 2>&1;then echo 'FAIL portable overwrite';exit 1;fi
# Independently corrupt an encrypted volume on the disposable vendor server.
printf 'invalid-volume' > "$W/corrupted.zip"
curl -fsS -u "$ACCOUNT:$PASSWORD" -T "$W/corrupted.zip" "${DAV}portable-r476/part-000001.zip" >/dev/null
if mb_task r-in "$INSPECT" >/dev/null 2>&1;then echo 'FAIL corrupted portable volume';exit 1;fi
for verb in cloud-dav-backup cloud-dav-restore cloud-dav-source-backup cloud-dav-source-restore;do
 if "$CLI" plugins "$verb" > "$W/$verb.log" 2>&1;then echo "FAIL legacy $verb";exit 1;fi
 grep -qi 'static cloud DAV execution retired' "$W/$verb.log"
done
echo "PASS genuine $PROVIDER native signed portable inspect and selected restore with independent pinned index and negative controls"
echo "NOT CERTIFIED provider source file revisions/shares/ACL, calendar/contact app metadata, enterprise HA or distributed transaction snapshots"
