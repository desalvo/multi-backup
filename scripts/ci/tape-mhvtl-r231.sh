#!/usr/bin/env bash
# Real Linux SCSI stack, virtual media only. NEVER run on an operator host.
set -Eeuo pipefail
umask 077
if [[ "$GITHUB_ACTIONS" != true || "$RUNNER_ENVIRONMENT" != github-hosted ]]; then
  echo "REFUSED: disposable GitHub-hosted VM only" >&2; exit 3
fi
root="$(pwd)"
test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
cli="$root/rust/target/debug/multi-backup-native"
test -x "$cli"
evidence="$root/tape-evidence/mhvtl"
mkdir -p "$evidence"
work="$(mktemp -d)"
pin=2c40a9382d9e689226da604cc88dd842d3073722
cleanup(){
  code=$?
  set +e
  sudo journalctl -u 'vtllibrary@*' -u 'vtltape@*' -u mhvtl-media.service --no-pager -n 150 > "$evidence/services.log" 2>&1
  sudo lsscsi -g > "$evidence/devices-final.txt" 2>&1
  if (( code != 0 )); then
    cat "$evidence/devices-final.txt" "$evidence/services.log"
    sudo dmesg | tail -n 100
  fi
  if [[ -e "$work/started" ]]; then sudo systemctl stop mhvtl.target; fi
  rm -rf -- "$work"
  exit "$code"
}
trap cleanup EXIT
test ! -e /etc/mhvtl
test ! -d /sys/module/mhvtl
if lsscsi | grep -Eq ' (tape|mediumx) '; then echo "Existing tape hardware; refusing" >&2; exit 3; fi
git init -q "$work/mhvtl"
git -C "$work/mhvtl" fetch --depth 1 https://github.com/markh794/mhvtl.git "$pin"
git -C "$work/mhvtl" checkout -q --detach FETCH_HEAD
test "$(git -C "$work/mhvtl" rev-parse HEAD)" = "$pin"
printf '%s\n' "$pin" > "$evidence/emulator-sha"
make -C "$work/mhvtl"
make -C "$work/mhvtl" kernel
test -s "$work/mhvtl/kernel/mhvtl.ko"
modinfo "$work/mhvtl/kernel/mhvtl.ko" | tee "$evidence/module-info.txt"
uname -a > "$evidence/kernel.txt"
sudo make -C "$work/mhvtl" install
sudo modprobe sg
sudo modprobe st
sudo modprobe mhvtl
sudo tee /etc/mhvtl/device.conf >/dev/null <<'CONF'
VERSION: 5

Library: 10 CHANNEL: 0 TARGET: 1 LUN: 0
 Vendor identification: STK
 Product identification: L700
 Unit serial number: MBCI000010
 NAA: 10:22:33:44:ab:00:01:00
 Home directory: /var/lib/mhvtl
 PERSIST: True
 Backoff: 400

Drive: 11 CHANNEL: 0 TARGET: 1 LUN: 1
 Library ID: 10 Slot: 1
 Vendor identification: IBM
 Product identification: ULT3580-TD8
 Product revision level: HB81
 Unit serial number: MBCI000011
 NAA: 10:22:33:44:ab:00:01:01
 Compression: factor 1 enabled 0
 Backoff: 400

Drive: 12 CHANNEL: 0 TARGET: 1 LUN: 2
 Library ID: 10 Slot: 2
 Vendor identification: IBM
 Product identification: ULT3580-TD8
 Product revision level: HB81
 Unit serial number: MBCI000012
 NAA: 10:22:33:44:ab:00:01:02
 Compression: factor 1 enabled 0
 Backoff: 400
CONF
sudo tee /etc/mhvtl/library_contents.10 >/dev/null <<'CONF'
VERSION: 2

Drive 1:
Drive 2:

Picker 1:

MAP 1:

