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
  if "$connected"; then sudo nvme disconnect -n "$nqn" >/dev/null 2>&1; fi
  if "$created_p"; then
    sudo rm -f "$p/subsystems/$nqn"
    sudo rmdir "$p"
  fi
  if "$created_sub"; then
    printf 0 | sudo tee "$sub/namespaces/1/enable" >/dev/null
    sudo rmdir "$sub/namespaces/1"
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
sudo "$cli" plugins nvmeof-snapshot-backup --snapshot-json "$work/source.json" \
  --root "$work/store" --identity "$work/identity" --label nvmetcp --json > "$work/backup.json"
jq -e '.provider=="nvmeof" and .encrypted and .verified and .bytes==8388608' "$work/backup.json"
id=$(jq -er .backup_id "$work/backup.json")
sudo "$cli" plugins nvmeof-restore-image --root "$work/store" --identity "$work/identity" \
  --id "$id" --destination "$work/recovered" --json > "$work/restore.json"
jq -e '.offline_image_only and (.remote_namespace_restore_certified|not)' "$work/restore.json"
hex=$(printf '%s' "$nqn" | xxd -p -c 1000)
sudo cmp "$work/namespace.img" "$work/recovered/nvmeof/$hex/ns_1.raw"
if sudo "$cli" plugins nvmeof-restore-image --root "$work/store" --identity "$work/identity" \
  --id "$id" --destination "$work/recovered"; then exit 1;fi
sudo jq '.expected_wwid="wrong-id"' "$work/source.json" > "$work/bad.json"
sudo chown root:root "$work/bad.json";sudo chmod 0600 "$work/bad.json"
if sudo "$cli" plugins nvmeof-snapshot-backup --snapshot-json "$work/bad.json" \
  --root "$work/store" --identity "$work/identity" --label wrong-wwid;then exit 1;fi
sudo blockdev --setrw "$device"
if sudo "$cli" plugins nvmeof-snapshot-backup --snapshot-json "$work/source.json" \
  --root "$work/store" --identity "$work/identity" --label writable;then exit 1;fi
sudo blockdev --setro "$device"
mkdir -p nvmeof-evidence
cp "$work/backup.json" "$work/restore.json" nvmeof-evidence/
printf '%s\n' "$GITHUB_SHA" > nvmeof-evidence/SOURCE_SHA
echo 'PASS genuine loopback NVMe/TCP encrypted snapshot, new offline restore and independent byte readback' | tee nvmeof-evidence/PASS
