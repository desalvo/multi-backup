#!/usr/bin/env bash
# Real upstream rclone HDFS integration server. Disposable isolated host;
# the old upstream fixture is not a production HDFS distribution.
set -Eeuo pipefail
umask 077
[[ "$RUNNER_ENVIRONMENT" == github-hosted && "$GITHUB_ACTIONS" == true ]]
root="$PWD"
cli="$root/rust/target/debug/multi-backup-native"
test -x "$cli"
work="$(mktemp -d)"
ct="mb-hdfs-r242-$$"
mkdir -p "$root/hdfs-evidence"
evidence="$root/hdfs-evidence"
cleanup(){
  docker logs "$ct" > "$evidence/hdfs-server.log" 2>&1 || :
  docker rm -f "$ct" >/dev/null 2>&1 || :
  rm -rf "$work"
}
trap cleanup EXIT
# Upstream's documented real integration image; record resolved immutable digest.
image="rclone/test-hdfs@sha256:7f62d4970ee78a178f1900614eaed88ec7a2ef0cf52c776d59094874a9c2bfc7"
docker pull "$image"
docker image inspect "$image" --format '{{json .RepoDigests}}' > "$evidence/image-resolved.json"
[[ "$image" =~ ^rclone/test-hdfs@sha256:[a-f0-9]{64}$ ]]
printf '%s\n' "$image" > "$evidence/image.txt"
docker run -d --name "$ct" --hostname rclone-hdfs -e KERBEROS=true \
  -p 127.0.0.1:8020:8020 -p 127.0.0.1:9866:9866 \
  -p 127.0.0.1:88:88/tcp -p 127.0.0.1:88:88/udp "$image" >/dev/null
export KRB5_CONFIG="$work/krb5.conf" KRB5CCNAME="FILE:$work/ccache"
cat > "$KRB5_CONFIG" <<'CFG'
[libdefaults]
 default_realm = KERBEROS.RCLONE
 dns_lookup_realm = false
 dns_lookup_kdc = false
[realms]
 KERBEROS.RCLONE = {
   kdc = 127.0.0.1
 }
CFG
cat > "$work/rclone.conf" <<'CFG'
[hdfs]
type = hdfs
namenode = 127.0.0.1:8020
service_principal_name = hdfs/localhost
data_transfer_protection = privacy
CFG
for _ in $(seq 1 60);do
  if printf 'user\n' | timeout 5 kinit user@KERBEROS.RCLONE >/dev/null 2>&1;then break;fi
  sleep 2
done
klist -s
for _ in $(seq 1 60);do
  if timeout 8 rclone --config "$work/rclone.conf" lsd hdfs: >/dev/null 2>&1;then break;fi
  sleep 2
done
rclone --config "$work/rclone.conf" lsd hdfs:
docker exec "$ct" hdfs version > "$evidence/hadoop-version.txt"
rclone version > "$evidence/rclone-version.txt"
mkdir "$work/private"
dd if=/dev/urandom of="$work/source.bin" bs=1024 count=512 status=none
# A responding NameNode does not imply a registered, writable DataNode.
# Require an actual privacy-protected block write and independent byte readback.
# Each attempt uses a new disposable name; no overwrite or retry of app data.
ready=false
for attempt in $(seq 1 60); do
  probe="mb-readiness-$attempt.bin"
  if timeout 20 rclone --config "$work/rclone.conf" --retries 1 --low-level-retries 1 copyto "$work/source.bin" "hdfs:$probe" >> "$evidence/datanode-readiness.log" 2>&1 &&
     timeout 20 rclone --config "$work/rclone.conf" cat "hdfs:$probe" 2>> "$evidence/datanode-readiness.log" | cmp -s "$work/source.bin" -; then
    ready=true
    break
  fi
  sleep 3
done
if ! "$ready"; then
  docker exec "$ct" hdfs dfsadmin -report > "$evidence/datanode-report.txt" 2>&1 || :
  echo 'No usable authenticated HDFS DataNode after bounded write/read probes' >&2
  exit 1
