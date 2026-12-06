#!/usr/bin/env bash
# Actual vendor packages in an ephemeral private container, no host device,
# repository, credentials or production datastore mounts.
set -Eeuo pipefail
umask 077
test "${RUNNER_ENVIRONMENT:-}" = github-hosted
test "${GITHUB_ACTIONS:-}" = true
W=$(mktemp -d)
NAME=mb-pbs-r251
CLI="$(realpath rust/target/debug/multi-backup-native)"
cleanup(){
 set +e
 docker rm -f "$NAME" >/dev/null 2>&1 || :
 rm -rf "$W"
}
trap cleanup EXIT
cat > "$W/Dockerfile" <<'DOCKER'
FROM debian:trixie-slim
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -qq && apt-get install -y --no-install-recommends ca-certificates curl openssl jq age procps && \
    curl --fail --location --retry 4 --silent --show-error https://enterprise.proxmox.com/debian/proxmox-archive-keyring-trixie.gpg -o /usr/share/keyrings/proxmox-archive-keyring.gpg && \
    echo '136673be77aba35dcce385b28737689ad64fd785a797e57897589aed08db6e45  /usr/share/keyrings/proxmox-archive-keyring.gpg' | sha256sum -c - && \
    printf 'deb [signed-by=/usr/share/keyrings/proxmox-archive-keyring.gpg] https://download.proxmox.com/debian/pbs trixie pbs-no-subscription\n' > /etc/apt/sources.list.d/pbs-test.list && \
    printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d && chmod 0755 /usr/sbin/policy-rc.d && \
    apt-get update -qq && apt-get install -y --no-install-recommends proxmox-backup-server proxmox-backup-client && \
    rm -rf /var/lib/apt/lists/*
CMD ["sleep","infinity"]
DOCKER
docker build -t mb-pbs-r251:lab "$W"
docker run -d --name "$NAME" --hostname mb-pbs-r251.lab.invalid --dns-search . --init --network none --tmpfs /run:rw --tmpfs /tmp:rw,size=2g mb-pbs-r251:lab >/dev/null
docker cp "$CLI" "$NAME:/usr/local/bin/multi-backup-native"
if test "${MB_SIGNED_PBS_LAB:-0}" = 1;then
 docker cp rust/target/debug/multi-backup-plugin-host "$NAME:/usr/local/bin/multi-backup-plugin-host"
 # Docker cp to a tmpfs may land beneath the mounted filesystem.
 docker cp rust/target/release/libmulti_backup_plugin_pbs.so "$NAME:/usr/local/bin/libmulti_backup_plugin_pbs.so"
 docker cp scripts/ci/signed-task-fixture.sh "$NAME:/usr/local/bin/signed-task-fixture.sh"
 for f in rust/target/debug/multi-backup-plugin-host rust/target/release/libmulti_backup_plugin_pbs.so scripts/ci/signed-task-fixture.sh;do
   n=$(basename "$f")
   test "$(sha256sum "$f"|cut -d' ' -f1)" = "$(docker exec "$NAME" sha256sum "/usr/local/bin/$n"|cut -d' ' -f1)"
 done
 docker exec "$NAME" test -x /usr/bin/proxmox-backup-client
fi
docker exec -i -e MB_SIGNED_PBS_LAB="${MB_SIGNED_PBS_LAB:-0}" "$NAME" bash -se <<'INNER' | tee "$W/acceptance.log"
set -Eeuo pipefail
trap 'rc=$?; echo "FAIL PBS acceptance at fixture line $LINENO (rc=$rc)" >&2; exit "$rc"' ERR
umask 077
D=/tmp/mb-pbs
mkdir -p "$D" /srv/mbstore
# The vendor systemd mount normally provides this writable runtime directory.
install -d -m 0770 -o backup -g backup /run/proxmox-backup
# Manual daemon startup replaces vendor systemd preparation in this isolated lab.
install -d -m 0750 -o backup -g backup /var/lib/proxmox-backup /var/lib/proxmox-backup/rrdb /var/lib/proxmox-backup/jobstates /var/lib/proxmox-backup/tape
runuser -u backup -- test -w /var/lib/proxmox-backup/jobstates
runuser -u backup -- test -w /var/lib/proxmox-backup/rrdb
systemd-tmpfiles --create --prefix=/run/proxmox-backup >/dev/null 2>&1 || :
chmod 0700 "$D"
# Keep the vendor certificate CN independent of the hosted runner DNS suffix.
# Network remains disabled; this is only a disposable local lab identity.
printf '\n127.0.1.1 mb-pbs-r251.lab.invalid mb-pbs-r251\n' >> /etc/hosts
FQDN=$(hostname -f)
test "$FQDN" = mb-pbs-r251.lab.invalid
test "${#FQDN}" -le 64
# Use the actual installed daemon paths, not a simulator or fake client.
if ! proxmox-backup-manager cert update --force >"$D/cert.log" 2>&1;then
  echo "FAIL PBS certificate initialization";tail -n 15 "$D/cert.log";exit 1
fi
API=$(find /usr/lib -type f -name proxmox-backup-api -print -quit)
PROXY=$(find /usr/lib -type f -name proxmox-backup-proxy -print -quit)
test -x "$API";test -x "$PROXY"
(umask 0027; exec "$API") >"$D/api.log" 2>&1 &
API_PID=$!
# Vendor proxy normally runs as backup.
(umask 0027; exec runuser -u backup -- "$PROXY") >"$D/proxy.log" 2>&1 &
PROXY_PID=$!
ready=0
for n in $(seq 1 12);do
  # PBS deliberately delays unauthenticated API requests. Use the actual
  # login page for liveness, never as provider acceptance.
  if code=$(curl -ksS --max-time 15 -o /dev/null -w "%{http_code}" https://127.0.0.1:8007/ 2>/dev/null);then
    case "$code" in 200|301|302|303|401) ready=1;break;; esac
  fi
  echo "PBS proxy readiness attempt $n: HTTP ${code:-unavailable}"
  if ! kill -0 "$API_PID" 2>/dev/null || ! kill -0 "$PROXY_PID" 2>/dev/null;then break;fi
  sleep 1
done
if test "$ready" != 1;then
  echo "FAIL PBS service startup before creation of any credentials"
  tail -n 25 "$D/api.log" "$D/proxy.log"
  exit 1
fi
# No insecure TLS in provider traffic. The above health probe does not carry credentials.
FP=$(openssl x509 -in /etc/proxmox-backup/proxy.pem -noout -fingerprint -sha256 | cut -d= -f2)
test "${#FP}" = 95
proxmox-backup-manager datastore create mbstore /srv/mbstore >"$D/datastore.log" 2>&1
for user in mbwriter mbreader;do
  proxmox-backup-manager user create "$user@pbs" >/dev/null
  # The vendor CLI on PBS 4.2 prints a Result: JSON object, not --output-format.
  # Keep the entire output private and validate the expected token identity.
  proxmox-backup-manager user generate-token "$user@pbs" lab > "$D/$user.result"
  sed '1s/^Result:[[:space:]]*//' "$D/$user.result" > "$D/$user.json"
  jq -er --arg id "$user@pbs!lab" 'select(.tokenid == $id) | .value | select(type == "string" and length > 0)' "$D/$user.json" > "$D/$user.token"
