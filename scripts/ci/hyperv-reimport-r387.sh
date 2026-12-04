#!/usr/bin/env bash
# Native tool export/import acceptance for bounded signed artifact handoff.
# Disposable hosted runner only; no remote provider/service qualification.
set -Eeuo pipefail
STAGE=initialization
trap 'rc=$?; printf "Hyper-V lab failure: stage=%s line=%s exit=%s\n" "$STAGE" "$LINENO" "$rc" >&2; exit "$rc"' ERR
umask 077
test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted
KIND="${1:?provider}"
[[ "$KIND" = hyperv ]] || exit 2
case "$KIND" in openstack|hyperv|container|registry|bitbucket) ;; *) exit 2;; esac
W=$(mktemp -d)
TAG="mb-handoff-fixture:$(basename "$W" | tr '[:upper:]' '[:lower:]')"
RESTORED="mb-handoff-restored:$(basename "$W" | tr '[:upper:]' '[:lower:]')"
CID=""
cleanup(){
 if test -n "$CID";then docker rm "$CID" >/dev/null 2>&1 || true;fi
 if [ "$KIND" = container ] || [ "$KIND" = registry ];then docker image rm "$TAG" "$RESTORED" >/dev/null 2>&1 || true;fi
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
STAGE=signed_fixture
mb_sign_fixture "$KIND" "rust/target/release/libmulti_backup_plugin_${KIND}.so" "$W" '["b-in","r-out"]'
age-keygen -o "$W/key" >/dev/null 2>&1
age-keygen -o "$W/wrong-key" >/dev/null 2>&1
RECIPIENT=$(age-keygen -y "$W/key")
# Produce a genuine small native artifact; no external image, registry,
# cloud account or service credentials are involved.
STAGE=native_export
case "$KIND" in
 container|registry)
  EXT=tar
  mkdir "$W/rootfs"
  printf 'multi-backup native image roundtrip\n' > "$W/rootfs/proof"
  tar -C "$W/rootfs" -cf "$W/rootfs.tar" proof
  docker import --change 'CMD ["/proof"]' "$W/rootfs.tar" "$TAG" >/dev/null
  docker image inspect --format '{{json .RootFS.Layers}}' "$TAG" > "$W/layers.json"
  if [ "$KIND" = container ];then
   docker image save -o "$W/reference.tar" "$TAG"
   # Remove original tag and image so the later load cannot silently
   # succeed by inspecting the original object.
   docker image rm "$TAG" >/dev/null
  else
   skopeo copy "docker-daemon:$TAG" "oci:$W/layout:proof"
   # OCI archive from real tool-produced layout; omit the root dot entry,
   # preserve exact blob content. No links or special files allowed.
   python3 - "$W" <<'PY'
import pathlib,sys,tarfile
r=pathlib.Path(sys.argv[1]); layout=r/"layout"
with tarfile.open(r/"reference.tar","w") as archive:
    for p in sorted(layout.rglob("*")):
        if p.is_symlink() or not (p.is_dir() or p.is_file()):
            raise ValueError("unexpected OCI layout entry")
        if p.is_file():
            archive.add(p,arcname=p.relative_to(layout).as_posix(),recursive=False)
PY
   docker image rm "$TAG" >/dev/null
  fi
  printf 'not a native image archive\n' > "$W/invalid.tar"
  ;;
 openstack|hyperv)
  EXT=qcow2; test "$KIND" != hyperv || EXT=vhdx
  python3 - "$W/source.raw" <<'PY'
import sys
with open(sys.argv[1],"wb") as f:
    f.write(bytes(range(256))*256)
PY
  if [ "$EXT" = vhdx ];then
   qemu-img convert -f raw -O vhdx -o block_size=1048576 "$W/source.raw" "$W/reference.$EXT"
  else
   qemu-img convert -f raw -O qcow2 "$W/source.raw" "$W/reference.$EXT"
  fi
  printf 'not a native disk image\n' > "$W/invalid.$EXT"
  ;;
 bitbucket)
  EXT=$(python3 scripts/ci/bounded-artifact-fixture.py "$KIND" "$W")
  git -C "$W/git-fixture" rev-parse HEAD > "$W/commit"
  cp "$W/git-fixture/proof" "$W/git-proof"
  rm -rf "$W/git-fixture"
  ;;
