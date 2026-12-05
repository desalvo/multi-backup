#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
cd /tmp/mb-rados
CLI=./native
source ./signed-task-fixture.sh
MB_TASK_ROOT="$PWD"; MB_TASK_ID=rados; MB_TASK_HOST="$PWD/plugin-host"
mb_sign_fixture rados "$PWD/plugin-rados.so" "$PWD"
age-keygen -o age.key >/dev/null 2>&1
age-keygen -o wrong-age.key >/dev/null 2>&1
# Independent official library readback, not the embedded Rust helper.
independent(){
 /usr/bin/python3 -I - "$@" <<'PY'
import rados,sys,json,hashlib
cfg=json.load(open(sys.argv[1]));obj=sys.argv[2];expected=open(sys.argv[3],"rb").read()
opts={"mon_host":",".join(cfg["monitors"]),"key":open(cfg["key_file"]).read().strip(),
    "auth_client_required":"cephx","ms_client_mode":"secure","ms_mon_client_mode":"secure"}
with rados.Rados(rados_id=cfg["client"][7:],conffile=None,conf=opts) as cluster:
 assert cluster.get_fsid()==cfg["fsid"] and cluster.pool_lookup(cfg["pool"])==cfg["pool_id"]
 with cluster.open_ioctx(cfg["pool"]) as io:
  io.set_namespace(cfg["namespace"])
  actual=io.read(obj,len(expected)+1)
  assert actual==expected
  print(io.get_last_version())
PY
}
VERSION=$(independent source.json source.bin reference.bin)
SHA=$(sha256sum reference.bin | cut -d' ' -f1);BYTES=$(stat -c %s reference.bin)
backup(){
 mb_task b-in "$(jq -n --arg profile "$PWD/source.json" --argjson version "$1" --argjson bytes "$BYTES" --arg sha "$2" --arg recipient "$(age-keygen -y age.key)" --arg destination "$PWD/source.age" '{profile:$profile,object:"source.bin",version:$version,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')"
}
if backup "$((VERSION+1))" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong version';exit 1;fi
if backup "$VERSION" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong hash';exit 1;fi
test ! -e source.age
backup "$VERSION" "$SHA" > bin.json
age -d -i age.key source.age | cmp reference.bin -
CSHA=$(sha256sum source.age|cut -d' ' -f1);CBYTES=$(stat -c %s source.age)
FSID=$(jq -er .fsid archive.json);POOLID=$(jq -er .pool_id archive.json)
upload(){
 mb_task b-out "$(jq -n --arg profile "$PWD/$1" --arg archive "$PWD/source.age" --arg identity "$PWD/$2" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg confirm "NEW-RADOS:$FSID:$POOLID:archive:archive/fixture.age" '{profile:$profile,object:"archive/fixture.age",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
if upload reader.json age.key >/dev/null 2>&1;then echo 'FAIL readonly CephX accepted write';exit 1;fi
if upload archive.json wrong-age.key >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
upload archive.json age.key > bout.json
AV=$(jq -er .version bout.json)
test "$(independent reader.json archive/fixture.age source.age)" = "$AV"
if upload archive.json age.key >/dev/null 2>&1;then echo 'FAIL overwrite';exit 1;fi
recover(){
 mb_task r-in "$(jq -n --arg profile "$PWD/reader.json" --argjson version "$AV" --argjson bytes "$CBYTES" --arg sha "$CSHA" --arg identity "$PWD/$1" --arg destination "$PWD/recovered.age" '{profile:$profile,object:"archive/fixture.age",version:$version,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')"
}
if recover wrong-age.key >/dev/null 2>&1;then echo 'FAIL wrong recovery key';exit 1;fi
test ! -e recovered.age
recover age.key > rin.json
cmp source.age recovered.age
restore(){
 mb_task r-out "$(jq -n --arg profile "$PWD/recovery.json" --arg object "$1" --arg archive "$PWD/recovered.age" --arg identity "$PWD/age.key" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "NEW-RADOS:$FSID:$POOLID:recovery:$1" '{profile:$profile,object:$object,archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')"
}
restore restored/data.bin > rout.json
test "$(independent recovery.json restored/data.bin reference.bin)" = "$(jq -er .version rout.json)"
if restore restored/data.bin >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
set +e
restore restored/race.bin > race1.json 2>/dev/null & A=$!
restore restored/race.bin > race2.json 2>/dev/null & B=$!
wait "$A";RA=$?;wait "$B";RB=$?
set -e
test "$(( (RA == 0) + (RB == 0) ))" = 1
independent recovery.json restored/race.bin reference.bin >/dev/null
echo 'PASS native RADOS four roles: exact object version, non-admin scoped CephX, atomic exclusive race and independent content'

# Exact fresh admin-route round trip in the same attested three-node lab.
source scripts/ci/signed-admin-media-fixture.sh
trap mb_server_stop EXIT
mb_server_start
mb_media_task b-in "$(jq -n --arg profile "$PWD/source.json" --argjson version "$VERSION" --argjson bytes "$BYTES" --arg sha "$SHA" --arg recipient "$(age-keygen -y age.key)" --arg destination "$PWD/admin-source.age" '{profile:$profile,object:"source.bin",version:$version,bytes:$bytes,sha256:$sha,recipient:$recipient,destination:$destination}')" > admin-bin.json
age -d -i age.key admin-source.age | cmp reference.bin -
ABYTES=$(stat -c %s admin-source.age);ASHA=$(sha256sum admin-source.age|cut -d' ' -f1)
mb_media_task b-out "$(jq -n --arg profile "$PWD/archive.json" --arg archive "$PWD/admin-source.age" --arg identity "$PWD/age.key" --argjson bytes "$ABYTES" --arg sha "$ASHA" --arg confirm "NEW-RADOS:$FSID:$POOLID:archive:archive/admin.age" '{profile:$profile,object:"archive/admin.age",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')" > admin-bout.json
AV2=$(jq -er .version admin-bout.json)
test "$(independent reader.json archive/admin.age admin-source.age)" = "$AV2"
mb_media_task r-in "$(jq -n --arg profile "$PWD/reader.json" --argjson version "$AV2" --argjson bytes "$ABYTES" --arg sha "$ASHA" --arg identity "$PWD/age.key" --arg destination "$PWD/admin-recovered.age" '{profile:$profile,object:"archive/admin.age",version:$version,bytes:$bytes,sha256:$sha,identity:$identity,destination:$destination}')" > admin-rin.json
cmp admin-source.age admin-recovered.age
mb_media_task r-out "$(jq -n --arg profile "$PWD/recovery.json" --arg archive "$PWD/admin-recovered.age" --arg identity "$PWD/age.key" --argjson bytes "$BYTES" --arg sha "$SHA" --arg confirm "NEW-RADOS:$FSID:$POOLID:recovery:restored/admin.bin" '{profile:$profile,object:"restored/admin.bin",archive:$archive,identity:$identity,bytes:$bytes,sha256:$sha,confirm:$confirm}')" > admin-rout.json
test "$(independent recovery.json restored/admin.bin reference.bin)" = "$(jq -er .version admin-rout.json)"
mb_server_stop
echo 'PASS native RADOS and protected admin route with independent librados content/version verification'
