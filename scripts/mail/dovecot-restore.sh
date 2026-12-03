#!/usr/bin/env bash
# Restore a verified native Dovecot dsync export into a newly reserved Maildir.
set -euo pipefail
umask 077
config="" mailbox="" archive="" sha="" bytes="" destination="" confirm=""
while (( $# )); do
 (( $# >= 2 )) || exit 2
 case "$1" in
  --config) [[ -z "$config" ]] || exit 2; config="$2";;
  --mailbox) [[ -z "$mailbox" ]] || exit 2; mailbox="$2";;
  --archive) [[ -z "$archive" ]] || exit 2; archive="$2";;
  --sha256) [[ -z "$sha" ]] || exit 2; sha="$2";;
  --bytes) [[ -z "$bytes" ]] || exit 2; bytes="$2";;
  --destination) [[ -z "$destination" ]] || exit 2; destination="$2";;
  --confirm) [[ -z "$confirm" ]] || exit 2; confirm="$2";;
  *) exit 2;;
 esac
 shift 2
done
[[ "$(id -u)" != 0 && "$config" = /* && -f "$config" && "$archive" = /* && "$destination" = /* && "$destination" != / ]] || exit 1
[[ "$mailbox" =~ ^[a-zA-Z0-9][a-zA-Z0-9._@+-]{0,127}$ && "$sha" =~ ^[a-fA-F0-9]{64}$ && "$bytes" =~ ^[1-9][0-9]{0,7}$ ]] || exit 1
(( bytes <= 8388608 )) || exit 1
[[ "$confirm" == "NEW-MAILDIR:$mailbox:$destination" ]] || exit 1
parent="$(dirname -- "$destination")"
[[ "$(realpath -e -- "$parent")" == "$parent" && "$(stat -c %u -- "$parent")" == "$(id -u)" && "$(stat -c %a -- "$parent")" == 700 ]] || { echo 'Recovery parent must be canonical owner-private 0700' >&2; exit 1; }
[[ ! -e "$destination" && ! -L "$destination" ]] || exit 1
stage="$(mktemp -d -- "$parent/.mb-mail-import.XXXXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
# Read and authenticate the exact bounded archive once; reject path traversal,
# duplicate members, symlinks, special files, and archives not rooted in export.
python3 - "$archive" "$sha" "$bytes" "$stage" <<'PY'
import os,stat,sys,hashlib,tarfile,io
from pathlib import Path,PurePosixPath
archive,sha,n,stage=sys.argv[1:]; n=int(n)
fd=os.open(archive,os.O_RDONLY|os.O_NOFOLLOW)
with os.fdopen(fd,"rb") as f:
 s=os.fstat(f.fileno())
 if not stat.S_ISREG(s.st_mode) or s.st_uid!=os.geteuid() or s.st_mode&0o077 or s.st_size!=n:
  raise SystemExit("Unsafe mail export file")
 raw=f.read(n+1)
if len(raw)!=n or hashlib.sha256(raw).hexdigest()!=sha.lower():raise SystemExit("Mail export digest mismatch")
root=Path(stage);seen=set();total=0
with tarfile.open(fileobj=io.BytesIO(raw),mode="r:") as t:
 for m in t:
  name=m.name.rstrip("/")
  p=PurePosixPath(name)
  if not p.parts or p.parts[0]!="export" or p.is_absolute() or any(x in (".","..") for x in name.split("/")) or name in seen:
   raise SystemExit("Unsafe mail archive path")
  seen.add(name)
  if len(seen)>100000: raise SystemExit("Too many archive members")
  dest=root.joinpath(*p.parts)
  if m.isdir(): dest.mkdir(parents=True,exist_ok=True,mode=0o700)
  elif m.isfile():
   total+=m.size
   if total>n:raise SystemExit("Archive expands beyond bound")
   dest.parent.mkdir(parents=True,exist_ok=True,mode=0o700)
   with t.extractfile(m) as inp,dest.open("xb") as out:
    while True:
     b=inp.read(65536)
     if not b:break
     out.write(b)
  else:raise SystemExit("Unsupported archive member")
if not (root/"export").is_dir():raise SystemExit("Missing native export")
PY
# mkdir is the create-only publication reservation. On import failure do not
# delete the target; an operator must inspect the incomplete Maildir.
mkdir -m 0700 -- "$destination"
doveadm -c "$config" -o "mail_location=maildir:$stage/export" backup "maildir:$destination"
printf 'Native Dovecot Maildir recovery complete; verify mailbox metadata and messages before activation.\n'