Slot 1: MB0001L8
Slot 2: MB0002L8
Slot 3: MB0003L8
Slot 4:
CONF
sudo rm -f /etc/mhvtl/library_contents.30
sudo sed -i 's/^CAPACITY=.*/CAPACITY=64/' /etc/mhvtl/mhvtl.conf
sudo systemctl daemon-reload
touch "$work/started"
sudo systemctl start mhvtl.target
# Find by SCSI host driver AND exact H:C:T:L, not global /dev numbering.
host=""
for attempt in $(seq 1 60); do
  for h in /sys/class/scsi_host/host*; do
    if [[ -r "$h/proc_name" ]] && [[ "$(cat "$h/proc_name")" = mhvtl ]]; then
      host="$(basename "$h" | cut -c5-)"
    fi
  done
  if [[ -n "$host" ]] && [[ -d "/sys/class/scsi_device/$host:0:1:0/device/scsi_generic" ]] \
     && [[ -d "/sys/class/scsi_device/$host:0:1:1/device/scsi_tape" ]] \
     && [[ -d "/sys/class/scsi_device/$host:0:1:2/device/scsi_tape" ]]; then break; fi
  sleep 2
done
test -n "$host"
scsi="/sys/class/scsi_device/$host:0:1"
changer="/dev/$(ls "$scsi:0/device/scsi_generic")"
tape1="/dev/n$(ls "$scsi:1/device/scsi_tape" | grep -Ex 'st[0-9]+')"
tape2="/dev/n$(ls "$scsi:2/device/scsi_tape" | grep -Ex 'st[0-9]+')"
[[ "$changer" =~ ^/dev/sg[0-9]+$ && "$tape1" =~ ^/dev/nst[0-9]+$ && "$tape2" =~ ^/dev/nst[0-9]+$ ]]
test "$tape1" != "$tape2"
sudo udevadm settle
test -c "$changer" && test -c "$tape1" && test -c "$tape2"
test "$(cat "$scsi:0/device/type")" = 8
test "$(cat "$scsi:1/device/type")" = 1
test "$(cat "$scsi:2/device/type")" = 1
grep -qx 'ULT3580-TD8' <(xargs < "$scsi:1/device/model")
grep -qx 'ULT3580-TD8' <(xargs < "$scsi:2/device/model")
sudo lsscsi -g | tee "$evidence/devices.txt"
sudo sg_inq "$changer" | tee "$evidence/changer-inquiry.txt"
robot(){ sudo timeout 60 mtx -f "$changer" "$@"; }
tape(){ local dev="$1"; shift; sudo timeout 60 mt -f "$dev" "$@"; }
status(){ robot status | tee "$evidence/$1.txt"; }
assert_barcode(){
  local file="$1" kind="$2" element="$3" barcode="$4"
  python3 - "$file" "$kind" "$element" "$barcode" <<'PY'
import re,sys,pathlib
path,kind,element,barcode=sys.argv[1:]
pattern=rf"^\s*{re.escape(kind)}\s+{element}\s*:\s*Full\b.*VolumeTag\s*=\s*{re.escape(barcode)}(?:\s|$)"
assert re.search(pattern,pathlib.Path(path).read_text(),re.M), (kind,element,barcode)
PY
}
serial=MBCI000010
sudo install -d -m 0700 "$work/signed"
sudo bash "$root/scripts/ci/tape-dynamic-call.sh" "$work/signed" setup
tape_task(){ sudo bash "$root/scripts/ci/tape-dynamic-call.sh" "$work/signed" "$@"; }
native_robot(){
  local verb="$1" slot="$2" drive="$3" barcode="$4"
  tape_task "tape-robot-$verb" --changer "$changer" --serial "$serial" \
    --slot "$slot" --drive "$drive" --volume "$barcode" \
    --confirm "EXCLUSIVE:$serial:$barcode:$slot:$drive:$verb" --json \
    > "$evidence/native-$verb-$slot-$drive.json"
}
tape_task tape-robot-inventory --changer "$changer" --serial "$serial" --json > "$evidence/native-initial.json"
if tape_task tape-robot-inventory --changer "$changer" --serial WRONGSERIAL --json >/dev/null 2>&1; then
  echo "Wrong changer serial accepted" >&2; exit 1