fi
# Reuse the independently verified immutable test input.
test -n "$probe"
docker exec "$ct" hdfs dfs -cat "/$probe" | cmp "$work/source.bin" -
hash="$(sha256sum "$work/source.bin" | cut -d' ' -f1)"
age-keygen -o "$work/private/key" >/dev/null 2>&1
recipient="$(age-keygen -y "$work/private/key")"
cfg="$work/rclone.conf"
"$cli" plugins cloud-file-import --config "$cfg" --provider hdfs --path "$probe" \
  --recipient "$recipient" --expected-sha256 "$hash" --destination "$work/private/import.age" \
  --max-bytes 1048576 --json > "$evidence/import.json"
age -d -i "$work/private/key" "$work/private/import.age" | cmp "$work/source.bin" -
cipher_hash="$(sha256sum "$work/private/import.age" | cut -d' ' -f1)"
# Qualify a pre-provisioned destination directory and the same throttled
# rclone transport as the app. Only disposable probes may be retried.
# Never retry an ambiguous application write or suppress its failure.
rclone --config "$cfg" --retries 1 mkdir hdfs:Backups
write_ready=false
for attempt in $(seq 1 12); do
  target="Backups/transport-probe-$attempt.age"
  if timeout 30 rclone --config "$cfg" --retries 1 --disable-http2 \
    --bwlimit 128k --transfers 1 --checkers 1 --multi-thread-streams 0 \
    copyto --ignore-existing "$work/private/import.age" "hdfs:$target" \
    >> "$evidence/datanode-readiness.log" 2>&1 &&
    timeout 30 rclone --config "$cfg" cat "hdfs:$target" 2>> "$evidence/datanode-readiness.log" |
    cmp -s "$work/private/import.age" -; then
    write_ready=true
    break
  fi
  sleep 3
done
if ! "$write_ready"; then
  docker exec "$ct" hdfs dfsadmin -report > "$evidence/datanode-report.txt" 2>&1 || :
  echo 'HDFS nested throttled ciphertext transport not ready' >&2
  exit 1
fi
"$cli" plugins cloud-file-upload --config "$cfg" --provider hdfs --directory Backups \
  --archive "$work/private/import.age" --identity "$work/private/key" --expected-sha256 "$cipher_hash" \
  --rate-bps 131072 --max-bytes 2097152 --json > "$evidence/upload.json"
path="$(jq -er .path "$evidence/upload.json")"
docker exec "$ct" hdfs dfs -cat "/$path" | cmp "$work/private/import.age" -
"$cli" plugins cloud-file-recover --config "$cfg" --provider hdfs --path "$path" \
  --identity "$work/private/key" --expected-sha256 "$cipher_hash" --destination "$work/private/recover.age" \
  --max-bytes 2097152 --json > "$evidence/recover.json"
age -d -i "$work/private/key" "$work/private/recover.age" | cmp "$work/source.bin" -
if "$cli" plugins cloud-file-recover --config "$cfg" --provider hdfs --path "$path" \
  --identity "$work/private/key" --expected-sha256 "$cipher_hash" --destination "$work/private/recover.age" >/dev/null 2>&1;then exit 1;fi
sed '/service_principal_name/d' "$cfg" > "$work/insecure.conf"
if "$cli" plugins cloud-file-import --config "$work/insecure.conf" --provider hdfs --path "$probe" \
  --recipient "$recipient" --expected-sha256 "$hash" --destination "$work/private/unsafe.age" >/dev/null 2>&1;then exit 1;fi
test ! -e "$work/private/unsafe.age"
printf '%s\n' "$GITHUB_SHA" > "$evidence/SOURCE_SHA"
echo 'PASS genuine Kerberos HDFS byte transfer with privacy, encrypted B-In/B-Out/R-In, independent Hadoop CLI readback and no-clobber' | tee "$evidence/PASS"
