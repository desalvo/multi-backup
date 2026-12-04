#!/usr/bin/env bash
# Actual OpenStack Swift packages, proxy/account/container/object services and
# three replicated devices on one disposable hosted VM. Not physical HA.
set -Eeuo pipefail
trap 'echo "Swift lab failed at line $LINENO" >&2' ERR
test "$GITHUB_ACTIONS" = true && test "$RUNNER_ENVIRONMENT" = github-hosted
umask 077
CLI="$(realpath rust/target/debug/multi-backup-native)"
W=$(mktemp -d)
PIDS=()
CA="/usr/local/share/ca-certificates/mb-swift-$RANDOM-$$.crt"
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 set +e
 for pid in "${PIDS[@]}";do kill "$pid" 2>/dev/null || true;done
 for pid in "${PIDS[@]}";do wait "$pid" 2>/dev/null || true;done
 sudo rm -f "$CA";sudo update-ca-certificates >/dev/null 2>&1 || true
 rm -rf "$W"
}
trap cleanup EXIT
mkdir "$W/conf" "$W/devices" "$W/cache"
for n in 1 2 3;do mkdir "$W/devices/d$n";done
cat > "$W/conf/swift.conf" <<EOF
[swift-hash]
swift_hash_path_prefix = $(openssl rand -hex 32)
swift_hash_path_suffix = $(openssl rand -hex 32)
[storage-policy:0]
name = default
default = yes
EOF
# The official daemon setup reads this conventional hash config. This is
# a disposable hosted VM only; never invoke on a real Swift installation.
sudo install -d /etc/swift
sudo install -m 0600 -o "$(id -u)" -g "$(id -g)" "$W/conf/swift.conf" /etc/swift/swift.conf
for entry in account:16000 container:16100 object:16200;do
 IFS=: read -r kind base <<< "$entry"
 builder="$W/conf/$kind.builder"
 swift-ring-builder "$builder" create 6 3 1 >/dev/null
 for n in 1 2 3;do
  port=$((base+n))
  swift-ring-builder "$builder" add "r1z$n-127.0.0.1:$port/d$n" 100 >/dev/null
 done
 swift-ring-builder "$builder" rebalance >/dev/null
 for n in 1 2 3;do
  port=$((base+n));cfg="$W/$kind-$n.conf"
  cat > "$cfg" <<EOF
[DEFAULT]
bind_ip = 127.0.0.1
bind_port = $port
workers = 0
user = $(id -un)
swift_dir = $W/conf
devices = $W/devices
mount_check = false
disable_fallocate = true
recon_cache_path = $W/cache
log_level = WARNING
[pipeline:main]
pipeline = $kind-server
[app:$kind-server]
use = egg:swift#$kind
EOF
  swift-"$kind"-server "$cfg" > "$W/$kind-$n.log" 2>&1 & PIDS+=($!)
 done
done
memcached -l 127.0.0.1 -p 16300 -U 0 > "$W/cache.log" 2>&1 & PIDS+=($!)
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj '/CN=Multi Backup isolated Swift CA' \
 -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' \
 -keyout "$W/ca-key.pem" -out "$W/ca.pem" >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj '/CN=localhost' \
 -keyout "$W/key.pem" -out "$W/server.csr" >/dev/null 2>&1
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'keyUsage=critical,digitalSignature,keyEncipherment' \
 'extendedKeyUsage=serverAuth' 'subjectAltName=DNS:localhost,IP:127.0.0.1' > "$W/server.ext"
openssl x509 -req -in "$W/server.csr" -CA "$W/ca.pem" -CAkey "$W/ca-key.pem" -CAcreateserial \
 -days 1 -extfile "$W/server.ext" -out "$W/cert.pem" >/dev/null 2>&1
sudo install -m 0644 "$W/ca.pem" "$CA";sudo update-ca-certificates >/dev/null
OWNER=$(openssl rand -hex 32);READER=$(openssl rand -hex 32);WRITER=$(openssl rand -hex 32)
cat > "$W/proxy.conf" <<EOF
[DEFAULT]
bind_ip = 127.0.0.1
bind_port = 16400
workers = 0
user = $(id -un)
swift_dir = $W/conf
cert_file = $W/cert.pem
key_file = $W/key.pem
log_level = WARNING
[pipeline:main]
pipeline = catch_errors gatekeeper healthcheck cache tempauth proxy-server
[filter:catch_errors]
use = egg:swift#catch_errors
[filter:gatekeeper]
use = egg:swift#gatekeeper
[filter:healthcheck]
use = egg:swift#healthcheck
[filter:cache]
use = egg:swift#memcache
memcache_servers = 127.0.0.1:16300
[filter:tempauth]
use = egg:swift#tempauth
user_mb_owner = $OWNER .admin
user_mb_reader = $READER
user_mb_writer = $WRITER
[app:proxy-server]
use = egg:swift#proxy
account_autocreate = true
allow_account_management = true
EOF
swift-proxy-server "$W/proxy.conf" > "$W/proxy.log" 2>&1 & PIDS+=($!)
ORIGIN=https://127.0.0.1:16400
for n in $(seq 1 60);do
 if curl --fail --silent --cacert "$W/ca.pem" "$ORIGIN/healthcheck" >/dev/null 2>&1;then break;fi;sleep 1
