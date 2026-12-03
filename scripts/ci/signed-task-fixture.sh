#!/usr/bin/env bash
# Sourced only in disposable CI labs. Ephemeral signer is never published.
# Arguments: module ID, absolute/relative compiled library, private lab root.
mb_sign_fixture(){
 local id="$1" library="$2" root="$3" roles="${4:-[\"b-in\",\"b-out\",\"r-in\",\"r-out\"]}" pub signer digest arch
 test -d "$root" && test -f "$library" || return 1
 mkdir -m 700 -p "$root/modules/$id"
 chmod 700 "$root/modules" "$root/modules/$id"
 cp "$library" "$root/modules/$id/plugin.so"
 chmod 600 "$root/modules/$id/plugin.so"
 openssl genpkey -algorithm ED25519 -out "$root/fixture-signing-key.pem"
 pub=$(openssl pkey -in "$root/fixture-signing-key.pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
 # Use the actual raw DER tail for the fingerprint, independently of hex.
 signer=$(openssl pkey -in "$root/fixture-signing-key.pem" -pubout -outform DER | tail -c 32 | sha256sum | cut -d' ' -f1)
 digest=$(sha256sum "$root/modules/$id/plugin.so"|cut -d' ' -f1)
 arch=$(uname -m);test "$arch" = x86_64 || test "$arch" = aarch64
 jq -n --arg id "$id" --arg arch "$arch" --arg digest "$digest" --argjson roles "$roles" '{id:$id,version:"0.1.0",abi:1,os:"linux",arch:$arch,library:"plugin.so",sha256:$digest,roles:$roles}' > "$root/modules/$id/manifest.json"
 openssl pkeyutl -sign -inkey "$root/fixture-signing-key.pem" -rawin -in "$root/modules/$id/manifest.json" -out "$root/modules/$id/manifest.sig"
 rm "$root/fixture-signing-key.pem"
 jq -n --arg id "$id" --arg pub "$pub" --arg signer "$signer" --arg digest "$digest" --argjson roles "$roles" '{schema:1,keys:[$pub],approved:{($id):{version:"0.1.0",sha256:$digest,signer:$signer,roles:$roles}},revoked_signers:[],revoked_digests:[]}' > "$root/policy.json"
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
