#!/usr/bin/env bash
# Run in the extracted appliance chroot after initialization, with real age.
set -euo pipefail
root="$1"; uid="$2"; gid="$3"
old=/var/lib/multi-backup/data
new=/mnt/reattached-store
key=/etc/multi-backup/secrets/age-identity
registry=/var/lib/multi-backup/recovery-test.json
native() { chroot --userspec="$uid:$gid" "$root" /usr/bin/env MULTI_BACKUP_AGE_MODE=private-linux /usr/bin/multi-backup-native "$@"; }
id="$(native recovery identify --root "$old" --identity "$key")"
# Refuse the missing private provenance even with Debian age still on PATH.
proof="$root/usr/lib/multi-backup/age/1.4.0/provenance.json"
mv "$proof" "$proof.held"
if native recovery identify --root "$old" --identity "$key" >/dev/null 2>&1; then echo "Missing proof accepted" >&2; exit 1; fi
mv "$proof.held" "$proof"
test "$(native recovery identify --root "$old" --identity "$key")" = "$id"
echo "PASS Debian classic read, private hybrid store and missing receipt refusal"
native recovery create-registry --root "$old" --identity "$key" --registry "$registry"
# The extraction chroot deliberately has no /proc mount; exercise only its
# explicit recovery roots. Production still defaults to kernel mount discovery.
python3 - "$root$registry" <<'PY'
import json
import sys
from pathlib import Path
p = Path(sys.argv[1])
r = json.loads(p.read_text())
r["scan_local_mounts"] = False
p.write_text(json.dumps(r))
PY
install -d -o "$uid" -g "$gid" -m0700 "$root/var/lib/multi-backup/recovery-fixture"
printf 'reattached encrypted data\n' > "$root/var/lib/multi-backup/recovery-fixture/proof"
printf '[{"namespace":"fixture","directory":"/var/lib/multi-backup/recovery-fixture"}]\n' > "$root/var/lib/multi-backup/recovery-source.json"
chown "$uid:$gid" "$root/var/lib/multi-backup/recovery-source.json" "$root/var/lib/multi-backup/recovery-fixture/proof"
native storage backup --root "$old" --identity "$key" --label recovery-test --sources-json /var/lib/multi-backup/recovery-source.json > "$root/var/lib/multi-backup/recovery-snapshot.json"
snapshot="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "$root/var/lib/multi-backup/recovery-snapshot.json")"
mv "$root$old" "$root$new"
test "$(native recovery identify --root "$new" --identity "$key")" = "$id"
test "$(native recovery resolve-root --registry "$registry" --identity "$key")" = "$new"
resolved="$(native recovery resolve-stores --registry "$registry" --identity "$key")"
[[ "$resolved" == "$new" ]] || { printf "Expected exact store path %s, got %s\\n" "$new" "$resolved" >&2; exit 1; }
native storage verify --root "$new" --identity "$key" --id "$snapshot"
native storage restore --root "$new" --identity "$key" --id "$snapshot" --destination /var/lib/multi-backup/recovery-output
cmp "$root/var/lib/multi-backup/recovery-fixture/proof" "$root/var/lib/multi-backup/recovery-output/fixture/proof"
cp -a "$root$new" "$root$old"
if native recovery discover --registry "$registry" --identity "$key"; then echo "Duplicate accepted" >&2; exit 1; fi
rm -rf -- "$root$old"
chroot "$root" age-keygen -o /var/lib/multi-backup/recovery-wrong.age >/dev/null 2>&1
chown "$uid:$gid" "$root/var/lib/multi-backup/recovery-wrong.age"
if native recovery discover --registry "$registry" --identity /var/lib/multi-backup/recovery-wrong.age; then echo "Wrong key accepted" >&2; exit 1; fi
mv "$root$new" "$root/var/lib/multi-backup/not-searched"
if native recovery discover --registry "$registry" --identity "$key"; then echo "Missing store accepted" >&2; exit 1; fi
mv "$root/var/lib/multi-backup/not-searched" "$root$old"
test "$(native recovery resolve-root --registry "$registry" --identity "$key")" = "$old"
echo "PASS encrypted local store identity, moved path, full restore, duplicate/wrong key/missing rejection."
