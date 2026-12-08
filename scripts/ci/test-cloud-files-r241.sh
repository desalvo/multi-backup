#!/usr/bin/env bash
# Genuine rclone HTTPS WebDAV server/client; no vendor-server certification.
# Google/Microsoft transport explicitly synthetic.
set -Eeuo pipefail
umask 077
[[ "$RUNNER_ENVIRONMENT" == github-hosted && "$GITHUB_ACTIONS" == true ]]
root="$PWD"
cli="$root/rust/target/debug/multi-backup-native"
test -x "$cli"
work="$(mktemp -d)"
pid=""
ca="/usr/local/share/ca-certificates/mb-cloud-r241-$$.crt"
cleanup(){
  if [[ -n "$pid" ]];then kill "$pid" 2>/dev/null || :; wait "$pid" 2>/dev/null || :;fi
  sudo rm -f "$ca"
  sudo update-ca-certificates >/dev/null 2>&1 || :
  rm -rf "$work"
}
trap cleanup EXIT
mkdir "$work/remote" "$work/private" "$work/bin"
mkdir "$work/remote/Backups"
dd if=/dev/urandom of="$work/remote/source.bin" bs=1024 count=512 status=none
openssl req -x509 -nodes -newkey rsa:2048 -days 1 -subj '/CN=localhost' \
  -addext 'subjectAltName=DNS:localhost,IP:127.0.0.1' \
  -keyout "$work/server.key" -out "$work/server.crt" >/dev/null 2>&1
sudo install -m 0644 "$work/server.crt" "$ca"
sudo update-ca-certificates >/dev/null
rclone serve webdav "$work/remote" --addr 127.0.0.1:18742 \
  --cert "$work/server.crt" --key "$work/server.key" \
  --user mb-ci --pass mb-ci-only-password > "$work/server.log" 2>&1 &
pid=$!
for _ in {1..30}; do
  if curl -fsS -u mb-ci:mb-ci-only-password https://localhost:18742/source.bin -o /dev/null;then break;fi
  kill -0 "$pid";sleep 1
done
curl -fsS -u mb-ci:mb-ci-only-password https://localhost:18742/source.bin -o /dev/null
password="$(rclone obscure mb-ci-only-password)"
cat > "$work/private/rclone.conf" <<CFG
[owncloud]
type = webdav
url = https://localhost:18742/
vendor = owncloud
user = mb-ci
pass = $password
[nextcloud]
type = webdav
url = https://localhost:18742/
vendor = nextcloud
user = mb-ci
pass = $password
[alfresco]
type = webdav
url = https://localhost:18742/
vendor = other
user = mb-ci
pass = $password
[google-drive]
type = drive
[onedrive]
type = onedrive
CFG
cfg="$work/private/rclone.conf"
age-keygen -o "$work/private/key" >/dev/null 2>&1
recipient="$(age-keygen -y "$work/private/key")"
hash="$(sha256sum "$work/remote/source.bin" | cut -d' ' -f1)"
roundtrip(){
  local provider="$1"
  local ciphertext="$work/private/$provider.age"
  local restored="$work/private/$provider-recovered.age"
  "$cli" plugins cloud-file-import --config "$cfg" --provider "$provider" --path source.bin \
    --recipient "$recipient" --expected-sha256 "$hash" --destination "$ciphertext" --max-bytes 1048576 --json > "$work/import.json"
  jq -e '.encrypted and .source_bytes==524288' "$work/import.json"
  age -d -i "$work/private/key" "$ciphertext" | cmp "$work/remote/source.bin" -
  local encrypted_hash
  encrypted_hash="$(sha256sum "$ciphertext" | cut -d' ' -f1)"
  "$cli" plugins cloud-file-upload --config "$cfg" --provider "$provider" --directory Backups \
    --archive "$ciphertext" --identity "$work/private/key" --expected-sha256 "$encrypted_hash" \
    --max-bytes 2097152 --rate-bps 131072 --json > "$work/upload.json"
  jq -e '.verified_remote_readback and (.atomic_create_guaranteed==false)' "$work/upload.json"
  local path
  path="$(jq -er .path "$work/upload.json")"
  "$cli" plugins cloud-file-recover --config "$cfg" --provider "$provider" --path "$path" \
    --identity "$work/private/key" --expected-sha256 "$encrypted_hash" --destination "$restored" --max-bytes 2097152 --json > "$work/recover.json"
  jq -e .age_authenticated "$work/recover.json"
  cmp "$ciphertext" "$restored"
  age -d -i "$work/private/key" "$restored" | cmp "$work/remote/source.bin" -
  if "$cli" plugins cloud-file-recover --config "$cfg" --provider "$provider" --path "$path" \
    --identity "$work/private/key" --expected-sha256 "$encrypted_hash" --destination "$restored" >/dev/null 2>&1;then exit 1;fi
  if "$cli" plugins cloud-file-import --config "$cfg" --provider "$provider" --path source.bin \
    --recipient "$recipient" --expected-sha256 "$(printf '%064d' 0)" --destination "$work/private/bad.age" >/dev/null 2>&1;then exit 1;fi
  test ! -e "$work/private/bad.age"
  if "$cli" plugins cloud-file-import --config "$cfg" --provider "$provider" --path source.bin \
    --recipient "$recipient" --expected-sha256 "$hash" --destination "$work/private/too-big.age" --max-bytes 100 >/dev/null 2>&1;then exit 1;fi
  test ! -e "$work/private/too-big.age"
  echo "PASS: $provider exact SHA256 streaming B-In, authenticated B-Out, R-In and negative checks"
}
for provider in owncloud nextcloud alfresco;do
 if "$cli" plugins cloud-file-import --config "$cfg" --provider "$provider" --path source.bin --recipient "$recipient" --expected-sha256 "$hash" --destination "$work/private/retired-$provider.age" >/dev/null 2>&1;then echo "FAIL retired provider $provider";exit 1;fi
 test ! -e "$work/private/retired-$provider.age"
