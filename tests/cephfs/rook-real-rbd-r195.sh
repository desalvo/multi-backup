#!/usr/bin/env bash
# Executes only in the disposable *real* 3-OSD Rook cluster client pod.
set -Eeuo pipefail
umask 077
CLI=/usr/local/bin/multi-backup-native
for bin in ceph rbd age-keygen jq sha256sum cmp;do command -v "$bin" >/dev/null;done
D="$(mktemp -d /tmp/mb-rbd-r195.XXXXXXXX)"
trap 'rm -rf "$D"' EXIT
POOL=mb-ci-rbd
ceph osd pool create "$POOL" 32 >/dev/null
rbd pool init "$POOL"
dd if=/dev/urandom of="$D/source.raw" bs=1M count=2 status=none
rbd import --image-format 2 "$D/source.raw" "$POOL/source" >/dev/null
rbd snap create "$POOL/source@frozen"
SNAP="$(rbd snap ls --format json "$POOL/source" | jq -er '.[] | select(.name=="frozen") | .id')"
test "$SNAP" -gt 0
SIZE="$(wc -c < "$D/source.raw" | tr -d ' ')"
HASH="$(sha256sum "$D/source.raw" | awk '{print $1}')"
rbd resize --size 4M "$POOL/source" >/dev/null
rbd export --no-progress "$POOL/source@frozen" "$D/pinned.raw" >/dev/null
cmp "$D/source.raw" "$D/pinned.raw"
jq -n --arg pool "$POOL" --arg hash "$HASH" --argjson size "$SIZE" \
  --argjson snap "$SNAP" \
  '{pool:$pool,image:"source",snapshot:"frozen",snapshot_id:$snap,bytes:$size,sha256:$hash}' > "$D/snapshot.json"
chmod 0600 "$D/snapshot.json"
age-keygen -o "$D/identity" >/dev/null 2>&1
RECIPIENT="$(age-keygen -y "$D/identity")"
"$CLI" storage init --root "$D/store" --recipient "$RECIPIENT" >/dev/null
"$CLI" plugins rbd-snapshot-backup --snapshot-json "$D/snapshot.json" \
  --root "$D/store" --identity "$D/identity" --label real-rbd-snapshot \
  --json > "$D/backup.json"
jq -e '.provider=="rbd" and .encrypted and .bytes == 2097152' "$D/backup.json" >/dev/null
ID="$(jq -er .backup_id "$D/backup.json")"
"$CLI" storage verify-chain --root "$D/store" --identity "$D/identity" --id "$ID" >/dev/null
"$CLI" plugins rbd-restore-new --root "$D/store" --identity "$D/identity" \
  --id "$ID" --pool "$POOL" --image recovered-new \
  --confirm-new-image "$POOL/recovered-new" --json > "$D/restore.json"
jq -e '.provider=="rbd" and .created_new_image and .bytes==2097152' "$D/restore.json" >/dev/null
rbd export --no-progress "$POOL/recovered-new" "$D/recovered.raw" >/dev/null
cmp "$D/source.raw" "$D/recovered.raw"
if "$CLI" plugins rbd-restore-new --root "$D/store" --identity "$D/identity" \
  --id "$ID" --pool "$POOL" --image recovered-new \
  --confirm-new-image "$POOL/recovered-new" >/dev/null 2>&1;then
  echo 'FAIL: RBD allowed replacing existing output image' >&2;exit 1
fi
jq '.sha256="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"' \
  "$D/snapshot.json" > "$D/bad-snapshot.json"
chmod 0600 "$D/bad-snapshot.json"
if "$CLI" plugins rbd-snapshot-backup --snapshot-json "$D/bad-snapshot.json" \
  --root "$D/store" --identity "$D/identity" --label incorrect-sha >/dev/null 2>&1;then
  echo 'FAIL: RBD accepted the wrong independently pinned SHA256' >&2;exit 1
fi
echo 'PASS real RBD snapshot ID+hash pinned Rust age B-In, new-image import and independent RBD export restore with negative tests'

