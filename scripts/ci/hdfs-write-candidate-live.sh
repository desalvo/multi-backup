#!/usr/bin/env bash
# Signed candidate test: real HDFS, real Kerberos, exact native module.
# Use the actual signed broker; production release qualification is separate.
# Never invoke against a non-disposable service or on self-hosted runners.
set -Eeuo pipefail
umask 077
test "${RUNNER_ENVIRONMENT:-}" = github-hosted && test "${GITHUB_ACTIONS:-}" = true
test "$(id -u)" -ne 0
ROOT="$1"; CT="$2"; PRIVATE="$3"; EVIDENCE="$4"; HASH="$5"
test "$ROOT" = "$(pwd -P)"
case "$CT" in mb-hdfs-r242-[0-9]*) ;;*) exit 2;;esac
test "$(docker inspect -f '{{.Config.Image}}' "$CT")" = rclone/test-hdfs@sha256:7f62d4970ee78a178f1900614eaed88ec7a2ef0cf52c776d59094874a9c2bfc7
test "$(stat -c %u "$PRIVATE")" = "$(id -u)" && test "$(stat -c %a "$PRIVATE")" = 700
test -f "$PRIVATE/import.age" && test -f "$PRIVATE/key"
W=$(mktemp -d)
# Use a known system-owned hierarchy rather than /opt (runner images
# may make /opt group-writable for tool installers). Never chmod an ancestor.
INSTALL="/usr/lib/mb-hdfs-fixture-${GITHUB_RUN_ID:?}-${GITHUB_RUN_ATTEMPT:?}"
[[ "$INSTALL" =~ ^/usr/lib/mb-hdfs-fixture-[0-9]+-[0-9]+$ ]]
python3 - <<'PY'
import os,stat,pathlib
for p in (pathlib.Path("/usr/lib"),*pathlib.Path("/usr/lib").parents):
    m=p.lstat()
    assert stat.S_ISDIR(m.st_mode) and m.st_uid==0 and m.st_mode&0o022==0
