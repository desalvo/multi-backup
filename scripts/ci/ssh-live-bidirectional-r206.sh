#!/usr/bin/env bash
# Genuine OpenSSH server + SSH native B-In/B-Out; disposable loopback fixture.
set -Eeuo pipefail
umask 077
test "$RUNNER_ENVIRONMENT" = github-hosted
CLI=rust/target/debug/multi-backup-native
test -x "$CLI"
W=$(mktemp -d /tmp/mb-ssh-real.XXXXXXXX)
PORT=22999
cleanup(){
 set +e
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if mountpoint -q "$W/ram-stage";then sudo umount "$W/ram-stage";fi
 if test -r "$W/sshd-sftp.pid";then sudo kill "$(cat "$W/sshd-sftp.pid")" >/dev/null 2>&1 || :;fi
 if test -r "$W/sshd.pid";then sudo kill "$(cat "$W/sshd.pid")" >/dev/null 2>&1 || :;fi
 sudo rm -rf -- "$W"
}
trap cleanup EXIT
ssh-keygen -q -t ed25519 -N '' -f "$W/client"
ssh-keygen -q -t ed25519 -N '' -f "$W/host"
cp "$W/client.pub" "$W/authorized_keys"
chmod 0600 "$W/client" "$W/host" "$W/authorized_keys"
mkdir -p "$W/remote" "$W/source/nested"
printf 'Native SSH backup confidential input\n' > "$W/source/nested/secret.txt"
dd if=/dev/urandom of="$W/source/blob.bin" bs=1024 count=512 status=none
cp "$W/source/blob.bin" "$W/remote-input.bin"
DATA_SHA=$(sha256sum "$W/remote-input.bin" | awk '{print $1}')
DATA_BYTES=$(wc -c < "$W/remote-input.bin")
RUNNER_NAME=$(id -un)
cat >"$W/sshd.conf" <<EOF
Port $PORT
ListenAddress 127.0.0.1
HostKey $W/host
PidFile $W/sshd.pid
AuthorizedKeysFile $W/authorized_keys
PubkeyAuthentication yes
PasswordAuthentication no
KbdInteractiveAuthentication no
StrictModes no
PermitRootLogin no
AllowUsers $RUNNER_NAME
UsePAM yes
Subsystem sftp internal-sftp
LogLevel VERBOSE
EOF
sudo mkdir -p /run/sshd
sudo /usr/sbin/sshd -f "$W/sshd.conf" -E "$W/sshd.log"
printf '[127.0.0.1]:%s %s\n' "$PORT" "$(ssh-keygen -y -f "$W/host")" > "$W/known_hosts"
chmod 0600 "$W/known_hosts"
for attempt in $(seq 1 20);do
 if ssh -T -o BatchMode=yes -o StrictHostKeyChecking=yes \
   -o UserKnownHostsFile="$W/known_hosts" -o GlobalKnownHostsFile=/dev/null \
   -o IdentitiesOnly=yes -i "$W/client" -p "$PORT" \
   "$RUNNER_NAME@127.0.0.1" "test -d $W/remote" >/dev/null 2>&1;then break;fi
 sleep 1
done
ssh -T -o BatchMode=yes -o StrictHostKeyChecking=yes \
 -o UserKnownHostsFile="$W/known_hosts" -o GlobalKnownHostsFile=/dev/null \
 -o IdentitiesOnly=yes -i "$W/client" -p "$PORT" \
 "$RUNNER_NAME@127.0.0.1" "test -d $W/remote" || {
 echo 'FAIL: real disposable sshd rejected pinned-key login' >&2
 sudo tail -20 "$W/sshd.log" | sed -E 's/(SHA256:)[A-Za-z0-9+/=]+/\\1[redacted]/g' >&2 || :
 exit 1
}
jq -n --arg host 127.0.0.1 --arg user "$RUNNER_NAME" \
 --arg key "$W/client" --arg known "$W/known_hosts" \
 --arg dir "$W/remote" --argjson port "$PORT" \
 '{host:$host,user:$user,port:$port,identity_file:$key,known_hosts_file:$known,remote_directory:$dir}' \
 >"$W/ssh-output.json"
