#!/usr/bin/env bash
# Genuine Linux NVMe/TCP loopback target and initiator; ephemeral CI host ONLY.
set -Eeuo pipefail
umask 077
[[ "${RUNNER_ENVIRONMENT:-}" == github-hosted && "${GITHUB_ACTIONS:-}" == true ]]
cli="$PWD/rust/target/debug/multi-backup-native"
test -x "$cli"
work=$(mktemp -d)
nqn="nqn.2026-01.invalid:mb-ci-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
host="nqn.2026-01.invalid:mb-host-$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
cfg=/sys/kernel/config/nvmet
port=17420
sub="$cfg/subsystems/$nqn"
h="$cfg/hosts/$host"
p="$cfg/ports/$port"
created_sub=false; created_h=false; created_p=false; connected=false
cleanup(){
  set +e
  if mountpoint -q "$work/mount";then sudo umount "$work/mount";fi
  if "$connected"; then sudo nvme disconnect -n "$nqn" >/dev/null 2>&1; fi
  if "$created_p"; then
    sudo rm -f "$p/subsystems/$nqn"
    sudo rmdir "$p"
  fi
  if "$created_sub"; then
    for ns in 3 2 1;do
      if sudo test -d "$sub/namespaces/$ns";then printf 0 | sudo tee "$sub/namespaces/$ns/enable" >/dev/null;sudo rmdir "$sub/namespaces/$ns";fi
    done
    sudo rm -f "$sub/allowed_hosts/$host"
    sudo rmdir "$sub"
  fi
  if "$created_h"; then sudo rmdir "$h"; fi
  sudo rm -rf -- "$work"
}
trap cleanup EXIT
sudo modprobe nvmet
sudo modprobe nvmet_tcp
sudo modprobe nvme_tcp
test -d "$cfg/subsystems"
# No existing subsystem, host or port may be modified.
sudo mkdir "$sub"; created_sub=true
sudo mkdir "$h"; created_h=true
sudo mkdir "$p"; created_p=true
sudo ln -s "$h" "$sub/allowed_hosts/$host"
printf 0 | sudo tee "$sub/attr_allow_any_host" >/dev/null
dd if=/dev/urandom of="$work/namespace.img" bs=1M count=8 status=none
sudo mkdir "$sub/namespaces/1"
printf '%s' "$work/namespace.img" | sudo tee "$sub/namespaces/1/device_path" >/dev/null
printf 1 | sudo tee "$sub/namespaces/1/enable" >/dev/null
truncate -s 8M "$work/blank.img"
truncate -s 96M "$work/archive.img"
for ns in 2 3;do
  sudo mkdir "$sub/namespaces/$ns"
  backing=blank.img;test "$ns" = 2 || backing=archive.img
  printf "%s" "$work/$backing" | sudo tee "$sub/namespaces/$ns/device_path" >/dev/null
  printf 1 | sudo tee "$sub/namespaces/$ns/enable" >/dev/null
done
printf tcp | sudo tee "$p/addr_trtype" >/dev/null
printf ipv4 | sudo tee "$p/addr_adrfam" >/dev/null
printf 127.0.0.1 | sudo tee "$p/addr_traddr" >/dev/null
printf 4420 | sudo tee "$p/addr_trsvcid" >/dev/null
sudo ln -s "$sub" "$p/subsystems/$nqn"
sudo nvme connect -t tcp -a 127.0.0.1 -s 4420 -n "$nqn" --hostnqn "$host"
connected=true
sudo udevadm settle
device=''
for _ in $(seq 1 30);do
  for c in /sys/class/nvme/nvme*;do
    [[ -f "$c/subsysnqn" ]] || continue
    [[ "$(cat "$c/subsysnqn")" == "$nqn" ]] || continue
    ctrl="${c##*/}"
    for b in /sys/class/block/"${ctrl}"n*;do
      [[ -f "$b/nsid" ]] || continue
      [[ "$(cat "$b/nsid")" == 1 ]] || continue
      [[ -b "/dev/${b##*/}" ]] || continue
      device="/dev/${b##*/}"
      break
    done
  done
  [[ -n "$device" ]] && break
  sleep 1
