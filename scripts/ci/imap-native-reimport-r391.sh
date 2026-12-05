#!/usr/bin/env bash
# Genuine Dovecot mailbox export and independent import; disposable runner only.
# Local mbox handoff qualification, NOT remote IMAP auth or UID/flag preservation.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
KIND=imap
EXT=mbox
W=$(mktemp -d)
DOVE_STARTED=false
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if "$DOVE_STARTED";then sudo dovecot -c "$W/dovecot.conf" stop || true;fi
 if sudo test -f "$W/dovecot.log";then sudo tail -80 "$W/dovecot.log" >&2;fi
 if mountpoint -q "$W/ram";then sudo umount "$W/ram";fi
 sudo rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram" "$W/home" "$W/export" "$W/reimport" "$W/restored"
sudo mount -t tmpfs -o "size=48m,noswap,nodev,nosuid,noexec,uid=$(id -u),gid=$(id -g),mode=0700" tmpfs "$W/ram"
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_ROOT="$W"; MB_TASK_ID="$KIND"; MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-media-fixture.sh
mb_sign_fixture "$KIND" "rust/target/release/libmulti_backup_plugin_imap.so" "$W" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
# Isolated Dovecot instance with no network listeners or remote accounts.
sudo systemctl stop dovecot || true
touch "$W/empty-passwd"
chmod 600 "$W/empty-passwd"
cat > "$W/dovecot.conf" <<CONF
base_dir = $W/dove-run
state_dir = $W/dove-state
protocols =
listen = 127.0.0.1
ssl = no
log_path = $W/dovecot.log
info_log_path = $W/dovecot.log
service auth {
  user = root
  unix_listener auth-userdb {
    mode = 0600
    user = root
  }
}
service auth-worker {
  user = root
}
mail_location = maildir:$W/home/Maildir
namespace inbox {
  type = private
  separator = /
  prefix =
  inbox = yes
}
mail_home = $W/home
first_valid_uid = $(id -u)
last_valid_uid = $(id -u)
userdb {
  driver = static
  args = uid=$(id -u) gid=$(id -g) home=$W/home allow_all_users=yes
}
passdb {
  driver = passwd-file
  args = $W/empty-passwd
}
CONF
# Validate config before launch. The runner is disposable, no public listener.
sudo doveconf -c "$W/dovecot.conf" -n
sudo dovecot -c "$W/dovecot.conf"
DOVE_STARTED=true
ready=false
for attempt in $(seq 1 30);do
 if sudo timeout 5 doveadm -c "$W/dovecot.conf" user mb-fixture >/dev/null 2>&1;then ready=true;break;fi
 sleep 1
done
"$ready" || { echo "Dovecot auth preflight failed";exit 1; }
for n in 1 2;do
 printf 'From: fixture@example.invalid\nTo: backup@example.invalid\nMessage-ID: <mb-fixture-%s@example.invalid>\nSubject: Multi Backup fixture %s\nDate: Thu, 01 Jan 2026 12:00:00 +0000\n\nIndependent body token %s\n' "$n" "$n" "$n" > "$W/message-$n"
 sudo doveadm -c "$W/dovecot.conf" save -u mb-fixture -m INBOX < "$W/message-$n"