# RBD archive target contains age ciphertext only; no mapping required.
FSID="$(ceph fsid)"
mkdir "$D/archive-source"
printf 'RBD independent encrypted archive fixture\n' > "$D/archive-source/value.txt"
CONFIRM="NEW-ARCHIVE:$FSID:$POOL/archive-new"
if "$CLI" plugins rbd-output-backup --source "$D/archive-source" --pool "$POOL" --image archive-new --fsid "$FSID" --confirm-new-image wrong --recipient "$RECIPIENT" --identity "$D/identity";then echo 'FAIL wrong confirmation';exit 1;fi
"$CLI" plugins rbd-output-backup --source "$D/archive-source" --pool "$POOL" --image archive-new --fsid "$FSID" --confirm-new-image "$CONFIRM" --recipient "$RECIPIENT" --identity "$D/identity" --max-transfer-bps 10485760 --json > "$D/archive-pin.json"
jq -e '.pool=="mb-ci-rbd" and .image=="archive-new" and (.bytes>0) and (.image_id|length>0)' "$D/archive-pin.json"
rbd export --no-progress "$POOL/archive-new" "$D/ciphertext.raw"
test "$(head -c 21 "$D/ciphertext.raw")" = 'age-encryption.org/v1'
if grep -aFq 'RBD independent encrypted archive fixture' "$D/ciphertext.raw";then echo 'FAIL plaintext in image';exit 1;fi
"$CLI" plugins rbd-output-restore --receipt "$D/archive-pin.json" --identity "$D/identity" --destination "$D/archive-recovered" --json
cmp "$D/archive-source/value.txt" "$D/archive-recovered/multi-backup/rbd-archive/value.txt"
if "$CLI" plugins rbd-output-backup --source "$D/archive-source" --pool "$POOL" --image archive-new --fsid "$FSID" --confirm-new-image "$CONFIRM" --recipient "$RECIPIENT" --identity "$D/identity";then echo 'FAIL existing archive';exit 1;fi
jq '.image_id="bad"' "$D/archive-pin.json" > "$D/bad-pin.json"
if "$CLI" plugins rbd-output-restore --receipt "$D/bad-pin.json" --identity "$D/identity" --destination "$D/bad";then echo 'FAIL changed image ID';exit 1;fi
test ! -e "$D/bad"
age-keygen -o "$D/wrong-key" >/dev/null 2>&1
if "$CLI" plugins rbd-output-restore --receipt "$D/archive-pin.json" --identity "$D/wrong-key" --destination "$D/wrong";then echo 'FAIL wrong age key';exit 1;fi
test ! -e "$D/wrong"
echo 'PASS genuine RBD encrypted image B-Out/R-In, pinned FSID and ID, independent readback, create-only and wrong-key denial'

