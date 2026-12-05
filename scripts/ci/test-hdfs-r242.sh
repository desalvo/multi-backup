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
  if mountpoint -q "$work/ram"; then sudo umount "$work/ram" || { echo 'HDFS private RAM unmount failed' >&2; return 1; }; fi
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
if [[ "${MB_HDFS_TEST_R_OUT_ONLY:-false}" == true ]]; then
# Native R-Out: authenticate the same raw age payload; actual Hadoop SDK
# executes in the pinned integration container, with the exact user ticket.
docker exec "$ct" mkdir -p /tmp/mb-r267-sdk
docker cp "$root/scripts/hdfs/MultiBackupHdfsRestore.java" "$ct:/tmp/mb-r267-sdk/MultiBackupHdfsRestore.java"
docker exec "$ct" sh -ec 'cd /tmp/mb-r267-sdk; javac -source 8 -target 8 -classpath "$(hadoop classpath --glob)" MultiBackupHdfsRestore.java; jar cf helper.jar MultiBackupHdfsRestore.class'
docker cp "$ct:/tmp/mb-r267-sdk/helper.jar" "$work/private/helper.jar"
chmod 0600 "$work/private/helper.jar"
helper_sha="$(sha256sum "$work/private/helper.jar" | cut -d' ' -f1)"
# Java 8 GSS in the upstream lab requires the forwardable/proxiable
# tickets requested by the container's own krb5.conf. The host MIT cache
# was issued with different flags and Java rejected the TGS request (101).
# Obtain a fresh ticket from the same real KDC inside the container.
printf 'user\n' | docker exec -i -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/ccache "$ct" kinit -f -p user@KERBEROS.RCLONE
docker exec "$ct" chmod 0600 /tmp/mb-r267-sdk/ccache
docker exec -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/ccache "$ct" klist -f > "$evidence/native-ticket-flags.txt"
grep -F 'user@KERBEROS.RCLONE' "$evidence/native-ticket-flags.txt"
# Verify a genuine Hadoop CLI using exactly this identity and cache before
# the application test. No fallback to the daemon's default login cache.
docker exec -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/ccache "$ct" hdfs dfs -ls hdfs://localhost:8020/ > "$evidence/native-hdfs-preflight.txt"
mkdir "$work/launcher"
export MB_HDFS_TEST_DIAGNOSTICS="$evidence/native-helper.log"
export MB_HDFS_TEST_CONTAINER="$ct" MB_HDFS_TEST_JAR="$work/private/helper.jar" MB_HDFS_TEST_JAR_SHA="$helper_sha"
cat > "$work/launcher/hadoop" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
test "$1" = jar
test "$2" = "$MB_HDFS_TEST_JAR"
test "$3" = MultiBackupHdfsRestore
test "$(sha256sum "$2" | cut -d' ' -f1)" = "$MB_HDFS_TEST_JAR_SHA"
test "$(docker exec "$MB_HDFS_TEST_CONTAINER" sha256sum /tmp/mb-r267-sdk/helper.jar | cut -d' ' -f1)" = "$MB_HDFS_TEST_JAR_SHA"
shift 2
exec docker exec -i -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/ccache "$MB_HDFS_TEST_CONTAINER" hadoop jar /tmp/mb-r267-sdk/helper.jar "$@" 2>> "$MB_HDFS_TEST_DIAGNOSTICS"
SH
chmod 0700 "$work/launcher/hadoop"
rclone --config "$cfg" --retries 1 mkdir hdfs:Backups
rclone --config "$cfg" lsd hdfs: | grep -F Backups
target="hdfs://localhost:8020/Backups/restored-r267.bin"
restore() {
 PATH="$work/launcher:$PATH" "$cli" plugins hdfs-file-restore --archive "$work/private/import.age" \
 --identity "$work/private/key" --expected-bytes 524288 --expected-sha256 "$hash" \
 --helper-jar "$work/private/helper.jar" --helper-sha256 "$helper_sha" \
 --target "$target" --principal user@KERBEROS.RCLONE --confirm-target "NEW-HDFS:user@KERBEROS.RCLONE:$target" --json
}
if ! restore > "$evidence/native-rout.json";then
  tail -50 "$evidence/native-helper.log" >&2 || :
  exit 1
fi
jq -e '.create_only and .independent_remote_readback and (.bytes == 524288)' "$evidence/native-rout.json"
docker exec "$ct" hdfs dfs -cat /Backups/restored-r267.bin | cmp "$work/source.bin" -
if restore > "$evidence/native-rout-duplicate.json" 2> "$evidence/native-rout-duplicate.log"; then
 echo "Unsafe duplicate HDFS R-Out accepted" >&2; exit 1
