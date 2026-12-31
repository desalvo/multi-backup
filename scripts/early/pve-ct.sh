#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
trap 'printf "FAIL PVE container line %s\\n" "$LINENO" >&2' ERR
[[ $(systemd-detect-virt --container) == lxc && $(hostname) == "mb$3" && $(cat /etc/debian_version) == "$3"* ]]
[[ $2 =~ ^[a-f0-9]{40}$ && $(cat /usr/share/doc/multi-backup/SOURCE_SHA) == "$2" ]]
cd /var/lib/multi-backup
sec=/etc/multi-backup/secrets
key=$sec/age-identity
registry=$sec/storage-registry.json
gen=/usr/lib/multi-backup/age/1.4.0/bin/age-keygen
native(){
 runuser -u multi-backup -- env MULTI_BACKUP_AGE_MODE=private-linux /usr/bin/multi-backup-native "$@"
}
storage(){
 native storage "$1" --root "$PWD/data" "${@:2}"
}
if [[ $1 == new ]]; then
 [[ ! -e $key && ! -e data && ! -e /etc/multi-backup/server.env ]]
 "$gen" -o "$key" >/dev/null 2>&1
 recipient=$("$gen" -y "$key")
 [[ $recipient == age1pq1* ]]
 install -m 0600 /etc/multi-backup/server.env.example /etc/multi-backup/server.env
 for f in private-gate recovery-secret; do openssl rand -hex 32 > "$sec/$f"; done
 install -m 0600 /root/mb-test.hash "$sec/admin-hash"
 chown multi-backup:multi-backup "$sec"/{private-gate,recovery-secret,admin-hash,age-identity}
 chmod 0600 "$sec"/{private-gate,recovery-secret,admin-hash,age-identity}
 storage init --recipient "$recipient" >/dev/null
 native recovery create-registry --root "$PWD/data" --identity "$key" --registry "$PWD/storage-registry.json" >/dev/null
 install -o multi-backup -g multi-backup -m 0600 "$PWD/storage-registry.json" "$registry"
 rm "$PWD/storage-registry.json"
 printf 'MULTI_BACKUP_LXC_APPLIANCE=true\nMULTI_BACKUP_LOCAL_RECOVERY_REGISTRY=%s\n' "$registry" >> /etc/multi-backup/server.env
 mkdir fixture exports
 head -c 81920 /dev/urandom > fixture/proof
 echo '[{"namespace":"fixture","directory":"/var/lib/multi-backup/fixture"}]' > sources.json
 chown -R multi-backup:multi-backup fixture exports sources.json
 storage backup --identity "$key" --label pve --sources-json "$PWD/sources.json" --mode full > snapshot
 mv fixture/proof /root/reference
 systemctl daemon-reload
 systemctl enable --now multi-backup-server
else
 [[ $1 == restored && ! -e fixture/proof ]]
 id=$(sed -nE 's/.*"id"[[:space:]]*:[[:space:]]*"([^"]+)".*/\1/p' snapshot | head -1)
 [[ $id =~ ^[0-9a-f]{64}$ ]]
 storage verify --identity "$key" --id "$id" | grep -E '"healthy"[[:space:]]*:[[:space:]]*true'
 storage restore --identity "$key" --id "$id" --destination "$PWD/recovered" >/dev/null
 cmp /root/reference recovered/fixture/proof
 if storage restore --identity "$key" --id "$id" --destination "$PWD/recovered" >/dev/null 2>&1; then exit 1; fi
 cmp /root/reference recovered/fixture/proof
fi
echo "PVE Debian $3 $1 registry and server checks"
native recovery discover --registry "$registry" --identity "$key" >/dev/null
url=http://127.0.0.1:8080
for route in healthz readyz; do
 curl -q --retry 30 --retry-connrefused --retry-delay 1 -fsS --max-time 5 "$url/$route" >/dev/null
done
systemctl is-active multi-backup-server
printf 'X-Multi-Backup-Private-Gate: %s\n' "$(cat "$sec/private-gate")" > /run/gate-header
[[ $(curl -qsS -o /dev/null -w '%{http_code}' "$url/api/backups") == 404 ]]
[[ $(curl -qsS -H @/run/gate-header -o /dev/null -w '%{http_code}' "$url/api/backups") == 401 ]]