done
for principal in mbwriter@pbs 'mbwriter@pbs!lab';do
  proxmox-backup-manager acl update /datastore/mbstore DatastoreBackup --auth-id "$principal" >/dev/null
done
for principal in mbreader@pbs 'mbreader@pbs!lab';do
  proxmox-backup-manager acl update /datastore/mbstore DatastoreReader --auth-id "$principal" >/dev/null
done
for user in mbwriter mbreader;do
 jq -n --arg repo "$user@pbs!lab@127.0.0.1:mbstore" --arg token "$D/$user.token" --arg fp "$FP" '{repository:$repo,namespace:null,password_file:$token,tls_fingerprint:$fp}' > "$D/$user-config.json"
done
age-keygen -o "$D/key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$D/key")
mkdir "$D/source"
printf 'PBS authenticated ciphertext archive fixture\n' > "$D/source/message.txt"
CLI=/usr/local/bin/multi-backup-native
CONFIRM=NEW-PBS-ARCHIVE:127.0.0.1:mbstore:/
if "$CLI" plugins pbs-output-backup --config "$D/mbwriter-config.json" --recovery-config "$D/mbwriter-config.json" --source "$D/source" --recipient "$RECIPIENT" --identity "$D/key" --confirm-target "$CONFIRM";then echo 'FAIL same principal';exit 1;fi
"$CLI" plugins pbs-output-backup --config "$D/mbwriter-config.json" --recovery-config "$D/mbreader-config.json" --source "$D/source" --recipient "$RECIPIENT" --identity "$D/key" --confirm-target "$CONFIRM" --max-transfer-bps 10485760 --json > "$D/receipt.json"
jq -e '.snapshot|startswith("host/mb-")' "$D/receipt.json"
"$CLI" plugins pbs-output-restore --config "$D/mbreader-config.json" --receipt "$D/receipt.json" --identity "$D/key" --destination "$D/recovered" --json
cmp "$D/source/message.txt" "$D/recovered/multi-backup/pbs-archive/message.txt"
age-keygen -o "$D/wrong-key" >/dev/null 2>&1
if "$CLI" plugins pbs-output-restore --config "$D/mbreader-config.json" --receipt "$D/receipt.json" --identity "$D/wrong-key" --destination "$D/wrong";then echo 'FAIL wrong age key';exit 1;fi
test ! -e "$D/wrong"
if "$CLI" plugins pbs-output-restore --config "$D/mbreader-config.json" --receipt "$D/receipt.json" --identity "$D/key" --destination "$D/recovered";then echo 'FAIL existing destination';exit 1;fi
if "$CLI" plugins pbs-output-backup --config "$D/mbreader-config.json" --recovery-config "$D/mbwriter-config.json" --source "$D/source" --recipient "$RECIPIENT" --identity "$D/key" --confirm-target "$CONFIRM";then echo 'FAIL reader wrote PBS archive';exit 1;fi
# Separate genuine PBS VM image source, not a padded host-archive alias.
# No running hypervisor or CT/PVE restore claim.
VMID=9001
VM_EPOCH=$(date +%s)
VM_STAMP=$(date -u -d "@$VM_EPOCH" +%Y-%m-%dT%H:%M:%SZ)
VM_SNAPSHOT="vm/$VMID/$VM_STAMP"
VM_REPO="mbwriter@pbs!lab@127.0.0.1:mbstore"
# Aligned real image with nontrivial bytes; its independent digest is recorded
# before the official vendor client writes the VM snapshot.
dd if=/dev/urandom of="$D/vm.img" bs=4096 count=16 status=none
VM_SHA=$(sha256sum "$D/vm.img"|cut -d' ' -f1)
VM_BYTES=$(stat -c %s "$D/vm.img")
PBS_PASSWORD_FILE="$D/mbwriter.token" PBS_FINGERPRINT="$FP" \
  proxmox-backup-client backup "drive-scsi0.img:$D/vm.img" \
    --repository "$VM_REPO" --backup-type vm --backup-id "$VMID" \
    --backup-time "$VM_EPOCH" --crypt-mode none >"$D/vm-seed.log" 2>&1
