#!/usr/bin/env bash
# Export the mailbox configured for this effective non-root account.
# No userdb guessing, remote command construction, overwrite or live-spool tar.
set -euo pipefail
umask 077
config="" mailbox="" output=""
while (( $# )); do
    (( $# >= 2 )) || exit 2
    case "$1" in
      --config) [[ -z "$config" ]] || exit 2; config="$2";;
      --mailbox) [[ -z "$mailbox" ]] || exit 2; mailbox="$2";;
      --output) [[ -z "$output" ]] || exit 2; output="$2";;
      *) echo "Unknown option" >&2; exit 2;;
    esac
    shift 2
done
[[ "$(id -u)" != 0 && "$config" = /* && -f "$config" && "$output" = /* && "$output" = *.tar ]] || { echo "Use a dedicated non-root mailbox owner, absolute Dovecot config and new .tar path" >&2; exit 1; }
[[ "$mailbox" =~ ^[a-zA-Z0-9][a-zA-Z0-9._@+-]{0,127}$ ]] || exit 1
parent="$(dirname -- "$output")"
[[ "$(realpath -e -- "$parent")" == "$parent" && "$(stat -c %u -- "$parent")" == "$(id -u)" && "$(stat -c %a -- "$parent")" == 700 ]] || { echo "Output parent must be an owner-private canonical directory (0700)" >&2; exit 1; }
[[ ! -e "$output" && ! -L "$output" && ! -e "$output.receipt.json" && ! -L "$output.receipt.json" ]] || { echo "Refusing overwrite" >&2; exit 1; }
stage="$(mktemp -d -- "$parent/.mb-mail-export.XXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
doveadm -c "$config" backup "maildir:$stage/export"
[[ -d "$stage/export" && ! -L "$stage/export" ]] || exit 1
[[ -z "$(find "$stage/export" ! -type d ! -type f -print -quit)" ]] || { echo "Unsupported link or special file in dsync export" >&2; exit 1; }
tar -C "$stage" -cf "$stage/export.tar" export
python3 - "$stage" "$mailbox" <<'PY'
import hashlib
import json
import os
import sys
from pathlib import Path
p=Path(sys.argv[1])
h=hashlib.sha256()
with (p/"export.tar").open("rb") as f:
    for block in iter(lambda: f.read(1024*1024), b""):
        h.update(block)
    os.fsync(f.fileno())
with (p/"receipt.json").open("x") as f:
    json.dump({"schema":1,"engine":"dovecot","mailbox":sys.argv[2],"bytes":(p/"export.tar").stat().st_size,"sha256":h.hexdigest()},f)
    f.flush()
    os.fsync(f.fileno())
PY
# Same-filesystem create-only publication; receipt last. If interrupted after
# first link, no receipt means incomplete, and operator must resolve it.
ln -T -- "$stage/export.tar" "$output"
ln -T -- "$stage/receipt.json" "$output.receipt.json"
printf 'Native Dovecot export completed; protect plaintext and transmit receipt independently.\n'
