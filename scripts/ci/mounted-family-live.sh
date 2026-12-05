#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
W=$(mktemp -d); LOOP=""
cleanup(){ for m in "$W/ro" "$W/rw";do if mountpoint -q "$m";then umount "$m";fi;done; if test -n "$LOOP";then losetup -d "$LOOP";fi;rm -rf "$W"; }
trap cleanup EXIT
mkdir -m 700 "$W/ro" "$W/rw" "$W/private"
truncate -s 64M "$W/disposable.img";LOOP=$(losetup --find --show "$W/disposable.img")
[[ "$LOOP" =~ ^/dev/loop[0-9]+$ ]]
mkfs.ext4 -F -q "$LOOP";mount -o rw,nodev,nosuid,noexec "$LOOP" "$W/rw"
printf 'signed mounted filesystem exact file fixture\n' > "$W/rw/proof.bin"
mount --bind "$W/rw" "$W/ro";mount -o remount,bind,ro "$W/ro"
age-keygen -o "$W/private/key" >/dev/null 2>&1
bash scripts/ci/mounted-family-roundtrip.sh posix "$W/ro" "$W/rw" "$W/private" "$W/private/key" "$W/ro/proof.bin"
# Real ext4 must never satisfy any other signed filesystem module.
CLI="$(realpath rust/target/debug/multi-backup-native)"
MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
source scripts/ci/signed-task-fixture.sh
for id in nfs smb cephfs glusterfs lustre sshfs beegfs orangefs gpfs daos xrootd dcache;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/private/reject-$id";mkdir -m 700 "$MB_TASK_ROOT"
 mb_sign_fixture "$id" "rust/target/release/libmulti_backup_plugin_${id//-/_}.so" "$MB_TASK_ROOT"
 jq -n --arg p "$id" --arg m "$W/ro" --arg s "$(findmnt -rn --mountpoint "$W/ro" -o SOURCE)" '{provider:$p,mount:$m,source:$s,fs_type:"ext4",snapshot_attested:true}' > "$MB_TASK_ROOT/profile.json"
 if mb_task b-in "$(jq -n --arg p "$MB_TASK_ROOT/profile.json" --arg d "$MB_TASK_ROOT/rejected.age" --arg r "$(age-keygen -y "$W/private/key")" --argjson b "$(stat -c %s "$W/ro/proof.bin")" --arg s "$(sha256sum "$W/ro/proof.bin"|cut -d' ' -f1)" '{profile:$p,filename:"proof.bin",destination:$d,recipient:$r,bytes:$b,sha256:$s}')" >/dev/null 2>&1;then echo "FAIL ext4 impersonated $id";exit 1;fi
 test ! -e "$MB_TASK_ROOT/rejected.age"
done

# Verify the new modules reject a real ext4 mount even with otherwise valid
# HPC role and mount-ID claims and a forged provider-specific FUSE subtype.
for id in daos xrootd dcache;do
 MB_TASK_ID="$id"; MB_TASK_ROOT="$W/private/reject-$id"
 fstype=fuse.daos; source_name=dfuse
 if test "$id" = xrootd;then fstype=fuse.eosxd; source_name=eos.example.invalid:/eos/data;fi
 if test "$id" = dcache;then fstype=nfs4; source_name=door.example.invalid:/pnfs/example/data;fi
 jq -n --arg p "$id" --arg m "$W/ro" --arg s "$source_name" --arg t "$fstype" --argjson mi "$(findmnt -rn --mountpoint "$W/ro" -o ID)" '{provider:$p,mount:$m,source:$s,fs_type:$t,snapshot_attested:true,access:"backup-read",expected_mount_id:$mi}' > "$MB_TASK_ROOT/profile.json"
 if mb_task b-in "$(jq -n --arg p "$MB_TASK_ROOT/profile.json" --arg d "$MB_TASK_ROOT/rejected.age" --arg r "$(age-keygen -y "$W/private/key")" --argjson b "$(stat -c %s "$W/ro/proof.bin")" --arg s "$(sha256sum "$W/ro/proof.bin"|cut -d' ' -f1)" '{profile:$p,filename:"proof.bin",destination:$d,recipient:$r,bytes:$b,sha256:$s}')" >/dev/null 2>&1;then echo "FAIL ext4 impersonated claimed HPC provider";exit 1;fi
 test ! -e "$MB_TASK_ROOT/rejected.age"
done
