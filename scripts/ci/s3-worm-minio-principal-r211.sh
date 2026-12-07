#!/usr/bin/env bash
# Genuine two-principal MinIO policy enforcement on an EPHEMERAL hosted runner.
set -Eeuo pipefail
umask 077
test "$GITHUB_ACTIONS" = true
test "$RUNNER_ENVIRONMENT" = github-hosted
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
NATIVE="$ROOT/rust/target/debug/multi-backup-native"
test -x "$NATIVE"
TMP="$(mktemp -d)"
SERVER_PID=""
TLS_CA="/usr/local/share/ca-certificates/mb-minio-r477-$$.crt"
cleanup() {
  sudo nginx -s stop -c "$TMP/nginx.conf" -p "$TMP/" >/dev/null 2>&1 || :
  sudo rm -f "$TLS_CA"
  sudo update-ca-certificates >/dev/null 2>&1 || :
  if test -n "$SERVER_PID"; then kill "$SERVER_PID" 2>/dev/null || :; wait "$SERVER_PID" 2>/dev/null || :; fi
  rm -rf -- "$TMP"
}
trap cleanup EXIT
export GOBIN="$TMP/bin" MC_CONFIG_DIR="$TMP/mc-config"
mkdir -p "$GOBIN" "$MC_CONFIG_DIR" "$TMP"/disk{1,2,3,4}
go install github.com/minio/minio@RELEASE.2025-10-15T17-29-55Z
go install github.com/minio/mc@RELEASE.2025-08-13T08-35-41Z
test -x "$GOBIN/mc"
export AWS_ACCESS_KEY_ID="ciroot$(openssl rand -hex 8)"
export AWS_SECRET_ACCESS_KEY="$(openssl rand -hex 24)"
export AWS_DEFAULT_REGION=us-east-1 AWS_EC2_METADATA_DISABLED=true AWS_PAGER=""
MINIO_ROOT_USER="$AWS_ACCESS_KEY_ID" MINIO_ROOT_PASSWORD="$AWS_SECRET_ACCESS_KEY" \
 "$GOBIN/minio" server "$TMP"/disk{1,2,3,4} \
 --address 127.0.0.1:9000 --console-address 127.0.0.1:9001 >"$TMP/minio.log" 2>&1 &