done
cat > "$work/bin/rclone" <<'PY'
#!/usr/bin/env python3
import pathlib, shutil, sys
args=sys.argv[1:]
assert args[0]=="--config"
root=pathlib.Path(args[1]).parent.parent/"remote"
args=args[2:]
assert args[:3]==["--retries","1","--disable-http2"]
args=args[3:]
if args[0]=="--bwlimit":
    assert args[:8]==["--bwlimit","128k","--transfers","1","--checkers","1","--multi-thread-streams","0"]
    args=args[8:]
def remote(s):
    provider,path=s.split(":",1)
    assert provider in ("google-drive","onedrive")
    return root/path
if args[0]=="cat":
    with remote(args[1]).open("rb") as f:shutil.copyfileobj(f,sys.stdout.buffer)
elif args[0]=="copyto":
    assert args[1]=="--ignore-existing"
    with open(args[2],"rb") as src,remote(args[3]).open("xb") as out:shutil.copyfileobj(src,out)
else:
    raise AssertionError(args)
PY
chmod 700 "$work/bin/rclone"
export PATH="$work/bin:$PATH"
# The previous synthetic Drive/Graph roundtrip exercised the retired CLI
# route, not a genuine vendor account. Test deliberate denial instead.
for provider in google-drive onedrive;do
  for verb in cloud-file-import cloud-file-upload cloud-file-recover;do
    if "$cli" plugins "$verb" --config "$cfg" --provider "$provider" --expected-sha256 "$hash" --json > "$work/retired-out" 2> "$work/retired-error";then exit 1;fi
    grep -F 'Static cloud exact-file execution retired' "$work/retired-error" >/dev/null
  done
done
sed 's,https://localhost,http://localhost,g' "$cfg" > "$work/private/unsafe.conf"
if "$cli" plugins cloud-file-import --config "$work/private/unsafe.conf" --provider owncloud --path source.bin \
  --recipient "$recipient" --expected-sha256 "$hash" --destination "$work/private/insecure.age" >/dev/null 2>&1;then exit 1;fi
test ! -e "$work/private/insecure.age"
echo 'PASS retired vendor fallback denial and retired Drive/Graph aliases; genuine vendor acceptance is separate'
