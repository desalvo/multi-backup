#!/usr/bin/env bash
# Remove only the fresh CI-owned age candidate work directory. Go module
# directories are intentionally read-only, so use Go's own cache cleanup.
set -euo pipefail
test "$#" = 2
work=$1
runner=$2
test "${work:0:1}" = / && test "${runner:0:1}" = /
test -d "$work" && test ! -L "$work"
work_real=$(realpath -e -- "$work")
runner_real=$(realpath -e -- "$runner")
test "$(dirname -- "$work_real")" = "$runner_real"
case "$(basename -- "$work_real")" in mb-age-candidate.*) ;; *) exit 2 ;; esac
test "$(stat -c '%u' -- "$work_real")" = "$(id -u)"
# A redirected cache must never be passed to go clean.
test ! -L "$work_real/gomodcache"
if test -e "$work_real/gomodcache"; then
  test -d "$work_real/gomodcache"
  test ! -L "$work_real/gocache" && test ! -L "$work_real/gopath"
  mkdir -p -- "$work_real/gocache" "$work_real/gopath"
  (cd "$work_real"; GOMODCACHE="$work_real/gomodcache" GOCACHE="$work_real/gocache" \
      GOPATH="$work_real/gopath" GOTOOLCHAIN=local GOFLAGS= GOENV=off GOPROXY=off \
      go clean -modcache)
  test ! -e "$work_real/gomodcache"
fi
rm -rf -- "$work_real"
test ! -e "$work_real"
