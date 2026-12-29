#!/usr/bin/env bash
set -euo pipefail
test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
test "$(uname -m)" = "$MAC_ARCH"
test "$(go env GOVERSION)" = go1.27.4
work="$(mktemp -d "$RUNNER_TEMP/mb-mac-helpers.XXXXXXXX")"
trap 'rm -rf -- "$work"' EXIT
mkdir -m700 "$work/gobin"
GOBIN="$work/gobin" GOPROXY=https://proxy.golang.org GOSUMDB=sum.golang.org \
  GOPRIVATE= GONOPROXY= GONOSUMDB= GOINSECURE= GOFLAGS= GOTOOLCHAIN=local \
  go install sigsum.org/sigsum-go/cmd/sigsum-verify@v0.13.1
python3 scripts/ci/stage-macos-helpers.py --arch "$MAC_ARCH" --work "$work"
MB_MAC_HELPER_DIR="$work/bin" PATH="$work/bin:$PATH" bash scripts/package-rust-macos-preview.sh
