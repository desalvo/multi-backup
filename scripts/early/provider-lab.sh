#!/usr/bin/env bash
# Positive checks with the exact staged native modules, never production grants.
set -Eeuo pipefail
umask 077
[[ $RUNNER_ENVIRONMENT == github-hosted && $GITHUB_ACTIONS == true && $EUID -ne 0 ]]
stage=$(realpath "$1")
proof="$stage/role-success"
test -s "$proof"
mkdir -p rust/target/release
for id in ad cmis gitlab gworkspace m365 mssql xen github ovirt seafile sia; do
 lib="rust/target/release/libmulti_backup_plugin_$id.so"
 [[ ! -e $lib && ! -L $lib ]]
 cp "$stage/modules/x86_64/$id.so" "$lib"
 cmp "$stage/modules/x86_64/$id.so" "$lib"
 case "$id" in
  github)
    bash scripts/ci/github-recovery-isolated.sh
    echo "$id r-out isolated-git" >> "$proof"
    continue;;
  ovirt)
    bash scripts/ci/ovirt-https-imageio-r213.sh
    sudo rm -f /usr/local/share/ca-certificates/multi-backup-ovirt-r213-test.crt
    sudo update-ca-certificates --fresh >/dev/null
    echo "$id b-in loopback-https" >> "$proof"
    continue;;
  seafile|sia)
    bash scripts/early/https-lab.sh "$id"
    for role in b-in b-out r-in r-out; do echo "$id $role loopback-https" >> "$proof"; done
    continue;;
  gitlab) bash scripts/ci/native-archive-expansion-live.sh gitlab;;
  xen) bash scripts/ci/bounded-artifact-live.sh xen;;
  *) bash scripts/ci/service-artifact-live.sh "$id";;
 esac
 printf '%s b-in archive\n%s r-out archive\n' "$id" "$id" >> "$proof"
done
python3 -I - "$stage" <<'PY'
import json, os, sys
from pathlib import Path
stage = Path(sys.argv[1])
rows = json.loads((stage / "assets/RC3-roles.json").read_bytes())["results"]
expected = {(p, "r-out"): "offline-media" for p in ("ovirt", "pbs", "proxmox", "fc")}
expected.update({(p, r): "archive" for p in "ad cmis gitlab gworkspace m365 mssql xen".split() for r in ("b-in","r-out")})
expected.update({(p, r): "loopback-https" for p in ("seafile","sia") for r in ("b-in","b-out","r-in","r-out")})
expected["github", "r-out"] = "isolated-git"
expected["ovirt", "b-in"] = "loopback-https"
actual = (stage / "role-success").read_text().splitlines()
if sorted(actual) != sorted(" ".join([p,r,m]) for (p,r),m in expected.items()) or len(actual) != 28:
    raise ValueError("Incomplete, ambiguous or unknown operations")
modules = {(row["provider"], row["role"]): row["module"] for row in rows}
with (stage / "assets/RC3-operations.txt").open("x") as f:
    for (p,r),mode in sorted(expected.items()):
        print(os.environ["GITHUB_SHA"], p, r, mode, modules[p,r], file=f)
PY