done
test -b "$device"
sys="/sys/class/block/${device##*/}"
test "$(sudo blockdev --getsize64 "$device")" = 8388608
sudo blockdev --setro "$device"
test "$(cat "$sys/ro")" = 1
hash=$(sha256sum "$work/namespace.img" | cut -d' ' -f1)
sudo cmp "$device" "$work/namespace.img"
jq -n --arg d "$device" --arg n "$nqn" --arg w "$(cat "$sys/wwid")" --arg h "$hash" \
  '{device:$d,subsystem_nqn:$n,namespace_id:1,expected_wwid:$w,bytes:8388608,sha256:$h}' > "$work/source.json"
age-keygen -o "$work/identity" >/dev/null 2>&1
"$cli" storage init --root "$work/store" --recipient "$(age-keygen -y "$work/identity")"
sudo chown root:root "$work/source.json" "$work/identity"
sudo chmod 0600 "$work/source.json" "$work/identity"
sudo chown -R root:root "$work/store"
test "${MB_SIGNED_SAN_LAB:-}" = 1
S="$work/signed-data";sudo mkdir -m 700 "$S"
signed(){ sudo env RUNNER_ENVIRONMENT="$RUNNER_ENVIRONMENT" GITHUB_ACTIONS="$GITHUB_ACTIONS" bash scripts/ci/signed-san-image-roles.sh nvmeof "$S" "$@"; }
signed install
sudo install -m 600 "$work/source.json" "$S/source.json"
sudo install -m 600 "$work/identity" "$S/identity"
signed backup "$S/source.json" "$work/store" "$S/identity" nvmetcp > "$work/backup.json"
jq -e '.plugin=="nvmeof" and .direction=="b-in" and .encrypted and .verified and .bytes==8388608' "$work/backup.json"
id=$(jq -er .id "$work/backup.json")
signed restore "$work/store" "$S/identity" "$id" "$S/recovered" > "$work/restore.json"
jq -e '.offline_image_only and .create_only and (.block_device_written|not)' "$work/restore.json"
hex=$(printf '%s' "$nqn" | xxd -p -c 1000)
sudo cmp "$work/namespace.img" "$S/recovered/nvmeof/$hex/ns_1.raw"
if signed restore "$work/store" "$S/identity" "$id" "$S/recovered";then exit 1;fi
sudo jq '.expected_wwid="wrong-id"' "$work/source.json" > "$work/bad.json"
sudo chown root:root "$work/bad.json";sudo chmod 0600 "$work/bad.json"
sudo install -m 600 "$work/bad.json" "$S/bad.json"
if signed backup "$S/bad.json" "$work/store" "$S/identity" wrong-wwid;then exit 1;fi
sudo blockdev --setrw "$device"
if signed backup "$S/source.json" "$work/store" "$S/identity" writable;then exit 1;fi
sudo blockdev --setro "$device"
# Separate genuine blank and archive namespaces belonging to the same pinned
# kernel controller; no existing host device or target is modified.
prefix="${device%n*}"
raw=""
out=""
for b in /sys/class/block/"${prefix##*/}"n*;do
  test -f "$b/nsid" || continue
  case "$(cat "$b/nsid")" in
    2) raw="/dev/${b##*/}";;
    3) out="/dev/${b##*/}";;
  esac