done
curl --fail --silent --show-error --cacert "$W/ca.pem" "$ORIGIN/healthcheck" >/dev/null || {
 for log in "$W/"*.log;do echo "Diagnostic $(basename "$log")";tail -10 "$log";done;exit 1;
}
auth(){
 local name="$1" key="$2"
 printf 'header = "X-Auth-User: mb:%s"\nheader = "X-Auth-Key: %s"\n' "$name" "$key" > "$W/$name.auth"
 curl --fail --silent --show-error --cacert "$W/ca.pem" --config "$W/$name.auth" \
   -D "$W/$name.headers" -o /dev/null "$ORIGIN/auth/v1.0"
 awk 'BEGIN{IGNORECASE=1} /^X-Auth-Token:/{gsub("\r","",$2);print $2}' "$W/$name.headers" > "$W/$name.token"
 test -s "$W/$name.token"
 printf 'header = "X-Auth-Token: %s"\n' "$(cat "$W/$name.token")" > "$W/$name.curl"
}
auth owner "$OWNER";auth reader "$READER";auth writer "$WRITER"
URL="$ORIGIN/v1/AUTH_mb"
request(){
 local who="$1";shift
 curl --fail --silent --show-error --cacert "$W/ca.pem" --config "$W/$who.curl" "$@"
}
for c in source archive recovery;do
 request owner -X PUT -H 'X-Container-Read: mb:reader,mb:writer' -H 'X-Container-Write: mb:writer' "$URL/$c" >/dev/null
done
dd if=/dev/urandom of="$W/source.bin" bs=1M count=2 status=none
request owner -X PUT -T "$W/source.bin" "$URL/source/data.bin" >/dev/null
profile(){
 local container="$1" token="$2" name="$3"
 jq -n --arg storage_url "$URL" --arg container "$container" --arg token_file "$W/$token.token" \
 '{storage_url:$storage_url,account:"AUTH_mb",container:$container,token_file:$token_file}' > "$W/$name.json"
}
profile source reader source
profile archive reader archive-reader
profile recovery reader recovery-reader
for c in archive recovery;do
 profile "$c" writer "$c-writer"
 printf 'SWIFT-SINGLE-WRITER:%s:AUTH_mb/%s\n' "$URL" "$c" > "$W/$c.lock";chmod 0600 "$W/$c.lock"
 DEV=$(stat -c %d "$W/$c.lock");INO=$(stat -c %i "$W/$c.lock")
 jq --arg lock "$W/$c.lock" --argjson dev "$DEV" --argjson ino "$INO" \
 '.single_writer_lock=$lock|.lock_dev=$dev|.lock_ino=$ino' "$W/$c-writer.json" > "$W/$c.json"
done
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
SHA=$(sha256sum "$W/source.bin"|cut -d' ' -f1);BYTES=$(stat -c %s "$W/source.bin")
ETAG=$(md5sum "$W/source.bin"|cut -d' ' -f1)
# Dynamic-only acceptance; no compiled adapter path.
  HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
  mkdir -m 700 "$W/incoming" "$W/incoming/swift"
  cp rust/target/release/libmulti_backup_plugin_swift.so "$W/incoming/swift/plugin.so"
  chmod 600 "$W/incoming/swift/plugin.so"
  openssl genpkey -algorithm ED25519 -out "$W/test-signer.pem"
  PUB=$(openssl pkey -in "$W/test-signer.pem" -pubout -outform DER | tail -c 32 | xxd -p -c 32)
  SIGNER=$(printf '%s' "$PUB" | xxd -r -p | sha256sum | cut -d' ' -f1)
  DIGEST=$(sha256sum "$W/incoming/swift/plugin.so"|cut -d' ' -f1)
  ARCH=$(uname -m);test "$ARCH" = x86_64 || test "$ARCH" = aarch64
  jq -n --arg arch "$ARCH" --arg digest "$DIGEST" '{id:"swift",version:"0.1.0",abi:1,os:"linux",arch:$arch,library:"plugin.so",sha256:$digest,roles:["b-in","b-out","r-in","r-out"]}' > "$W/incoming/swift/manifest.json"
  openssl pkeyutl -sign -inkey "$W/test-signer.pem" -rawin -in "$W/incoming/swift/manifest.json" -out "$W/incoming/swift/manifest.sig"
  rm "$W/test-signer.pem"
  jq -n --arg pub "$PUB" --arg signer "$SIGNER" --arg digest "$DIGEST" '{schema:1,keys:[$pub],approved:{swift:{version:"0.1.0",sha256:$digest,signer:$signer,roles:["b-in","b-out","r-in","r-out"]}},revoked_signers:[],revoked_digests:[]}' > "$W/policy.json"
  chmod 600 "$W/policy.json" "$W/incoming/swift/manifest.json" "$W/incoming/swift/manifest.sig"
  source scripts/ci/signed-task-fixture.sh
  mb_install_fixture swift "$W" "$DIGEST" "$HOST"