done
sudo doveadm -c "$W/dovecot.conf" fetch -u mb-fixture 'hdr.message-id hdr.subject body' mailbox INBOX all > "$W/original.txt"
sudo doveadm -c "$W/dovecot.conf" backup -u mb-fixture "mbox:$W/export:INBOX=$W/reference.mbox"
test -s "$W/reference.mbox"
# Native producer is Dovecot, not a synthetic byte header.
sudo chown "$(id -u):$(id -g)" "$W/reference.mbox"
printf 'not a native mbox\n' > "$W/invalid.mbox"
chmod 600 "$W/reference.$EXT" "$W/invalid.$EXT"
test "$(stat -c %s "$W/reference.$EXT")" -le 8388608
CONF_PREFIX="NEW-$(printf '%s' "$KIND" | tr '[:lower:]' '[:upper:]')-ARCHIVE"
make_profile(){
 jq -n --arg source "$1" --arg ram "$W/ram" --argjson bytes "$(stat -c %s "$1")" --arg sha "$(sha256sum "$1"|cut -d' ' -f1)" '{source:$source,ram_stage:$ram,bytes:$bytes,sha256:$sha,quiesced:true}' > "$2"
}
make_profile "$W/reference.$EXT" "$W/source.json"
make_profile "$W/invalid.$EXT" "$W/invalid.json"
BYTES=$(stat -c %s "$W/reference.$EXT");SHA=$(sha256sum "$W/reference.$EXT"|cut -d' ' -f1)
backup(){
 local runner="$1" profile="$2" dest="$3" sha="$4" payload
 if [ "$KIND" = clickhouse ];then
   payload=$(jq -n --arg p "$profile" --arg r "$RECIPIENT" --arg d "$dest" --argjson b "$BYTES" --arg s "$sha" '{profile:$p,recipient:$r,destination:$d,bytes:$b,sha256:$s}')
 else
   payload=$(jq -n --arg p "$profile" --arg r "$RECIPIENT" --arg d "$dest" '{profile:$p,recipient:$r,destination:$d}')
 fi
 "$runner" b-in "$payload"
}
if backup mb_task "$W/invalid.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL invalid input';exit 1;fi
test ! -e "$W/forbidden.age"
jq '.quiesced=false' "$W/source.json" > "$W/not-quiesced.json"
if backup mb_task "$W/not-quiesced.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL unquiesced profile';exit 1;fi
if [ "$KIND" = clickhouse ];then
 if backup mb_task "$W/source.json" "$W/forbidden.age" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
else
 jq '.sha256="0000000000000000000000000000000000000000000000000000000000000000"' "$W/source.json" > "$W/wrong-digest.json"
 if backup mb_task "$W/wrong-digest.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
fi
test ! -e "$W/forbidden.age"
backup mb_task "$W/source.json" "$W/native.age" "$SHA" > "$W/bin.json"
age -d -i "$W/key" "$W/native.age" | cmp "$W/reference.$EXT" -
target(){
 jq -n --arg ram "$W/ram" --arg d "$1" '{ram_stage:$ram,destination:$d}' > "$2"
}
restore(){
 local runner="$1" profile="$2" archive="$3" key="$4" confirm="$5"
 "$runner" r-out "$(jq -n --arg p "$profile" --arg a "$archive" --arg i "$key" --argjson b "$BYTES" --arg s "$SHA" --arg c "$confirm" '{profile:$p,archive:$a,identity:$i,bytes:$b,sha256:$s,confirm:$c}')"
}
target "$W/recovered.$EXT" "$W/target.json"
CONF="$CONF_PREFIX:$W/recovered.$EXT"
if restore mb_task "$W/target.json" "$W/native.age" "$W/wrong-key" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" > "$W/rout.json"
cmp "$W/reference.$EXT" "$W/recovered.$EXT"
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
mb_server_start
backup mb_media_task "$W/source.json" "$W/admin.age" "$SHA" > "$W/admin-bin.json"
target "$W/admin-recovered.$EXT" "$W/admin-target.json"
restore mb_media_task "$W/admin-target.json" "$W/admin.age" "$W/key" "$CONF_PREFIX:$W/admin-recovered.$EXT" > "$W/admin-rout.json"
cmp "$W/reference.$EXT" "$W/admin-recovered.$EXT"
mb_server_stop
# Import the recovered native mbox into a distinct empty Maildir.
sudo doveadm -c "$W/dovecot.conf" -o "mail_location=maildir:$W/restored" import -u mb-fixture "mbox:$W/reimport:INBOX=$W/admin-recovered.mbox" "" all
sudo doveadm -c "$W/dovecot.conf" -o "mail_location=maildir:$W/restored" fetch -u mb-fixture 'hdr.message-id hdr.subject body' mailbox INBOX all > "$W/restored.txt"
# Compare exact exported/reimported message identities and bodies, not just
# archive bytes. Dovecot may assign different mailbox UIDs.
cmp "$W/original.txt" "$W/restored.txt"
for n in 1 2;do
 grep -Fq "mb-fixture-$n@example.invalid" "$W/restored.txt"
 grep -Fq "Independent body token $n" "$W/restored.txt"
done
echo "PASS imap genuine Dovecot export and independent mailbox import/content verification; bounded signed mbox handoff only; no remote service qualification"
