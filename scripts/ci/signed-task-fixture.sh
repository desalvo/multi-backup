#!/usr/bin/env bash
# Sourced only in disposable CI labs. Ephemeral signer is never published.
# Arguments: module ID, compiled library, private lab root, manifest roles, optional distinct approval roles.
mb_sign_fixture(){
 local id="$1" library="$2" root="$3" roles="${4:-[\"b-in\",\"b-out\",\"r-in\",\"r-out\"]}" pub signer digest arch
 local approval_roles="${5:-$roles}"
 test -d "$root" && test -f "$library" || return 1
 root=$(realpath "$root") || return 1
 mkdir -m 700 -p "$root/incoming/$id"
 chmod 700 "$root/incoming" "$root/incoming/$id"
 cp "$library" "$root/incoming/$id/plugin.so"
 chmod 600 "$root/incoming/$id/plugin.so"
 openssl genpkey -algorithm ED25519 -out "$root/fixture-signing-key.pem"
 pub=$(openssl pkey -in "$root/fixture-signing-key.pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
 # Use the actual raw DER tail for the fingerprint, independently of hex.
 signer=$(openssl pkey -in "$root/fixture-signing-key.pem" -pubout -outform DER | tail -c 32 | sha256sum | cut -d' ' -f1)
 digest=$(sha256sum "$root/incoming/$id/plugin.so"|cut -d' ' -f1)
 arch=$(uname -m);test "$arch" = x86_64 || test "$arch" = aarch64
 jq -n --arg id "$id" --arg arch "$arch" --arg digest "$digest" --argjson roles "$roles" '{id:$id,version:"0.1.0",abi:1,os:"linux",arch:$arch,library:"plugin.so",sha256:$digest,roles:$roles}' > "$root/incoming/$id/manifest.json"
 openssl pkeyutl -sign -inkey "$root/fixture-signing-key.pem" -rawin -in "$root/incoming/$id/manifest.json" -out "$root/incoming/$id/manifest.sig"
 rm "$root/fixture-signing-key.pem"
 jq -n --arg id "$id" --arg pub "$pub" --arg signer "$signer" --arg digest "$digest" --argjson roles "$approval_roles" '{schema:1,keys:[$pub],approved:{($id):{version:"0.1.0",sha256:$digest,signer:$signer,roles:$roles}},revoked_signers:[],revoked_digests:[]}' > "$root/policy.json"
 chmod 600 "$root/policy.json" "$root/incoming/$id/manifest.json" "$root/incoming/$id/manifest.sig"
 mb_install_fixture "$id" "$root" "$digest" "${MB_TASK_HOST:-$(dirname "$(realpath "$CLI")")/multi-backup-plugin-host}"
}
# Exercise the real administrator package lifecycle before every provider lab.
# No production key, no policy mutation by the installer, no unsigned fallback.
mb_install_fixture(){
 local id="$1" root="$2" digest="$3" host="$4" policy_before
 root=$(realpath "$root") || return 1
 mkdir -m 700 "$root/modules" || return 1
 policy_before=$(sha256sum "$root/policy.json") || return 1
 "$CLI" plugins dynamic-install --module-root "$root/modules" --source-root "$root/incoming" --policy "$root/policy.json" --host "$host" --module "$id" --digest "$digest" --confirm-target "INSTALL:$id:$digest" > "$root/install-receipt.json" || return 1
 jq -e --arg id "$id" --arg digest "$digest" '.id==$id and .operation=="install" and .new_digest==$digest and .requires_rescan==true' "$root/install-receipt.json" >/dev/null || return 1
 test "$(sha256sum "$root/policy.json")" = "$policy_before" || return 1
 for name in manifest.json manifest.sig plugin.so; do
  cmp "$root/incoming/$id/$name" "$root/modules/$id/$name" || return 1
 done
 if "$CLI" plugins dynamic-install --module-root "$root/modules" --source-root "$root/incoming" --policy "$root/policy.json" --host "$host" --module "$id" --digest "$digest" --confirm-target "INSTALL:$id:$digest" >/dev/null 2>&1; then
  echo 'FAIL duplicate package installation accepted' >&2; return 1
 fi
}
mb_task(){
 local role="$1" payload="$2" request rc=0
 local prefix=()
 if test -n "${MB_TASK_DIAGNOSTICS:-}";then prefix=(diagnostics run --directory "$MB_TASK_DIAGNOSTICS" --);fi
 request=$(mktemp "$MB_TASK_ROOT/request.XXXXXXXX")
 printf '%s' "$payload" > "$request"
 "$CLI" "${prefix[@]}" plugins dynamic-execute --module-root "$MB_TASK_ROOT/modules" --policy "$MB_TASK_ROOT/policy.json" --module "$MB_TASK_ID" --role "$role" --host "$MB_TASK_HOST" --request "$request" --timeout-seconds 120 --json || rc=$?
 rm -f "$request"
 return "$rc"
}
