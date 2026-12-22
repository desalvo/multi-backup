#!/usr/bin/env bash
# Check the local object graph only. No scanner, secret material or network.
set -euo pipefail
export GIT_NO_LAZY_FETCH=1 GIT_TERMINAL_PROMPT=0
reject() {
  echo 'Incomplete or externally stored Git history. Use a full standalone clone for private review.' >&2
  exit 2
}
[[ -z "${GIT_DIR:-}${GIT_WORK_TREE:-}${GIT_COMMON_DIR:-}${GIT_OBJECT_DIRECTORY:-}${GIT_ALTERNATE_OBJECT_DIRECTORIES:-}${GIT_SHALLOW_FILE:-}" ]] || reject
root=$(git rev-parse --show-toplevel 2>/dev/null) || reject
cd "$root"
[[ -d .git && ! -L .git && -d .git/objects && ! -L .git/objects ]] || reject
[[ ! -s .git/objects/info/alternates && ! -s .git/info/grafts ]] || reject
[[ "$(git rev-parse --is-shallow-repository 2>/dev/null)" == false ]] || reject
replacements=$(git for-each-ref --format='%(objectname)' refs/replace/ 2>/dev/null) || reject
[[ -z "$replacements" ]] || reject
rc=0
git config --local --get-regexp '^(extensions\.partialclone|remote\..*\.(promisor|partialclonefilter))$' >/dev/null 2>&1 || rc=$?
[[ "$rc" == 1 ]] || reject
git rev-parse --verify 'HEAD^{commit}' >/dev/null 2>&1 || reject
git rev-list --all HEAD --objects --missing=error >/dev/null 2>&1 || reject
