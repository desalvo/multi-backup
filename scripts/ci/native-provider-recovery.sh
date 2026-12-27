#!/usr/bin/env bash
# Synthetic data in isolated, single-use containers. Never attach a host volume or a socket.
set -Eeuo pipefail
umask 077
[[ ${GITHUB_ACTIONS:-} = true && ${RUNNER_ENVIRONMENT:-} = github-hosted ]] || exit 2
KIND=${1:?provider}
EXT=tar
args=()
cmd=()
case "$KIND" in
 cassandra)
  image=cassandra@sha256:8b774810a1a6cf1c5974c4a719b84b3f9096d5d12e923c56e3f8031a942e8bf9
  args=(--hostname localhost -e CASSANDRA_RPC_ADDRESS=127.0.0.1 -e CASSANDRA_BROADCAST_RPC_ADDRESS=127.0.0.1 -e MAX_HEAP_SIZE=1024M -e HEAP_NEWSIZE=256M -e CASSANDRA_LISTEN_ADDRESS=127.0.0.1 -e CASSANDRA_BROADCAST_ADDRESS=127.0.0.1 -e CASSANDRA_SEEDS=127.0.0.1);;
 influxdb) image=influxdb@sha256:299ebda2c7e308dbef42e26ac9b8fd1d9b3bcb8a0aee80c6509aa0219c1d0290;;
 opensearch)
  image=opensearchproject/opensearch@sha256:e96cc6ae1500a073d973c0906f30f7cf4d9c461f32f855f9242a2da933660cdd
  args=(-e discovery.type=single-node -e DISABLE_SECURITY_PLUGIN=true -e DISABLE_INSTALL_DEMO_CONFIG=true -e 'OPENSEARCH_JAVA_OPTS=-Xms512m -Xmx512m' -e path.repo=/tmp/export -e network.host=127.0.0.1);;
 gitea)
  EXT=zip
  image=gitea/gitea@sha256:4216d612992a25ed5fe6062679ca0be0b224f93c0b6fdba03e6c8f3d623cfb4e
  args=(--entrypoint /bin/sh -e GITEA_WORK_DIR=/tmp/site)
  cmd=(-c 'sleep 3600');;
 *) exit 2;;
esac
W=$(mktemp -d)
CID=""
cleanup(){
 if test -n "$CID";then docker rm -fv "$CID" >/dev/null 2>&1 || true;fi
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
inside(){ docker exec "$CID" "$@"; }
search(){ inside curl --max-time 60 -fsS -H 'Content-Type: application/json' "http://127.0.0.1:9200/$1" "${@:2}"; }
ready(){
 case "$KIND" in
  cassandra) inside cqlsh -e 'SELECT release_version FROM system.local';;
  influxdb) inside influx -execute 'SHOW DATABASES';;
  opensearch) search '_cluster/health?wait_for_status=yellow&timeout=5s' | jq -e '.timed_out == false';;
  gitea) inside gitea --version;;
 esac
}
start(){
 CID=$(docker run --network=none --memory=3g --pids-limit=1024 -d "${args[@]}" "$image" "${cmd[@]}")
 for i in {1..75};do
  if ready >/dev/null 2>&1;then break;fi
  test "$(docker inspect -f '{{.State.Running}}' "$CID")" = true || { echo "Service exited"; if [[ $KIND == cassandra ]]; then docker logs "$CID" 2>&1 | grep -Ei 'error|exception|caused by|fatal' | tail -12 || true; fi; exit 1; }
  sleep 2
 done
 ready >/dev/null
 case "$KIND" in
  cassandra)
   inside cqlsh -e "CREATE KEYSPACE proof WITH replication = {'class':'SimpleStrategy','replication_factor':1}; CREATE TABLE proof.kv (k int PRIMARY KEY, v text);"
   inside mkdir -p /tmp/export
   inside chown cassandra /tmp/export;;
  opensearch|influxdb) inside mkdir -p /tmp/export;;
 esac
}
register(){ search _snapshot/lab -XPUT -d '{"type":"fs","settings":{"location":"/tmp/export"}}' | jq -e .acknowledged; }
proof=$(openssl rand -hex 16)
echo "Starting isolated $KIND export"
start
case "$KIND" in
 cassandra)
  inside cqlsh -e "INSERT INTO proof.kv (k,v) VALUES (1,'$proof');"
  inside nodetool snapshot -t mbtest -cf kv proof
  inside sh -ec 'cp /var/lib/cassandra/data/proof/kv-*/snapshots/mbtest/* /tmp/export/' ;;
 influxdb)
  inside influx -execute 'CREATE DATABASE proof'
  inside influx -database proof -execute "INSERT marker value=\"$proof\""
  inside influxd backup -portable -db proof /tmp/export;;
 opensearch)
  search proof -XPUT -d '{"settings":{"number_of_shards":1,"number_of_replicas":0}}' | jq -e .acknowledged
  search 'proof/_doc/1?refresh=true' -XPUT -d "{\"marker\":\"$proof\"}" | jq -e '.result=="created"'
  register
  search '_snapshot/lab/demo?wait_for_completion=true' -XPUT -d '{"indices":"proof","include_global_state":false}' | jq -e '.snapshot.state=="SUCCESS"';;
 gitea)
  inside mkdir -p /tmp/site/repos/demo /tmp/site/data /tmp/gitea
  docker exec -i "$CID" sh -c 'cat > /tmp/site/app.ini' <<'INI'
