#!/usr/bin/env bash
# Run both manifests even if one fails. Classify findings only after validating
# both exit codes and both reports. Private files never enter the checkout.
set -euo pipefail
umask 077
work=$(mktemp -d "${RUNNER_TEMP:?}/mb-audit.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
reports=()
for req in requirements.txt requirements-docs.txt; do
  audit_rc=0
  report="$work/$req.json"
  python -m pip_audit --strict -r "$req" --format json --output "$report" > "$work/$req.log" 2>&1 || audit_rc=$?
  reports+=("$report" "$audit_rc")
done
python scripts/ci/summarize-pip-audit.py "${reports[@]}"