if "$CLI" plugins swift-object-backup --json >/dev/null 2>&1;then
 echo 'FAIL obsolete direct provider entry point accepted';exit 1
fi
task(){
 local role="$1" payload="$2" req
 req=$(mktemp "$W/request.XXXXXXXX")
 printf '%s' "$payload" > "$req"
 local rc=0
 "$CLI" plugins dynamic-execute --module-root "$W/modules" --policy "$W/policy.json" --module swift --role "$role" --host "$HOST" --request "$req" --timeout-seconds 120 --json || rc=$?
 rm -f "$req"
 return "$rc"
}
backup(){
  task b-in "$(jq -n --arg profile "$W/source.json" --arg etag "$1" --arg sha "$2" --argjson bytes "$BYTES" --arg recipient "$(age-keygen -y "$W/key")" --arg destination "$W/source.age" '{profile:$profile,object:"data.bin",etag:$etag,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')"
}
if backup "$(printf '%032d' 0)" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong ETag';exit 1;fi
if backup "$ETAG" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong hash';exit 1;fi
test ! -e "$W/source.age"
backup "$ETAG" "$SHA" > "$W/bin.json"
age -d -i "$W/key" "$W/source.age" | cmp "$W/source.bin" -
CSHA=$(sha256sum "$W/source.age"|cut -d' ' -f1);CBYTES=$(stat -c %s "$W/source.age")
ACONF="NEW-SWIFT-SINGLE-WRITER:$URL:AUTH_mb:archive:$(stat -c %d "$W/archive.lock"):$(stat -c %i "$W/archive.lock"):archive/fixture.age"
upload(){
  task b-out "$(jq -n --arg profile "$W/$1.json" --arg archive "$W/source.age" --arg identity "$2" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg confirm "$3" '{profile:$profile,object:"archive/fixture.age",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
jq --arg token "$W/reader.token" '.token_file=$token' "$W/archive.json" > "$W/forbidden.json"
if upload forbidden "$W/key" "$ACONF" >/dev/null 2>&1;then echo 'FAIL readonly token write';exit 1;fi
if upload archive "$W/wrong-key" "$ACONF" >/dev/null 2>&1;then echo 'FAIL wrong archive key';exit 1;fi
if upload archive "$W/key" WRONG >/dev/null 2>&1;then echo 'FAIL wrong target confirmation';exit 1;fi
# Distinguish an ACL denial from any accidental creation; independently
# prove the namespace is absent before valid publication.
for who in owner reader writer;do
 code=$(curl --silent --show-error --cacert "$W/ca.pem" --config "$W/$who.curl" -I -o /dev/null -w '%{http_code}' "$URL/archive/archive/fixture.age")
 echo "Swift pre-upload HEAD ($who): HTTP $code"
 test "$code" = 404 || { echo 'FAIL fresh archive key not proven absent';exit 1; }
done
upload archive "$W/key" "$ACONF" > "$W/bout.json"
AV=$(md5sum "$W/source.age"|cut -d' ' -f1)
request reader "$URL/archive/archive/fixture.age" -o "$W/independent.age"
cmp "$W/source.age" "$W/independent.age"
if upload archive "$W/key" "$ACONF" >/dev/null 2>&1;then echo 'FAIL duplicate B-Out';exit 1;fi
recover(){
  task r-in "$(jq -n --arg profile "$W/archive-reader.json" --arg etag "$AV" --arg identity "$1" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg destination "$W/recovered.age" '{profile:$profile,object:"archive/fixture.age",etag:$etag,identity:$identity,bytes:$bytes,sha256:$sha,destination:$destination}')"
}
if recover "$W/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong R-In key';exit 1;fi
recover "$W/key" > "$W/rin.json"
cmp "$W/source.age" "$W/recovered.age"
restore(){
  task r-out "$(jq -n --arg profile "$W/recovery.json" --arg object "$1" --arg archive "$W/recovered.age" --arg identity "$W/key" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "NEW-SWIFT-SINGLE-WRITER:$URL:AUTH_mb:recovery:$(stat -c %d "$W/recovery.lock"):$(stat -c %i "$W/recovery.lock"):$1" '{profile:$profile,object:$object,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
restore restored/data.bin > "$W/rout.json"
if restore restored/data.bin >/dev/null 2>&1;then echo 'FAIL duplicate R-Out';exit 1;fi
set +e
restore restored/race.bin > "$W/race1.json" 2>/dev/null & A=$!
restore restored/race.bin > "$W/race2.json" 2>/dev/null & B=$!
wait "$A";RA=$?;wait "$B";RB=$?
set -e
test "$(( (RA == 0) + (RB == 0) ))" = 1
for f in data.bin race.bin;do
 request reader "$URL/recovery/restored/$f" -o "$W/independent-$f";cmp "$W/source.bin" "$W/independent-$f"
done

# Fresh all-role protected server round trip, before revoking policy below.
MB_TASK_ROOT="$W"; MB_TASK_ID=swift; MB_TASK_HOST="$HOST"
source scripts/ci/signed-admin-media-fixture.sh
mb_server_start
mb_media_task b-in "$(jq -n --arg profile "$W/source.json" --arg etag "$ETAG" --arg sha "$SHA" --argjson bytes "$BYTES" --arg recipient "$(age-keygen -y "$W/key")" --arg destination "$W/admin-source.age" '{profile:$profile,object:"data.bin",etag:$etag,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')" > "$W/admin-bin.json"
age -d -i "$W/key" "$W/admin-source.age" | cmp "$W/source.bin" -
ACSHA=$(sha256sum "$W/admin-source.age"|cut -d' ' -f1); ACBYTES=$(stat -c %s "$W/admin-source.age")
ACONF_ADMIN="NEW-SWIFT-SINGLE-WRITER:$URL:AUTH_mb:archive:$(stat -c %d "$W/archive.lock"):$(stat -c %i "$W/archive.lock"):archive/admin.age"
mb_media_task b-out "$(jq -n --arg profile "$W/archive.json" --arg archive "$W/admin-source.age" --arg identity "$W/key" --argjson bytes "$ACBYTES" --arg sha "$ACSHA" --arg confirm "$ACONF_ADMIN" '{profile:$profile,object:"archive/admin.age",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')" > "$W/admin-bout.json"
AAV=$(md5sum "$W/admin-source.age"|cut -d' ' -f1)
request reader "$URL/archive/archive/admin.age" -o "$W/admin-independent.age"
cmp "$W/admin-source.age" "$W/admin-independent.age"
mb_media_task r-in "$(jq -n --arg profile "$W/archive-reader.json" --arg etag "$AAV" --argjson bytes "$ACBYTES" --arg sha "$ACSHA" --arg identity "$W/key" --arg destination "$W/admin-recovered.age" '{profile:$profile,object:"archive/admin.age",etag:$etag,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')" > "$W/admin-rin.json"
cmp "$W/admin-source.age" "$W/admin-recovered.age"
RCONF_ADMIN="NEW-SWIFT-SINGLE-WRITER:$URL:AUTH_mb:recovery:$(stat -c %d "$W/recovery.lock"):$(stat -c %i "$W/recovery.lock"):restored/admin.bin"
mb_media_task r-out "$(jq -n --arg profile "$W/recovery.json" --arg archive "$W/admin-recovered.age" --arg identity "$W/key" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "$RCONF_ADMIN" '{profile:$profile,object:"restored/admin.bin",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')" > "$W/admin-rout.json"
request reader "$URL/recovery/restored/admin.bin" -o "$W/admin-independent.bin"
cmp "$W/source.bin" "$W/admin-independent.bin"
mb_server_stop

 # A signed binary without an exact role grant cannot execute.
 jq '.approved.swift.roles=["b-in"]' "$W/policy.json" > "$W/denied.json"
 mv "$W/denied.json" "$W/policy.json"
 if restore restored/unauthorized.bin >/dev/null 2>&1;then echo 'FAIL unauthorized task';exit 1;fi
 echo 'PASS independently compiled signed Swift task ABI and role denial'
echo 'PASS genuine Swift TLS proxy/account/container/object three replicated devices, all four roles under one pinned writer lock, scoped ACL, independent readback and concurrent no-overwrite; no distributed fencing claim'
