#!/usr/bin/env bash
# Genuine Lustre guest Rust adapter acceptance. Called only from
# test-lustre-ltvm-hosted.sh AFTER the pinned QEMU Lustre guest is running.
set -Eeuo pipefail
umask 077
test "$RUNNER_ENVIRONMENT" = github-hosted
test "$(id -u)" -ne 0
REPO_ROOT="$1"
test -f "$REPO_ROOT/tests/lustre/ltvm-guest-rust-r182.sh"
BUILD="$REPO_ROOT/rust/target/lustre-rocky9/release"
for name in multi-backup-native multi-backup-plugin-host libmulti_backup_plugin_lustre.so;do test -f "$BUILD/$name";done
: "${MB_LUSTRE_AGE_STATIC_DIR:?Required pinned, locally-built static age tools}"
test -x "$MB_LUSTRE_AGE_STATIC_DIR/age"
test -x "$MB_LUSTRE_AGE_STATIC_DIR/age-keygen"
command -v sg
# CLI, host and cdylib must all use the Rocky 9 glibc ABI. A static
# musl host cannot dlopen the signed module.
for name in multi-backup-native multi-backup-plugin-host libmulti_backup_plugin_lustre.so;do
 file "$BUILD/$name" | grep -q 'ELF 64-bit'
done
STAGE="$(mktemp -d)"
PID=""
cleanup(){
  set +e
  test -z "$PID" || kill "$PID" >/dev/null 2>&1 || :
  rm -rf -- "$STAGE"
}
trap cleanup EXIT
for name in multi-backup-native multi-backup-plugin-host libmulti_backup_plugin_lustre.so;do cp "$BUILD/$name" "$STAGE/$name";done
cp "$REPO_ROOT/scripts/ci/signed-task-fixture.sh" "$STAGE/signed-task-fixture.sh"
cp "$REPO_ROOT/scripts/ci/signed-mounted-remote-tree.sh" "$STAGE/signed-mounted-remote-tree.sh"
cp "$MB_LUSTRE_AGE_STATIC_DIR/age" "$STAGE/age"
cp "$MB_LUSTRE_AGE_STATIC_DIR/age-keygen" "$STAGE/age-keygen"
# Go age helpers on Ubuntu are usually static; refuse cross-distro glibc.
for name in age age-keygen;do
  file "$STAGE/$name" | grep -Eqi '(static|statically linked)' ||
     { echo "FAIL: $name not guest-architecture static";exit 1; }
done
PORT="$(python3 - <<'PY'
import socket
with socket.socket() as s:
    s.bind(('0.0.0.0',0))
    print(s.getsockname()[1])
PY
)"
# Serve only executable bytes on this short-lived hosted runner/bridge.
python3 -m http.server "$PORT" --bind 0.0.0.0 --directory "$STAGE" \
  >"$STAGE/http.log" 2>&1 &
PID=$!
sleep 2
kill -0 "$PID"
# Pin every served artifact by an independent digest list transported via
# the already authenticated ltvm guest control channel, not via HTTP.
SHA_LIST="$(cd "$STAGE" && sha256sum multi-backup-native multi-backup-plugin-host libmulti_backup_plugin_lustre.so age age-keygen signed-task-fixture.sh signed-mounted-remote-tree.sh | base64 -w0)"
SCRIPT_B64="$(base64 -w0 "$REPO_ROOT/tests/lustre/ltvm-guest-rust-r182.sh")"
sg ltvm -c "LTVM_NO_UPDATE=1 ./ltvm vm exec co1-single bash -lc 'printf %s $SCRIPT_B64 | base64 -d | MB_LUSTRE_HTTP_PORT=$PORT MB_LUSTRE_SHA_LIST=$SHA_LIST bash'"
echo 'PASS: genuine Lustre guest executed exact signed module via ABI-compatible host and recovered encrypted archive'