esac
chmod 600 "$W/reference.$EXT" "$W/invalid.$EXT"
STAGE=bounded_native_validation
printf "Native artifact bytes: %s\n" "$(stat -c %s "$W/reference.$EXT")"
qemu-img info --output=json "$W/reference.$EXT" | jq -e --arg ext "$EXT" '.format==$ext' >/dev/null
test "$(stat -c %s "$W/reference.$EXT")" -gt 8388608
test "$(stat -c %s "$W/reference.$EXT")" -le 16777216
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
STAGE=oversize_negative
jq '.bytes=16777217' "$W/source.json" > "$W/oversize.json"
if backup mb_task "$W/oversize.json" "$W/forbidden.age" "$SHA" >/dev/null 2>&1;then echo "FAIL oversized VHDX";exit 1;fi
test ! -e "$W/forbidden.age"
STAGE=signed_cli_backup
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
STAGE=signed_cli_restore
restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" > "$W/rout.json"
cmp "$W/reference.$EXT" "$W/recovered.$EXT"
if restore mb_task "$W/target.json" "$W/native.age" "$W/key" "$CONF" >/dev/null 2>&1;then echo 'FAIL duplicate restore';exit 1;fi
STAGE=signed_admin_roundtrip
mb_server_start
backup mb_media_task "$W/source.json" "$W/admin.age" "$SHA" > "$W/admin-bin.json"
target "$W/admin-recovered.$EXT" "$W/admin-target.json"
restore mb_media_task "$W/admin-target.json" "$W/admin.age" "$W/key" "$CONF_PREFIX:$W/admin-recovered.$EXT" > "$W/admin-rout.json"
cmp "$W/reference.$EXT" "$W/admin-recovered.$EXT"
mb_server_stop
STAGE=independent_native_reimport
# Import the *recovered* artifact using independent native tooling; the
# original source is not available as an alternative image or Git repo.
case "$KIND" in
 container|registry)
  if [ "$KIND" = container ];then
   docker image load -i "$W/admin-recovered.tar"
   docker image tag "$TAG" "$RESTORED"
  else
   # Extract only the exact regular files into a new private layout,
   # ignoring archive ownership (Skopeo oci-archive attempts chown).
   python3 - "$W" <<'PY'
import pathlib,sys,tarfile
r=pathlib.Path(sys.argv[1]); dest=r/"recovered-layout"
dest.mkdir(mode=0o700)
with tarfile.open(r/"admin-recovered.tar","r:") as archive:
    seen=set()
    for m in archive:
        n=pathlib.PurePosixPath(m.name)
        if not m.isfile() or n.is_absolute() or ".." in n.parts or m.name in seen:
            raise ValueError("unexpected OCI archive entry")
        if m.name not in ("oci-layout","index.json") and not (len(n.parts)==3 and n.parts[:2]==("blobs","sha256") and len(n.name)==64 and all(c in "0123456789abcdef" for c in n.name)):
            raise ValueError("unexpected OCI layout path")
        seen.add(m.name)
        p=dest/n; p.parent.mkdir(parents=True,exist_ok=True)
        with p.open("xb") as out:
            out.write(archive.extractfile(m).read(8388609))
        if p.stat().st_size!=m.size: raise ValueError("OCI size mismatch")
PY
   skopeo copy "oci:$W/recovered-layout:proof" "docker-daemon:$RESTORED"
  fi
  docker image inspect --format '{{json .RootFS.Layers}}' "$RESTORED" > "$W/recovered-layers.json"
  cmp "$W/layers.json" "$W/recovered-layers.json"
  CID=$(docker create "$RESTORED" /proof)
  docker export "$CID" -o "$W/recovered-rootfs.tar"
  tar -xOf "$W/recovered-rootfs.tar" proof | cmp "$W/rootfs/proof" -
  ;;
 bitbucket)
  git -c protocol.file.allow=always clone --no-local "$W/admin-recovered.bundle" "$W/restored-repo"
  git -C "$W/restored-repo" rev-parse HEAD | cmp "$W/commit" -
  cmp "$W/git-proof" "$W/restored-repo/proof"
  git -C "$W/restored-repo" fsck --full --strict
  ;;
 openstack|hyperv)
  qemu-img info --output=json "$W/admin-recovered.$EXT" | jq -e --arg ext "$EXT" '.format==$ext' >/dev/null
  qemu-img convert -f "$EXT" -O raw "$W/admin-recovered.$EXT" "$W/restored.raw"
  cmp "$W/source.raw" "$W/restored.raw"
  ;;
esac
echo "PASS $KIND genuine native artifact export and independent import/content verification; bounded signed handoff only; no remote service qualification"
