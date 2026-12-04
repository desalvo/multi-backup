#!/usr/bin/env bash
# Real loop device is intentionally NOT a SAN transport. Verify that every
# signed SAN provider refuses an unrelated device and cross-provider profile.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
W=$(mktemp -d /tmp/mb-san-r344.XXXXXXXX)
LOOP=""
cleanup(){ if test -n "$LOOP";then losetup -d "$LOOP"||:;fi;rm -rf "$W"; }
trap cleanup EXIT
mkdir -m 700 "$W/store" "$W/source"
truncate -s 8M "$W/fixture.img"
LOOP=$(losetup --find --show --read-only "$W/fixture.img")
age-keygen -o "$W/key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
SHA=$(sha256sum "$W/fixture.img"|cut -d' ' -f1)
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
jq -n --arg d "$LOOP" --arg s "$SHA" '{device:$d,target_iqn:"iqn.2026-12.test:fixture",lun:0,expected_serial:"fixture",bytes:8388608,sha256:$s}' > "$W/iscsi.json"
jq -n --arg d "$LOOP" --arg s "$SHA" '{device:$d,initiator_wwpn:"0x1000000000000001",target_wwpn:"0x1000000000000002",lun:0,expected_wwid:"fixture",bytes:8388608,sha256:$s}' > "$W/fc.json"
jq -n --arg d "$LOOP" --arg s "$SHA" '{device:$d,subsystem_nqn:"nqn.2026-12.test:fixture",namespace_id:1,expected_wwid:"fixture",bytes:8388608,sha256:$s}' > "$W/nvmeof.json"
jq -n --arg s "$SHA" '{volume:{vg:"mb_missing",lv:"fixture",vg_uuid:"abcdef-abcd-abcd-abcd-abcd-abcd-abcdef",lv_uuid:"abcdef-abcd-abcd-abcd-abcd-abcd-abcdef",bytes:8388608,mode:"local"},sha256:$s}' > "$W/lvm.json"
for id in iscsi fc lvm nvmeof;do
 MB_TASK_ID="$id";MB_TASK_ROOT="$W/signed-$id";mkdir -m 700 "$MB_TASK_ROOT"
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_$id.so" "$MB_TASK_ROOT"
 if mb_task b-in "$(jq -n --arg p "$W/$id.json" --arg r "$W/store" --arg k "$W/key" '{profile:$p,root:$r,identity:$k,label:"synthetic negative fixture"}')" >/dev/null 2>&1;then echo "FAIL unrelated transport $id";exit 1;fi
 for role in b-out r-in r-out;do if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL missing request $id $role";exit 1;fi;done
 if mb_task r-out "$(jq -n --arg r "$W/store" --arg k "$W/key" --arg d "$LOOP" --arg id "$(printf '%064d' 0)" '{root:$r,identity:$k,id:$id,destination:$d,confirm:"WRONG"}')" >/dev/null 2>&1;then echo "FAIL raw target $id";exit 1;fi
done
test "$(sha256sum "$W/fixture.img"|cut -d' ' -f1)" = "$SHA"
echo 'PASS signed SAN transport negative boundaries; not actual SAN field acceptance'
