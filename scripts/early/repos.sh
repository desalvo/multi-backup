#!/usr/bin/env bash
# Inputs from the reviewed build only. A single Early RSA key signs RPMs,
# both metadata formats and the outer index. No key material in artifacts.
set -Eeuo pipefail
umask 077
stage=$(realpath "$1")
out="$stage/assets"
export GNUPGHOME
GNUPGHOME=$(mktemp -d)
trap 'gpgconf --kill gpg-agent || true; rm -rf "$GNUPGHOME"' EXIT
[[ -n "$MB_EARLY_GPG_KEY" && -n "$MB_EARLY_PLUGIN_KEY" ]]
printf '%s\n' "$MB_EARLY_PLUGIN_KEY" > "$GNUPGHOME/plugins.pem"
printf '%s\n' "${MB_EARLY_GPG_PASSPHRASE:-}" > "$GNUPGHOME/pass"
printf '%s\n' "$MB_EARLY_GPG_KEY" > "$GNUPGHOME/private"
unset MB_EARLY_GPG_KEY MB_EARLY_GPG_PASSPHRASE MB_EARLY_PLUGIN_KEY
gpg --batch --pinentry-mode loopback --passphrase-file "$GNUPGHOME/pass" --import "$GNUPGHOME/private"
mapfile -t keys < <(gpg --batch --with-colons --list-secret-keys | awk -F: '$1=="sec"{next_key=1} $1=="fpr" && next_key{print $10; next_key=0}')
[[ ${#keys[@]} == 1 && ${keys[0]} =~ ^[0-9A-F]{40}$ ]]
fp=${keys[0]}
[[ "$fp" == A19A20A4D28CC6F9C96539A8DA90E8EE7BA74433 ]]
gpg --batch --export "$fp" > "$out/MB-Early.gpg"
gpg --batch --armor --export "$fp" > "$out/MB-Early.asc"
printf 'GPG public fingerprint %s\n' "$fp"
sign(){
 gpg --batch --yes --pinentry-mode loopback --passphrase-file "$GNUPGHOME/pass" --local-user "$fp" --digest-algo SHA256 "$@"
}
# Keep the RPM wrapper independent of rpm's distribution-specific gpg2 path.
cat > "$GNUPGHOME/rpm-gpg" <<'GPG'
#!/bin/sh
exec /usr/bin/gpg --batch --pinentry-mode loopback --passphrase-file "$GNUPGHOME/pass" "$@"
GPG
chmod 700 "$GNUPGHOME/rpm-gpg"
mkdir "$GNUPGHOME/rpmdb"
rpmkeys --dbpath "$GNUPGHOME/rpmdb" --import "$out/MB-Early.asc"
one(){
 local files=("$1"/$2)
 [[ ${#files[@]} == 1 && -s "${files[0]}" ]]
 cp -- "${files[0]}" "$3/"
}
shopt -s nullglob
for family in rocky alma; do
 for v in 8 9 10; do
  target="$family-el$v"
  repo="$stage/$target"
  mkdir "$repo"
  one "$stage/packages/rust-only-$target-rpm-preview" '*.rpm' "$repo"
  one "$stage/packages/rust-agent-$target-preview" '*.rpm' "$repo"
  one "$stage/packages/rc3-server-$target" '*.rpm' "$repo"
  for pkg in "$repo"/*.rpm; do
   [[ $(rpm -qp --queryformat '%{VERSION}-%{RELEASE}.%{ARCH}' "$pkg") == "0.1.0-653.rc3.el$v.x86_64" ]]
   rpmsign --define "_gpg_name $fp" --define "__gpg $GNUPGHOME/rpm-gpg" --define "_gpg_digest_algo sha256" --addsign "$pkg"
   rpmkeys --dbpath "$GNUPGHOME/rpmdb" --checksig --verbose "$pkg" > "$GNUPGHOME/verification"
   grep -Eq 'RSA/SHA(256|512) Signature.*: OK' "$GNUPGHOME/verification"
  done
  [[ $(rpm -qp --queryformat '%{NAME}\n' "$repo"/*.rpm | LC_ALL=C sort | paste -sd, -) == multi-backup-agent,multi-backup-rust,multi-backup-server ]]
  createrepo_c --checksum sha256 "$repo"
  sign --armor --detach-sign "$repo/repodata/repomd.xml"
  gpgv --keyring "$out/MB-Early.gpg" "$repo/repodata/repomd.xml.asc" "$repo/repodata/repomd.xml"
  tar -C "$repo" -czf "$out/MB-RC3-r653-$target.tar.gz" .
 done
done
for target in debian-12-amd64 debian-12-arm64 debian-13-amd64 debian-13-arm64 ubuntu-24.04-amd64; do
 repo="$stage/$target"
 mkdir "$repo"
 if [[ "$target" == ubuntu* ]]; then
  one "$out" '*.deb' "$repo"
 else
  one "$stage/packages/rust-only-$target-deb-preview" '*.deb' "$repo"
  one "$stage/packages/rust-agent-$target-preview" '*.deb' "$repo"
  one "$stage/packages/rc3-server-$target" '*.deb' "$repo"
 fi
 (
  cd "$repo"
  for deb in *.deb; do
   [[ $(dpkg-deb -f "$deb" Architecture) == "${target##*-}" && $(dpkg-deb -f "$deb" Version) == 0.1.0~rc3.r653* ]]
  done
  apt-ftparchive packages . > Packages
  count=3
  [[ "$target" != ubuntu* ]] || count=1
  [[ $(grep -c '^Package: multi-backup-' Packages) == "$count" ]]
  gzip -nk Packages
  apt-ftparchive -o APT::FTPArchive::Release::Origin=Multi-Backup-Early release . > "../$target.Release"
  mv "../$target.Release" Release
  sign --clearsign --output InRelease Release
  sign --armor --detach-sign --output Release.gpg Release
  gpgv --keyring "$out/MB-Early.gpg" InRelease
  tar -czf "$out/MB-RC3-r653-$target.tar.gz" .
 )
done
python3 -I scripts/early/catalog.py "$stage" "$GNUPGHOME/plugins.pem" "$GITHUB_RUN_ID"
cp scripts/early/mb-early.py "$out/mb-early-rc3.py"
cp docs/EARLY_RC3.md "$out/"
cp scripts/early/pillow.json "$out/RC3-pillow.json"
for asset in TECHNICAL-SCOPE.json TECHNICAL_RC.md SERVER_TRIAL_R614.md admin-denials.txt image-{arm64,amd64}.id; do
 mv "$out/$asset" "$out/RC3-$asset"
done
(
 cd "$out"
 python3 -I - <<'PY'
import hashlib, json, os, time
from pathlib import Path
artifacts={}
for f in sorted(Path.cwd().iterdir()):
    if f.is_symlink() or not f.is_file() or f.stat().st_size == 0:
        raise ValueError("Invalid asset")
    with f.open('rb') as stream:
        artifacts[f.name]=hashlib.file_digest(stream, "sha256").hexdigest()
now=int(time.time())
if now >= 1799193600:
    raise ValueError("MB-58 expired")
record=dict(channel="early-release",candidate="0.1.0-rc.3",build=653,source=os.environ["GITHUB_SHA"],
            sequence=int(os.environ["GITHUB_RUN_ID"]),issued=now,expires=min(1799193600,now+6*86400),
            production=False,sha256=artifacts)
Path("MB-Early-RC3.json").write_text(json.dumps(record,indent=2,sort_keys=True)+"\n")
PY
 sign --armor --detach-sign MB-Early-RC3.json
 sha256sum -- * > "$stage/sha256"
 mv "$stage/sha256" SHA256SUMS-RC3
 sign --armor --detach-sign SHA256SUMS-RC3
 gpgv --keyring "$out/MB-Early.gpg" MB-Early-RC3.json.asc MB-Early-RC3.json
 sha256sum --strict -c SHA256SUMS-RC3
)
