#!/usr/bin/env bash
# Genuine Apache HTTPS WebDAV, disposable hosted runner only.
set -Eeuo pipefail
umask 077
if [[ "${GITHUB_ACTIONS:-}" != true || "${RUNNER_ENVIRONMENT:-}" != github-hosted ]]; then
 echo "A disposable GitHub-hosted runner is required" >&2
 exit 2
fi
BASE=/var/lib/mb-r342-dav
PUBLIC=/var/www/mb-r342-dav
CERT=/usr/local/share/ca-certificates/mb-r342-dav.crt
SITE=$BASE/apache.conf
# Refuse to reuse any previous instance, including broken symlinks.
for target in "$BASE" "$PUBLIC" "$CERT"; do
 sudo test ! -e "$target" && sudo test ! -L "$target" || exit 2
done
W=$(mktemp -d /tmp/mb-dav-r342.XXXXXXXX)
apache(){ (cd / && sudo -u www-data /usr/sbin/apache2 -f "$SITE" "$@"); }
cleanup(){
 local rc=$?
 set +e
 if sudo test -f "$BASE/runtime/httpd.pid"; then
   apache -k stop >/dev/null 2>&1 || rc=1
 fi
 if ((rc)); then
   echo "Apache synthetic method/status and diagnostic codes only"
   sudo grep -E '^[A-Z]{3,16} [0-9]{3}$' "$BASE/runtime/status.log" 2>/dev/null | tail -40
   sudo grep -Eo 'AH[0-9]{5}' "$BASE/runtime/error.log" 2>/dev/null | sort -u
 fi
 sudo rm -f -- "$CERT" || rc=1
 sudo rm -rf -- "$PUBLIC" "$BASE" || rc=1
 sudo update-ca-certificates --fresh >/dev/null 2>&1 || rc=1
 rm -rf -- "$W" || rc=1
 exit "$rc"
}
trap cleanup EXIT
mkdir -m 700 "$W/private"
R="$W/private"; CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
sudo install -d -o root -g www-data -m 0750 "$BASE"
sudo install -d -o www-data -g www-data -m 0700 "$PUBLIC" "$BASE/runtime"
printf 'signed Apache DAV fixture\n' > "$R/plain.bin"
sudo install -o www-data -g www-data -m 0644 "$R/plain.bin" "$PUBLIC/plain.bin"
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=MB-r342-test-CA -keyout "$R/ca.key" -out "$R/ca.crt" >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj /CN=localhost -keyout "$R/tls.key" -out "$R/tls.csr" >/dev/null 2>&1
printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\n' > "$R/ext"
openssl x509 -req -in "$R/tls.csr" -CA "$R/ca.crt" -CAkey "$R/ca.key" -CAcreateserial -days 2 -extfile "$R/ext" -out "$R/tls.crt" >/dev/null 2>&1
sudo install -m 0644 "$R/ca.crt" "$CERT"
sudo update-ca-certificates >/dev/null
sudo install -m 0644 "$R/tls.crt" /var/lib/mb-r342-dav/tls.crt
sudo install -m 0640 -o root -g www-data "$R/tls.key" /var/lib/mb-r342-dav/tls.key
for user in backup recovery archive restore;do
 pass=$(openssl rand -hex 18)
 if test "$user" = backup;then printf '%s\n' "$pass" | sudo htpasswd -ic /var/lib/mb-r342-dav/htpasswd "$user" >/dev/null;else printf '%s\n' "$pass" | sudo htpasswd -i /var/lib/mb-r342-dav/htpasswd "$user" >/dev/null;fi
 printf '%s' "$pass" | jq -Rs '{password:.}' > "$R/$user.credential"
 jq -n --arg endpoint 'https://localhost:24443/' --arg username "$user" '{endpoint:$endpoint,username:$username}' > "$R/$user.config"
 case "$user" in backup)role=backup-read;;recovery)role=recovery-read;;archive)role=archive-write;;restore)role=restore-write;;esac
 jq -n --arg c "$R/$user.config" --arg k "$R/$user.credential" --arg a "$role" '{provider:"webdav",config:$c,credential:$k,access:$a}' > "$R/$user.profile"
