#!/usr/bin/env bash
# Genuine RustFS S3 WORM compatibility acceptance; no mock, no external endpoint.
set -Eeuo pipefail
umask 077
if [ "${GITHUB_ACTIONS:-}" != true ] || [ "${RUNNER_ENVIRONMENT:-}" != github-hosted ]; then
  echo "REFUSED: requires disposable GitHub hosted CI" >&2; exit 3
fi
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
NATIVE="$ROOT/rust/target/debug/multi-backup-native"
test -x "$NATIVE"
for dep in docker aws age-keygen python3 openssl;do command -v "$dep" >/dev/null;done
TMP="$(mktemp -d)"
CONTAINER="mb-rustfs-ci-$$"
IMAGE="docker.io/rustfs/rustfs:1.0.3"
cleanup(){ if declare -F mb_s3_lab_cleanup >/dev/null;then mb_s3_lab_cleanup;fi; docker rm -f "$CONTAINER" >/dev/null 2>&1 || :;rm -rf -- "$TMP"; }
trap cleanup EXIT
export AWS_ACCESS_KEY_ID="rustfs-ci-$(openssl rand -hex 8)"
export AWS_SECRET_ACCESS_KEY="$(openssl rand -hex 24)"
export AWS_DEFAULT_REGION=us-east-1 AWS_EC2_METADATA_DISABLED=true AWS_PAGER=""
docker pull "$IMAGE" >/dev/null
IMAGE_SHA="$(docker image inspect "$IMAGE" --format '{{.Id}}')"
docker run -d --rm --name "$CONTAINER" \
  --security-opt no-new-privileges:true -p 127.0.0.1:9000:9000 \
  --tmpfs /data:rw,nosuid,nodev,uid=10001,gid=10001,size=512m \
  -e RUSTFS_VOLUMES=/data -e RUSTFS_ADDRESS=0.0.0.0:9000 \
  -e RUSTFS_CONSOLE_ENABLE=false \
  -e RUSTFS_ACCESS_KEY="$AWS_ACCESS_KEY_ID" \
  -e RUSTFS_SECRET_KEY="$AWS_SECRET_ACCESS_KEY" "$IMAGE" >/dev/null
