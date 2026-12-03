#!/usr/bin/env bash
# Genuine hosted TLS+authenticated WebDAV server and davfs2 kernel/FUSE client.
# Synthetic quiescent fixture only; never claims actual provider snapshot fidelity.
set -euo pipefail
umask 077
test "${RUNNER_ENVIRONMENT:-}" = github-hosted || { echo "Only dedicated hosted CI" >&2; exit 1; }
CLI=rust/target/debug/multi-backup-native
test -x "$CLI"
WORK=$(mktemp -d "$HOME/.mb-webdav-r046.XXXXXXXX")
RO="$WORK/ro"; ROOT="$WORK/export"; STORE="$WORK/age-store"; IDENTITY="$WORK/age-identity"
mkdir -p "$RO" "$ROOT/nested"
SERVER_PID=""
WRITE_PID=""
cleanup() {
  set +e
  if test -n "${APACHE_ROOT:-}"; then
    sudo apache2 -f "$APACHE_ROOT/httpd.conf" -k stop >/dev/null 2>&1 || :
    sudo rm -rf -- "$APACHE_ROOT"
  fi
  if test -n "${RW:-}" && mountpoint -q "$RW"; then sudo umount "$RW"; fi
  if mountpoint -q "$RO"; then sudo umount "$RO"; fi
  if [ -n "$SERVER_PID" ]; then kill "$SERVER_PID" 2>/dev/null || :; wait "$SERVER_PID" 2>/dev/null || :; fi
  if [ -n "$WRITE_PID" ]; then kill "$WRITE_PID" 2>/dev/null || :; wait "$WRITE_PID" 2>/dev/null || :; fi
  sudo rm -rf -- "$WORK"
}
trap cleanup EXIT
printf "WebDAV original content\n" > "$ROOT/nested/data.txt"
dd if=/dev/urandom of="$ROOT/test.bin" bs=1M count=2 status=none
HASH=$(sha256sum "$ROOT/test.bin" | awk '{print $1}')
# A self-signed HTTPS *leaf* is not a valid CA: rustls rejects it even
# when OpenSSL/curl sometimes accept it as a directly trusted certificate.
# Create a throwaway CA and a separate CA:FALSE TLS server leaf.
openssl req -x509 -newkey rsa:3072 -sha256 -nodes -days 2 \
  -subj '/CN=Multi Backup disposable WebDAV test CA' \
  -addext 'basicConstraints=critical,CA:TRUE' \
  -addext 'keyUsage=critical,keyCertSign,cRLSign' \
  -keyout "$WORK/ca.key" -out "$WORK/ca.crt" >/dev/null 2>&1
openssl req -newkey rsa:2048 -sha256 -nodes \
  -subj /CN=localhost -keyout "$WORK/webdav.key" \
  -out "$WORK/webdav.csr" >/dev/null 2>&1
cat > "$WORK/server.ext" <<'CERT'
subjectAltName=DNS:localhost,IP:127.0.0.1
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
CERT
openssl x509 -req -in "$WORK/webdav.csr" \
  -CA "$WORK/ca.crt" -CAkey "$WORK/ca.key" -CAcreateserial \
  -days 1 -sha256 -extfile "$WORK/server.ext" \
  -out "$WORK/webdav.crt" >/dev/null 2>&1
chmod 0600 "$WORK/ca.key" "$WORK/webdav.key"
openssl verify -purpose sslserver -CAfile "$WORK/ca.crt" "$WORK/webdav.crt"
sudo install -m 0644 "$WORK/ca.crt" /usr/local/share/ca-certificates/mb-webdav-r046.crt
sudo update-ca-certificates >/dev/null
PASSWORD=$(openssl rand -hex 20)
htpasswd -nbB mbci "$PASSWORD" > "$WORK/htpasswd"
rclone serve webdav "$ROOT" --addr 127.0.0.1:18919 --cert "$WORK/webdav.crt" \
  --key "$WORK/webdav.key" --htpasswd "$WORK/htpasswd" --read-only \
  --min-tls-version tls1.2 > "$WORK/server.log" 2>&1 &