done
test -b "$raw";test -b "$out";test "$raw" != "$device";test "$out" != "$raw"
test "$(sudo blockdev --getsize64 "$raw")" = 8388608
test "$(sudo blockdev --getsize64 "$out")" = 100663296
raw_wid="$(cat "/sys/class/block/${raw##*/}/wwid")"
out_wid="$(cat "/sys/class/block/${out##*/}/wwid")"
jq -n --arg d "$raw" --arg n "$nqn" --arg w "$raw_wid" '{device:$d,subsystem_nqn:$n,namespace_id:2,expected_wwid:$w,bytes:8388608}' > "$work/raw.json"
sudo chown root:root "$work/raw.json";sudo chmod 0600 "$work/raw.json"
confirm="BLANK-NVME:$nqn:2:$raw_wid:8388608"
if sudo "$cli" plugins nvmeof-restore-blank-namespace --config "$work/raw.json" --root "$work/store" --identity "$work/identity" --id "$id" --confirm-target "$confirm" >"$work/retired-raw.log" 2>&1;then echo 'FAIL static raw route still active';exit 1;fi
grep -Fq 'Static NVMe raw recovery retired' "$work/retired-raw.log"
sudo cmp "$raw" "$work/blank.img"
sudo install -m 600 "$work/raw.json" "$S/raw.json"
if signed raw "$work/store" "$S/identity" "$id" "$S/raw.json" "$confirm" >/dev/null 2>&1;then echo 'FAIL raw without separate approval';exit 1;fi
sudo cmp "$raw" "$work/blank.img"
signed authorize-raw
if signed raw "$work/store" "$S/identity" "$id" "$S/raw.json" wrong >/dev/null 2>&1;then echo 'FAIL raw wrong confirmation';exit 1;fi
sudo cmp "$raw" "$work/blank.img"
signed raw "$work/store" "$S/identity" "$id" "$S/raw.json" "$confirm" > "$work/raw-signed.json"
jq -e '.block_device_written and .verified and .receipt.blank_before_write and .receipt.verified_block_readback and .receipt.namespace_id==2' "$work/raw-signed.json"
jq '.receipt' "$work/raw-signed.json" > "$work/raw-receipt.json"
sudo cmp "$raw" "$work/namespace.img"
if signed raw "$work/store" "$S/identity" "$id" "$S/raw.json" "$confirm";then echo 'FAIL signed nonblank target';exit 1;fi
sudo cmp "$raw" "$work/namespace.img"
mkdir "$work/mount" "$work/source"
printf 'NVMe TCP archive fixture\n' > "$work/source/message.txt"
sudo mkfs.ext4 -q "$out"
sudo mount "$out" "$work/mount"
jq -n --arg m "$work/mount" --arg d "$out" --arg n "$nqn" --arg w "$out_wid" '{mountpoint:$m,device:{kind:"nvmeof",device:{device:$d,subsystem_nqn:$n,namespace_id:3,expected_wwid:$w,bytes:100663296}}}' > "$work/output.json"
sudo chown root:root "$work/output.json";sudo chmod 0600 "$work/output.json"
recipient="$(sudo age-keygen -y "$work/identity")"
test "${MB_SIGNED_SAN_LAB:-}" = 1 || { echo 'FAIL signed SAN lab required';exit 1; }
sudo env RUNNER_ENVIRONMENT="$RUNNER_ENVIRONMENT" GITHUB_ACTIONS="$GITHUB_ACTIONS" MB_SAN_UNMOUNT_AFTER=1 bash scripts/ci/signed-san-live-roles.sh nvmeof "$work/source.json" "$work/namespace.img" "$work/output.json" "$work/mount" "$work/source" | tee "$work/signed-san.log"
sed -n 's/^MB_SAN_B_OUT_RECEIPT=//p' "$work/signed-san.log" > "$work/output-receipt.json"
sed -n 's/^MB_SAN_R_IN_RECEIPT=//p' "$work/signed-san.log" > "$work/signed-recovery-receipt.json"
jq -e '.plugin=="nvmeof" and .direction=="b-out" and .encrypted and .verified' "$work/output-receipt.json" >/dev/null
jq -e '.plugin=="nvmeof" and .direction=="r-in" and .verified' "$work/signed-recovery-receipt.json" >/dev/null
mkdir -p nvmeof-evidence
cp "$work/backup.json" "$work/restore.json" "$work/raw-receipt.json" "$work/output-receipt.json" "$work/signed-recovery-receipt.json" nvmeof-evidence/
printf '%s\n' "$GITHUB_SHA" > nvmeof-evidence/SOURCE_SHA
echo 'PASS genuine loopback NVMe/TCP snapshot, new offline image, blank raw namespace recovery and encrypted mounted B-Out/R-In' | tee nvmeof-evidence/PASS
