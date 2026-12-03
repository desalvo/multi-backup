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
docker exec -i "$NAME" bash -se <<'INNER' | tee "$W/acceptance.log"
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
echo 'PASS genuine PBS datastore encrypted archive B-Out/R-In, distinct non-admin principals and independent restore'
INNER
grep -Fxq 'PASS genuine PBS datastore encrypted archive B-Out/R-In, distinct non-admin principals and independent restore' "$W/acceptance.log"
