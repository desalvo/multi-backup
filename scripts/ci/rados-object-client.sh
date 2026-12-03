#!/usr/bin/env bash
set -Eeuo pipefail
umask 077
cd /tmp/mb-rados
CLI=./native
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
 "$CLI" plugins rados-object-backup --config source.json --object source.bin --version "$1" \
 --expected-bytes "$BYTES" --expected-sha256 "$2" --recipient "$(age-keygen -y age.key)" --destination "$PWD/source.age" --json
}
if backup "$((VERSION+1))" "$SHA" >/dev/null 2>&1;then echo 'FAIL wrong version';exit 1;fi
if backup "$VERSION" "$(printf '%064d' 0)" >/dev/null 2>&1;then echo 'FAIL wrong hash';exit 1;fi
test ! -e source.age
backup "$VERSION" "$SHA" > bin.json
age -d -i age.key source.age | cmp reference.bin -
CSHA=$(sha256sum source.age|cut -d' ' -f1);CBYTES=$(stat -c %s source.age)
FSID=$(jq -er .fsid archive.json);POOLID=$(jq -er .pool_id archive.json)
upload(){
 "$CLI" plugins rados-archive-upload --config "$1" --object archive/fixture.age --archive source.age --identity "$2" \
 --expected-bytes "$CBYTES" --expected-sha256 "$CSHA" --confirm-target "NEW-RADOS:$FSID:$POOLID:archive:archive/fixture.age" --json
}
if upload reader.json age.key >/dev/null 2>&1;then echo 'FAIL readonly CephX accepted write';exit 1;fi
if upload archive.json wrong-age.key >/dev/null 2>&1;then echo 'FAIL wrong age key';exit 1;fi
upload archive.json age.key > bout.json
AV=$(jq -er .version bout.json)
test "$(independent reader.json archive/fixture.age source.age)" = "$AV"
if upload archive.json age.key >/dev/null 2>&1;then echo 'FAIL overwrite';exit 1;fi
recover(){
 "$CLI" plugins rados-archive-recover --config reader.json --object archive/fixture.age --version "$AV" \
 --expected-bytes "$CBYTES" --expected-sha256 "$CSHA" --identity "$1" --destination "$PWD/recovered.age" --json
}
if recover wrong-age.key >/dev/null 2>&1;then echo 'FAIL wrong recovery key';exit 1;fi
test ! -e recovered.age
recover age.key > rin.json
cmp source.age recovered.age
restore(){
 "$CLI" plugins rados-object-restore --config recovery.json --object "$1" --archive recovered.age --identity age.key \
 --expected-bytes "$BYTES" --expected-sha256 "$SHA" --confirm-target "NEW-RADOS:$FSID:$POOLID:recovery:$1" --json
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
