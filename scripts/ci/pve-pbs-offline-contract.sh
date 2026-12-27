#!/usr/bin/env bash
# Real Linux CLI and signed packages with disposable, local-only inputs.
# No admin helper, PVE/PBS host, credential or guest command is used here.
set -Eeuo pipefail
umask 077
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
CLI="$(realpath "${1:-rust/target/debug}/multi-backup-native")"
MB_TASK_HOST="$(realpath "${1:-rust/target/debug}/multi-backup-plugin-host")"
modules="${2:-rust/target/release}"
source scripts/ci/signed-task-fixture.sh
for id in proxmox pbs; do
    mkdir -m 700 "$work/$id"
    grants='["b-in","b-out","r-in","r-out","r-out-guest"]'
    if [[ $id == proxmox ]]; then
        grants='["b-in","b-out","r-in","r-out","r-out-guest","b-in-vzdump"]'
    fi
    mb_sign_fixture "$id" "$modules/libmulti_backup_plugin_$id.so" "$work/$id" \
        '["b-in","b-out","r-in","r-out"]' "$grants"
done
age-keygen -o "$work/identity" >/dev/null 2>&1
python3 tests/test_pve_pbs_field.py --offline-cli "$work" "$CLI" "$MB_TASK_HOST"
