#!/usr/bin/env bash
set -euo pipefail
head_sha="$(git rev-parse HEAD)"
arch="$(uname -m)"
go_version="$(go env GOVERSION)"
test "$head_sha" = "$GITHUB_SHA"
test "$arch" = "$MAC_ARCH"
test "$go_version" = go1.27.4
work="$(mktemp -d "$RUNNER_TEMP/mb-mac-helpers.XXXXXXXX")"
trap 'rm -rf -- "$work"' EXIT
mkdir -m700 "$work/gobin"
# Only retry transient DNS timeouts from the pinned Go endpoints. A bad
# checksum, untrusted certificate, other diagnostic or partial install stops here.
retryable_lookup() {
  local line matched=0
  local pkg='sigsum.org/sigsum-go/cmd/sigsum-verify@v0.13.1'
  local progress='^go: downloading [A-Za-z0-9._~+/-]+ v[0-9]+[.][0-9]+[.][0-9]+[a-zA-Z0-9.+-]*$'
  local lookup='^Get "https://(proxy|sum)[.]golang[.]org/[a-zA-Z0-9.@_~+!%/-]+": dial tcp: lookup (proxy|sum)[.]golang[.]org: i/o timeout$'
  while IFS= read -r line || [[ -n "$line" ]]; do
    if [[ -z "$line" || "$line" =~ $progress ]]; then
      continue
    fi
    [[ "$line" == "go: $pkg: "* ]] || return 1
    line=${line#"go: $pkg: "}
    line=${line#"$pkg: "}
    [[ "$line" =~ $lookup ]] || return 1
    [[ "${BASH_REMATCH[1]}" == "${BASH_REMATCH[2]}" ]] || return 1
    matched=1
  done < "$1"
  test "$matched" = 1
}

for attempt in 1 2 3; do
  if GOBIN="$work/gobin" GOPROXY=https://proxy.golang.org GOSUMDB=sum.golang.org \
     GOPRIVATE= GONOPROXY= GONOSUMDB= GOINSECURE= GOFLAGS= GOTOOLCHAIN=local \
     go install sigsum.org/sigsum-go/cmd/sigsum-verify@v0.13.1 2>"$work/diagnostic"; then
    break
  else
    status=$?
  fi
  if [[ "$attempt" == 3 || -e "$work/gobin/sigsum-verify" || -L "$work/gobin/sigsum-verify" ]] ||
     ! retryable_lookup "$work/diagnostic"; then
    echo "Sigsum verifier install failed on attempt $attempt (exit $status)" >&2
    exit "$status"
  fi
  echo "Temporary DNS timeout fetching the pinned Sigsum verifier, retrying ($attempt/2)" >&2
  sleep "$((attempt * 10))"
done
python3 scripts/ci/stage-macos-helpers.py --arch "$MAC_ARCH" --work "$work"
MB_MAC_HELPER_DIR="$work/bin" PATH="$work/bin:$PATH" bash scripts/package-rust-macos-preview.sh
