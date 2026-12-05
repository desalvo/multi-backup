#!/usr/bin/env bash
# Real signed Git bundle handoff through the new scheduler, no fallback.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
W=$(mktemp -d)
cleanup(){ if mountpoint -q "$W/ram";then sudo umount "$W/ram";fi;rm -rf "$W"; }
trap cleanup EXIT
mkdir -m 700 "$W/ram"
sudo mount -t tmpfs -o "size=48m,noswap,nodev,nosuid,noexec,uid=$(id -u),gid=$(id -g),mode=0700" tmpfs "$W/ram"
CLI=$(realpath rust/target/debug/multi-backup-native)
SCHED=$(realpath rust/target/debug/multi-backup-signed-scheduler)
MB_TASK_ROOT="$W"; MB_TASK_ID=bitbucket; MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
source scripts/ci/signed-task-fixture.sh
mb_sign_fixture bitbucket rust/target/release/libmulti_backup_plugin_bitbucket.so "$W" '["b-in","r-out"]'
digest=$(jq -er .approved.bitbucket.sha256 "$W/policy.json")
age-keygen -o "$W/key" >/dev/null 2>&1
recipient=$(age-keygen -y "$W/key")
EXT=$(python3 scripts/ci/bounded-artifact-fixture.py bitbucket "$W")
test "$EXT" = bundle
bytes=$(stat -c %s "$W/reference.bundle"); sha=$(sha256sum "$W/reference.bundle"|cut -d' ' -f1)
jq -n --arg p "$W/reference.bundle" --arg ram "$W/ram" --argjson n "$bytes" --arg s "$sha" '{source:$p,ram_stage:$ram,bytes:$n,sha256:$s,quiesced:true}' > "$W/source.json"
jq -n --arg p "$W/source.json" --arg r "$recipient" --arg d "$W/archive.age" '{profile:$p,recipient:$r,destination:$d}' > "$W/backup.json"
jq -n --arg ram "$W/ram" --arg d "$W/restored.bundle" '{ram_stage:$ram,destination:$d}' > "$W/target.json"
jq -n --arg p "$W/target.json" --arg a "$W/archive.age" --arg i "$W/key" --argjson n "$bytes" --arg s "$sha" --arg c "NEW-BITBUCKET-ARCHIVE:$W/restored.bundle" '{profile:$p,archive:$a,identity:$i,bytes:$n,sha256:$s,confirm:$c}' > "$W/restore.json"
make_task(){
 jq -n --arg id "$1" --arg role "$2" --arg m "$digest" --arg p "$3" --arg h "$(sha256sum "$3"|cut -d' ' -f1)" '{id:$id,enabled:true,interval_seconds:60,plugin:"bitbucket",role:$role,module_sha256:$m,request:$p,request_sha256:$h,timeout_seconds:120}'
}
make_task backup b-in "$W/backup.json" > "$W/b-task"
make_task restore r-out "$W/restore.json" | jq '.depends_on=["backup"]' > "$W/r-task"
jq -s '{schema:1,tasks:.}' "$W/b-task" "$W/r-task" > "$W/schedule.json"
run(){ "$SCHED" "$W/schedule.json" "$W/state.json" "$W/modules" "$W/policy.json" "$MB_TASK_HOST"; }
run > "$W/first.json"
jq -e 'length==2 and all(.[];.status=="completed" and .attempt==1)' "$W/first.json"
age -d -i "$W/key" "$W/archive.age" | cmp "$W/reference.bundle" -
cmp "$W/reference.bundle" "$W/restored.bundle"
git -c protocol.file.allow=always clone --no-local "$W/restored.bundle" "$W/restored-git"
git -C "$W/restored-git" fsck --full --strict
cmp "$W/git-fixture/proof" "$W/restored-git/proof"
run > "$W/second.json"
jq -e 'length==2 and all(.[];.status=="one_shot_complete" and .attempt==1)' "$W/second.json"
# New explicitly approved schedule ID but revoked package: never fallback.
jq '.destination += ".new.age"' "$W/backup.json" > "$W/revoked-request.json"
make_task revoked b-in "$W/revoked-request.json" > "$W/revoked-task"
jq -s '{schema:1,tasks:.}' "$W/revoked-task" > "$W/schedule.json"
jq --arg d "$digest" '.revoked_digests=[$d]' "$W/policy.json" > "$W/revoked-policy"
mv "$W/revoked-policy" "$W/policy.json"
if run > "$W/revoked-result.json";then echo 'FAIL revoked package';exit 1;fi
jq -e '.[0].status=="blocked_reconciliation" and .[0].attempt==1' "$W/revoked-result.json"
test ! -e "$W/archive.age.new.age"
if run > "$W/retry.json";then echo 'FAIL uncertain task retried';exit 1;fi
cmp "$W/revoked-result.json" "$W/retry.json"
# A dependent restore must never execute after a revoked upstream.
jq '.id="dependent" | .depends_on=["revoked"]' "$W/r-task" > "$W/dependent-task"
jq -s '{schema:1,tasks:.}' "$W/revoked-task" "$W/dependent-task" > "$W/schedule.json"
if run > "$W/blocked-chain.json";then echo 'FAIL blocked chain accepted';exit 1;fi
jq -e '.[0].status=="blocked_reconciliation" and .[1].status=="blocked_dependency" and .[1].attempt==0' "$W/blocked-chain.json"
echo 'PASS genuine signed-only scheduler B-In/R-Out, native Git import, one-shot, revoked digest and durable no-retry'
echo 'PASS signed scheduler dependency ordering and blocked downstream after revoked upstream'

# Terminal manual abandonment preserves uncertainty and blocked downstream.
"$SCHED" --inspect "$W/state.json" > "$W/journal.json"
REV=$(jq -er '.[]|select(.id=="revoked" and .status=="blocked_reconciliation")|.revision' "$W/journal.json")
EVIDENCE=$(sha256sum "$W/revoked-result.json"|cut -d' ' -f1)
if "$SCHED" --abandon "$W/state.json" revoked "$REV" 1 "$EVIDENCE" WRONG;then echo 'FAIL invalid abandonment';exit 1;fi
"$SCHED" --abandon "$W/state.json" revoked "$REV" 1 "$EVIDENCE" "ABANDON:revoked:$REV:1" | jq -e --arg e "$EVIDENCE" '.status=="abandoned_terminal" and .evidence_sha256==$e'
if run > "$W/abandoned-chain.json";then echo 'FAIL abandoned chain success';exit 1;fi
jq -e '.[0].status=="abandoned_terminal" and .[1].status=="blocked_dependency" and .[1].attempt==0' "$W/abandoned-chain.json"
if "$SCHED" --abandon "$W/state.json" revoked "$REV" 1 "$EVIDENCE" "ABANDON:revoked:$REV:1";then echo 'FAIL repeat abandonment';exit 1;fi
test ! -e "$W/archive.age.new.age"
echo 'PASS signed scheduler terminal operator acknowledgement, no retry and no dependent execution'