fi
if native_robot load 1 0 WRONG; then echo "Wrong barcode accepted" >&2; exit 1; fi
status initial
assert_barcode "$evidence/initial.txt" 'Storage Element' 1 MB0001L8
assert_barcode "$evidence/initial.txt" 'Storage Element' 2 MB0002L8
native_robot load 1 0 MB0001L8
native_robot load 2 1 MB0002L8
if native_robot load 3 0 MB0003L8; then echo "Occupied drive accepted" >&2; exit 1; fi
status loaded
assert_barcode "$evidence/loaded.txt" 'Data Transfer Element' 0 MB0001L8
assert_barcode "$evidence/loaded.txt" 'Data Transfer Element' 1 MB0002L8
mkdir -p "$work/source"
dd if=/dev/urandom of="$work/source/payload.bin" bs=64K count=32 status=none
printf 'virtual LTO recovery\n' > "$work/source/proof.txt"
age-keygen -o "$work/key" 2>/dev/null
recipient="$(age-keygen -y "$work/key")"
"$cli" archive create --source "$work/source" --output "$work/original.tar.gz.age" --recipient "$recipient" --prefix fixture
"$cli" archive verify --archive "$work/original.tar.gz.age" --identity "$work/key"
size="$(stat -c %s "$work/original.tar.gz.age")"
split -b "$(( (size+1)/2 ))" -d -a 1 "$work/original.tar.gz.age" "$work/part-"
test -s "$work/part-0" && test -s "$work/part-1"
for dev in "$tape1" "$tape2"; do tape "$dev" setblk 0; tape "$dev" rewind; done
sudo timeout 90 dd if="$work/part-0" of="$tape1" bs=64K status=none
sudo timeout 90 dd if="$work/part-1" of="$tape2" bs=64K status=none
tape "$tape1" rewind
tape "$tape2" rewind
native_robot unload 1 0 MB0001L8
native_robot unload 2 1 MB0002L8
status unloaded
assert_barcode "$evidence/unloaded.txt" 'Storage Element' 1 MB0001L8
assert_barcode "$evidence/unloaded.txt" 'Storage Element' 2 MB0002L8
# Deliberately swap drives. The barcode identifies each segment.
native_robot load 2 0 MB0002L8
native_robot load 1 1 MB0001L8
status swapped
assert_barcode "$evidence/swapped.txt" 'Data Transfer Element' 0 MB0002L8
assert_barcode "$evidence/swapped.txt" 'Data Transfer Element' 1 MB0001L8
if assert_barcode "$evidence/swapped.txt" 'Data Transfer Element' 0 MB0001L8 2>/dev/null; then
  echo "Wrong barcode was accepted" >&2; exit 1
fi
for dev in "$tape1" "$tape2"; do tape "$dev" setblk 0; tape "$dev" rewind; done
sudo timeout 90 dd if="$tape2" bs=64K status=none > "$work/read-0"
sudo timeout 90 dd if="$tape1" bs=64K status=none > "$work/read-1"
cmp "$work/part-0" "$work/read-0"
cmp "$work/part-1" "$work/read-1"
cat "$work/read-0" "$work/read-1" > "$work/recovered.tar.gz.age"
cmp "$work/original.tar.gz.age" "$work/recovered.tar.gz.age"
"$cli" archive verify --archive "$work/recovered.tar.gz.age" --identity "$work/key"
"$cli" archive extract --archive "$work/recovered.tar.gz.age" --identity "$work/key" --destination "$work/restored"
cmp "$work/source/payload.bin" "$work/restored/fixture/payload.bin"
cmp "$work/source/proof.txt" "$work/restored/fixture/proof.txt"
cat "$work/read-1" "$work/read-0" > "$work/wrong.tar.gz.age"
if "$cli" archive verify --archive "$work/wrong.tar.gz.age" --identity "$work/key" >/dev/null 2>&1; then
  echo "Reversed cartridges unexpectedly verified" >&2; exit 1
fi
native_robot unload 2 0 MB0002L8
native_robot unload 1 1 MB0001L8
status final
assert_barcode "$evidence/final.txt" 'Storage Element' 1 MB0001L8
assert_barcode "$evidence/final.txt" 'Storage Element' 2 MB0002L8
printf '%s\n' "$GITHUB_SHA" > "$evidence/SOURCE_SHA"
printf 'PASS: signed dynamic SCSI changer load/unload, two LTO-8 drives, swapped media, exact age restore; virtual only, raw transport, not production LTFS\n' | tee "$evidence/PASS"
cat "$evidence/PASS" >> "$GITHUB_STEP_SUMMARY"