s3(){ aws --endpoint-url http://127.0.0.1:9000 --region us-east-1 s3api "$@"; }
ready=0
for n in $(seq 1 90);do
  if s3 list-buckets >/dev/null 2>&1;then ready=1;break;fi
  if [ "$(docker inspect -f '{{.State.Running}}' "$CONTAINER" 2>/dev/null || true)" != true ];then break;fi
  sleep 1
done
if [ "$ready" -ne 1 ];then
  echo "FAIL real RustFS server not healthy" >&2
  docker logs "$CONTAINER" --tail 65 >&2 || :
  exit 1
fi
echo "PASS real RustFS server started ($IMAGE_SHA)"
BUCKET=rustfs-ci-worm
CONTROL=rustfs-ci-control
s3 create-bucket --bucket "$BUCKET" --object-lock-enabled-for-bucket >/dev/null
s3 put-bucket-versioning --bucket "$BUCKET" --versioning-configuration Status=Enabled >/dev/null
s3 put-object-lock-configuration --bucket "$BUCKET" \
  --object-lock-configuration '{"ObjectLockEnabled":"Enabled","Rule":{"DefaultRetention":{"Mode":"COMPLIANCE","Days":30}}}' >/dev/null
s3 get-bucket-versioning --bucket "$BUCKET" --query Status --output text | grep -qx Enabled
s3 get-object-lock-configuration --bucket "$BUCKET" \
  --query 'ObjectLockConfiguration.Rule.DefaultRetention.Mode' --output text | grep -qx COMPLIANCE
s3 create-bucket --bucket "$CONTROL" >/dev/null
echo 'delete this unprotected control object' > "$TMP/delete-control.txt"
s3 put-object --bucket "$CONTROL" --key sentinel --body "$TMP/delete-control.txt" >/dev/null
s3 delete-object --bucket "$CONTROL" --key sentinel >/dev/null
if s3 head-object --bucket "$CONTROL" --key sentinel >/dev/null 2>&1;then
  echo "FAIL ordinary deletion did not work" >&2;exit 1
fi
age-keygen -o "$TMP/key.age" >/dev/null 2>&1
age-keygen -o "$TMP/wrong.age" >/dev/null 2>&1
PUB="$(age-keygen -y "$TMP/key.age")"
export PUB TMP
python3 - <<'PY'
import json,os
cfg={"provider":"rustfs","endpoint":"http://localhost:9000","region":"us-east-1",
 "bucket":"rustfs-ci-worm","prefix":"ci/rustfs/r050","recipient":os.environ["PUB"],
 "retention_days":2,"allow_loopback_http_for_testing":True}
with open(os.path.join(os.environ["TMP"],"rustfs.json"),"w") as f:json.dump(cfg,f)
cfg["bucket"]="rustfs-ci-control"
with open(os.path.join(os.environ["TMP"],"not-worm.json"),"w") as f:json.dump(cfg,f)
PY
source "$ROOT/scripts/ci/signed-s3-backend-fixture.sh"
mb_s3_lab_init "$TMP" "$NATIVE"
mb_s3_lab_retirement
mb_worm_lab_init
mb_worm_lab_preflight "$TMP/rustfs.json" b-out
mb_worm_lab_preflight "$TMP/rustfs.json" r-in
if mb_worm_lab_preflight "$TMP/not-worm.json" b-out >/dev/null 2>&1;then
  echo "FAIL RustFS unlocked bucket accepted as WORM" >&2;exit 1
fi
mkdir -p "$TMP/source/nested"
echo 'genuine RustFS S3 restore' > "$TMP/source/nested/hello.txt"
dd if=/dev/urandom of="$TMP/source/binary.bin" bs=1024 count=256 status=none
mb_worm_lab_backup "$TMP/rustfs.json" "$TMP/source" > "$TMP/record.json"
read -r ID VERSION < <(python3 - "$TMP/record.json" <<'PY'
import json,sys
r=json.load(open(sys.argv[1]));assert len(r["id"])==32 and r["archive_version"] not in ("","null",None)
print(r["id"],r["archive_version"])
PY
)
KEY="ci/rustfs/r050/snapshots/$ID.tar.gz.age"
MANIFEST="ci/rustfs/r050/manifests/$ID.json"
s3 get-object-retention --bucket "$BUCKET" --key "$KEY" --version-id "$VERSION" > "$TMP/retention-before.json"
MANIFEST_VER="$(s3 head-object --bucket "$BUCKET" --key "$MANIFEST" --query VersionId --output text)"
test -n "$MANIFEST_VER" && test "$MANIFEST_VER" != null && test "$MANIFEST_VER" != None
s3 get-object-retention --bucket "$BUCKET" --key "$MANIFEST" --version-id "$MANIFEST_VER" \
  --query Retention.Mode --output text | grep -qx COMPLIANCE
python3 - "$TMP/retention-before.json" <<'PY'
import datetime,json,sys
r=json.load(open(sys.argv[1]))["Retention"]
until=datetime.datetime.fromisoformat(r["RetainUntilDate"].replace("Z","+00:00"))
assert r["Mode"]=="COMPLIANCE"
assert (until-datetime.datetime.now(datetime.timezone.utc)).total_seconds()>86400
PY
mb_worm_lab_verify "$TMP/rustfs.json" "$TMP/record.json" "$TMP/key.age"
if mb_worm_lab_verify "$TMP/rustfs.json" "$TMP/record.json" "$TMP/wrong.age" >/dev/null 2>&1;then
  echo "FAIL incorrect age key accepted" >&2;exit 1
fi
mb_worm_lab_restore "$TMP/rustfs.json" "$TMP/record.json" "$TMP/key.age" "$TMP/restore"
# Native archive::create intentionally prefixes source members with
# multi-backup/s3-vault/<snapshot-id>; verify that exact namespace.
RESTORE_FILES="$TMP/restore/multi-backup/s3-vault/$ID"
test -d "$RESTORE_FILES"
cmp "$TMP/source/nested/hello.txt" "$RESTORE_FILES/nested/hello.txt"
cmp "$TMP/source/binary.bin" "$RESTORE_FILES/binary.bin"
if mb_worm_lab_restore "$TMP/rustfs.json" "$TMP/record.json" "$TMP/key.age" "$TMP/restore" >/dev/null 2>&1;then
  echo "FAIL overwrite accepted" >&2;exit 1
fi
if s3 delete-object --bucket "$BUCKET" --key "$KEY" --version-id "$VERSION" \
    >"$TMP/delete.log" 2>&1;then
  echo "FAIL RustFS deleted retained COMPLIANCE version" >&2;exit 1
fi
if ! grep -Eqi 'AccessDenied|Forbidden|403|retention|object.?lock' "$TMP/delete.log";then
  echo "FAIL delete failed without retention denial" >&2
  sed -n '1,15p' "$TMP/delete.log" >&2;exit 1
fi
SOON="$(date -u -d '+3 hours' +%Y-%m-%dT%H:%M:%SZ)"
if s3 put-object-retention --bucket "$BUCKET" --key "$KEY" --version-id "$VERSION" \
   --retention "Mode=COMPLIANCE,RetainUntilDate=$SOON" \
   >"$TMP/shorten.log" 2>&1;then
  echo "FAIL RustFS shortened COMPLIANCE retention" >&2;exit 1
fi
s3 get-object-retention --bucket "$BUCKET" --key "$KEY" --version-id "$VERSION" >"$TMP/retention-after.json"
python3 - "$TMP/retention-before.json" "$TMP/retention-after.json" <<'PY'
import datetime,json,sys
old,new=(json.load(open(p))["Retention"] for p in sys.argv[1:])
parse=lambda s:datetime.datetime.fromisoformat(s.replace("Z","+00:00"))
assert new["Mode"]=="COMPLIANCE"
assert parse(new["RetainUntilDate"])>=parse(old["RetainUntilDate"])
PY
mb_worm_lab_verify "$TMP/rustfs.json" "$TMP/record.json" "$TMP/key.age"
# A bare DELETE without versionId may create a delete marker and hide an
# immutable manifest. The independently escrowed version ID MUST still
# support verified age decryption and restore after this attack.
s3 delete-object --bucket "$BUCKET" --key "$MANIFEST" > "$TMP/delete-marker.json"
if s3 head-object --bucket "$BUCKET" --key "$MANIFEST" >/dev/null 2>&1;then
  echo "FAIL: RustFS did not hide current manifest with a delete marker" >&2;exit 1
fi
jq 'del(.manifest_version)' "$TMP/record.json" > "$TMP/missing-pin.json"
if mb_worm_lab_verify "$TMP/rustfs.json" "$TMP/missing-pin.json" "$TMP/key.age" >/dev/null 2>&1;then
  echo "FAIL: mutable manifest lookup unexpectedly ignored the delete marker" >&2;exit 1
fi
mb_worm_lab_verify "$TMP/rustfs.json" "$TMP/record.json" "$TMP/key.age"
mb_worm_lab_restore "$TMP/rustfs.json" "$TMP/record.json" "$TMP/key.age" "$TMP/pinned-restore"
cmp "$TMP/source/binary.bin" "$TMP/pinned-restore/multi-backup/s3-vault/$ID/binary.bin"
mb_worm_lab_negatives "$TMP/rustfs.json" "$TMP/record.json" "$TMP/key.age" "$TMP/source"
echo 'PASS actual RustFS immutable COMPLIANCE anti-ransomware vault, pinned age receipt, undeletable encrypted version, remote delete-marker rescue and verified NEW restore'
echo 'NOT CERTIFIED physical host loss, same-host root compromise, remote service compromise or key loss'

# r178 B-In: genuine pinned-version object import to age-encrypted chunk
# store, not a mock or mutable "latest version" read.
INPUT_KEY=ci/rustfs/r050/source-versioned.txt
printf 'Original versioned RustFS source bytes\n' > "$TMP/s3-original.txt"
OLD_VERSION="$(s3 put-object --bucket "$BUCKET" --key "$INPUT_KEY" \
  --body "$TMP/s3-original.txt" --query VersionId --output text)"
test -n "$OLD_VERSION" && test "$OLD_VERSION" != None && test "$OLD_VERSION" != null
printf 'New conflicting latest RustFS version\n' > "$TMP/s3-newer.txt"
s3 put-object --bucket "$BUCKET" --key "$INPUT_KEY" \
  --body "$TMP/s3-newer.txt" >/dev/null
DIGEST="$(sha256sum "$TMP/s3-original.txt" | cut -d' ' -f1)"
mkdir "$TMP/age-object-store"
"$NATIVE" storage init --root "$TMP/age-object-store" --recipient "$PUB"
BYTES=$(stat -c %s "$TMP/s3-original.txt")
mb_s3_lab_backup "$TMP/rustfs.json" source-versioned.txt "$OLD_VERSION" "$DIGEST" "$BYTES" "$TMP/age-object-store" "$TMP/key.age" "Pinned RustFS object" > "$TMP/imported.json"
IMPORTED_ID="$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1]))["id"])' "$TMP/imported.json")"
"$NATIVE" storage restore --root "$TMP/age-object-store" --identity "$TMP/key.age" \
  --id "$IMPORTED_ID" --destination "$TMP/object-recovery"
cmp "$TMP/s3-original.txt" \
  "$TMP/object-recovery/s3/$BUCKET/$INPUT_KEY"
if mb_s3_lab_backup "$TMP/rustfs.json" source-versioned.txt "$OLD_VERSION" "$(printf '%064d' 0)" "$BYTES" "$TMP/age-object-store" "$TMP/key.age" "Reject corrupt digest" >/dev/null 2>&1;then
  echo "FAIL: RustFS B-In accepted an independent mismatching SHA256" >&2
  exit 1
fi
echo "PASS: S3 B-In genuine RustFS old version pinned across newer write, SHA256 and age restore"
export MB_DR_CI_TMP="$TMP" MB_DR_CI_NATIVE="$NATIVE" MB_DR_CI_PUB="$PUB" \
  MB_DR_CI_KEY="$TMP/key.age" MB_DR_CI_BUCKET="$BUCKET"
bash "$ROOT/scripts/ci/db-disaster-rustfs-live.sh"
echo "PASS real RustFS versioned COMPLIANCE, verified age backup and pinned recovery after delete marker"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ];then
  {
    echo "### RustFS real S3 WORM acceptance"
    echo "- Image $IMAGE SHA $IMAGE_SHA"
    echo "- S3 versioning + COMPLIANCE retention and mandatory age restore: PASS"
    echo "- Unlocked control delete succeeded; version-specific delete and retention-shortening denied"
    echo "- Scope: one ephemeral RustFS server, not hardware/admin tamper resistance"
  } >> "$GITHUB_STEP_SUMMARY"
fi