done
sudo chown root:www-data /var/lib/mb-r342-dav/htpasswd
sudo chmod 0640 /var/lib/mb-r342-dav/htpasswd
sudo tee "$SITE" >/dev/null <<'APACHE'
ServerRoot "/etc/apache2"
ServerName localhost
DefaultRuntimeDir /var/lib/mb-r342-dav/runtime
PidFile /var/lib/mb-r342-dav/runtime/httpd.pid
ErrorLog /var/lib/mb-r342-dav/runtime/error.log
LoadModule mpm_event_module /usr/lib/apache2/modules/mod_mpm_event.so
LoadModule authn_core_module /usr/lib/apache2/modules/mod_authn_core.so
LoadModule authn_file_module /usr/lib/apache2/modules/mod_authn_file.so
LoadModule authz_core_module /usr/lib/apache2/modules/mod_authz_core.so
LoadModule authz_user_module /usr/lib/apache2/modules/mod_authz_user.so
LoadModule auth_basic_module /usr/lib/apache2/modules/mod_auth_basic.so
LoadModule socache_shmcb_module /usr/lib/apache2/modules/mod_socache_shmcb.so
LoadModule ssl_module /usr/lib/apache2/modules/mod_ssl.so
LoadModule dav_module /usr/lib/apache2/modules/mod_dav.so
LoadModule dav_fs_module /usr/lib/apache2/modules/mod_dav_fs.so
User www-data
Group www-data
Listen 127.0.0.1:24443 https
SSLProtocol -all +TLSv1.2 +TLSv1.3
SSLSessionCache none
DavLockDB /var/lib/mb-r342-dav/runtime/lock
<Directory />
 Require all denied
</Directory>
<VirtualHost *:24443>
 ServerName localhost
 CustomLog /var/lib/mb-r342-dav/runtime/status.log "%m %>s"
 FileETag MTime Size
 DocumentRoot /var/www/mb-r342-dav
 SSLEngine on
 SSLCertificateFile /var/lib/mb-r342-dav/tls.crt
 SSLCertificateKeyFile /var/lib/mb-r342-dav/tls.key
 <Directory /var/www/mb-r342-dav>
  DAV On
  Options -Indexes
  AllowOverride None
  AuthType Basic
  AuthName "Disposable signed DAV"
  AuthUserFile /var/lib/mb-r342-dav/htpasswd
  <Limit GET HEAD OPTIONS PROPFIND>
   Require valid-user
  </Limit>
  <LimitExcept GET HEAD OPTIONS PROPFIND>
   Require user archive restore
  </LimitExcept>
 </Directory>
