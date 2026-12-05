#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
W=$(mktemp -d /var/lib/libvirt/images/mb-ci.XXXXXXXX)
SRC_UUID=$(cat /proc/sys/kernel/random/uuid)
DST_UUID=$(cat /proc/sys/kernel/random/uuid)
SRC_NAME=mb-source-${SRC_UUID:0:8}
DST_NAME=mb-recovered-${DST_UUID:0:8}
v(){ virsh --connect qemu:///system "$@"; }
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 v undefine "$DST_UUID" >/dev/null 2>&1 || true
 v undefine "$SRC_UUID" >/dev/null 2>&1 || true
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/source" "$W/store"
CLI="$(realpath rust/target/debug/multi-backup-native)"
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-task-fixture.sh
MB_TASK_ROOT="$W"; MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
MB_TASK_ID=libvirt
mb_sign_fixture libvirt rust/target/release/libmulti_backup_plugin_libvirt.so "$W" '["b-in","r-out"]'
age-keygen -o "$W/key.age-id" >/dev/null 2>&1
age-keygen -o "$W/wrong.age-id" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key.age-id")
"$CLI" storage init --root "$W/store" --recipient "$RECIPIENT"
qemu-img create -f qcow2 "$W/source/disk.qcow2" 32M
qemu-io -f qcow2 -c 'write -P 0x5a 1M 64k' "$W/source/disk.qcow2"
chmod 600 "$W/source/disk.qcow2"
cat > "$W/source-definition.xml" <<EOF
<domain type='qemu'><name>$SRC_NAME</name><uuid>$SRC_UUID</uuid><memory unit='KiB'>262144</memory><vcpu>1</vcpu><os><type arch='x86_64'>hvm</type><boot dev='hd'/></os><devices><disk type='file' device='disk'><driver name='qemu' type='qcow2'/><source file='$W/source/disk.qcow2'/><target dev='vda' bus='virtio'/></disk></devices></domain>
EOF
v define "$W/source-definition.xml"
test "$(LC_ALL=C v domstate "$SRC_UUID")" = 'shut off'
LC_ALL=C v dumpxml --inactive "$SRC_UUID" > "$W/source/domain.xml"
D_BYTES=$(stat -c %s "$W/source/disk.qcow2"); D_SHA=$(sha256sum "$W/source/disk.qcow2"|cut -d' ' -f1)
X_BYTES=$(stat -c %s "$W/source/domain.xml"); X_SHA=$(sha256sum "$W/source/domain.xml"|cut -d' ' -f1)
jq -n --arg src "$W/source" --arg uuid "$SRC_UUID" --argjson db "$D_BYTES" --arg ds "$D_SHA" --argjson xb "$X_BYTES" --arg xs "$X_SHA" '{source:$src,uuid:$uuid,offline_attested:true,disk:{bytes:$db,sha256:$ds},xml:{bytes:$xb,sha256:$xs}}' > "$W/source.json"
jq '.offline_attested=false' "$W/source.json" > "$W/unsafe.json"
jq '.disk.sha256="0000000000000000000000000000000000000000000000000000000000000000"' "$W/source.json" > "$W/wrong.json"
backup(){
 local runner="${2:-mb_task}"
 "$runner" b-in "$(jq -n --arg profile "$1" --arg root "$W/store" --arg identity "$W/key.age-id" '{profile:$profile,root:$root,identity:$identity,label:"offline lab"}')"
}
if backup "$W/unsafe.json" >/dev/null 2>&1;then echo 'FAIL offline attestation';exit 1;fi
if backup "$W/wrong.json" >/dev/null 2>&1;then echo 'FAIL disk digest';exit 1;fi
mb_server_start
backup "$W/source.json" mb_server_task > "$W/bin.json"
ID=$(jq -er .id "$W/bin.json")
"$CLI" storage verify --root "$W/store" --identity "$W/key.age-id" --id "$ID"
DEST="$W/restored"
jq -n --arg dest "$DEST" --arg source "$SRC_UUID" --arg new "$DST_UUID" --arg name "$DST_NAME" --argjson db "$D_BYTES" --arg ds "$D_SHA" --argjson xb "$X_BYTES" --arg xs "$X_SHA" '{destination:$dest,source_uuid:$source,new_uuid:$new,new_name:$name,disk:{bytes:$db,sha256:$ds},xml:{bytes:$xb,sha256:$xs}}' > "$W/restore.json"
restore(){
 local runner="${3:-mb_task}"
 "$runner" r-out "$(jq -n --arg profile "$W/restore.json" --arg root "$W/store" --arg identity "$1" --arg id "$ID" --arg confirm "$2" '{profile:$profile,root:$root,identity:$identity,id:$id,confirm:$confirm}')"
}
CONF="NEW-LIBVIRT-PACKAGE:$DST_UUID:$DEST"
if restore "$W/wrong.age-id" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if restore "$W/key.age-id" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
test ! -e "$DEST"
restore "$W/key.age-id" "$CONF" mb_server_task > "$W/rout.json"
jq -e '.create_only and .independent_readback and .xml_validated and .native_define_required and (.vm_defined|not)' "$W/rout.json"
if restore "$W/key.age-id" "$CONF" >/dev/null 2>&1;then echo 'FAIL overwrite';exit 1;fi
if mb_task b-out '{}' >/dev/null 2>&1;then echo 'FAIL unauthorized role';exit 1;fi
cmp "$W/source/disk.qcow2" "$DEST/disk.qcow2"
cmp "$W/source/domain.xml" "$DEST/domain.xml"
qemu-io -r -f qcow2 -c 'read -P 0x5a 1M 64k' "$DEST/disk.qcow2"
# Independent genuine local QEMU/libvirt definition of a NEW fixture only.
if v dominfo "$DST_UUID" >/dev/null 2>&1;then echo 'FAIL UUID exists';exit 1;fi
if v dominfo "$DST_NAME" >/dev/null 2>&1;then echo 'FAIL name exists';exit 1;fi
v define --validate "$DEST/recovered-domain.xml"
test "$(v domuuid "$DST_NAME")" = "$DST_UUID"
test "$(LC_ALL=C v domstate "$DST_UUID")" = 'shut off'
test "$(LC_ALL=C v domstate "$SRC_UUID")" = 'shut off'
LC_ALL=C v dumpxml --inactive "$DST_UUID" | grep -F "$DEST/disk.qcow2"
echo 'PASS genuine signed offline libvirt/QEMU package, independent qcow2 data and new inactive domain definition; no boot, live, multi-disk, external backing or full device-fidelity qualification'
