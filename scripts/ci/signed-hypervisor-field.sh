#!/usr/bin/env bash
# Real-field-only helper. Requires a preapproved installed package from
# the exact build. Never creates or enrolls a trust key.
mb_field_prepare(){
 local id="$1" runtime="$2" compiled="$3" request_dir="$4" library digest approved
 test "${RUNNER_ENVIRONMENT:-}" = self-hosted && test "$(id -u)" -ne 0 || return 3
 case "$id" in vmware|ovirt);; *) return 3;; esac
 for d in "$runtime" "$runtime/modules" "$runtime/modules/$id" "$request_dir";do
  test -d "$d" && test ! -L "$d" && test "$(realpath "$d")" = "$d" &&
   test "$(stat -c %u "$d")" = "$(id -u)" && test "$(stat -c %a "$d")" = 700 || return 3
 done
 for f in "$runtime/policy.json" "$runtime/modules/$id/manifest.json" "$runtime/modules/$id/manifest.sig" "$runtime/modules/$id/plugin.so";do
  test -f "$f" && test ! -L "$f" && test "$(stat -c %u "$f")" = "$(id -u)" &&
   test "$(stat -c %a "$f")" = 600 || return 3
 done
 library="$runtime/modules/$id/plugin.so"
 test -f "$compiled" && cmp -s "$compiled" "$library" || {
  echo "DENIED: independently approved installed module differs from exact field build" >&2;return 3;
 }
 digest=$(sha256sum "$library"|cut -d' ' -f1) || return 3
 approved=$(jq -er --arg id "$id" '.approved[$id]|select(.roles|sort==["b-in","r-out"])|.sha256' "$runtime/policy.json") || return 3
 test "$approved" = "$digest" || return 3
 MB_FIELD_ID="$id"; MB_FIELD_ROOT="$runtime"; MB_FIELD_REQUEST_DIR="$request_dir"
}
mb_field_task(){
 local role="$1" payload="$2" request rc=0
 test -n "${MB_FIELD_ROOT:-}" && test -n "${MB_FIELD_ID:-}" || return 3
 case "$role" in b-in|r-out);; *) return 3;; esac
 request=$(mktemp "$MB_FIELD_REQUEST_DIR/request.XXXXXXXX") || return 3
 chmod 600 "$request"
 printf '%s' "$payload" > "$request"
 "$NATIVE" plugins dynamic-execute --module-root "$MB_FIELD_ROOT/modules" --policy "$MB_FIELD_ROOT/policy.json" --module "$MB_FIELD_ID" --role "$role" --host "$FIELD_HOST" --request "$request" --timeout-seconds 1800 --json || rc=$?
 rm -f -- "$request"
 return "$rc"
}