SERVER_PID=$!
for n in $(seq 1 30); do
  if curl -fsS -u "mbci:$PASSWORD" https://localhost:18919/ >/dev/null 2>&1; then break; fi
  sleep 1
done
curl -fsS -u "mbci:$PASSWORD" https://localhost:18919/nested/data.txt >/dev/null
if curl -fsS https://localhost:18919/nested/data.txt >/dev/null 2>&1; then
  echo "FAIL unauthenticated server access" >&2; exit 1
fi
printf "%s %s %s\n" "https://localhost:18919/" mbci "$PASSWORD" | sudo tee -a /etc/davfs2/secrets >/dev/null
sudo chmod 0600 /etc/davfs2/secrets
unset PASSWORD
# davfs2 1.7.1 on newer Linux kernels may mount successfully but return
# EINVAL from getdents64/readdir due to an undersized FUSE buffer.
# Official davfs2 fix is 1.7.2; documented compatibility workaround: buf_size 64.
# Apply ONLY inside the disposable GitHub-hosted runner, before mounting.
printf '\n# Multi Backup CI: davfs2 kernel/FUSE readdir compatibility\nbuf_size 64\n' \
  | sudo tee -a /etc/davfs2/davfs2.conf >/dev/null
sudo mount -t davfs -o ro "https://localhost:18919/" "$RO"
# Do not mask readdir errors or accept an empty mounted directory.
if ! ls -la "$RO" > "$WORK/davfs-directory-list.txt"; then
  echo "FAIL: actual davfs2 directory readdir failed (check buf_size/kernel)" >&2
  exit 1
fi
test -r "$RO/nested/data.txt" && test -r "$RO/test.bin" || {
  echo "FAIL: expected authenticated WebDAV fixture is not readable" >&2; exit 1;
}
FSTYPE="$(findmnt -rn -T "$RO" -o FSTYPE)"
MOUNT_SOURCE="$(findmnt -rn -T "$RO" -o SOURCE)"
case "$FSTYPE" in
    fuse.davfs) ;;
    fuse)
      # Ubuntu's genuine davfs2 helper exposes a generic FUSE type.
      # The exact HTTPS source plus the Rust mountinfo attestation must agree.
      test "$MOUNT_SOURCE" = "https://localhost:18919/" || {
        echo "FAIL generic FUSE mount lacks exact HTTPS WebDAV origin" >&2; exit 1;
      } ;;
    *) printf 'FAIL unexpected WebDAV FSTYPE %s\n' "$FSTYPE" >&2; exit 1 ;;
esac
"$CLI" plugins probe --plugin webdav --mount "$RO" --json > "$WORK/probe.json"
if ! jq -e '.rw_mount_option == false and (.fs_type == "fuse.davfs" or .fs_type == "fuse")' "$WORK/probe.json" >/dev/null; then
  echo "FAIL WebDAV probe did not attest read-only HTTPS davfs2 mount" >&2
  cat "$WORK/probe.json" >&2
  exit 1
fi
# davfs2 shows a LOCAL recovery/cache directory named lost+found at mount
# root. Prove that it is not a remote WebDAV collection before excluding it.
HTTP_CODE="$(curl -sS -u "mbci:$(sudo awk '$1=="https://localhost:18919/" {print $3}' /etc/davfs2/secrets | tail -1)" \
  -X PROPFIND -H 'Depth: 0' -o "$WORK/virtual-davfs-response" \
  -w '%{http_code}' 'https://localhost:18919/lost+found/')"
test "$HTTP_CODE" = 404 || {
  echo "FAIL: davfs recovery directory is present on server or unverifiable; do not exclude" >&2
  exit 1
}
echo "PASS: WebDAV server has no lost+found; davfs2 generated local recovery directory can be excluded"
if "$CLI" plugins backup --input webdav --output posix --source "$RO" \
  --root "$STORE" --identity "$IDENTITY" --label not-attested >/dev/null 2>&1; then
  echo "FAIL WebDAV allowed backup without external snapshot attestation" >&2; exit 1
