#!/usr/bin/env bash
# Owner-only local inspection. Never run this script in CI or upload its report.
set -euo pipefail
umask 077
if [[ -n "${CI:-}" || -n "${GITHUB_ACTIONS:-}" ]]; then
  echo "Run on an owner-controlled workstation only." >&2; exit 2
fi
root=$(git rev-parse --show-toplevel)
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
  0) echo "No findings." ;;
  23) echo "Potential exposures: inspect the redacted report locally, rotate/revoke real credentials, verify synthetic fixtures individually." ;;
  *) echo "Scanner failed; coverage incomplete." ;;
esac
printf 'Private report directory: %s\n' "$dir"
echo "Do not upload, paste or commit this report. Remove it securely after review."
exit "$rc"