jq -n --arg repo 'mbreader@pbs!lab@127.0.0.1:mbstore' --arg snap "$VM_SNAPSHOT" \
  --arg token "$D/mbreader.token" --arg fp "$FP" --arg hash "$VM_SHA" \
  --argjson bytes "$VM_BYTES" '{repository:$repo,snapshot:$snap,filename:"drive-scsi0.img.fidx",namespace:null,password_file:$token,tls_fingerprint:$fp,expected_bytes:$bytes,sha256:$hash}' >"$D/vm-profile.json"
"$CLI" storage init --root "$D/vm-store" --recipient "$RECIPIENT"
"$CLI" plugins pbs-disk-backup --snapshot-json "$D/vm-profile.json" \
  --root "$D/vm-store" --identity "$D/key" --label PBS_VM_LAB --max-transfer-bps 10485760 --json >"$D/vm-receipt.json"
VM_ID=$(jq -er '.id | select(type=="string" and length>0)' "$D/vm-receipt.json")
jq -e --argjson bytes "$VM_BYTES" '.native_pbs_read_verified and .encrypted and (.restored_to_new_guest|not) and (.bytes==$bytes)' "$D/vm-receipt.json"
"$CLI" plugins pbs-disk-restore-offline --root "$D/vm-store" --identity "$D/key" \
  --id "$VM_ID" --destination "$D/vm-recovered" --json