RUN_USER = git
[server]
APP_DATA_PATH = /tmp/site/data
[repository]
ROOT = /tmp/site/repos
[database]
DB_TYPE = sqlite3
PATH = /tmp/site/data/proof.db
[security]
INSTALL_LOCK = true
[log]
MODE = console
LEVEL = Error
INI
  inside gitea -c /tmp/site/app.ini migrate >/dev/null
  inside git init -q -b main /tmp/work
  inside sh -ec 'cd /tmp/work; echo "$1" > marker; git add marker; git -c user.email=lab@example.invalid -c user.name=Lab commit -qm proof' sh "$proof"
  inside git clone -q --bare /tmp/work /tmp/site/repos/demo/proof.git
  inside sh -ec 'cd /tmp; gitea -c /tmp/site/app.ini dump --tempdir /tmp/gitea --file /tmp/backup.zip' >/dev/null
  docker cp "$CID:/tmp/backup.zip" "$W/reference.zip";;
esac
if [[ $EXT == tar ]];then
 mkdir "$W/src"
 docker cp "$CID:/tmp/export/." "$W/src/"
 python3 scripts/ci/native-recovery-archive.py pack "$W/src" "$W/reference.tar"
 rm -rf "$W/src"
fi
docker rm -fv "$CID" >/dev/null
CID=""
printf 'invalid artifact' > "$W/invalid.$EXT"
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
echo "Positive $KIND signed backup and ciphertext readback"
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
test ! -e "$W/recovered.$EXT"
echo "Positive $KIND signed restore"
restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" > "$W/rout.json"
cmp "$W/reference.$EXT" "$W/recovered.$EXT"
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
# Both rejection paths must preserve all original bytes and leave no partial recovery.
cmp "$W/reference.$EXT" "$W/recovered.$EXT"
age -d -i "$W/key" "$W/native.age" | cmp "$W/reference.$EXT" -
mb_server_start
backup mb_media_task "$W/source.json" "$W/admin.age" "$SHA" > "$W/admin-bin.json"
target "$W/admin-recovered.$EXT" "$W/admin-target.json"
restore mb_media_task "$W/admin-target.json" "$W/admin.age" "$W/key" "$CONF_PREFIX:$W/admin-recovered.$EXT" > "$W/admin-rout.json"
cmp "$W/reference.$EXT" "$W/admin-recovered.$EXT"
mb_server_stop
echo "Reading restored $KIND artifact on clean storage"
if [[ $EXT == tar ]];then
 start
 # Only consume the byte-identical tar built above from regular files.
 docker exec -i "$CID" tar -xf - -C /tmp/export < "$W/admin-recovered.tar"
fi
case "$KIND" in
 cassandra)
  inside chown -R cassandra /tmp/export
  inside nodetool import proof kv /tmp/export
  inside cqlsh -e 'SELECT v FROM proof.kv WHERE k=1;' | grep -F "$proof" >/dev/null;;
 influxdb)
  inside influxd restore -portable -db proof -newdb replay /tmp/export
  inside influx -database replay -execute 'SELECT value FROM marker' | grep -F "$proof" >/dev/null;;
 opensearch)
  register
  search '_snapshot/lab/demo/_restore?wait_for_completion=true' -XPOST -d '{"indices":"proof","include_global_state":false}' | jq -e '.snapshot.shards.failed==0 and .snapshot.shards.successful==1'
  search proof/_doc/1 | jq -e --arg p "$proof" '._source.marker==$p';;
 gitea)
  python3 scripts/ci/native-recovery-archive.py git "$W/admin-recovered.zip" "$W/replay.git"
  git --git-dir="$W/replay.git" fsck --full
  test "$(git --git-dir="$W/replay.git" show HEAD:marker)" = "$proof";;
esac
test -z "$(find "$W/ram" -mindepth 1 -print -quit)"
jq -n --arg p "$KIND" --arg s "$GITHUB_SHA" --arg r "$GITHUB_RUN_ID" --arg a "$GITHUB_RUN_ATTEMPT" \
 --arg m "$(sha256sum "rust/target/release/libmulti_backup_plugin_${KIND}.so"|cut -d' ' -f1)" \
 --arg image "$image" --argjson bytes "$BYTES" --arg hash "$SHA" \
 '{schema:1,provider:$p,source:$s,run:$r,attempt:$a,image:$image,module_sha256:$m,bytes:$bytes,artifact_sha256:$hash,roles:["b-in","r-out"],native_readback:true,administrator_route:true,production:false}' > native-recovery.json
echo "PASS $KIND native export and independent readback from signed administrator recovery"