age-keygen -o "$W/agekey" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/agekey")
"$CLI" plugins ssh-output-backup --config "$W/ssh-output.json" \
 --source "$W/source" --filename job-0001.tar.gz.age \
 --recipient "$RECIPIENT" --identity "$W/agekey" --max-transfer-bps 10485760 --json >"$W/ssh-bout.json"
jq -e '.provider=="ssh" and .encrypted and .create_only and .independent_remote_readback and .restored_members>0' "$W/ssh-bout.json"
test -s "$W/remote/job-0001/job-0001.tar.gz.age"
test -s "$W/remote/job-0001/job-0001.tar.gz.age.sha256"
test "$(sha256sum "$W/remote/job-0001/job-0001.tar.gz.age" | awk '{print $1}')" = "$(jq -r .sha256 "$W/ssh-bout.json")"
"$CLI" plugins ssh-output-restore --config "$W/ssh-output.json" \
 --filename job-0001.tar.gz.age --identity "$W/agekey" \
 --destination "$W/recovered" --json >"$W/ssh-restore.json"
jq -e '.provider=="ssh" and .restored_members>0 and .verified' "$W/ssh-restore.json"
cmp "$W/source/blob.bin" "$W/recovered/multi-backup/ssh-native/blob.bin"
cmp "$W/source/nested/secret.txt" "$W/recovered/multi-backup/ssh-native/nested/secret.txt"
if "$CLI" plugins ssh-output-backup --config "$W/ssh-output.json" \
 --source "$W/source" --filename job-0001.tar.gz.age \
 --recipient "$RECIPIENT" --identity "$W/agekey" >/dev/null 2>&1;then
 echo 'FAIL SSH remote ciphertext overwritten' >&2;exit 1
fi
if "$CLI" plugins ssh-output-restore --config "$W/ssh-output.json" \
 --filename job-0001.tar.gz.age --identity "$W/agekey" \
 --destination "$W/recovered" >/dev/null 2>&1;then
 echo 'FAIL SSH local restore overwritten' >&2;exit 1
fi
ssh-keygen -q -t ed25519 -N '' -f "$W/untrusted"
cp "$W/untrusted.pub" "$W/wrong-known"
chmod 0600 "$W/wrong-known"
jq --arg key "$W/wrong-known" '.known_hosts_file=$key' \
 "$W/ssh-output.json" > "$W/invalid-config.json"
if "$CLI" plugins ssh-output-restore --config "$W/invalid-config.json" \
 --filename job-0001.tar.gz.age --identity "$W/agekey" \
 --destination "$W/not-created" >/dev/null 2>&1;then
 echo 'FAIL SSH accepted untrusted host key' >&2;exit 1
fi
jq -n --arg host 127.0.0.1 --arg user "$RUNNER_NAME" --arg key "$W/client" \
 --arg known "$W/known_hosts" --arg remote "$W/remote-input.bin" \
 --arg sha "$DATA_SHA" --argjson bytes "$DATA_BYTES" --argjson port "$PORT" \
 '{host:$host,user:$user,port:$port,identity_file:$key,known_hosts_file:$known,
 remote_file:$remote,expected_sha256:$sha,expected_bytes:$bytes}' > "$W/ssh-in.json"
"$CLI" storage init --root "$W/store" --recipient "$RECIPIENT" >/dev/null
"$CLI" plugins ssh-backup --config "$W/ssh-in.json" \
 --root "$W/store" --identity "$W/agekey" --label real-ssh-b-in \
 --json > "$W/ssh-in-result.json"
ID=$(jq -er .id "$W/ssh-in-result.json")
"$CLI" storage verify-chain --root "$W/store" --identity "$W/agekey" --id "$ID" >/dev/null
"$CLI" plugins restore --input posix --output posix --root "$W/store" \
 --identity "$W/agekey" --id "$ID" --destination "$W/ssh-b-in-restored" >/dev/null
RECOVERED=$(find "$W/ssh-b-in-restored" -type f -name '*.bin' -print -quit)
test -n "$RECOVERED"
cmp "$W/remote-input.bin" "$RECOVERED"
# A second REAL OpenSSH daemon accepts only SFTP: no remote shell.
sed -e "s/^Port $PORT$/Port 22998/" \
    -e "s#^PidFile $W/sshd.pid\$#PidFile $W/sshd-sftp.pid#" \
    "$W/sshd.conf" > "$W/sshd-sftp.conf"