# Exact signed module in the same disposable real Rook cluster.
if test "${MB_SIGNED_RBD_LAB:-0}" = 1;then
  MB_TASK_ID=rbd;MB_TASK_HOST=/usr/local/bin/multi-backup-plugin-host;MB_TASK_ROOT="$D/signed"
  mkdir -m 700 "$MB_TASK_ROOT" "$D/signed-store"
  source /tmp/signed-task-fixture.sh
  mb_sign_fixture rbd /tmp/libmulti_backup_plugin_rbd.so "$MB_TASK_ROOT"
  # Separate per-role non-admin CephX clients, pool-only OSD capabilities.
  # Never emit keyrings or access profiles into the logs.
  ceph config generate-minimal-conf > "$D/scoped-ceph.conf"
  for role in snapshot-read archive-write archive-read restore-write;do
    client="client.mb-r423-$role"
    cap="profile rbd pool=$POOL"
    case "$role" in snapshot-read|archive-read) cap="profile rbd-read-only pool=$POOL";;esac
    ceph auth get-or-create "$client" mon 'profile rbd' osd "$cap" -o "$D/$role.keyring" >/dev/null
    chmod 600 "$D/$role.keyring"
    jq -n --arg f "$FSID" --arg c "$client" --arg conf "$D/scoped-ceph.conf" --arg k "$D/$role.keyring" --arg r "$role" '{fsid:$f,client:$c,conf:$conf,keyring:$k,role:$r}' > "$D/$role.json"
  done
  "$CLI" storage init --root "$D/signed-store" --recipient "$RECIPIENT" >/dev/null
  bin(){
    jq -n --arg a "$1" --arg s "$2" --arg r "$D/signed-store" --arg k "$D/identity" '{access:$a,snapshot:$s,root:$r,identity:$k,label:"signed-rbd"}'
  }
  if mb_task b-in "$(bin "$D/archive-read.json" "$D/snapshot.json")" >/dev/null 2>&1;then echo 'FAIL wrong signed RBD role';exit 1;fi
  if mb_task b-in "$(bin "$D/snapshot-read.json" "$D/bad-snapshot.json")" >/dev/null 2>&1;then echo 'FAIL wrong signed RBD hash';exit 1;fi
  mb_task b-in "$(bin "$D/snapshot-read.json" "$D/snapshot.json")" > "$D/signed-bin.json"
  jq -e --arg h "$HASH" '.plugin=="rbd" and .verified and .sha256==$h and .bytes==2097152' "$D/signed-bin.json"
  SID=$(jq -er .id "$D/signed-bin.json")
  rout(){
    jq -n --arg a "$D/restore-write.json" --arg r "$D/signed-store" --arg k "$D/identity" --arg id "$SID" --arg p "$POOL" --arg n "$1" --arg c "NEW-RBD:$FSID:$POOL/$1" '{access:$a,root:$r,identity:$k,id:$id,pool:$p,image:$n,confirm:$c}'
  }
  if mb_task r-out "$(rout signed-recovered | jq --arg c "$POOL/signed-recovered" '.confirm=$c')" >/dev/null 2>&1;then echo 'FAIL missing FSID in signed RBD confirmation';exit 1;fi
  if rbd info "$POOL/signed-recovered" >/dev/null 2>&1;then echo 'FAIL target created on denied confirmation';exit 1;fi
  mb_task r-out "$(rout signed-recovered)" | jq -e '.create_only and .readback_verified and (.guest_boot_certified|not)'
  rbd export --no-progress "$POOL/signed-recovered" "$D/signed-restored.raw" >/dev/null
  cmp "$D/source.raw" "$D/signed-restored.raw"
  if mb_task r-out "$(rout signed-recovered)" >/dev/null 2>&1;then echo 'FAIL duplicate signed RBD restore';exit 1;fi
  bout(){
    jq -n --arg a "$D/archive-write.json" --arg b "$1" --arg s "$D/archive-source" --arg k "$D/identity" --arg r "$RECIPIENT" --arg p "$POOL" --arg c "NEW-ARCHIVE:$FSID:$POOL/signed-archive" '{access:$a,recovery_access:$b,source:$s,identity:$k,recipient:$r,pool:$p,image:"signed-archive",confirm:$c}'
  }
  if mb_task b-out "$(bout "$D/archive-write.json")" >/dev/null 2>&1;then echo 'FAIL same signed Ceph principal';exit 1;fi
  mb_task b-out "$(bout "$D/archive-read.json")" > "$D/signed-bout.json"
  jq -e '.encrypted and .create_only and .readback_verified' "$D/signed-bout.json"
  jq -e .pin "$D/signed-bout.json" > "$D/signed-pin.json"
  rbd export --no-progress "$POOL/signed-archive" "$D/signed-cipher.raw" >/dev/null
  test "$(head -c 21 "$D/signed-cipher.raw")" = 'age-encryption.org/v1'
  if grep -aFq 'RBD independent encrypted archive fixture' "$D/signed-cipher.raw";then echo 'FAIL plaintext signed image';exit 1;fi
  rin(){
    jq -n --arg a "$D/archive-read.json" --arg p "$1" --arg k "$2" --arg d "$3" --arg c "NEW-VIRTUAL-RECOVERY:rbd:$3" '{access:$a,pin:$p,identity:$k,destination:$d,confirm:$c}'
  }
  jq '.image_id="bad"' "$D/signed-pin.json" > "$D/signed-bad-pin.json"
  if mb_task r-in "$(rin "$D/signed-bad-pin.json" "$D/identity" "$D/signed-invalid")" >/dev/null 2>&1;then echo 'FAIL changed signed RBD image ID';exit 1;fi
  test ! -e "$D/signed-invalid"
  if mb_task r-in "$(rin "$D/signed-pin.json" "$D/wrong-key" "$D/signed-wrong")" >/dev/null 2>&1;then echo 'FAIL signed RBD wrong key';exit 1;fi
  test ! -e "$D/signed-wrong"
  mb_task r-in "$(rin "$D/signed-pin.json" "$D/identity" "$D/signed-recovered-archive")" | jq -e '.verified and .create_only'
  cmp "$D/archive-source/value.txt" "$D/signed-recovered-archive/multi-backup/rbd-archive/value.txt"
  if mb_task r-in "$(rin "$D/signed-pin.json" "$D/identity" "$D/signed-recovered-archive")" >/dev/null 2>&1;then echo 'FAIL duplicate signed RBD archive recovery';exit 1;fi
  if mb_task b-out "$(bout "$D/archive-read.json")" >/dev/null 2>&1;then echo 'FAIL duplicate signed RBD archive';exit 1;fi
  echo 'PASS genuine RBD independent signed broker four roles with distinct CephX credentials and byte readback'
fi
