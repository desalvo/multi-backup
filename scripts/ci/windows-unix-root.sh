#!/bin/bash
# Build the disposable Linux test image without data, TLS keys or DB passwords.
set -euo pipefail
[[ "$(git rev-parse HEAD)" == "$GITHUB_SHA" ]]
context=$(mktemp -d)
trap 'rm -rf -- "$context"' EXIT
export CARGO_PROFILE_TEST_DEBUG=0
cargo test --locked --manifest-path rust-server/Cargo.toml --bin multi-backup-server \
    --no-run --message-format=json > "$context/build.jsonl"
exe=$(jq -ser '[.[] | select(.reason=="compiler-artifact" and .target.name=="multi-backup-server" and
 .profile.test==true and .executable!=null) | .executable] | if length==1 then .[0] else error("server test missing") end' "$context/build.jsonl")
"$exe" --list | grep 'windows_to_unix_pg16: test'
install -m 755 "$exe" "$context/server-test"
install -m 755 scripts/ci/windows-unix-guest.sh "$context/guest.sh"
sed -n '/^for name in ca other/,/^age -R /p' scripts/ci/agent-https-pg.sh > "$context/fixture.sh"
grep -q '^age -R ' "$context/fixture.sh"
echo "$GITHUB_SHA" > "$context/source"
rm "$context/build.jsonl"
cd "$context"
cat >Dockerfile <<'EOF'
FROM ubuntu:24.04
RUN mkdir -p /etc/postgresql-common && echo 'create_main_cluster = false' > /etc/postgresql-common/createcluster.conf && \
    apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends age openssl postgresql-16 util-linux && \
    rm -rf /var/lib/apt/lists/* && rm -f /etc/ssl/private/ssl-cert-snakeoil.key && test ! -e /var/lib/postgresql/16/main
COPY server-test guest.sh fixture.sh source /opt/
RUN test -x /usr/sbin/runuser && /opt/server-test --list | grep 'windows_to_unix_pg16: test'
EOF
docker build -q -t mb-wsl-ci .
id=$(docker create mb-wsl-ci)
docker export "$id" | gzip -1 > "$RUNNER_TEMP/guest.tar.gz"
docker rm "$id"
echo "digest=$(sha256sum "$RUNNER_TEMP/guest.tar.gz" | cut -d' ' -f1)" >> "$GITHUB_OUTPUT"