printf '\nForceCommand internal-sftp\n' >> "$W/sshd-sftp.conf"
sudo /usr/sbin/sshd -f "$W/sshd-sftp.conf" -E "$W/sshd-sftp.log"
printf '[127.0.0.1]:22998 %s\n' "$(ssh-keygen -y -f "$W/host")" >> "$W/known_hosts"
jq '.transport="sftp" | .port=22998' "$W/ssh-output.json" > "$W/sftp-output.json"
"$CLI" plugins ssh-output-backup --config "$W/sftp-output.json" \
 --source "$W/source" --filename sftp-only-0001.tar.gz.age \
 --recipient "$RECIPIENT" --identity "$W/agekey" --max-transfer-bps 10485760 --json > "$W/sftp-bout.json"
jq -e '.provider=="sftp" and .encrypted and .create_only and .independent_remote_readback' "$W/sftp-bout.json"
test -s "$W/remote/sftp-only-0001/sftp-only-0001.tar.gz.age"
test "$(stat -c '%a' "$W/remote/sftp-only-0001")" = 700
"$CLI" plugins ssh-output-restore --config "$W/sftp-output.json" \
 --filename sftp-only-0001.tar.gz.age --identity "$W/agekey" \
 --destination "$W/sftp-recovered" --json > "$W/sftp-restored.json"
cmp "$W/source/blob.bin" "$W/sftp-recovered/multi-backup/ssh-native/blob.bin"
if "$CLI" plugins ssh-output-backup --config "$W/sftp-output.json" \
 --source "$W/source" --filename sftp-only-0001.tar.gz.age \
 --recipient "$RECIPIENT" --identity "$W/agekey" >/dev/null 2>&1;then
 echo 'FAIL: SFTP-only server allowed duplicate remote encrypted object' >&2;exit 1
fi
age-keygen -o "$W/wrong-age" >/dev/null 2>&1
if "$CLI" plugins ssh-output-restore --config "$W/sftp-output.json" --filename sftp-only-0001.tar.gz.age --identity "$W/wrong-age" --destination "$W/wrong-restore";then echo 'FAIL wrong age key';exit 1;fi
test ! -e "$W/wrong-restore"
printf 'x' >> "$W/remote/sftp-only-0001/sftp-only-0001.tar.gz.age"
if "$CLI" plugins ssh-output-restore --config "$W/sftp-output.json" --filename sftp-only-0001.tar.gz.age --identity "$W/agekey" --destination "$W/tamper";then echo 'FAIL altered remote archive';exit 1;fi
test ! -e "$W/tamper"
echo 'PASS genuine ForceCommand internal-sftp-only server: create-only B-Out, independent GET, age restore and duplicate denial'
echo 'PASS real OpenSSH B-In with SHA-pinned source and encrypted age chunk recovery'
echo 'PASS real OpenSSH B-Out create-only ciphertext and SHA marker, independent remote GET and age restore'
echo 'NOT CERTIFIED large transfer resume, hostile same-account writers or physical HA'

# r264: genuine SFTP-v3 exclusive OPEN on both regular SSH and
# ForceCommand internal-sftp; no shell or plaintext tempfile.
for mode in ssh sftp; do
  cfg="$W/$mode-output.json"
  port=$(jq -er .port "$cfg")
  target="restored-$mode.bin"
  confirm="NEW-SFTP:127.0.0.1:$port:$RUNNER_NAME:$W/remote/$target"
  restore_source(){
    "$CLI" plugins ssh-source-restore --source-config "$1" --config "$cfg" \
      --new-filename "$target" --root "$W/store" --identity "$2" --id "$ID" --confirm-target "$3" --json
  }
  jq '.expected_sha256="0000000000000000000000000000000000000000000000000000000000000000"' "$W/ssh-in.json" > "$W/bad-source.json"
  if restore_source "$W/ssh-in.json" "$W/agekey" WRONG;then echo 'FAIL wrong confirmation';exit 1;fi
  if restore_source "$W/bad-source.json" "$W/agekey" "$confirm";then echo 'FAIL wrong digest';exit 1;fi
  if restore_source "$W/ssh-in.json" "$W/wrong-age" "$confirm";then echo 'FAIL wrong age key';exit 1;fi
  test ! -e "$W/remote/$target"
  restore_source "$W/ssh-in.json" "$W/agekey" "$confirm" > "$W/r264-$mode.json"
  jq -e '.create_only and .independent_remote_readback and .plaintext_remote_restore and (.plaintext_spool|not)' "$W/r264-$mode.json"
  cmp "$W/remote-input.bin" "$W/remote/$target"
  test "$(stat -c '%a' "$W/remote/$target")" = 600
  if restore_source "$W/ssh-in.json" "$W/agekey" "$confirm";then echo 'FAIL SFTP exclusive open overwrote';exit 1;fi
  cmp "$W/remote-input.bin" "$W/remote/$target"
