#!/usr/bin/env bash
# Owner-only local inspection. Never run this script in CI or upload its report.
set -euo pipefail
umask 077
if [[ -n "${CI:-}" || -n "${GITHUB_ACTIONS:-}" ]]; then
  echo "Run on an owner-controlled workstation only." >&2; exit 2
fi
root=$(git rev-parse --show-toplevel)
bash "$root/scripts/ci/check-review-history.sh"
dir=$(mktemp -d "${HOME}/multi-backup-security.XXXXXXXX")
chmod 700 "$dir"
image=ghcr.io/gitleaks/gitleaks:v8.30.1@sha256:c00b6bd0aeb3071cbcb79009cb16a60dd9e0a7c60e2be9ab65d25e6bc8abbb7f
docker pull "$image" >/dev/null
rc=0
docker run --rm --network none --read-only --cap-drop ALL \
  --user "$(id -u):$(id -g)" --env HOME=/tmp --tmpfs /tmp:rw,noexec,nosuid,size=64m \
  -v "$root:/repo:ro" -v "$dir:/report:rw" "$image" \
  git --gitleaks-ignore-path /repo/.gitleaksignore --ignore-gitleaks-allow --redact=100 --no-banner --exit-code 23 --report-format json \
  --report-path /report/findings.json /repo >"$dir/scanner.log" 2>&1 || rc=$?
chmod 600 "$dir"/* 2>/dev/null || true
case "$rc" in
  0) echo "No findings in the locally available history." ;;
  23) echo "Potential exposures: inspect the redacted report locally, rotate/revoke real credentials, verify synthetic fixtures individually." ;;
  *) echo "Scanner failed; coverage incomplete." ;;
esac
# Optional static analysis with a preinstalled Bandit; never install packages
# or upload diagnostics from this owner-controlled review.
bandit_rc=0
if command -v bandit >/dev/null 2>&1; then
  (cd "$root" && bandit -q -r . -x ./tests,./.git -ll -f json -o "$dir/bandit.json") >"$dir/bandit.log" 2>&1 || bandit_rc=$?
  chmod 600 "$dir"/bandit.* 2>/dev/null || true
  if [[ "$bandit_rc" != 0 ]]; then
    echo "Bandit findings or execution error: inspect the private local report."
  else
    echo "Bandit completed successfully."
  fi
else
  echo "Bandit unavailable: install it in a trusted local virtual environment and repeat the static review."
  bandit_rc=2
fi
printf 'Private report directory: %s\n' "$dir"
echo "Do not upload, paste or commit this report. Remove it securely after review."
if [[ "$rc" != 0 ]]; then exit "$rc"; fi
exit "$bandit_rc"