fi
age-keygen -o "$IDENTITY" >/dev/null 2>&1
RECEIVER=$(sed -n 's/^# public key: //p' "$IDENTITY" | head -1)
"$CLI" storage init --root "$STORE" --recipient "$RECEIVER" >/dev/null
"$CLI" plugins backup --input webdav --output posix --source "$RO" \
  --root "$STORE" --identity "$IDENTITY" --label "genuine davfs2 input" \
  --namespace data --source-snapshot-attested --davfs-cache-not-on-remote \
  --json > "$WORK/result.json"
SNAPSHOT=$(jq -er '.id | select(length==64)' "$WORK/result.json")
"$CLI" storage verify-chain --root "$STORE" --identity "$IDENTITY" --id "$SNAPSHOT" >/dev/null
"$CLI" plugins restore --input posix --output posix --root "$STORE" \
  --identity "$IDENTITY" --id "$SNAPSHOT" --destination "$WORK/recovered" >/dev/null
cmp "$ROOT/nested/data.txt" "$WORK/recovered/data/nested/data.txt"
cmp "$ROOT/test.bin" "$WORK/recovered/data/test.bin"
test "$HASH" = "$(sha256sum "$WORK/recovered/data/test.bin" | awk '{print $1}')"
if "$CLI" plugins restore --input posix --output webdav --root "$STORE" \
  --identity "$IDENTITY" --id "$SNAPSHOT" --destination "$RO/not-supported" >/dev/null 2>&1; then
  echo "FAIL unimplemented WebDAV output allowed" >&2; exit 1
fi
# r183: independent genuine HTTPS/Basic Auth RW WebDAV server and
# actual davfs2 RW mounted B-Out with exact ciphertext downloaded over HTTP.
# No production DAV endpoint or personal cloud account involved.
RW="$WORK/rw"
mkdir -p "$RW" "$WORK/local-output/nested"
printf 'real authenticated RW WebDAV age output\n' > "$WORK/local-output/nested/source.txt"
AUTH_PASS="$(sudo awk '$1=="https://localhost:18919/" {print $3}' /etc/davfs2/secrets | tail -1)"
test -n "$AUTH_PASS"
rclone serve webdav "$ROOT" --addr 127.0.0.1:18920 \
  --cert "$WORK/webdav.crt" --key "$WORK/webdav.key" \
  --htpasswd "$WORK/htpasswd" --min-tls-version tls1.2 \
  > "$WORK/write-server.log" 2>&1 &
WRITE_PID=$!
for n in $(seq 1 30);do
  if curl -fsS -u "mbci:$AUTH_PASS" https://localhost:18920/nested/data.txt >/dev/null 2>&1;then break;fi
  sleep 1
done
curl -fsS -u "mbci:$AUTH_PASS" https://localhost:18920/nested/data.txt >/dev/null
printf '%s %s %s\n' 'https://localhost:18920/' mbci "$AUTH_PASS" | sudo tee -a /etc/davfs2/secrets >/dev/null
sudo chmod 0600 /etc/davfs2/secrets
sudo mount -t davfs -o "rw,uid=$(id -u),gid=$(id -g),file_mode=0600,dir_mode=0700" https://localhost:18920/ "$RW"
# davfs2 mounted with sudo is root-owned unless the CI user's UID/GID are
# explicit; a hidden tempfile must be writable without running the Rust
# backup process as root.
test -w "$RW" && touch "$RW/.mb-write-probe"
rm -f -- "$RW/.mb-write-probe"
"$CLI" plugins probe --plugin webdav --mount "$RW" --json \
  | jq -e '.rw_mount_option == true and (.fs_type == "fuse.davfs" or .fs_type == "fuse")'
# Native HTTPS API B-Out is intentionally distinct from the mounted
# davfs2 B-Out: the latter ACKed cached writes without remote durability.
# We require actual HTTP PUT (If-None-Match: *) and an independent HTTPS GET
# for BOTH ciphertext and completion marker before returning success.
if "$CLI" plugins mounted-backup --output webdav --mount "$RO" \
  --source "$WORK/local-output" --filename should-not-write.tar.gz.age \
  --recipient "$RECEIVER" --identity "$IDENTITY" >/dev/null 2>&1;then
  echo 'FAIL: read-only WebDAV mount accepted B-Out' >&2;exit 1
