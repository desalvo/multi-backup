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
 # All four providers, including FC without a physical fabric, must
 # deny retired routes before profile access or any side effect.
 for op in backup restore;do
   if test "$op" = backup;then args=(--source "$W/source" --recipient "$RECIPIENT");else args=(--destination "$W/retired-$id");fi
   if "$CLI" plugins "$id-output-$op" --config "$W/$id.json" --filename retired.tar.gz.age --identity "$W/key" "${args[@]}" > "$W/retired.log" 2>&1;then echo "FAIL static archive $id $op";exit 1;fi
   grep -Fq 'Static SAN archive execution retired' "$W/retired.log"
 done
 test ! -e "$W/retired-$id"
 if test "$id" = iscsi || test "$id" = nvmeof;then
  reason="Static iSCSI image execution retired";test "$id" != nvmeof || reason="Static NVMe image execution retired"
  for op in snapshot-backup restore-image;do
   if test "$op" = snapshot-backup;then args=(--snapshot-json "$W/missing" --label retired);else args=(--id "$(printf '%064d' 0)" --destination "$W/retired-image-$id");fi
   if "$CLI" plugins "$id-$op" --root "$W/missing-store" --identity "$W/missing-key" "${args[@]}" >"$W/retired.log" 2>&1;then echo "FAIL static image $id $op";exit 1;fi
   grep -Fq "$reason" "$W/retired.log"
  done
  test ! -e "$W/missing-store" && test ! -e "$W/retired-image-$id"
 fi
 for role in b-out r-in r-out;do if mb_task "$role" '{}' >/dev/null 2>&1;then echo "FAIL missing request $id $role";exit 1;fi;done
 if mb_task r-out "$(jq -n --arg r "$W/store" --arg k "$W/key" --arg d "$LOOP" --arg id "$(printf '%064d' 0)" '{root:$r,identity:$k,id:$id,destination:$d,confirm:"WRONG"}')" >/dev/null 2>&1;then echo "FAIL raw target $id";exit 1;fi
done
# Independently create typed encrypted fixture manifests to exercise the
# offline R-Out route for every provider (not actual transport B-In).
mkdir -m 700 "$W/typed-store"
"$CLI" storage init --root "$W/typed-store" --recipient "$RECIPIENT" --chunk-mib 1 >/dev/null
for id in iscsi fc lvm nvmeof;do
 MB_TASK_ID="$id";MB_TASK_ROOT="$W/signed-$id"
 case "$id" in
  iscsi) member="$(printf '%s' iqn.2026-12.test:fixture|od -An -v -tx1|tr -d ' \n')/lun_0.raw";;
  fc) member="0x1000000000000002/lun_0.raw";;
  lvm) member="abcdef-abcd-abcd-abcd-abcd-abcd-abcdef/abcdef-abcd-abcd-abcd-abcd-abcd-abcdee.raw";;
  nvmeof) member="$(printf '%s' nqn.2026-12.test:fixture|od -An -v -tx1|tr -d ' \n')/ns_1.raw";;
 esac
 mkdir -m 700 -p "$W/typed-$id/$(dirname "$member")"
 cp "$W/fixture.img" "$W/typed-$id/$member"
 jq -n --arg d "$W/typed-$id" --arg ns "$id" '[{namespace:$ns,directory:$d}]' > "$W/$id-typed-sources.json"
 "$CLI" storage backup --sources-json "$W/$id-typed-sources.json" --root "$W/typed-store" --identity "$W/key" --label "typed offline fixture $id" --json > "$W/$id-typed.json"
 BID=$(jq -er .id "$W/$id-typed.json")
 req=$(jq -n --arg r "$W/typed-store" --arg k "$W/key" --arg i "$BID" --arg d "$W/restored-$id" --arg c "NEW-BLOCK-IMAGE:$id:$W/restored-$id" '{root:$r,identity:$k,id:$i,destination:$d,confirm:$c}')
 mb_task r-out "$req" | jq -e '.verified and .create_only and .offline_image_only and (.block_device_written|not)'
 cmp "$W/fixture.img" "$W/restored-$id/$id/$member"
 if mb_task r-out "$req" >/dev/null 2>&1;then echo "FAIL duplicate typed restore $id";exit 1;fi
done
test "$(sha256sum "$W/fixture.img"|cut -d' ' -f1)" = "$SHA"
echo 'PASS four signed SAN offline image restore routes from independent typed encrypted fixtures; no real FC fabric claim'
echo 'PASS signed SAN transport negative boundaries; not actual SAN field acceptance'
