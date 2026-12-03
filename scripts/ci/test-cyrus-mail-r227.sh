#!/usr/bin/env bash
set -euo pipefail
umask 077
work="$1"; account="$2"; cli="$3"
[[ "$work" == "$HOME"/.mb-ssh-ci.* && "$account" == "$(id -un)" ]] || exit 1
container="mb-cyrus-r227-$$"
image="mb-cyrus-r227:ci"
trap 'docker rm -f "$container" >/dev/null 2>&1 || :' EXIT
docker build -f tests/mail/cyrus.Dockerfile -t "$image" .
docker run --network none --init -d --name "$container" "$image" sleep infinity >/dev/null
docker exec "$container" bash /usr/local/bin/cyrus-fixture.sh source
docker cp "$container:/mb-cyrus-ci/private/output.tar" "$work/remote/cyrus-native.tar"
docker cp "$container:/mb-cyrus-ci/private/output.tar.receipt.json" "$work/cyrus-receipt.json"
chmod 0600 "$work/remote/cyrus-native.tar" "$work/cyrus-receipt.json"
python3 - "$work" <<'PY'
import hashlib,json,sys
from pathlib import Path
w=Path(sys.argv[1])
ssh=json.loads((w/"ssh-source.json").read_text())
p=w/"remote/cyrus-native.tar"
receipt=json.loads((w/"cyrus-receipt.json").read_text())
assert receipt["bytes"]==p.stat().st_size and receipt["sha256"]==hashlib.sha256(p.read_bytes()).hexdigest()
ssh.update(remote_file=str(p),expected_bytes=receipt["bytes"],expected_sha256=receipt["sha256"])
(w/"cyrus-native.json").write_text(json.dumps({"engine":"cyrus","mailbox":"cyrus-fixture","export_snapshot_attested":True,"ssh":ssh,"limits":{"max_concurrent_jobs":1,"threads_per_job":1,"max_transfer_bytes_per_sec":1048576}}))
PY
"$cli" plugins mail-server-backup --profile-json "$work/cyrus-native.json" --root "$work/stream-store" --identity "$work/stream-age-identity" --label native-cyrus > "$work/cyrus-snapshot.json"
id="$(jq -er .id "$work/cyrus-snapshot.json")"
"$cli" storage verify --root "$work/stream-store" --identity "$work/stream-age-identity" --id "$id"
"$cli" storage restore --root "$work/stream-store" --identity "$work/stream-age-identity" --id "$id" --destination "$work/cyrus-restored"
hash="$(printf '%s' cyrus-fixture | sha256sum | awk '{print $1}')"
file="$work/cyrus-restored/mailboxes/cyrus/$hash/ssh/127.0.0.1/$account/${work#/}/remote/cyrus-native.tar"
cmp "$work/remote/cyrus-native.tar" "$file"
# Actual exclusive SFTP R-Out to a new export on the recovery host.
# Use a canonical safe non-dot path accepted by the production SSH policy.
stage_root="$(mktemp -d /tmp/mb-mail-cyrus.XXXXXXXX)"
chmod 0700 "$stage_root"
trap 'docker rm -f "$container" >/dev/null 2>&1 || :; rm -rf -- "$stage_root"' EXIT
jq --arg dir "$stage_root" '{host,user,port,identity_file,known_hosts_file,remote_directory:$dir,transport:"sftp"}' "$work/ssh-source.json" > "$work/mail-recovery.json"
port=$(jq -er .port "$work/mail-recovery.json")
target=restored-cyrus.tar
confirm="NEW-MAIL:cyrus:cyrus-fixture:127.0.0.1:$port:$account:$stage_root/$target"
stage_mail(){
 "$cli" plugins mail-server-stage-restore --profile-json "$work/cyrus-native.json" --config "$work/mail-recovery.json" \
   --new-filename "$target" --root "$work/stream-store" --identity "$work/stream-age-identity" --id "$id" --confirm-target "$1"
}
if stage_mail WRONG;then echo 'FAIL wrong mailbox confirmation';exit 1;fi
test ! -e "$stage_root/$target"
stage_mail "$confirm" > "$work/cyrus-stage-receipt.json"
jq -e '.provider=="mail-server" and .create_only and .independent_remote_readback and .native_import_required and (.mailbox_restored|not)' "$work/cyrus-stage-receipt.json"
cmp "$work/remote/cyrus-native.tar" "$stage_root/$target"
if stage_mail "$confirm";then echo 'FAIL duplicate mailbox export';exit 1;fi
test "$(stat -c '%a' "$stage_root/$target")" = 600
docker cp "$stage_root/$target" "$container:/mb-cyrus-ci/private/input.tar"
docker exec "$container" sh -ec 'chown cyrus:"$(id -gn cyrus)" /mb-cyrus-ci/private/input.tar; chmod 0600 /mb-cyrus-ci/private/input.tar; mv /mb-cyrus-ci/private/original /mb-cyrus-ci/private/old-fenced'
docker exec "$container" bash /usr/local/bin/cyrus-fixture.sh restore
echo 'PASS native Cyrus offline export, real pinned SSH and age, new native Cyrus instance restore'