done
echo 'PASS genuine regular SSH and forced SFTP-only R-Out with exclusive OPEN and independent readback'

# r275: exceed the old 8 MiB memory cap using a multichunk, incompressible
# 12 MiB source and the actual forced SFTP-only subsystem.
dd if=/dev/urandom of="$W/large-input.bin" bs=1M count=12 status=none
LARGE_SHA=$(sha256sum "$W/large-input.bin" | cut -d' ' -f1)
jq --arg remote "$W/large-input.bin" --arg sha "$LARGE_SHA" \
 '.remote_file=$remote | .expected_sha256=$sha | .expected_bytes=12582912' "$W/ssh-in.json" > "$W/large-in.json"
"$CLI" plugins ssh-backup --config "$W/large-in.json" \
 --root "$W/store" --identity "$W/agekey" --label multichunk-sftp --json > "$W/large-source.json"
LARGE_ID=$(jq -er .id "$W/large-source.json")
large_restore(){
 "$CLI" plugins ssh-source-restore --source-config "$1" --config "$W/sftp-output.json" \
 --new-filename restored-large.bin --root "$W/store" --identity "$W/agekey" --id "$LARGE_ID" \
 --confirm-target "NEW-SFTP:127.0.0.1:22998:$RUNNER_NAME:$W/remote/restored-large.bin" --json
}
jq '.expected_sha256="0000000000000000000000000000000000000000000000000000000000000000"' "$W/large-in.json" > "$W/large-bad.json"
if large_restore "$W/large-bad.json" >/dev/null 2>&1;then echo 'FAIL wrong digest on multichunk stream';exit 1;fi
test ! -e "$W/remote/restored-large.bin"
large_restore "$W/large-in.json" > "$W/large-restored.json"
jq -e '.bytes==12582912 and .verified_chunk_stream and .create_only and .independent_remote_readback and (.plaintext_spool|not)' "$W/large-restored.json"
cmp "$W/large-input.bin" "$W/remote/restored-large.bin"
if large_restore "$W/large-in.json" >/dev/null 2>&1;then echo 'FAIL duplicate multichunk stream';exit 1;fi
cmp "$W/large-input.bin" "$W/remote/restored-large.bin"
echo 'PASS genuine forced SFTP multichunk 12 MiB verified streaming R-Out without plaintext spool'

# Native rsync file import, with actual OpenSSH and nonswappable RAM staging.
mkdir "$W/ram-stage"
sudo mount -t ramfs -o nodev,nosuid,noexec ramfs "$W/ram-stage"
sudo chown "$(id -u):$(id -g)" "$W/ram-stage";chmod 0700 "$W/ram-stage"
jq -n --arg host 127.0.0.1 --argjson port "$PORT" --arg user "$RUNNER_NAME" \
 --arg identity_file "$W/client" --arg known_hosts_file "$W/known_hosts" \
 --arg remote_file "$W/remote-input.bin" --arg ram_stage "$W/ram-stage" \
 '{host:$host,port:$port,user:$user,identity_file:$identity_file,known_hosts_file:$known_hosts_file,remote_file:$remote_file,ram_stage:$ram_stage}' > "$W/rsync.json"