VM_RECOVERED=$(find "$D/vm-recovered" -type f -name drive-scsi0.img.fidx -print -quit)
test -n "$VM_RECOVERED";cmp "$D/vm.img" "$VM_RECOVERED"
"$CLI" storage list --root "$D/vm-store" --identity "$D/key" --json >"$D/vm-before.json"
for neg in hash size filename tls;do
  case "$neg" in
    hash) jq '.sha256=("0"*64)' "$D/vm-profile.json" >"$D/vm-negative.json";;
    size) jq '.expected_bytes+=4096' "$D/vm-profile.json" >"$D/vm-negative.json";;
    filename) jq '.filename="missing.img.fidx"' "$D/vm-profile.json" >"$D/vm-negative.json";;
    tls) jq '.tls_fingerprint=(("00:"*31)+"00")' "$D/vm-profile.json" >"$D/vm-negative.json";;
  esac
  if "$CLI" plugins pbs-disk-backup --snapshot-json "$D/vm-negative.json" \
      --root "$D/vm-store" --identity "$D/key" --label NEGATIVE --json;then
    echo "FAIL PBS VM source accepted invalid $neg";exit 1
  fi
done
"$CLI" storage list --root "$D/vm-store" --identity "$D/key" --json >"$D/vm-after.json"
cmp "$D/vm-before.json" "$D/vm-after.json"
if "$CLI" plugins pbs-disk-restore-offline --root "$D/vm-store" --identity "$D/key" \
   --id "$VM_ID" --destination "$D/vm-recovered";then echo 'FAIL existing VM image target';exit 1;fi
echo 'PASS genuine PBS VM image B-In and offline byte-identical recovery with negative source and TLS tests'

echo 'PASS genuine PBS datastore encrypted archive B-Out/R-In, distinct non-admin principals and independent restore'

if test "${MB_SIGNED_PBS_LAB:-0}" = 1;then
# The broker copies the library to a private tempfile directory before
# dlopen. Docker's /tmp tmpfs is normally noexec. Keep /tmp protected;
# provide a private executable directory on the disposable container layer.
install -d -m 0700 /var/lib/mb-signed-runtime
export TMPDIR=/var/lib/mb-signed-runtime
/usr/local/bin/multi-backup-plugin-host /usr/local/bin/libmulti_backup_plugin_pbs.so || {
  echo 'FAIL exact PBS direct ABI probe before broker (loader or process protection)' >&2
  ldd /usr/local/bin/libmulti_backup_plugin_pbs.so >&2 || :
  exit 1
}
# Exercise the exact signed module against the same genuine isolated PBS,
# distinct from the static baseline. No alternate execution path.
MB_TASK_ID=pbs;MB_TASK_HOST=/usr/local/bin/multi-backup-plugin-host;MB_TASK_ROOT="$D/signed"
mkdir -m 700 "$MB_TASK_ROOT" "$D/signed-vm-store"
source /usr/local/bin/signed-task-fixture.sh
mb_sign_fixture pbs /usr/local/bin/libmulti_backup_plugin_pbs.so "$MB_TASK_ROOT"
"$CLI" storage init --root "$D/signed-vm-store" --recipient "$RECIPIENT" >/dev/null
pbs_bin(){
 jq -n --arg p "$1" --arg r "$D/signed-vm-store" --arg k "$D/key" '{profile:$p,root:$r,identity:$k,label:"signed-pbs-vm"}'
}
mb_task b-in "$(pbs_bin "$D/vm-profile.json")" > "$D/signed-vm.json"
jq -e --argjson n "$VM_BYTES" '.plugin=="pbs" and .direction=="b-in" and .verified and .encrypted and .bytes==$n' "$D/signed-vm.json"
SID=$(jq -er .id "$D/signed-vm.json")
pbs_rout(){
 jq -n --arg r "$D/signed-vm-store" --arg k "$D/key" --arg id "$SID" --arg d "$1" --arg c "NEW-VIRTUAL-RECOVERY:pbs:$1" '{root:$r,identity:$k,id:$id,destination:$d,confirm:$c}'
}
mb_task r-out "$(pbs_rout "$D/signed-vm-recovered")" | jq -e '.verified and .offline_only and .create_only and (.guest_boot_certified|not)'
cmp "$D/vm.img" "$(find "$D/signed-vm-recovered" -type f -name drive-scsi0.img.fidx -print -quit)"
if mb_task r-out "$(pbs_rout "$D/signed-vm-recovered")" >/dev/null 2>&1;then echo 'FAIL duplicate signed PBS offline restore';exit 1;fi
for neg in hash size filename tls;do
 case "$neg" in
  hash) jq '.sha256=("0"*64)' "$D/vm-profile.json";;
  size) jq '.expected_bytes+=4096' "$D/vm-profile.json";;
  filename) jq '.filename="missing.img.fidx"' "$D/vm-profile.json";;
  tls) jq '.tls_fingerprint=(("00:"*31)+"00")' "$D/vm-profile.json";;
 esac > "$D/signed-negative.json"
 if mb_task b-in "$(pbs_bin "$D/signed-negative.json")" >/dev/null 2>&1;then echo "FAIL signed PBS accepted $neg";exit 1;fi
