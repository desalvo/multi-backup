#!/usr/bin/env bash
# Native Dovecot 2.3 dsync + real pinned SSH + age + native import to NEW Maildir.
# Called only by the disposable OpenSSH fixture. Does not start an IMAP daemon.
set -euo pipefail
umask 077
work="$1"; account="$2"; cli="$3"
[[ "$work" == "$HOME"/.mb-ssh-ci.* && "$account" == "$(id -un)" ]] || exit 1
dovecot --version
base="$work/dovecot"
mkdir -p "$base"/{source/{cur,new,tmp},home,run}
cat > "$base/dovecot.conf" <<EOF
base_dir = $base/run
state_dir = $base/run
mail_home = $base/home
mail_location = maildir:$base/source
mail_uid = $(id -u)
mail_gid = $(id -g)
first_valid_uid = $(id -u)
ssl = no
protocols = imap
EOF
cat > "$base/source/new/1700000000.M1.fixture" <<'MAIL'
From: sender@example.invalid
To: mailbox@example.invalid
Subject: Multi Backup native mail acceptance
Message-ID: <native-mail-001@example.invalid>
Date: Tue, 14 Nov 2023 22:13:20 +0000

Original INBOX message.
MAIL
mkdir -p "$base/source/.Archive/"{cur,new,tmp}
cat > "$base/source/.Archive/cur/1700000001.M2.fixture:2,FS" <<'MAIL'
From: sender@example.invalid
To: mailbox@example.invalid
Subject: Archived native mail
Message-ID: <native-mail-002@example.invalid>
Date: Tue, 14 Nov 2023 22:13:21 +0000

Original archived message, flagged and seen.
MAIL
# Read from the actual mailbox engine; no live spool tar used as source.
bash scripts/mail/dovecot-export.sh --config "$base/dovecot.conf" --mailbox native@example.invalid --output "$work/remote/dovecot-native.tar"
doveadm -c "$base/dovecot.conf" -f tab fetch 'mailbox uid guid flags hdr.message-id' ALL > "$base/original.tsv"
test -s "$base/original.tsv"
test -s "$work/remote/dovecot-native.tar.receipt.json"
python3 - "$work" <<'PY'
import hashlib,json,sys
from pathlib import Path
w=Path(sys.argv[1])
ssh=json.loads((w/"ssh-source.json").read_text())
p=w/"remote/dovecot-native.tar"
receipt=json.loads(Path(str(p)+".receipt.json").read_text())
assert receipt["bytes"]==p.stat().st_size and receipt["sha256"]==hashlib.sha256(p.read_bytes()).hexdigest()
ssh.update(remote_file=str(p),expected_bytes=receipt["bytes"],expected_sha256=receipt["sha256"])
(w/"dovecot-native.json").write_text(json.dumps({"engine":"dovecot","mailbox":"native@example.invalid","export_snapshot_attested":True,"ssh":ssh,"limits":{"max_concurrent_jobs":1,"threads_per_job":1,"max_transfer_bytes_per_sec":1048576}}))
PY
"$cli" plugins mail-server-backup --profile-json "$work/dovecot-native.json" --root "$work/stream-store" --identity "$work/stream-age-identity" --label native-dovecot > "$base/snapshot.json"
id="$(jq -er .id "$base/snapshot.json")"
"$cli" storage verify --root "$work/stream-store" --identity "$work/stream-age-identity" --id "$id"
"$cli" storage restore --root "$work/stream-store" --identity "$work/stream-age-identity" --id "$id" --destination "$base/restored"
hash="$(printf '%s' native@example.invalid | sha256sum | awk '{print $1}')"
recovered="$base/restored/mailboxes/dovecot/$hash/ssh/127.0.0.1/$account/${work#/}/remote/dovecot-native.tar"
cmp "$work/remote/dovecot-native.tar" "$recovered"
# Actual exclusive SFTP R-Out to a new export on the recovery host.
# Use a canonical safe non-dot path accepted by the production SSH policy.
stage_root="$(mktemp -d /tmp/mb-mail-dovecot.XXXXXXXX)"
chmod 0700 "$stage_root"
trap 'rm -rf -- "$stage_root"' EXIT
jq --arg dir "$stage_root" '{host,user,port,identity_file,known_hosts_file,remote_directory:$dir,transport:"sftp"}' "$work/ssh-source.json" > "$work/mail-recovery.json"
port=$(jq -er .port "$work/mail-recovery.json")
target=restored-dovecot.tar
confirm="NEW-MAIL:dovecot:native@example.invalid:127.0.0.1:$port:$account:$stage_root/$target"
stage_mail(){
 "$cli" plugins mail-server-stage-restore --profile-json "$work/dovecot-native.json" --config "$work/mail-recovery.json" \
   --new-filename "$target" --root "$work/stream-store" --identity "$work/stream-age-identity" --id "$id" --confirm-target "$1"
}
if stage_mail WRONG;then echo 'FAIL wrong mailbox confirmation';exit 1;fi
test ! -e "$stage_root/$target"
stage_mail "$confirm" > "$base/dovecot-stage-receipt.json"
jq -e '.provider=="mail-server" and .create_only and .independent_remote_readback and .native_import_required and (.mailbox_restored|not)' "$base/dovecot-stage-receipt.json"
cmp "$work/remote/dovecot-native.tar" "$stage_root/$target"
if stage_mail "$confirm";then echo 'FAIL duplicate mailbox export';exit 1;fi
test "$(stat -c '%a' "$stage_root/$target")" = 600
bash scripts/mail/dovecot-restore.sh --config "$base/dovecot.conf" --mailbox native@example.invalid \
  --archive "$stage_root/$target" --sha256 "$(sha256sum "$recovered" | awk '{print $1}')" \
  --bytes "$(stat -c %s "$recovered")" --destination "$base/recovered-mailbox" \
  --confirm "NEW-MAILDIR:native@example.invalid:$base/recovered-mailbox"

doveadm -c "$base/dovecot.conf" -o "mail_location=maildir:$base/recovered-mailbox" -f tab fetch 'mailbox uid guid flags hdr.message-id' ALL > "$base/restored.tsv"
LC_ALL=C sort "$base/original.tsv" > "$base/original.sorted"
LC_ALL=C sort "$base/restored.tsv" > "$base/restored.sorted"
cmp "$base/original.sorted" "$base/restored.sorted"
grep -q native-mail-001 "$base/restored.tsv"
grep -q native-mail-002 "$base/restored.tsv"
echo 'PASS native Dovecot dsync export, pinned SSH encrypted backup, native restore to new Maildir and mailbox UID/GUID/flags comparison'