jq --arg root "$W" '.ram_stage=$root' "$W/rsync.json" > "$W/rsync-unsafe.json"
jq --arg kh "$W/wrong-known" '.known_hosts_file=$kh' "$W/rsync.json" > "$W/rsync-wrong-host.json"
source scripts/ci/signed-task-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_ID=rsync
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
mb_sign_fixture rsync rust/target/release/libmulti_backup_plugin_rsync.so "$W"
rsync_backup(){
 mb_task b-in "$(jq -n --arg profile "$1" --argjson bytes "$DATA_BYTES" --arg sha "$2" --arg recipient "$RECIPIENT" --arg destination "$W/rsync-source.age" '{profile:$profile,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')"
}
for bad in rsync-unsafe rsync-wrong-host;do
 if rsync_backup "$W/$bad.json" "$DATA_SHA" >/dev/null 2>&1;then echo "FAIL $bad";exit 1;fi
 test ! -e "$W/rsync-source.age"
done
if rsync_backup "$W/rsync.json" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong SHA';exit 1;fi
rsync_backup "$W/rsync.json" "$DATA_SHA" > "$W/rsync-bin.json"
age -d -i "$W/agekey" "$W/rsync-source.age" | cmp "$W/remote-input.bin" -
if rsync_backup "$W/rsync.json" "$DATA_SHA" >/dev/null 2>&1;then echo 'FAIL duplicate rsync backup';exit 1;fi
cp "$W/rsync-source.age" "$W/remote/rsync-archive.age"
jq --arg remote "$W/remote/rsync-archive.age" '.remote_file=$remote' "$W/rsync.json" > "$W/rsync-recovery.json"
RCSHA=$(sha256sum "$W/rsync-source.age"|cut -d' ' -f1);RCBYTES=$(stat -c %s "$W/rsync-source.age")
rsync_recover(){
 mb_task r-in "$(jq -n --arg profile "$W/rsync-recovery.json" --argjson bytes "$RCBYTES" --arg sha "$RCSHA" --arg identity "$1" --arg destination "$W/rsync-recovered.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')"
}
if rsync_recover "$W/wrong-age" >/dev/null 2>&1;then echo 'FAIL wrong rsync age key';exit 1;fi
test ! -e "$W/rsync-recovered.age"
rsync_recover "$W/agekey" > "$W/rsync-rin.json"
cmp "$W/rsync-source.age" "$W/rsync-recovered.age"
if rsync_recover "$W/agekey" >/dev/null 2>&1;then echo 'FAIL duplicate rsync recovery';exit 1;fi
test -z "$(find "$W/ram-stage" -mindepth 1 -print -quit)"
echo 'PASS genuine rsync over pinned OpenSSH, B-In/R-In non-swappable ramfs, wrong host/hash/key and duplicate refusal'

# All four roles with real rsync plus explicit create-only publication.
mkdir -m 700 "$W/rsync-out"
RDEV=$(stat -c %d "$W/rsync-out");RINO=$(stat -c %i "$W/rsync-out")
jq --arg remote "$W/rsync-out/archive-test.age" --argjson dev "$RDEV" --argjson ino "$RINO" \
 '.remote_file=$remote|.remote_parent_dev=$dev|.remote_parent_ino=$ino' "$W/rsync.json" > "$W/rsync-out.json"