fi
docker exec "$ct" hdfs dfs -cat /Backups/restored-r267.bin | cmp "$work/source.bin" -
echo 'PASS genuine native HDFS R-Out, Kerberos principal, exclusive NameNode create and independent readback' | tee "$evidence/PASS_R_OUT"
# Exercise the new provider-scoped helper against the genuine NameNode.
# This is native SDK evidence only: broker admission remains denied.
docker cp "$root/scripts/hdfs/MultiBackupHdfsWrite.java" "$ct:/tmp/mb-r267-sdk/MultiBackupHdfsWrite.java"
docker exec "$ct" sh -ec 'cd /tmp/mb-r267-sdk; javac -source 8 -target 8 -classpath "$(hadoop classpath --glob)" MultiBackupHdfsWrite.java; jar cf write.jar MultiBackupHdfsWrite.class'
# Explicit RPC privacy for the new helper; use a private copy of the
# container's actual client configuration, not a daemon configuration change.
docker exec "$ct" sh -ec 'mkdir -m 700 /tmp/mb-r267-sdk/conf; cp -a "${HADOOP_CONF_DIR:-$HADOOP_HOME/etc/hadoop}/." /tmp/mb-r267-sdk/conf/'
docker cp "$ct:/tmp/mb-r267-sdk/conf/core-site.xml" "$work/private/native-core-site.xml"
python3 - "$work/private/native-core-site.xml" <<'PY'
import sys
import xml.etree.ElementTree as E
p=sys.argv[1]
t=E.parse(p)
root=t.getroot()
for item in list(root):
    if item.findtext("name")=="hadoop.rpc.protection":
        root.remove(item)
