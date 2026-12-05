#!/usr/bin/env bash
# Disposable artifact handoff acceptance; no live provider certification.
set -Eeuo pipefail
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
KIND="${1:?provider}"
case "$KIND" in opensearch|cassandra|influxdb|openstack|hyperv|xen|container|registry|bitbucket|imap) ;; *) exit 2;; esac
W=$(mktemp -d)
cleanup(){
 if declare -F mb_server_stop >/dev/null;then mb_server_stop;fi
 if mountpoint -q "$W/ram";then sudo umount "$W/ram";fi
 rm -rf "$W"
}
trap cleanup EXIT
mkdir -m 700 "$W/ram"
sudo mount -t tmpfs -o "size=48m,noswap,nodev,nosuid,noexec,uid=$(id -u),gid=$(id -g),mode=0700" tmpfs "$W/ram"
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_ROOT="$W"; MB_TASK_ID="$KIND"; MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
source scripts/ci/signed-task-fixture.sh
source scripts/ci/signed-admin-media-fixture.sh
mb_sign_fixture "$KIND" "rust/target/release/libmulti_backup_plugin_${KIND}.so" "$W" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
EXT=$(python3 scripts/ci/bounded-artifact-fixture.py "$KIND" "$W")
CONF_PREFIX="NEW-$(printf '%s' "$KIND" | tr '[:lower:]' '[:upper:]')-ARCHIVE"
make_profile(){
 jq -n --arg source "$1" --arg ram "$W/ram" --argjson bytes "$(stat -c %s "$1")" --arg sha "$(sha256sum "$1"|cut -d' ' -f1)" '{source:$source,ram_stage:$ram,bytes:$bytes,sha256:$sha,quiesced:true}' > "$2"
}
make_profile "$W/reference.$EXT" "$W/source.json"
make_profile "$W/invalid.$EXT" "$W/invalid.json"
BYTES=$(stat -c %s "$W/reference.$EXT");SHA=$(sha256sum "$W/reference.$EXT"|cut -d' ' -f1)
backup(){
 local runner="$1" profile="$2" dest="$3" sha="$4" payload
 if [ "$KIND" = clickhouse ];then
   payload=$(jq -n --arg p "$profile" --arg r "$RECIPIENT" --arg d "$dest" --argjson b "$BYTES" --arg s "$sha" '{profile:$p,recipient:$r,destination:$d,bytes:$b,sha256:$s}')
 else
   payload=$(jq -n --arg p "$profile" --arg r "$RECIPIENT" --arg d "$dest" '{profile:$p,recipient:$r,destination:$d}')
 fi
 "$runner" b-in "$payload"
}
if backup mb_task "$W/invalid.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL invalid input';exit 1;fi
test ! -e "$W/forbidden.age"
jq '.quiesced=false' "$W/source.json" > "$W/not-quiesced.json"
if backup mb_task "$W/not-quiesced.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL unquiesced profile';exit 1;fi
if [ "$KIND" = clickhouse ];then
 if backup mb_task "$W/source.json" "$W/forbidden.age" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
else
 jq '.sha256="0000000000000000000000000000000000000000000000000000000000000000"' "$W/source.json" > "$W/wrong-digest.json"
 if backup mb_task "$W/wrong-digest.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong digest';exit 1;fi
fi
test ! -e "$W/forbidden.age"
backup mb_task "$W/source.json" "$W/native.age" "$SHA" > "$W/bin.json"
age -d -i "$W/key" "$W/native.age" | cmp "$W/reference.$EXT" -
target(){
 jq -n --arg ram "$W/ram" --arg d "$1" '{ram_stage:$ram,destination:$d}' > "$2"
}
restore(){
 local runner="$1" profile="$2" archive="$3" key="$4" confirm="$5"
 "$runner" r-out "$(jq -n --arg p "$profile" --arg a "$archive" --arg i "$key" --argjson b "$BYTES" --arg s "$SHA" --arg c "$confirm" '{profile:$p,archive:$a,identity:$i,bytes:$b,sha256:$s,confirm:$c}')"
}
target "$W/recovered.$EXT" "$W/target.json"
CONF="$CONF_PREFIX:$W/recovered.$EXT"
if restore mb_task "$W/target.json" "$W/native.age" "$W/wrong-key" "$CONF" >/dev/null 2>&1;then echo 'FAIL wrong key';exit 1;fi
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" WRONG >/dev/null 2>&1;then echo 'FAIL wrong confirmation';exit 1;fi
restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" > "$W/rout.json"
cmp "$W/reference.$EXT" "$W/recovered.$EXT"
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
mb_server_start
backup mb_media_task "$W/source.json" "$W/admin.age" "$SHA" > "$W/admin-bin.json"
target "$W/admin-recovered.$EXT" "$W/admin-target.json"
restore mb_media_task "$W/admin-target.json" "$W/admin.age" "$W/key" "$CONF_PREFIX:$W/admin-recovered.$EXT" > "$W/admin-rout.json"
cmp "$W/reference.$EXT" "$W/admin-recovered.$EXT"
mb_server_stop
if [ "$KIND" = bitbucket ];then
 git -C "$W/git-fixture" bundle verify "$W/admin-recovered.bundle"
elif [ "$KIND" = openstack ] || [ "$KIND" = hyperv ];then
 qemu-img info --output=json "$W/admin-recovered.$EXT" | jq -e --arg ext "$EXT" '.format==$ext' >/dev/null
fi
echo "PASS $KIND bounded artifact handoff, independent bytes, negative cases and protected routes; no live service qualification"
