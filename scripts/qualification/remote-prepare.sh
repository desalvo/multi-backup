#!/usr/bin/env bash
# Stage helpers as an unprivileged user. The runner exposes them only inside
# its disposable, disconnected /usr/bin overlay, never in the host PATH.
set -Eeuo pipefail
umask 077
[[ $# == 1 && $EUID != 0 && $1 =~ ^/[A-Za-z0-9._/-]+$ ]]
root=$1
[[ $(realpath -e -- "$root") == "$root" && $(stat -c '%u:%a' -- "$root") == "$EUID:700" ]]
[[ -x /usr/lib/git-core/git && -x /usr/bin/git-lfs ]]
mkdir -p -- "$root/bin"
[[ ! -L "$root/bin" && $(stat -c '%u:%a' -- "$root/bin") == "$EUID:700" ]]
lab=$root/mb-gh-lab.offline
mkdir -- "$lab"
cp -- "$(dirname "$0")/../ci/github-recovery-fixture.py" "$lab/fixture.py"
set -C
for helper in git gh; do
    printf '#!/bin/sh\nexec /usr/bin/python3 -I "%s/fixture.py" "%s" "$@"\n' \
        "$lab" "$helper" > "$root/bin/$helper"
    chmod 0700 "$root/bin/$helper"
done