item=E.SubElement(root,"property")
E.SubElement(item,"name").text="hadoop.rpc.protection"
E.SubElement(item,"value").text="privacy"
t.write(p)
PY
docker cp "$work/private/native-core-site.xml" "$ct:/tmp/mb-r267-sdk/conf/core-site.xml"
# The upstream image originally advertises RPC integrity, not privacy.
# Replace only the exact disposable HDFS daemon processes, not the KDC or
# container supervisor. Avoid daemon wrapper PID-file/perfdata races.
docker exec "$ct" sh -ec '
 live_daemons() {
   for f in /proc/[0-9]*/cmdline;do
     test -r "$f" || continue
     if grep -zEqx "org\.apache\.hadoop\.hdfs\.server\.(namenode\.NameNode|datanode\.DataNode)" "$f" 2>/dev/null;then
       pid=${f#/proc/};pid=${pid%/cmdline}
       printf "%s\n" "$pid"
     fi
   done
 }
 for attempt in 1 2 3 4 5;do
   pids=$(live_daemons)
   test -n "$pids" || break
   for pid in $pids;do kill -TERM "$pid" 2>/dev/null || :;done
   sleep 2
 done
 pids=$(live_daemons)
 for pid in $pids;do kill -KILL "$pid" 2>/dev/null || :;done
 for attempt in 1 2 3 4 5;do
   test -n "$(live_daemons)" || break
   sleep 1
 done
 test -z "$(live_daemons)"
 cp /tmp/mb-r267-sdk/conf/core-site.xml "${HADOOP_CONF_DIR:-$HADOOP_HOME/etc/hadoop}/core-site.xml"
' > "$evidence/privacy-restart.log" 2>&1 || { cat "$evidence/privacy-restart.log" >&2; exit 1; }
# Foreground Hadoop commands run as detached container exec processes:
# never format, never reuse daemon PID files, preserve real on-disk data.
docker exec -d -e HADOOP_CONF_DIR=/tmp/mb-r267-sdk/conf "$ct" sh -ec 'exec hdfs namenode >/tmp/mb-r267-sdk/namenode-privacy.log 2>&1'
nn_ready=false
for attempt in $(seq 1 45);do
 if docker exec -e HADOOP_CONF_DIR=/tmp/mb-r267-sdk/conf -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/ccache "$ct" hdfs dfs -ls hdfs://localhost:8020/ >> "$evidence/privacy-preflight.log" 2>&1;then
   nn_ready=true;break
 fi
 sleep 2
done
if ! "$nn_ready";then
 docker exec "$ct" tail -100 /tmp/mb-r267-sdk/namenode-privacy.log >&2 || :
 echo 'Privacy NameNode did not start';exit 1
fi
docker exec -d -e HADOOP_CONF_DIR=/tmp/mb-r267-sdk/conf "$ct" sh -ec 'exec hdfs datanode >/tmp/mb-r267-sdk/datanode-privacy.log 2>&1'
privacy_ready=false
for attempt in $(seq 1 60);do
 if docker exec -e HADOOP_CONF_DIR=/tmp/mb-r267-sdk/conf -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/ccache "$ct" hdfs dfs -ls hdfs://localhost:8020/ >> "$evidence/privacy-preflight.log" 2>&1 &&
    docker exec -e HADOOP_CONF_DIR=/tmp/mb-r267-sdk/conf -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/ccache "$ct" hdfs dfs -cat "/$probe" 2>> "$evidence/privacy-preflight.log" | cmp -s "$work/source.bin" -;then
   privacy_ready=true;break
 fi
 sleep 2
done
if ! "$privacy_ready";then
 docker exec "$ct" tail -100 /tmp/mb-r267-sdk/namenode-privacy.log >&2 || :
 docker exec "$ct" tail -100 /tmp/mb-r267-sdk/datanode-privacy.log >&2 || :
 echo 'Disposable HDFS privacy RPC restart/preflight failed';exit 1
fi
docker exec "$ct" cat /tmp/mb-r267-sdk/namenode-privacy.log > "$evidence/privacy-namenode.log"
docker exec "$ct" cat /tmp/mb-r267-sdk/datanode-privacy.log > "$evidence/privacy-datanode.log"
native_write() {
 docker exec -i -e HADOOP_CONF_DIR=/tmp/mb-r267-sdk/conf -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/ccache "$ct" hadoop jar /tmp/mb-r267-sdk/write.jar MultiBackupHdfsWrite "$@"
}
for scope in archive restore;do
 if [[ "$scope" == archive ]];then
   input="$work/private/import.age"; target="hdfs://localhost:8020/Backups/archive-r389.age"
 else
   input="$work/source.bin"; target="hdfs://localhost:8020/Backups/restored-r389.bin"
 fi
 bytes="$(stat -c %s "$input")"
 native_write write "$target" user@KERBEROS.RCLONE "$bytes" "$scope" < "$input"
 native_write read "$target" user@KERBEROS.RCLONE "$bytes" "$scope" | cmp "$input" -
 if native_write write "$target" user@KERBEROS.RCLONE "$bytes" "$scope" < "$input";then echo 'FAIL native duplicate create';exit 1;fi
 native_write read "$target" user@KERBEROS.RCLONE "$bytes" "$scope" | cmp "$input" -
 echo "PASS genuine HDFS scoped SDK $scope exclusive create and independent readback (not signed broker)"
done


  if test "${MB_HDFS_TEST_WRITE_CANDIDATES:-false}" = true;then
    bash "$root/scripts/ci/hdfs-write-candidate-live.sh" "$root" "$ct" "$work/private" "$evidence" "$hash"
  fi
  printf '%s\n' "$GITHUB_SHA" > "$evidence/SOURCE_SHA"
  exit 0
fi
# The real signed module executes in the disposable host with a fresh,
# role-specific copy of the real KDC ticket cache. No fake Hadoop/rclone.
mkdir -m 700 "$work/ram"
sudo mount -t ramfs ramfs "$work/ram"
sudo chown "$(id -u):$(id -g)" "$work/ram"
chmod 0700 "$work/ram"
CLI="$cli"
MB_TASK_HOST="$root/rust/target/debug/multi-backup-plugin-host"
source "$root/scripts/ci/signed-task-fixture.sh"
MB_TASK_ID=hdfs;MB_TASK_ROOT="$work/signed";mkdir -m 700 "$MB_TASK_ROOT"
mb_sign_fixture hdfs "$root/rust/target/release/libmulti_backup_plugin_hdfs.so" "$MB_TASK_ROOT" '["b-in","r-in"]'
# Two separately provisioned caches (same disposable lab principal, not
# least-privilege separation evidence). Never upload ticket material.
cp "$work/ccache" "$work/private/backup-cache"
cp "$work/ccache" "$work/private/recovery-cache"
for access in backup-read recovery-read;do
  cache="$work/private/backup-cache"
  if test "$access" = recovery-read;then cache="$work/private/recovery-cache";fi
  cache_sha="$(sha256sum "$cache" | cut -d' ' -f1)"
  jq -n --arg a "$access" --arg c "$cache" --arg s "$cache_sha" --arg r "$work/ram" '{provider:"hdfs",access:$a,namenode:"127.0.0.1",port:8020,realm:"KERBEROS.RCLONE",kdc:"127.0.0.1",principal:"user@KERBEROS.RCLONE",service_host:"localhost",cache:$c,cache_sha256:$s,ram_stage:$r}' > "$work/private/$access.json"
done
signed_backup(){
  mb_task b-in "$(jq -n --arg p "$work/private/backup-read.json" --arg o "hdfs:$probe" --arg s "$1" --arg d "$work/private/signed-import.age" --arg r "$recipient" '{profile:$p,remote:$o,bytes:524288,sha256:$s,destination:$d,recipient:$r}')"
}
if signed_backup "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL signed HDFS wrong digest';exit 1;fi
test ! -e "$work/private/signed-import.age"
signed_backup "$hash" > "$evidence/signed-bin.json"
jq -e '.encrypted and .independent_readback and .kerberos_privacy_required' "$evidence/signed-bin.json"
age -d -i "$work/private/key" "$work/private/signed-import.age" | cmp "$work/source.bin" -
if signed_backup "$hash" >/dev/null 2>&1;then echo 'FAIL signed HDFS duplicate destination';exit 1;fi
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
if [[ "${MB_HDFS_TEST_SIGNED_READS_ONLY:-false}" == true ]];then
 # Independent genuine signed-read fixture: the already verified disposable
 # native upload is setup data, not a passing application B-Out test.
 path="$target"
else
 "$cli" plugins cloud-file-upload --config "$cfg" --provider hdfs --directory Backups \
  --archive "$work/private/import.age" --identity "$work/private/key" --expected-sha256 "$cipher_hash" \
  --rate-bps 131072 --max-bytes 2097152 --json > "$evidence/upload.json"
path="$(jq -er .path "$evidence/upload.json")"
fi
docker exec "$ct" hdfs dfs -cat "/$path" | cmp "$work/private/import.age" -
"$cli" plugins cloud-file-recover --config "$cfg" --provider hdfs --path "$path" \
  --identity "$work/private/key" --expected-sha256 "$cipher_hash" --destination "$work/private/recover.age" \
  --max-bytes 2097152 --json > "$evidence/recover.json"
age -d -i "$work/private/key" "$work/private/recover.age" | cmp "$work/source.bin" -
cipher_bytes="$(stat -c %s "$work/private/import.age")"
signed_recover(){
  mb_task r-in "$(jq -n --arg p "$work/private/recovery-read.json" --arg o "hdfs:$path" --arg s "$cipher_hash" --argjson b "$cipher_bytes" --arg d "$work/private/signed-recover.age" --arg k "$1" '{profile:$p,remote:$o,bytes:$b,sha256:$s,destination:$d,identity:$k}')"
}
age-keygen -o "$work/private/wrong-key" >/dev/null 2>&1
if signed_recover "$work/private/wrong-key" >/dev/null 2>&1;then echo 'FAIL signed HDFS wrong age key';exit 1;fi
test ! -e "$work/private/signed-recover.age"
signed_recover "$work/private/key" > "$evidence/signed-rin.json"
jq -e '.age_authenticated and .independent_readback and .kerberos_privacy_required' "$evidence/signed-rin.json"
cmp "$work/private/import.age" "$work/private/signed-recover.age"
age -d -i "$work/private/key" "$work/private/signed-recover.age" | cmp "$work/source.bin" -
if signed_recover "$work/private/key" >/dev/null 2>&1;then echo 'FAIL signed HDFS duplicate recovery';exit 1;fi
echo 'PASS genuine Kerberos HDFS signed B-In/R-In and independent content verification' | tee "$evidence/PASS_SIGNED_READS"
if [[ "${MB_HDFS_TEST_SIGNED_READS_ONLY:-false}" == true ]];then
 printf '%s\n' "$GITHUB_SHA" > "$evidence/SOURCE_SHA"
 exit 0
fi
if "$cli" plugins cloud-file-recover --config "$cfg" --provider hdfs --path "$path" \
  --identity "$work/private/key" --expected-sha256 "$cipher_hash" --destination "$work/private/recover.age" >/dev/null 2>&1;then exit 1;fi
sed '/service_principal_name/d' "$cfg" > "$work/insecure.conf"
if "$cli" plugins cloud-file-import --config "$work/insecure.conf" --provider hdfs --path "$probe" \
  --recipient "$recipient" --expected-sha256 "$hash" --destination "$work/private/unsafe.age" >/dev/null 2>&1;then exit 1;fi
test ! -e "$work/private/unsafe.age"
printf '%s\n' "$GITHUB_SHA" > "$evidence/SOURCE_SHA"
echo 'PASS genuine Kerberos HDFS byte transfer with privacy, encrypted B-In/B-Out/R-In, independent Hadoop CLI readback and no-clobber' | tee "$evidence/PASS"