</VirtualHost>
APACHE
sudo chown root:www-data "$SITE"
sudo chmod 0640 "$SITE"
apache -t
apache -k start
# Wait for the intended private CA and an authentication challenge before
# sending any credentials. A different listener must never satisfy readiness.
ready=false
for attempt in {1..30}; do
 status=$(curl --silent --noproxy '*' --cacert "$R/ca.crt" --max-time 2 \
   --resolve localhost:24443:127.0.0.1 --output /dev/null --write-out '%{http_code}' \
   https://localhost:24443/plain.bin) || status=000
 if [[ "$status" == 401 ]]; then ready=true; break; fi
 sleep 0.25
done
[[ "$ready" == true ]] || { echo "Private DAV readiness check failed" >&2; exit 1; }
echo "PASS isolated unprivileged Apache HTTPS DAV challenge"
etag(){ local user="$1" name="$2" pass;pass=$(jq -er .password "$R/$user.credential");printf 'user = "%s:%s"\n' "$user" "$pass" | curl --config - --silent --show-error --fail -H "Accept-Encoding: identity" -D - -o /dev/null "https://localhost:24443/$name"|awk 'tolower($1)=="etag:"{sub(/\r$/,"",$2);print $2}'|tail -1; }
strong_etag(){
 local tag="" i
 for i in $(seq 1 10);do
  tag=$(etag "$1" "$2")
  if [[ "$tag" == \"*\" ]];then printf '%s\n' "$tag";return 0;fi
  sleep 1
 done
 echo 'Strong DAV ETag not available' >&2;return 1
}
ETAG=$(strong_etag backup plain.bin)
age-keygen -o "$R/key" >/dev/null 2>&1;age-keygen -o "$R/wrong-key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$R/key")
MB_TASK_ROOT="$R/signed";mkdir -m 700 "$MB_TASK_ROOT";MB_TASK_ID=webdav
mb_sign_fixture webdav rust/target/release/libmulti_backup_plugin_webdav.so "$MB_TASK_ROOT"
SHA=$(sha256sum "$R/plain.bin"|cut -d' ' -f1);BYTES=$(stat -c %s "$R/plain.bin")
read_task(){ mb_task b-in "$(jq -n --arg p "$1" --arg v "$2" --arg d "$R/backup.age" --arg s "$3" --argjson n "$BYTES" --arg r "$RECIPIENT" '{profile:$p,object:"plain.bin",version:$v,bytes:$n,sha256:$s,destination:$d,recipient:$r}')"; }
if read_task "$R/archive.profile" "$ETAG" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong role';exit 1;fi
if read_task "$R/backup.profile" '"wrong-etag"' "$SHA" >/dev/null 2>&1;then echo 'FAIL stale ETag';exit 1;fi
if read_task "$R/backup.profile" "$ETAG" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong hash';exit 1;fi
test ! -e "$R/backup.age"
echo "B-In: exact pinned source"
read_task "$R/backup.profile" "$ETAG" "$SHA"|jq -e '.encrypted and .read_only'
age -d -i "$R/key" "$R/backup.age"|cmp "$R/plain.bin" -
if read_task "$R/backup.profile" "$ETAG" "$SHA" >/dev/null 2>&1;then echo 'FAIL local overwrite';exit 1;fi
C_BYTES=$(stat -c %s "$R/backup.age");C_SHA=$(sha256sum "$R/backup.age"|cut -d' ' -f1)
write_task(){ mb_task "$1" "$(jq -n --arg p "$R/$2.profile" --arg o "$3" --arg a "$R/backup.age" --arg k "$4" --arg c "$5" --argjson n "$6" --arg s "$7" '{profile:$p,object:$o,archive:$a,identity:$k,confirm:$c,bytes:$n,sha256:$s}')"; }
CONF='NEW-DAV:webdav:https://localhost:24443/:archive:archive-proof.age'
if write_task b-out archive archive-proof.age "$R/wrong-key" "$CONF" "$C_BYTES" "$C_SHA" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if write_task b-out archive archive-proof.age "$R/key" WRONG "$C_BYTES" "$C_SHA" >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
echo "B-Out: exclusive archive publication"
write_task b-out archive archive-proof.age "$R/key" "$CONF" "$C_BYTES" "$C_SHA"|jq -e '.encrypted and .create_only and .readback_verified'
sudo cmp "$R/backup.age" "$PUBLIC/archive-proof.age"
if write_task b-out archive archive-proof.age "$R/key" "$CONF" "$C_BYTES" "$C_SHA" >/dev/null 2>&1;then echo 'FAIL remote overwrite';exit 1;fi
echo "R-In: independent read principal, strong ETag and exact ciphertext"
V=$(strong_etag recovery archive-proof.age)
pass=$(jq -er .password "$R/recovery.credential")
printf 'user = "%s:%s"\n' recovery "$pass" | curl --config - --silent --show-error --fail -H "Accept-Encoding: identity" -H "If-Match: $V" "https://localhost:24443/archive-proof.age" | cmp "$R/backup.age" -
unset pass
recover(){ mb_task r-in "$(jq -n --arg p "$R/recovery.profile" --arg v "$V" --arg d "$R/recovered.age" --arg k "$1" --argjson n "$C_BYTES" --arg s "$C_SHA" '{profile:$p,object:"archive-proof.age",version:$v,bytes:$n,sha256:$s,destination:$d,identity:$k}')"; }
if recover "$R/wrong-key" >/dev/null 2>&1;then echo 'FAIL wrong recovery key';exit 1;fi
test ! -e "$R/recovered.age";recover "$R/key"|jq -e '.age_authenticated and .read_only'
cmp "$R/backup.age" "$R/recovered.age"
CONF='NEW-DAV:webdav:https://localhost:24443/:restore:restored-proof.bin'
echo "R-Out: exact new plaintext destination"
write_task r-out restore restored-proof.bin "$R/key" "$CONF" "$BYTES" "$SHA"|jq -e '(.encrypted|not) and .create_only and .readback_verified'
sudo cmp "$R/plain.bin" "$PUBLIC/restored-proof.bin"
if write_task r-out restore restored-proof.bin "$R/key" "$CONF" "$BYTES" "$SHA" >/dev/null 2>&1;then echo 'FAIL remote restore overwrite';exit 1;fi
echo 'PASS genuine Apache HTTPS signed DAV four roles, strong ETag, separate role profiles, wrong key/hash/version/confirmation and no-overwrite'