fi
python3 - "$WORK/webdav-output.json" <<'PY'
import json,os,sys
path=sys.argv[1]
with open(path,"x",encoding="utf-8") as target:
    json.dump({"endpoint":"https://127.0.0.1:18920/","username":"mbci"},target)
os.chmod(path,0o600)
PY
export MULTI_BACKUP_WEBDAV_PASSWORD="$AUTH_PASS"
"$CLI" plugins webdav-http-backup \
  --config "$WORK/webdav-output.json" \
  --source "$WORK/local-output" --filename new-webdav.tar.gz.age \
  --recipient "$RECEIVER" --identity "$IDENTITY" \
  --json > "$WORK/webdav-http-out.json"
jq -e '.create_only and .encrypted and .independent_https_readback and (.verified_members > 0)' "$WORK/webdav-http-out.json"
# Verify the HTTP endpoint *again*, independent of the Rust verification;
# still no WebDAV FUSE cache or client-side mount in the proof.
curl --fail --silent --show-error -u "mbci:$AUTH_PASS" \
  https://localhost:18920/new-webdav.tar.gz.age \
  -o "$WORK/downloaded-ciphertext.tar.gz.age"
curl --fail --silent --show-error -u "mbci:$AUTH_PASS" \
  https://localhost:18920/new-webdav.tar.gz.age.sha256 \
  -o "$WORK/remote-completion.sha256"
ACTUAL_HASH="$(sha256sum "$WORK/downloaded-ciphertext.tar.gz.age" | awk '{print $1}')"
test "$ACTUAL_HASH" = "$(jq -r .sha256 "$WORK/webdav-http-out.json")"
test "$ACTUAL_HASH" = "$(awk 'NR==1{print $1}' "$WORK/remote-completion.sha256")"
"$CLI" plugins webdav-http-restore --config "$WORK/webdav-output.json" \
  --filename new-webdav.tar.gz.age --identity "$IDENTITY" \
  --destination "$WORK/restored-from-webdav" --json > "$WORK/webdav-recover.json"
jq -e '.restored_members>0' "$WORK/webdav-recover.json"
cmp "$WORK/local-output/nested/source.txt" \
  "$WORK/restored-from-webdav/multi-backup/webdav-native/nested/source.txt"
if "$CLI" plugins webdav-http-backup \
  --config "$WORK/webdav-output.json" \
  --source "$WORK/local-output" --filename new-webdav.tar.gz.age \
  --recipient "$RECEIVER" --identity "$IDENTITY" >/dev/null 2>&1;then
  echo 'FAIL: WebDAV native API overwrote existing encrypted object' >&2;exit 1
fi
if "$CLI" plugins webdav-http-restore --config "$WORK/webdav-output.json" \
  --filename new-webdav.tar.gz.age --identity "$IDENTITY" \
  --destination "$WORK/restored-from-webdav" >/dev/null 2>&1;then
  echo 'FAIL: WebDAV native restore overwrote existing local directory' >&2;exit 1
fi

# r263: actual rclone server is known not to enforce conditional PUT in this
# laboratory. Exercise the Rust runtime rejection, not just curl.
PIN_STORE="$WORK/pinned-store"
BYTES=$(stat -c %s "$ROOT/test.bin")
"$CLI" storage init --root "$PIN_STORE" --recipient "$RECEIVER"
"$CLI" plugins webdav-source-backup --config "$WORK/webdav-output.json" \
  --filename test.bin --expected-bytes "$BYTES" --expected-sha256 "$HASH" \
  --root "$PIN_STORE" --identity "$IDENTITY" --label pinned-dav --json > "$WORK/pinned.json"