BCONF="NEW-RSYNC:127.0.0.1:$PORT:$RUNNER_NAME:$RDEV:$RINO:$W/rsync-out/archive-test.age"
rsync_upload(){
 mb_task b-out "$(jq -n --arg profile "$W/rsync-out.json" --arg archive "$W/rsync-source.age" --arg identity "$1" --argjson bytes "$RCBYTES" --arg sha "$RCSHA" --arg confirm "$2" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
if rsync_upload "$W/wrong-age" "$BCONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if rsync_upload "$W/agekey" WRONG >/dev/null 2>&1;then echo 'FAIL wrong target';exit 1;fi
rsync_upload "$W/agekey" "$BCONF" > "$W/rsync-bout.json"
cmp "$W/rsync-source.age" "$W/rsync-out/archive-test.age"
if rsync_upload "$W/agekey" "$BCONF" >/dev/null 2>&1;then echo 'FAIL duplicate B-Out';exit 1;fi
mb_task r-in "$(jq -n --arg profile "$W/rsync-out.json" --argjson bytes "$RCBYTES" --arg sha "$RCSHA" --arg identity "$W/agekey" --arg destination "$W/rsync-final.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')" > "$W/rsync-final.json"
rsync_restore(){
 local n="$1";local conf="NEW-RSYNC:127.0.0.1:$PORT:$RUNNER_NAME:$RDEV:$RINO:$W/rsync-out/$n"
 jq --arg remote "$W/rsync-out/$n" '.remote_file=$remote' "$W/rsync-out.json" > "$W/rsync-target-$n.json"
 mb_task r-out "$(jq -n --arg profile "$W/rsync-target-$n.json" --arg archive "$W/rsync-final.age" --arg identity "$W/agekey" --argjson bytes "$DATA_BYTES" --arg sha "$DATA_SHA" --arg confirm "$conf" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
rsync_restore restored-test.bin > "$W/rsync-rout.json"
cmp "$W/remote-input.bin" "$W/rsync-out/restored-test.bin"
if rsync_restore restored-test.bin >/dev/null 2>&1;then echo 'FAIL duplicate R-Out';exit 1;fi
# Concurrent test shares an immutable prepared config, not a mutable temp file.
jq --arg remote "$W/rsync-out/restored-race.bin" '.remote_file=$remote' "$W/rsync-out.json" > "$W/rsync-race.json"
race(){
 mb_task r-out "$(jq -n --arg profile "$W/rsync-race.json" --arg archive "$W/rsync-final.age" --arg identity "$W/agekey" --argjson bytes "$DATA_BYTES" --arg sha "$DATA_SHA" --arg confirm "NEW-RSYNC:127.0.0.1:$PORT:$RUNNER_NAME:$RDEV:$RINO:$W/rsync-out/restored-race.bin" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
set +e
race > "$W/rsync-race1.json" 2>/dev/null & A=$!
race > "$W/rsync-race2.json" 2>/dev/null & B=$!
wait "$A";RA=$?;wait "$B";RB=$?
set -e
test "$(( (RA == 0) + (RB == 0) ))" = 1
cmp "$W/remote-input.bin" "$W/rsync-out/restored-race.bin"
echo 'PASS genuine rsync four roles, pinned remote parent, exclusive atomic link publication and independent readback'


# Repeat all four rsync roles through the hardened admin API using
# independent fresh local and remote destinations.
source scripts/ci/signed-admin-media-fixture.sh
mb_server_start
mb_media_task b-in "$(jq -n --arg profile "$W/rsync.json" --argjson bytes "$DATA_BYTES" --arg sha "$DATA_SHA" --arg recipient "$RECIPIENT" --arg destination "$W/rsync-admin.age" '{profile:$profile,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')" > "$W/rsync-admin-bin.json"
age -d -i "$W/agekey" "$W/rsync-admin.age" | cmp "$W/remote-input.bin" -
ABYTES=$(stat -c %s "$W/rsync-admin.age");ASHA=$(sha256sum "$W/rsync-admin.age"|cut -d' ' -f1)
jq --arg remote "$W/rsync-out/archive-admin.age" '.remote_file=$remote' "$W/rsync-out.json" > "$W/rsync-admin-out.json"
ACONF="NEW-RSYNC:127.0.0.1:$PORT:$RUNNER_NAME:$RDEV:$RINO:$W/rsync-out/archive-admin.age"
mb_media_task b-out "$(jq -n --arg profile "$W/rsync-admin-out.json" --arg archive "$W/rsync-admin.age" --arg identity "$W/agekey" --argjson bytes "$ABYTES" --arg sha "$ASHA" --arg confirm "$ACONF" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')" > "$W/rsync-admin-bout.json"
cmp "$W/rsync-admin.age" "$W/rsync-out/archive-admin.age"
mb_media_task r-in "$(jq -n --arg profile "$W/rsync-admin-out.json" --argjson bytes "$ABYTES" --arg sha "$ASHA" --arg identity "$W/agekey" --arg destination "$W/rsync-admin-recovered.age" '{profile:$profile,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')" > "$W/rsync-admin-rin.json"
cmp "$W/rsync-admin.age" "$W/rsync-admin-recovered.age"
jq --arg remote "$W/rsync-out/restored-admin.bin" '.remote_file=$remote' "$W/rsync-out.json" > "$W/rsync-admin-target.json"
RCONF="NEW-RSYNC:127.0.0.1:$PORT:$RUNNER_NAME:$RDEV:$RINO:$W/rsync-out/restored-admin.bin"
mb_media_task r-out "$(jq -n --arg profile "$W/rsync-admin-target.json" --arg archive "$W/rsync-admin-recovered.age" --arg identity "$W/agekey" --argjson bytes "$DATA_BYTES" --arg sha "$DATA_SHA" --arg confirm "$RCONF" '{profile:$profile,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')" > "$W/rsync-admin-rout.json"
cmp "$W/remote-input.bin" "$W/rsync-out/restored-admin.bin"
test -z "$(find "$W/ram-stage" -mindepth 1 -print -quit)"
mb_server_stop

# Signed SSH bridge: reuse genuine pinned OpenSSH and forced SFTP service.
mkdir -m 700 "$W/signed-ssh"
MB_TASK_ROOT="$W/signed-ssh"; MB_TASK_ID=ssh
mb_sign_fixture ssh rust/target/release/libmulti_backup_plugin_ssh.so "$MB_TASK_ROOT"
signed_import(){ mb_task b-in "$(jq -n --arg p "$1" --arg root "$W/store" --arg key "$W/agekey" '{profile:$p,root:$root,identity:$key,label:"signed-ssh",namespace:""}')"; }
jq --arg kh "$W/wrong-known" '.known_hosts_file=$kh' "$W/ssh-in.json" > "$W/ssh-in-wrong-host.json"
if signed_import "$W/ssh-in-wrong-host.json" >/dev/null 2>&1;then echo 'FAIL signed wrong SSH host';exit 1;fi
SID=$(signed_import "$W/ssh-in.json"|jq -er '.id')
"$CLI" storage verify-chain --root "$W/store" --identity "$W/agekey" --id "$SID" >/dev/null
signed_out(){ mb_task b-out "$(jq -n --arg p "$W/sftp-output.json" --arg s "$W/source" --arg key "$W/agekey" --arg r "$RECIPIENT" --arg c "$1" '{profile:$p,source:$s,filename:"signed-ssh.tar.gz.age",identity:$key,recipient:$r,confirm:$c}')"; }
CONF="NEW-SSH:127.0.0.1:22998:$RUNNER_NAME:$W/remote/signed-ssh.tar.gz.age"
if signed_out WRONG >/dev/null 2>&1;then echo 'FAIL signed wrong confirmation';exit 1;fi
signed_out "$CONF"|jq -e '.encrypted and .create_only and .readback_verified'
if signed_out "$CONF" >/dev/null 2>&1;then echo 'FAIL signed overwrite';exit 1;fi
signed_recover(){ mb_task r-in "$(jq -n --arg p "$W/sftp-output.json" --arg i "$1" --arg d "$W/signed-ssh-recovered" '{profile:$p,filename:"signed-ssh.tar.gz.age",identity:$i,destination:$d,confirm:("NEW-SSH-LOCAL:"+$d)}')"; }
if signed_recover "$W/wrong-age" >/dev/null 2>&1;then echo 'FAIL signed wrong age key';exit 1;fi
signed_recover "$W/agekey"|jq -e '.verified and .create_only'
cmp "$W/source/blob.bin" "$W/signed-ssh-recovered/multi-backup/ssh-native/blob.bin"
signed_restore(){ mb_task r-out "$(jq -n --arg p "$W/sftp-output.json" --arg sp "$W/ssh-in.json" --arg root "$W/store" --arg key "$W/agekey" --arg id "$SID" --arg c "$1" '{profile:$p,source_profile:$sp,root:$root,identity:$key,id:$id,namespace:"",filename:"restored-signed-ssh.bin",confirm:$c}')"; }
CONF="NEW-SFTP:127.0.0.1:22998:$RUNNER_NAME:$W/remote/restored-signed-ssh.bin"
if signed_restore WRONG >/dev/null 2>&1;then echo 'FAIL signed wrong restore confirmation';exit 1;fi
signed_restore "$CONF"|jq -e '.create_only and .readback_verified'
cmp "$W/remote-input.bin" "$W/remote/restored-signed-ssh.bin"
if signed_restore "$CONF" >/dev/null 2>&1;then echo 'FAIL signed duplicate restore';exit 1;fi
echo 'PASS signed SSH bridge four roles against real pinned SSH and forced SFTP'