SERVER_PID=$!
admin(){ aws --endpoint-url http://127.0.0.1:9000 --region us-east-1 s3api "$@"; }
READY=0
for n in $(seq 1 90);do
  if admin list-buckets >/dev/null 2>&1;then READY=1;break;fi
  if ! kill -0 "$SERVER_PID" 2>/dev/null;then break;fi
  sleep 1
done
if test "$READY" != 1;then tail -n 40 "$TMP/minio.log" >&2;exit 1;fi
BUCKET=worm-r211-iam
admin create-bucket --bucket "$BUCKET" --object-lock-enabled-for-bucket >/dev/null
admin put-bucket-versioning --bucket "$BUCKET" --versioning-configuration Status=Enabled >/dev/null
admin put-object-lock-configuration --bucket "$BUCKET" \
 --object-lock-configuration '{"ObjectLockEnabled":"Enabled","Rule":{"DefaultRetention":{"Mode":"COMPLIANCE","Days":30}}}' >/dev/null
"$GOBIN/mc" alias set ephemeral http://127.0.0.1:9000 "$AWS_ACCESS_KEY_ID" "$AWS_SECRET_ACCESS_KEY" >/dev/null
python3 - "$ROOT" "$TMP" <<'PY'
import json,sys,pathlib
root,out=map(pathlib.Path,sys.argv[1:])
for role in ("writer","recovery"):
    text=(root/"docs"/"policies"/f"worm-{role}-iam.example.json").read_text()
    text=text.replace("__BUCKET__","worm-r211-iam").replace("__PREFIX__","ci/r211")
    policy=json.loads(text)
    # MinIO 2025 does not implement AWS IAM s3:PutObjectAcl. Keep the
    # production template strict, but remove only this unsupported DENY
    # action from the disposable MinIO fixture. Actual DELETE, PUT,
    # bucket-admin and versioned GET denials are tested against the server.
    for rule in policy["Statement"]:
        if rule["Effect"]=="Deny":
            rule["Action"]=[name for name in rule["Action"] if name!="s3:PutObjectAcl"]
            assert rule["Action"]
    (out/f"{role}.json").write_text(json.dumps(policy))
PY
WRITER="ciwriter$(openssl rand -hex 5)"
RECOVERY="cirecovery$(openssl rand -hex 5)"
WPASS="$(openssl rand -hex 24)"
RPASS="$(openssl rand -hex 24)"
"$GOBIN/mc" admin policy create ephemeral mb-ci-writer "$TMP/writer.json" >/dev/null
"$GOBIN/mc" admin policy create ephemeral mb-ci-recovery "$TMP/recovery.json" >/dev/null
"$GOBIN/mc" admin user add ephemeral "$WRITER" "$WPASS" >/dev/null
"$GOBIN/mc" admin user add ephemeral "$RECOVERY" "$RPASS" >/dev/null
"$GOBIN/mc" admin policy attach ephemeral mb-ci-writer --user="$WRITER" >/dev/null
"$GOBIN/mc" admin policy attach ephemeral mb-ci-recovery --user="$RECOVERY" >/dev/null
writer_api(){
  env AWS_ACCESS_KEY_ID="$WRITER" AWS_SECRET_ACCESS_KEY="$WPASS" \
   aws --endpoint-url http://127.0.0.1:9000 --region us-east-1 s3api "$@"
}
recovery_api(){
  env AWS_ACCESS_KEY_ID="$RECOVERY" AWS_SECRET_ACCESS_KEY="$RPASS" \
   aws --endpoint-url http://127.0.0.1:9000 --region us-east-1 s3api "$@"
}
writer(){
  env -u AWS_ACCESS_KEY_ID -u AWS_SECRET_ACCESS_KEY -u AWS_SESSION_TOKEN \
    MB_WORM_WRITER_ACCESS_KEY_ID="$WRITER" MB_WORM_WRITER_SECRET_ACCESS_KEY="$WPASS" \
    "$NATIVE" vault-worm "$@"
}
recovery(){
  env -u AWS_ACCESS_KEY_ID -u AWS_SECRET_ACCESS_KEY -u AWS_SESSION_TOKEN \
    MB_WORM_RECOVERY_ACCESS_KEY_ID="$RECOVERY" MB_WORM_RECOVERY_SECRET_ACCESS_KEY="$RPASS" \
    "$NATIVE" vault-worm "$@"
}
deny(){
 if "$@" >"$TMP/denied.log" 2>&1;then echo "FAIL IAM allowed forbidden request" >&2;exit 1;fi
 if ! grep -Eiq 'AccessDenied|Forbidden|403|not authorized' "$TMP/denied.log";then
   echo "FAIL denied without real IAM 403" >&2;sed -n '1,12p' "$TMP/denied.log" >&2;exit 1
 fi
}
age-keygen -o "$TMP/identity" >/dev/null 2>&1
age-keygen -o "$TMP/wrong" >/dev/null 2>&1
PUB="$(age-keygen -y "$TMP/identity")"
export PUB TMP
python3 - <<'PY'
import json,os
json.dump({"provider":"minio","endpoint":"http://127.0.0.1:9000",
 "region":"us-east-1","bucket":"worm-r211-iam","prefix":"ci/r211",
 "recipient":os.environ["PUB"],"retention_days":2,
 "allow_loopback_http_for_testing":True},open(os.environ["TMP"]+"/config.json","w"))
PY
mkdir -p "$TMP/source"
echo 'immutable two-user backup acceptance' > "$TMP/source/probe"
writer preflight --config "$TMP/config.json" > "$TMP/preflight.json"
writer backup --config "$TMP/config.json" --source "$TMP/source" > "$TMP/receipt.json"
ID="$(jq -er .record.id "$TMP/receipt.json")"
MV="$(jq -er .record.manifest_version "$TMP/receipt.json")"
AV="$(jq -er .record.archive_version "$TMP/receipt.json")"
jq -e '.attestation.recovery_verified==false' "$TMP/receipt.json" >/dev/null
OBJECT="ci/r211/snapshots/$ID.tar.gz.age"
MANIFEST="ci/r211/manifests/$ID.json"
deny writer_api get-object --bucket "$BUCKET" --key "$OBJECT" --version-id "$AV" "$TMP/leak.age"
deny writer_api delete-object --bucket "$BUCKET" --key "$OBJECT"
deny writer_api delete-object --bucket "$BUCKET" --key "$OBJECT" --version-id "$AV"
deny writer_api list-object-versions --bucket "$BUCKET"
deny writer_api put-bucket-policy --bucket "$BUCKET" --policy "file://$TMP/writer.json"
deny recovery_api put-object --bucket "$BUCKET" --key ci/r211/snapshots/unauthorized --body "$TMP/source/probe"
deny recovery_api delete-object --bucket "$BUCKET" --key "$MANIFEST"
deny recovery_api delete-object --bucket "$BUCKET" --key "$OBJECT" --version-id "$AV"
deny recovery_api list-object-versions --bucket "$BUCKET"
recovery_api get-object --bucket "$BUCKET" --key "$OBJECT" --version-id "$AV" "$TMP/readback.age" >/dev/null
test -s "$TMP/readback.age"
recovery verify --config "$TMP/config.json" --id "$ID" \
 --manifest-version "$MV" --identity "$TMP/identity" > "$TMP/verify.json"
jq -e '.attestation.recovery_verified==true' "$TMP/verify.json" >/dev/null
recovery restore --config "$TMP/config.json" --id "$ID" \
 --manifest-version "$MV" --identity "$TMP/identity" \
 --destination "$TMP/restore" >/dev/null
cmp "$TMP/source/probe" "$TMP/restore/multi-backup/s3-vault/$ID/probe"
if recovery verify --config "$TMP/config.json" --id "$ID" \
 --manifest-version "$MV" --identity "$TMP/wrong" >/dev/null 2>&1;then
 echo 'FAIL wrong decryption key accepted' >&2;exit 1
fi
if recovery restore --config "$TMP/config.json" --id "$ID" \
 --manifest-version "$MV" --identity "$TMP/identity" \
 --destination "$TMP/restore" >/dev/null 2>&1;then
 echo 'FAIL overwrite accepted' >&2;exit 1
fi
echo 'PASS REAL MinIO independent non-admin writer/recovery IAM denial, COMPLIANCE retention and age restore'
# Dedicated CA and TLS front end for real signed module acceptance.
# SigV4 Host is preserved exactly. The legacy HTTP fixture remains isolated.
openssl req -x509 -newkey rsa:3072 -nodes -sha256 -days 2 -subj '/CN=MB r477 disposable MinIO CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout "$TMP/ca.key" -out "$TMP/ca.crt" >/dev/null 2>&1
openssl req -newkey rsa:2048 -nodes -sha256 -subj /CN=localhost -keyout "$TMP/tls.key" -out "$TMP/tls.csr" >/dev/null 2>&1
printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n' > "$TMP/tls.ext"
openssl x509 -req -in "$TMP/tls.csr" -CA "$TMP/ca.crt" -CAkey "$TMP/ca.key" -CAcreateserial -days 1 -sha256 -extfile "$TMP/tls.ext" -out "$TMP/tls.crt" >/dev/null 2>&1
openssl verify -purpose sslserver -CAfile "$TMP/ca.crt" "$TMP/tls.crt"
sudo install -m 0644 "$TMP/ca.crt" "$TLS_CA"
sudo update-ca-certificates >/dev/null
cat > "$TMP/nginx.conf" <<EOF
worker_processes 1;
pid $TMP/nginx.pid;
error_log $TMP/nginx.error warn;
events { worker_connections 128; }
http {
  client_max_body_size 120m;
  server {
    listen 127.0.0.1:9443 ssl;
    ssl_certificate $TMP/tls.crt;
    ssl_certificate_key $TMP/tls.key;
    ssl_protocols TLSv1.2 TLSv1.3;
    location / {
      proxy_pass http://127.0.0.1:9000;
      proxy_http_version 1.1;
      proxy_set_header Host \$http_host;
      proxy_request_buffering off;
      proxy_read_timeout 180s;
    }
  }
}
EOF
sudo nginx -c "$TMP/nginx.conf" -p "$TMP/"
curl -fsS https://localhost:9443/minio/health/live >/dev/null
CLI="$NATIVE";MB_TASK_HOST="$ROOT/rust/target/debug/multi-backup-plugin-host"
source "$ROOT/scripts/ci/signed-task-fixture.sh"
mkdir -m 700 "$TMP/signed-worm-runtime" "$TMP/signed-s3-runtime" "$TMP/signed-source" "$TMP/signed-recovery" "$TMP/signed-store"
cp "$TMP/source/probe" "$TMP/signed-source/probe"
jq '.endpoint="https://localhost:9443"|.allow_loopback_http_for_testing=false' "$TMP/config.json" > "$TMP/signed-worm-config.json"
jq -n --arg a "$WRITER" --arg s "$WPASS" '{access_key:$a,secret_key:$s}' > "$TMP/signed-writer-key.json"
jq -n --arg a "$RECOVERY" --arg s "$RPASS" '{access_key:$a,secret_key:$s}' > "$TMP/signed-recovery-key.json"
for access in archive-write recovery-read;do
 if [[ "$access" == archive-write ]];then key="$TMP/signed-writer-key.json";else key="$TMP/signed-recovery-key.json";fi
 jq -n --arg c "$TMP/signed-worm-config.json" --arg k "$key" '{config:$c,credential:$k}' > "$TMP/worm-$access-inner.json"
 jq -n --arg a "$access" --arg c "$TMP/worm-$access-inner.json" '{provider:"anti-ransomware-vault",access:$a,config:$c}' > "$TMP/worm-$access.json"
done
MB_TASK_ID=anti-ransomware-vault;MB_TASK_ROOT="$TMP/signed-worm-runtime"
mb_sign_fixture "$MB_TASK_ID" "$ROOT/rust/target/release/libmulti_backup_plugin_anti_ransomware_vault.so" "$MB_TASK_ROOT" '["b-out","r-in"]'
WRITE=$(jq -n --arg p "$TMP/worm-archive-write.json" --arg s "$TMP/signed-source" --arg c "NEW-WORM:https://localhost:9443:$BUCKET:ci/r211" '{profile:$p,source:$s,confirm:$c}')
signed_task(){ env -u AWS_ACCESS_KEY_ID -u AWS_SECRET_ACCESS_KEY -u AWS_SESSION_TOKEN -u MB_WORM_WRITER_ACCESS_KEY_ID -u MB_WORM_WRITER_SECRET_ACCESS_KEY -u MB_WORM_RECOVERY_ACCESS_KEY_ID -u MB_WORM_RECOVERY_SECRET_ACCESS_KEY bash -c 'source "$1"; shift; mb_task "$@"' _ "$ROOT/scripts/ci/signed-task-fixture.sh" "$@"; }
export CLI MB_TASK_HOST MB_TASK_ROOT MB_TASK_ID
if signed_task b-out "$(jq '.confirm="wrong"' <<<"$WRITE")" >/dev/null 2>&1;then echo 'FAIL wrong signed WORM confirmation';exit 1;fi
signed_task b-out "$WRITE" > "$TMP/signed-worm.json"
jq -e '.compliance_locked and (.writer_received_age_identity|not) and (.recovery_verified|not)' "$TMP/signed-worm.json"
jq .record "$TMP/signed-worm.json" > "$TMP/pinned-worm.json"
WID=$(jq -er .id "$TMP/pinned-worm.json");WMV=$(jq -er .manifest_version "$TMP/pinned-worm.json");WAV=$(jq -er .archive_version "$TMP/pinned-worm.json")
deny writer_api get-object --bucket "$BUCKET" --key "ci/r211/snapshots/$WID.tar.gz.age" --version-id="$WAV" "$TMP/signed-leak.age"
deny recovery_api delete-object --bucket "$BUCKET" --key "ci/r211/snapshots/$WID.tar.gz.age" --version-id="$WAV"
VERIFY=$(jq -n --arg p "$TMP/worm-recovery-read.json" --arg r "$TMP/pinned-worm.json" --arg k "$TMP/identity" --arg c "VERIFY-WORM:$WID:$WMV" '{operation:"worm-verify-v1",profile:$p,receipt:$r,identity:$k,confirm:$c}')
signed_task r-in "$VERIFY" > "$TMP/signed-worm-verified.json"
jq -e '.verified and .compliance_locked and (.plaintext_published|not)' "$TMP/signed-worm-verified.json"
if signed_task r-in "$(jq --arg k "$TMP/wrong" '.identity=$k' <<<"$VERIFY")" >/dev/null 2>&1;then echo 'FAIL wrong WORM key';exit 1;fi
DEST="$TMP/signed-recovery/worm"
GET=$(jq -n --arg p "$TMP/worm-recovery-read.json" --arg r "$TMP/pinned-worm.json" --arg k "$TMP/identity" --arg d "$DEST" --arg c "RECOVER-WORM:$WID:$DEST" '{profile:$p,receipt:$r,identity:$k,destination:$d,confirm:$c}')
signed_task r-in "$GET" > "$TMP/signed-worm-restored.json"
jq -e '.verified and .create_only and .compliance_locked' "$TMP/signed-worm-restored.json"
cmp "$TMP/signed-source/probe" "$DEST/multi-backup/s3-vault/$WID/probe"
if signed_task r-in "$GET" >/dev/null 2>&1;then echo 'FAIL signed WORM overwrite';exit 1;fi
echo 'PASS genuine TLS MinIO signed WORM writer, pinned verify-only and recovery with distinct non-admin principals'
# Real S3 version-pinned streaming and target publication on separate
# versioned but non-WORM destination bucket. Lab admin only, not IAM cert.
admin create-bucket --bucket mb-r477-recovery >/dev/null
admin put-bucket-versioning --bucket mb-r477-recovery --versioning-configuration Status=Enabled >/dev/null
KEY=ci/r211/r477-source.bin
dd if=/dev/urandom of="$TMP/signed-source.bin" bs=1024 count=512 status=none
V=$(admin put-object --bucket "$BUCKET" --key "$KEY" --body "$TMP/signed-source.bin" --query VersionId --output text)
test -n "$V";test "$V" != null;test "$V" != None
admin put-object --bucket "$BUCKET" --key "$KEY" --body "$TMP/source/probe" >/dev/null
SHA=$(sha256sum "$TMP/signed-source.bin"|cut -d' ' -f1);BYTES=$(stat -c %s "$TMP/signed-source.bin")
jq '.bucket="mb-r477-recovery"' "$TMP/signed-worm-config.json" > "$TMP/signed-target-config.json"
jq -n --arg a "$AWS_ACCESS_KEY_ID" --arg s "$AWS_SECRET_ACCESS_KEY" '{access_key:$a,secret_key:$s}' > "$TMP/signed-s3-key.json"
for access in backup-read restore-write;do
 if [[ "$access" == backup-read ]];then cfg="$TMP/signed-worm-config.json";else cfg="$TMP/signed-target-config.json";fi
 jq -n --arg c "$cfg" --arg k "$TMP/signed-s3-key.json" --arg a "$access" '{provider:"s3",access:$a,config:$c,credential:$k}' > "$TMP/s3-$access.json"
done
MB_TASK_ID=s3;MB_TASK_ROOT="$TMP/signed-s3-runtime"
mb_sign_fixture s3 "$ROOT/rust/target/release/libmulti_backup_plugin_s3.so" "$MB_TASK_ROOT" '["b-in","r-out"]'
"$CLI" storage init --root "$TMP/signed-store" --recipient "$PUB"
SID=$("$CLI" recovery identify --root "$TMP/signed-store" --identity "$TMP/identity")
BIN=$(jq -n --arg p "$TMP/s3-backup-read.json" --arg k "$TMP/identity" --arg r "$TMP/signed-store" --arg sid "$SID" --arg v "$V" --arg sha "$SHA" --argjson bytes "$BYTES" '{operation:"s3-chunk-backup-v1",profile:$p,root:$r,identity:$k,storage_id:$sid,object:"r477-source.bin",version:$v,label:"signed version",expected_bytes:$bytes,expected_sha256:$sha,top_namespace:"project"}')
signed_task b-in "$BIN" > "$TMP/signed-s3-in.json"
BID=$(jq -er '.id|select(length==64)' "$TMP/signed-s3-in.json")
"$CLI" storage verify-chain --root "$TMP/signed-store" --identity "$TMP/identity" --id "$BID"
"$CLI" storage restore --root "$TMP/signed-store" --identity "$TMP/identity" --id "$BID" --destination "$TMP/signed-recovery/s3-local"
cmp "$TMP/signed-source.bin" "$TMP/signed-recovery/s3-local/project/s3/$BUCKET/$KEY"
for bad in "$(jq '.expected_bytes-=1' <<<"$BIN")" "$(jq --arg s "$(printf '%064d' 0)" '.expected_sha256=$s' <<<"$BIN")" "$(jq '.version="null"' <<<"$BIN")";do
 if signed_task b-in "$bad" >/dev/null 2>&1;then echo 'FAIL invalid pinned signed S3 source';exit 1;fi
done
ROUT=$(jq --arg p "$TMP/s3-restore-write.json" --arg cfg "$TMP/signed-worm-config.json" --arg b "$BID" --arg c "NEW-S3:https://localhost:9443:mb-r477-recovery:ci/r211/restored/r477.bin" 'del(.version,.label)|.operation="s3-chunk-restore-v1"|.profile=$p|.source_config=$cfg|.backup_id=$b|.new_key="restored/r477.bin"|.confirm=$c' <<<"$BIN")
if signed_task r-out "$(jq '.confirm="wrong"' <<<"$ROUT")" >/dev/null 2>&1;then echo 'FAIL wrong signed S3 confirmation';exit 1;fi
signed_task r-out "$ROUT" > "$TMP/signed-s3-out.json"
RVER=$(jq -er 'select(.create_only and .independent_version_readback and (.plaintext_spool|not))|.version_id' "$TMP/signed-s3-out.json")
admin get-object --bucket mb-r477-recovery --key ci/r211/restored/r477.bin --version-id="$RVER" "$TMP/signed-s3-readback" >/dev/null
cmp "$TMP/signed-source.bin" "$TMP/signed-s3-readback"
if signed_task r-out "$ROUT" >/dev/null 2>&1;then echo 'FAIL signed S3 overwrite';exit 1;fi
echo 'PASS genuine TLS MinIO signed version-pinned chunk B-In and exclusive R-Out with independent version readback'
echo 'LIMIT no physical 3-host root/storage-loss or cross-provider IAM portability certification'