PIN_ID=$(jq -er '.id | select(length==64)' "$WORK/pinned.json")
"$CLI" storage verify --root "$PIN_STORE" --identity "$IDENTITY" --id "$PIN_ID"
"$CLI" storage restore --root "$PIN_STORE" --identity "$IDENTITY" --id "$PIN_ID" --destination "$WORK/pin-recovered"
cmp "$ROOT/test.bin" "$WORK/pin-recovered/cloud-dav/webdav/test.bin"
if "$CLI" plugins webdav-source-restore --config "$WORK/webdav-output.json" --filename test.bin \
  --new-filename refused-rclone.bin --expected-bytes "$BYTES" --expected-sha256 "$HASH" \
  --root "$PIN_STORE" --identity "$IDENTITY" --id "$PIN_ID" \
  --confirm-target NEW-DAV:https://127.0.0.1:18920/:mbci:refused-rclone.bin --json >"$WORK/rclone-reject.log" 2>&1;then
  echo 'FAIL expected nonconforming rclone backend refusal';exit 1
fi
grep -F 'DAV server did not reject conflicting conditional PUT' "$WORK/rclone-reject.log"
test ! -e "$ROOT/refused-rclone.bin"
test -z "$(find "$ROOT" -maxdepth 1 -name 'mb-conditional-probe-*' -print -quit)"
echo 'PASS rclone unsafe conditional PUT rejected before actual restore target'

