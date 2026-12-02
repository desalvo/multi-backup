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
docker pull rclone/test-hdfs:latest
image="$(docker image inspect --format '{{index .RepoDigests 0}}' rclone/test-hdfs:latest)"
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
rclone --config "$work/rclone.conf" copyto "$work/source.bin" hdfs:source.bin
docker exec "$ct" hdfs dfs -cat /source.bin | cmp "$work/source.bin" -
hash="$(sha256sum "$work/source.bin" | cut -d' ' -f1)"
age-keygen -o "$work/private/key" >/dev/null 2>&1
recipient="$(age-keygen -y "$work/private/key")"
cfg="$work/rclone.conf"
"$cli" plugins cloud-file-import --config "$cfg" --provider hdfs --path source.bin \
  --recipient "$recipient" --expected-sha256 "$hash" --destination "$work/private/import.age" \
  --max-bytes 1048576 --json > "$evidence/import.json"
age -d -i "$work/private/key" "$work/private/import.age" | cmp "$work/source.bin" -
cipher_hash="$(sha256sum "$work/private/import.age" | cut -d' ' -f1)"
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
if "$cli" plugins cloud-file-import --config "$work/insecure.conf" --provider hdfs --path source.bin \
  --recipient "$recipient" --expected-sha256 "$hash" --destination "$work/private/unsafe.age" >/dev/null 2>&1;then exit 1;fi
test ! -e "$work/private/unsafe.age"
printf '%s\n' "$GITHUB_SHA" > "$evidence/SOURCE_SHA"
echo 'PASS genuine Kerberos HDFS byte transfer with privacy, encrypted B-In/B-Out/R-In, independent Hadoop CLI readback and no-clobber' | tee "$evidence/PASS"