done
pbs_bout(){
 jq -n --arg p "$1" --arg q "$2" --arg s "$D/source" --arg k "$D/key" --arg r "$RECIPIENT" --arg c "$CONFIRM" '{profile:$p,recovery_profile:$q,source:$s,identity:$k,recipient:$r,confirm:$c}'
}
if mb_task b-out "$(pbs_bout "$D/mbwriter-config.json" "$D/mbwriter-config.json")" >/dev/null 2>&1;then echo 'FAIL same signed PBS principal';exit 1;fi
if mb_task b-out "$(pbs_bout "$D/mbreader-config.json" "$D/mbwriter-config.json")" >/dev/null 2>&1;then echo 'FAIL signed reader write';exit 1;fi
mb_task b-out "$(pbs_bout "$D/mbwriter-config.json" "$D/mbreader-config.json")" > "$D/signed-archive.json"
jq -e '.encrypted and .readback_verified' "$D/signed-archive.json"
jq -e .pin "$D/signed-archive.json" > "$D/signed-pin.json"
pbs_rin(){
 jq -n --arg p "$D/mbreader-config.json" --arg pin "$D/signed-pin.json" --arg k "$1" --arg d "$2" --arg c "NEW-VIRTUAL-RECOVERY:pbs:$2" '{profile:$p,pin:$pin,identity:$k,destination:$d,confirm:$c}'
}
if mb_task r-in "$(pbs_rin "$D/wrong-key" "$D/signed-wrong")" >/dev/null 2>&1;then echo 'FAIL signed wrong PBS key';exit 1;fi
test ! -e "$D/signed-wrong"
mb_task r-in "$(pbs_rin "$D/key" "$D/signed-archive-recovered")" | jq -e '.verified and .create_only'
cmp "$D/source/message.txt" "$D/signed-archive-recovered/multi-backup/pbs-archive/message.txt"
if mb_task r-in "$(pbs_rin "$D/key" "$D/signed-archive-recovered")" >/dev/null 2>&1;then echo 'FAIL signed PBS duplicate archive recovery';exit 1;fi
echo 'PASS genuine PBS independent signed broker four roles with distinct credentials and byte readback'
fi
INNER
grep -Fxq 'PASS genuine PBS VM image B-In and offline byte-identical recovery with negative source and TLS tests' "$W/acceptance.log"
grep -Fxq 'PASS genuine PBS datastore encrypted archive B-Out/R-In, distinct non-admin principals and independent restore' "$W/acceptance.log"
if test "${MB_SIGNED_PBS_LAB:-0}" = 1;then
 grep -Fxq 'PASS genuine PBS independent signed broker four roles with distinct credentials and byte readback' "$W/acceptance.log"
fi