# Genuine separate Apache mod_dav_fs HTTPS lab, same pinned backup source.
# Use the distro's real DAV handler, no mock or custom protocol shim.
APACHE_ROOT=$(mktemp -d /var/tmp/mb-dav-r263.XXXXXXXX)
sudo chmod 0755 "$APACHE_ROOT"
sudo install -d -o www-data -g www-data -m 0700 "$APACHE_ROOT/data" "$APACHE_ROOT/locks"
sudo install -o www-data -g www-data -m 0600 "$ROOT/test.bin" "$APACHE_ROOT/data/test.bin"
sudo install -o root -g www-data -m 0640 "$WORK/htpasswd" "$APACHE_ROOT/htpasswd"
sudo install -o root -g root -m 0644 "$WORK/webdav.crt" "$APACHE_ROOT/leaf.crt"
sudo install -o root -g root -m 0600 "$WORK/webdav.key" "$APACHE_ROOT/leaf.key"
sudo a2enmod dav dav_fs ssl >/dev/null
sudo tee "$APACHE_ROOT/httpd.conf" >/dev/null <<APACHE
ServerRoot /etc/apache2
ServerName localhost
PidFile "$APACHE_ROOT/httpd.pid"
ErrorLog "$APACHE_ROOT/error.log"
LogLevel warn
DefaultRuntimeDir "$APACHE_ROOT"
User www-data
Group www-data
IncludeOptional /etc/apache2/mods-enabled/*.load
IncludeOptional /etc/apache2/mods-enabled/*.conf
Listen 127.0.0.1:18921 https
<VirtualHost 127.0.0.1:18921>
 ServerName localhost
 DocumentRoot "$APACHE_ROOT/data"
 SSLEngine on
 SSLCertificateFile "$APACHE_ROOT/leaf.crt"
 SSLCertificateKeyFile "$APACHE_ROOT/leaf.key"
 DavLockDB "$APACHE_ROOT/locks/dav"
 <Directory "$APACHE_ROOT/data">
  DAV On
  Options None
  AllowOverride None
  AuthType Basic
  AuthName "Multi Backup disposable DAV"
  AuthUserFile "$APACHE_ROOT/htpasswd"
  Require valid-user
 </Directory>
</VirtualHost>
APACHE
sudo apache2 -f "$APACHE_ROOT/httpd.conf" -t
if ! sudo apache2 -f "$APACHE_ROOT/httpd.conf" -k start; then
  sudo cat "$APACHE_ROOT/error.log" >&2 || :
  exit 1
fi
for attempt in $(seq 1 20); do
  if curl -fsS -u "mbci:$AUTH_PASS" https://localhost:18921/test.bin >/dev/null 2>&1; then break; fi
  sleep 1
done
curl -fsS -u "mbci:$AUTH_PASS" https://localhost:18921/test.bin -o "$WORK/apache-source"
cmp "$ROOT/test.bin" "$WORK/apache-source"
jq -n '{"endpoint":"https://127.0.0.1:18921/","username":"mbci"}' > "$WORK/apache-dav.json"
chmod 0600 "$WORK/apache-dav.json"
TARGET=restored-r263.bin
CONFIRM="NEW-DAV:https://127.0.0.1:18921/:mbci:$TARGET"
restore_pin(){
 "$CLI" plugins webdav-source-restore --config "$WORK/apache-dav.json" --filename test.bin \
 --new-filename "$TARGET" --expected-bytes "$BYTES" --expected-sha256 "$1" \
 --root "$PIN_STORE" --identity "$2" --id "$PIN_ID" --confirm-target "$3" --json
}
age-keygen -o "$WORK/wrong-r263-key" >/dev/null 2>&1
if restore_pin "$HASH" "$IDENTITY" INVALID;then echo 'FAIL wrong confirmation';exit 1;fi
if restore_pin "$(printf '%064d' 0)" "$IDENTITY" "$CONFIRM";then echo 'FAIL wrong digest';exit 1;fi
if restore_pin "$HASH" "$WORK/wrong-r263-key" "$CONFIRM";then echo 'FAIL wrong key';exit 1;fi
sudo test ! -e "$APACHE_ROOT/data/$TARGET"
restore_pin "$HASH" "$IDENTITY" "$CONFIRM" > "$WORK/remote-pin.json"
jq -e '.create_only and .independent_https_readback and .plaintext_remote_restore and .conditional_put_probed' "$WORK/remote-pin.json"
curl -fsS -u "mbci:$AUTH_PASS" "https://localhost:18921/$TARGET" -o "$WORK/remote-pin-readback"
cmp "$ROOT/test.bin" "$WORK/remote-pin-readback"
if restore_pin "$HASH" "$IDENTITY" "$CONFIRM";then echo 'FAIL duplicate target';exit 1;fi
# Independent actual server check: two concurrent conditional creates.
PROBE=https://localhost:18921/race-r263.bin
printf 'first contender\n' > "$WORK/race-first"
printf 'second contender\n' > "$WORK/race-second"
curl -sS -u "mbci:$AUTH_PASS" -H 'If-None-Match: *' -T "$WORK/race-first" -o /dev/null -w '%{http_code}' "$PROBE" >"$WORK/race-status1" &
P1=$!
curl -sS -u "mbci:$AUTH_PASS" -H 'If-None-Match: *' -T "$WORK/race-second" -o /dev/null -w '%{http_code}' "$PROBE" >"$WORK/race-status2" &
P2=$!
wait "$P1";wait "$P2"
C1=$(cat "$WORK/race-status1");C2=$(cat "$WORK/race-status2")
test "$C1:$C2" = 201:412 || test "$C1:$C2" = 412:201
curl -fsS -u "mbci:$AUTH_PASS" "$PROBE" -o "$WORK/race-content"
if test "$C1" = 201;then cmp "$WORK/race-first" "$WORK/race-content";else cmp "$WORK/race-second" "$WORK/race-content";fi
test -z "$(sudo find "$APACHE_ROOT/data" -maxdepth 1 -name 'mb-conditional-probe-*' -print -quit)"
echo 'PASS genuine Apache HTTPS WebDAV conditional-create R-Out and concurrent no-overwrite'
unset MULTI_BACKUP_WEBDAV_PASSWORD AUTH_PASS
echo 'PASS genuine TLS-authenticated WebDAV API ciphertext create-only B-Out, independent GET, sha256 marker and age restore'

echo "PASS authentic TLS+basic-auth rclone WebDAV server, real read-only davfs2 mount, Rust encrypted backup/verify/byte-for-byte local restore"
echo "NOT CERTIFIED remote ETag/ACL metadata, large transfers and provider-specific WebDAV locking/HA; mounted davfs2 RW is not a durable B-Out"