PY
test ! -e "$INSTALL"
created=0
cleanup(){
 local rc=$? i
 trap - EXIT
 set +e
 if mountpoint -q "$W/ram";then
  for i in 1 2 3 4 5;do
   sudo umount "$W/ram" && break
   sleep 1
  done
  if mountpoint -q "$W/ram";then
   echo 'FAIL private fixture mount still busy; no recursive removal' >&2
   if test "$rc" = 0;then rc=1;fi
   exit "$rc"
  fi
 fi
 if test "$created" = 1;then sudo rm -rf -- "$INSTALL" || { if test "$rc" = 0;then rc=1;fi; };fi
 rm -rf -- "$W" || { if test "$rc" = 0;then rc=1;fi; }
 exit "$rc"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram" "$W/runtime"
sudo mount -t ramfs ramfs "$W/ram"
sudo chown "$(id -u):$(id -g)" "$W/ram";chmod 700 "$W/ram"
sudo mkdir -m 755 "$INSTALL";created=1
sudo mkdir -m 755 "$INSTALL/hadoop" "$INSTALL/java"
# Use the exact actual Hadoop distribution and JDK from the pinned image.
# No launcher shim or hidden docker exec in the candidate worker.
HADOOP_HOME_IN=$(docker exec "$CT" sh -ec 'test -d "$HADOOP_HOME"; readlink -f "$HADOOP_HOME"')
JAVA_HOME_IN=$(docker exec "$CT" sh -ec 'test -d "$JAVA_HOME"; readlink -f "$JAVA_HOME"')
[[ "$HADOOP_HOME_IN" = /* && "$JAVA_HOME_IN" = /* ]]
sudo docker cp "$CT:$HADOOP_HOME_IN/." "$INSTALL/hadoop/"
# Debian's JRE contains documentation links escaping JAVA_HOME and
# runtime/security configuration symlinks into /etc. Copy genuine runtime
# file contents inside the container, not links into the runner filesystem.
# Documentation/man/source archives are not runtime dependencies.
docker exec "$CT" tar --dereference --exclude='./docs' --exclude='./man' --exclude='./src.zip' -C "$JAVA_HOME_IN" -cf - . \
 | sudo tar --no-same-owner --no-same-permissions -xf - -C "$INSTALL/java"
test -z "$(sudo find "$INSTALL/java" -type l -print -quit)"
sudo chown -R root:root "$INSTALL"
sudo chmod -R go-w "$INSTALL"
HADOOP=$(realpath "$INSTALL/hadoop/bin/hadoop")
JAVA_HOME=$(realpath "$INSTALL/java")
test -x "$HADOOP" && test -x "$JAVA_HOME/bin/java"
# Refuse an accidental path escaping the trusted copied installation.
[[ "$HADOOP" = "$INSTALL/"* && "$JAVA_HOME" = "$INSTALL/"* ]]
"$JAVA_HOME/bin/java" -version > "$EVIDENCE/candidate-host-java-version.txt" 2>&1
env -i PATH=/usr/bin:/bin JAVA_HOME="$JAVA_HOME" "$HADOOP" version > "$EVIDENCE/candidate-host-hadoop-version.txt"
docker cp "$CT:/tmp/mb-r267-sdk/write.jar" "$W/helper.jar"
sudo install -o root -g root -m 644 "$W/helper.jar" "$INSTALL/helper.jar"
HELPER="$INSTALL/helper.jar"
# Java 8 fixture credentials must be issued in the container with its
# actual KDC flags. They are used on the host by the copied JDK/Hadoop.
printf 'user\n' | docker exec -i -e KRB5CCNAME=FILE:/tmp/mb-r267-sdk/candidate-cache "$CT" kinit -f -p user@KERBEROS.RCLONE
docker cp "$CT:/tmp/mb-r267-sdk/candidate-cache" "$W/ticket"
chmod 600 "$W/ticket"
KRB5CCNAME="FILE:$W/ticket" klist -s
install -m 600 "$PRIVATE/import.age" "$W/import.age"
install -m 600 "$PRIVATE/key" "$W/key"
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
CLI="$ROOT/rust/target/debug/multi-backup-native"
MB_TASK_HOST="$ROOT/rust/target/debug/multi-backup-plugin-host"
MB_TASK_ID=hdfs;MB_TASK_ROOT="$W/runtime"
source "$ROOT/scripts/ci/signed-task-fixture.sh"
# Actual installed, explicitly approved signed module for all four roles.
mb_sign_fixture hdfs "$ROOT/rust/target/release/libmulti_backup_plugin_hdfs.so" "$MB_TASK_ROOT"
MODULE="$MB_TASK_ROOT/modules/hdfs"
DIGEST=$(jq -er .sha256 "$MODULE/manifest.json")
test "$DIGEST" = "$(sha256sum "$MODULE/plugin.so"|cut -d' ' -f1)"
cmp "$ROOT/rust/target/release/libmulti_backup_plugin_hdfs.so" "$MODULE/plugin.so"
# Verify signature independently using the exact installed ephemeral public key.
python3 - "$MB_TASK_ROOT/policy.json" "$W/pub.der" <<'PY'
import json,sys,pathlib
p=json.load(open(sys.argv[1])); key=bytes.fromhex(p["keys"][0])
assert len(key)==32
pathlib.Path(sys.argv[2]).write_bytes(bytes.fromhex("302a300506032b6570032100")+key)
PY
openssl pkeyutl -verify -pubin -keyform DER -inkey "$W/pub.der" -rawin -in "$MODULE/manifest.json" -sigfile "$MODULE/manifest.sig"
CIPHER_SHA=$(sha256sum "$W/import.age"|cut -d' ' -f1)
CIPHER_BYTES=$(stat -c %s "$W/import.age")
for role in b-out r-out;do
 if test "$role" = b-out;then
  ACCESS=archive-write;NAME=archive-candidate-r411.age;EXPECTED="$W/import.age"
 else
  ACCESS=restore-write;NAME=restored-candidate-r411.bin;EXPECTED="$PRIVATE/../source.bin"
 fi
 # Separate fixture profile and cache for each role; same lab principal.
 install -m 600 "$W/ticket" "$W/cache-$role"
 jq -n --arg a "$ACCESS" --arg cache "$W/cache-$role" --arg cs "$(sha256sum "$W/cache-$role"|cut -d' ' -f1)" --arg ram "$W/ram" --arg h "$HADOOP" --arg j "$JAVA_HOME" --arg jar "$HELPER" --arg js "$(sha256sum "$HELPER"|cut -d' ' -f1)" '{provider:"hdfs",access:$a,namenode:"localhost",port:8020,realm:"KERBEROS.RCLONE",kdc:"127.0.0.1",principal:"user@KERBEROS.RCLONE",cache:$cache,cache_sha256:$cs,ram_stage:$ram,hadoop:$h,java_home:$j,helper:$jar,helper_sha256:$js}' > "$W/$role-profile.json"
 TARGET="hdfs://localhost:8020/Backups/$NAME"
 jq -n --arg p "$W/$role-profile.json" --arg remote "hdfs:Backups/$NAME" --arg arc "$W/import.age" --arg key "$W/key" --arg h "$HASH" --arg ch "$CIPHER_SHA" --argjson cb "$CIPHER_BYTES" --arg c "NEW-HDFS:$ACCESS:user@KERBEROS.RCLONE:$TARGET" '{profile:$p,remote:$remote,archive:$arc,identity:$key,bytes:524288,sha256:$h,cipher_bytes:$cb,cipher_sha256:$ch,confirm:$c}' > "$W/$role.json"
 # Assert exact local authorization without running a provider operation.
 MB_HDFS_CANDIDATE_REQUEST="$W/$role.json" MB_HDFS_CANDIDATE_ROLE="$role" cargo test --locked --manifest-path "$ROOT/rust/Cargo.toml" -p multi-backup-plugin-hdfs hosted_candidate_authorization -- --ignored --nocapture
 # Execute only through the real broker and exact installed policy.
 candidate(){
  mb_task "$role" "$(cat "$1")"
 }
 # A caller-controlled JAR (even with the correct digest) must be denied.
 jq --arg jar "$W/helper.jar" '.helper=$jar' "$W/$role-profile.json" > "$W/untrusted-profile.json"
 jq --arg p "$W/untrusted-profile.json" '.profile=$p' "$W/$role.json" > "$W/bad.json"
 if candidate "$W/bad.json" >/dev/null 2>&1;then echo 'FAIL untrusted executable helper';exit 1;fi
 jq '.helper_sha256=("0"*64)' "$W/$role-profile.json" > "$W/untrusted-profile.json"
 if candidate "$W/bad.json" >/dev/null 2>&1;then echo 'FAIL wrong helper digest';exit 1;fi
 # A role-specific profile cannot authorize the other write role.
 other=b-out; if test "$role" = b-out;then other=r-out;fi
 if mb_task "$other" "$(cat "$W/$role.json")" >/dev/null 2>&1;then echo 'FAIL cross-role authorization';exit 1;fi
 jq '.confirm="WRONG"' "$W/$role.json" > "$W/bad.json"
 if candidate "$W/bad.json" >/dev/null 2>&1;then echo 'FAIL bad confirmation';exit 1;fi
 jq --arg k "$W/wrong-key" '.identity=$k' "$W/$role.json" > "$W/bad.json"
 if candidate "$W/bad.json" >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
 jq '.cipher_sha256=("0"*64)' "$W/$role.json" > "$W/bad.json"
 if candidate "$W/bad.json" >/dev/null 2>&1;then echo 'FAIL wrong ciphertext hash';exit 1;fi
 if docker exec "$CT" hdfs dfs -test -e "/Backups/$NAME";then echo 'FAIL target exists before write';exit 1;fi
 # No re-execution on failure: retain only the bounded broker observation.
 if ! candidate "$W/$role.json" > "$EVIDENCE/candidate-$role.json" 2> "$EVIDENCE/candidate-$role-phases.log";then
  cat "$EVIDENCE/candidate-$role-phases.log" >&2
  # Read-only independent observation in the isolated fixture; never
  # repeat an uncertain write, print provider payloads or delete targets.
  if timeout 30s docker exec "$CT" hdfs dfs -test -e "/Backups/$NAME" >/dev/null 2>&1;then
   if timeout 30s docker exec "$CT" hdfs dfs -cat "/Backups/$NAME" 2>/dev/null | cmp -s "$EXPECTED" -;then
    echo 'OBSERVE disposable target exists and independent bytes match' >&2
   else
    echo 'OBSERVE disposable target exists but independent bytes not verified' >&2
   fi
  else
   echo 'OBSERVE disposable target existence not verified' >&2
  fi
  echo "FAIL HDFS candidate $role; inspect the exact phase, do not retry" >&2
  exit 1
 fi
 cat "$EVIDENCE/candidate-$role-phases.log"
 jq -e --arg r "$role" '.plugin=="hdfs" and .direction==$r and .create_only and .independent_remote_readback and .kerberos_privacy_required' "$EVIDENCE/candidate-$role.json"
 docker exec "$CT" hdfs dfs -cat "/Backups/$NAME" | cmp "$EXPECTED" -
 if candidate "$W/$role.json" >/dev/null 2>&1;then echo 'FAIL duplicate native module write';exit 1;fi
 docker exec "$CT" hdfs dfs -cat "/Backups/$NAME" | cmp "$EXPECTED" -
 echo "PASS genuine HDFS $role exact signed broker, verified independent content"
done
