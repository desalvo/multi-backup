#!/usr/bin/env bash
# Disposable hosted CI only. Admin lab credentials do not certify IAM separation.
mb_s3_lab_init(){
  test "${GITHUB_ACTIONS:-}" = true && test "${RUNNER_ENVIRONMENT:-}" = github-hosted || return 1
  S3_LAB=$(realpath "$1")/signed-s3-lab
  CLI=$(realpath "$2")
  local repo
  repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
  MB_TASK_HOST="$repo/rust/target/debug/multi-backup-plugin-host"
  mkdir -m 700 "$S3_LAB" "$S3_LAB/runtime"
  S3_CA="/usr/local/share/ca-certificates/mb-s3-ci-$$.crt"
  openssl req -x509 -newkey rsa:3072 -nodes -sha256 -days 2 -subj '/CN=MB disposable S3 CI CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' -keyout "$S3_LAB/ca.key" -out "$S3_LAB/ca.crt" >/dev/null 2>&1
  openssl req -newkey rsa:2048 -nodes -sha256 -subj /CN=localhost -keyout "$S3_LAB/tls.key" -out "$S3_LAB/tls.csr" >/dev/null 2>&1
  printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n' > "$S3_LAB/tls.ext"
  openssl x509 -req -in "$S3_LAB/tls.csr" -CA "$S3_LAB/ca.crt" -CAkey "$S3_LAB/ca.key" -CAcreateserial -days 1 -sha256 -extfile "$S3_LAB/tls.ext" -out "$S3_LAB/tls.crt" >/dev/null 2>&1
  openssl verify -purpose sslserver -CAfile "$S3_LAB/ca.crt" "$S3_LAB/tls.crt"
  sudo install -m 0644 "$S3_LAB/ca.crt" "$S3_CA"
  sudo update-ca-certificates >/dev/null
  cat > "$S3_LAB/nginx.conf" <<EOF
worker_processes 1;
pid $S3_LAB/nginx.pid;
error_log $S3_LAB/nginx.error warn;
events { worker_connections 128; }
http {
  client_max_body_size 120m;
  server {
    listen 127.0.0.1:9443 ssl;
    ssl_certificate $S3_LAB/tls.crt;
    ssl_certificate_key $S3_LAB/tls.key;
    ssl_protocols TLSv1.2 TLSv1.3;
    location / {
      proxy_pass http://127.0.0.1:9000;
      proxy_http_version 1.1;
      proxy_set_header Host \$http_host;
      proxy_request_buffering off;
      proxy_read_timeout 180s;
    }
  }
}
EOF
  sudo nginx -c "$S3_LAB/nginx.conf" -p "$S3_LAB/"
  curl --silent --show-error --max-time 10 -o /dev/null https://localhost:9443/
  source "$repo/scripts/ci/signed-task-fixture.sh"
  MB_TASK_ROOT="$S3_LAB/runtime";MB_TASK_ID=s3
  mb_sign_fixture s3 "$repo/rust/target/release/libmulti_backup_plugin_s3.so" "$MB_TASK_ROOT" '["b-in","r-out"]'
  jq -n --arg a "${AWS_ACCESS_KEY_ID:?}" --arg s "${AWS_SECRET_ACCESS_KEY:?}" '{access_key:$a,secret_key:$s}' > "$S3_LAB/key.json"
}
mb_s3_lab_cleanup(){
  if [[ -n "${S3_LAB:-}" && -f "$S3_LAB/nginx.conf" ]];then
    sudo nginx -s stop -c "$S3_LAB/nginx.conf" -p "$S3_LAB/" >/dev/null 2>&1 || :
  fi
  if [[ -n "${S3_CA:-}" ]];then
    sudo rm -f -- "$S3_CA"
    sudo update-ca-certificates >/dev/null 2>&1 || :
  fi
}
mb_s3_lab_profile(){
  local input="$1" access="$2" config profile
  config=$(mktemp "$S3_LAB/config.XXXXXXXX") || return 1
  profile=$(mktemp "$S3_LAB/profile.XXXXXXXX") || return 1
  jq '.endpoint="https://localhost:9443"|.allow_loopback_http_for_testing=false' "$input" > "$config" || return 1
  jq -n --arg c "$config" --arg k "$S3_LAB/key.json" --arg a "$access" '{provider:"s3",access:$a,config:$c,credential:$k}' > "$profile" || return 1
  printf '%s' "$profile"
}
mb_s3_lab_task(){
  ( unset AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN MB_WORM_WRITER_ACCESS_KEY_ID MB_WORM_WRITER_SECRET_ACCESS_KEY MB_WORM_RECOVERY_ACCESS_KEY_ID MB_WORM_RECOVERY_SECRET_ACCESS_KEY
    mb_task "$@" )
}
mb_s3_lab_backup(){
  local cfg="$1" key="$2" version="$3" sha="$4" bytes="$5" root="$6" identity="$7" label="$8" p sid req
  p=$(mb_s3_lab_profile "$cfg" backup-read) || return 1
  sid=$("$CLI" recovery identify --root "$root" --identity "$identity") || return 1
  req=$(jq -n --arg p "$p" --arg key "$key" --arg v "$version" --arg sha "$sha" --argjson bytes "$bytes" --arg r "$root" --arg i "$identity" --arg sid "$sid" --arg label "$label" '{operation:"s3-chunk-backup-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,object:$key,version:$v,label:$label,expected_bytes:$bytes,expected_sha256:$sha}') || return 1
  mb_s3_lab_task b-in "$req"
}
mb_s3_lab_restore(){
  local cfg="$1" dst="$2" key="$3" new="$4" sha="$5" bytes="$6" root="$7" identity="$8" id="$9" confirm="${10}" p source sid req
  p=$(mb_s3_lab_profile "$dst" restore-write) || return 1
  source=$(mktemp "$S3_LAB/source.XXXXXXXX") || return 1
  jq '.endpoint="https://localhost:9443"|.allow_loopback_http_for_testing=false' "$cfg" > "$source" || return 1
  sid=$("$CLI" recovery identify --root "$root" --identity "$identity") || return 1
  req=$(jq -n --arg p "$p" --arg c "$source" --arg key "$key" --arg n "$new" --arg sha "$sha" --argjson bytes "$bytes" --arg r "$root" --arg i "$identity" --arg sid "$sid" --arg id "$id" --arg confirm "$confirm" '{operation:"s3-chunk-restore-v1",profile:$p,root:$r,identity:$i,storage_id:$sid,object:$key,new_key:$n,source_config:$c,backup_id:$id,expected_bytes:$bytes,expected_sha256:$sha,confirm:$confirm}') || return 1
  mb_s3_lab_task r-out "$req"
}
mb_s3_lab_retirement(){
  local family verb
  for family in s3-vault vault-worm;do
    for verb in preflight backup verify restore;do
      if "$CLI" "$family" "$verb" --config "$S3_LAB/absent-legacy-config.json" > "$S3_LAB/retired-$family-$verb.log" 2>&1;then return 1;fi
      grep -q 'Static WORM archive execution retired' "$S3_LAB/retired-$family-$verb.log" || return 1
    done
  done
  for verb in s3-object-backup s3-object-restore;do
    if "$CLI" plugins "$verb" > "$S3_LAB/retired-$verb.log" 2>&1;then return 1;fi
    grep -q 'Static S3 object execution retired' "$S3_LAB/retired-$verb.log" || return 1
  done
}
# Reuse the lab TLS endpoint, but install a separate signed WORM module
# with the exact two roles and no other dynamic execution authority.
mb_worm_lab_init(){
  local repo
  repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
  mkdir -m 700 "$S3_LAB/worm-runtime"
  (MB_TASK_ROOT="$S3_LAB/worm-runtime";MB_TASK_ID=anti-ransomware-vault
   mb_sign_fixture "$MB_TASK_ID" "$repo/rust/target/release/libmulti_backup_plugin_anti_ransomware_vault.so" "$MB_TASK_ROOT" '["b-out","r-in"]')
}
mb_worm_lab_profile(){
  local cfg="$1" access="$2" config inner profile
  config=$(mktemp "$S3_LAB/worm-config.XXXXXXXX") || return 1
  inner=$(mktemp "$S3_LAB/worm-inner.XXXXXXXX") || return 1
  profile=$(mktemp "$S3_LAB/worm-profile.XXXXXXXX") || return 1
  jq '.endpoint="https://localhost:9443"|.allow_loopback_http_for_testing=false' "$cfg" > "$config" || return 1
  jq -n --arg c "$config" --arg k "$S3_LAB/key.json" '{config:$c,credential:$k}' > "$inner" || return 1
  jq -n --arg c "$inner" --arg a "$access" '{provider:"anti-ransomware-vault",access:$a,config:$c}' > "$profile" || return 1
  printf '%s' "$profile"
}
mb_worm_lab_task(){
  (MB_TASK_ROOT="$S3_LAB/worm-runtime";MB_TASK_ID=anti-ransomware-vault
   mb_s3_lab_task "$@")
}
mb_worm_lab_backup(){
  local cfg="$1" source="$2" profile bucket prefix request
  profile=$(mb_worm_lab_profile "$cfg" archive-write) || return 1
  bucket=$(jq -er .bucket "$cfg") || return 1
  prefix=$(jq -er .prefix "$cfg") || return 1
  request=$(jq -n --arg p "$profile" --arg s "$source" --arg c "NEW-WORM:https://localhost:9443:$bucket:$prefix" '{profile:$p,source:$s,confirm:$c}') || return 1
  mb_worm_lab_task b-out "$request" | jq -e 'select(.compliance_locked and (.writer_received_age_identity|not) and (.recovery_verified|not))|.record'
}

mb_worm_lab_scope(){ jq -er '"https://localhost:9443:"+.bucket+":"+.prefix' "$1"; }
mb_worm_lab_preflight(){
  local cfg="$1" role="$2" access p scope req
  case "$role" in b-out) access=archive-write;; r-in) access=recovery-read;; *) return 1;; esac
  p=$(mb_worm_lab_profile "$cfg" "$access") || return 1
  scope=$(mb_worm_lab_scope "$cfg") || return 1
  req=$(jq -n --arg p "$p" --arg c "PREFLIGHT-WORM:$scope:$role" '{operation:"worm-preflight-v1",profile:$p,confirm:$c}') || return 1
  mb_worm_lab_task "$role" "$req"
}
mb_worm_lab_verify(){
  local cfg="$1" receipt="$2" key="$3" p id version req
  p=$(mb_worm_lab_profile "$cfg" recovery-read) || return 1
  id=$(jq -er .id "$receipt") || return 1
  version=$(jq -er '.manifest_version|select(type=="string" and length>0)' "$receipt") || return 1
  req=$(jq -n --arg p "$p" --arg r "$receipt" --arg k "$key" --arg c "VERIFY-WORM:$id:$version" '{operation:"worm-verify-v1",profile:$p,receipt:$r,identity:$k,confirm:$c}') || return 1
  mb_worm_lab_task r-in "$req" | jq -e 'select(.verified and .compliance_locked and (.plaintext_published|not))'
}
mb_worm_lab_restore(){
  local cfg="$1" receipt="$2" key="$3" dest="$4" p id req
  p=$(mb_worm_lab_profile "$cfg" recovery-read) || return 1
  id=$(jq -er .id "$receipt") || return 1
  req=$(jq -n --arg p "$p" --arg r "$receipt" --arg k "$key" --arg d "$dest" --arg c "RECOVER-WORM:$id:$dest" '{profile:$p,receipt:$r,identity:$k,destination:$d,confirm:$c}') || return 1
  mb_worm_lab_task r-in "$req" | jq -e 'select(.verified and .create_only and .compliance_locked)'
}
mb_worm_lab_negatives(){
  local cfg="$1" receipt="$2" key="$3" source="$4" p w scope id version req bad pin
  p=$(mb_worm_lab_profile "$cfg" recovery-read) || return 1
  w=$(mb_worm_lab_profile "$cfg" archive-write) || return 1
  scope=$(mb_worm_lab_scope "$cfg") || return 1
  id=$(jq -er .id "$receipt") || return 1
  version=$(jq -er .manifest_version "$receipt") || return 1
  req=$(jq -n --arg p "$p" --arg r "$receipt" --arg k "$key" --arg c "VERIFY-WORM:$id:$version" '{operation:"worm-verify-v1",profile:$p,receipt:$r,identity:$k,confirm:$c}') || return 1
  if mb_worm_lab_task b-out "$req" >/dev/null 2>&1;then echo 'FAIL writer invoked recovery';return 1;fi
  if mb_worm_lab_task r-in "$(jq --arg p "$w" '.profile=$p' <<<"$req")" >/dev/null 2>&1;then echo 'FAIL writer profile used for recovery';return 1;fi
  if mb_worm_lab_task r-in "$(jq -n --arg p "$w" --arg s "$source" --arg c "NEW-WORM:$scope" '{profile:$p,source:$s,confirm:$c}')" >/dev/null 2>&1;then echo 'FAIL recovery role invoked backup';return 1;fi
  for bad in "$(jq 'del(.manifest_version)' "$receipt")" "$(jq --arg s "$(printf '%064d' 0)" '.sha256=$s' "$receipt")" "$(jq '.bytes+=1' "$receipt")";do
    pin=$(mktemp "$S3_LAB/bad-receipt.XXXXXXXX") || return 1
    printf '%s' "$bad" > "$pin"
    if mb_worm_lab_verify "$cfg" "$pin" "$key" >/dev/null 2>&1;then echo 'FAIL invalid pinned receipt';return 1;fi
  done
  echo 'PASS signed WORM wrong-role, wrong-profile and missing/altered independent receipt controls'
}

# Exercise the existing append-only archive format via the signed broker. No
# network credentials or external WORM claims are used by this local fixture.
mb_local_vault_signed_roundtrip(){
  local r="$S3_LAB/local-preview" pub id req out writer reader
  mkdir -m 700 -p "$r" "$r/vault" "$r/source" "$r/profiles" "$r/keys" "$r/exports"
  age-keygen -o "$r/keys/identity" >/dev/null 2>&1 || return 1
  pub=$(age-keygen -y "$r/keys/identity") || return 1
  printf 'signed local append-only preview fixture\n' > "$r/source/proof.txt"
  writer="$r/profiles/writer.json";reader="$r/profiles/reader.json"
  jq -n --arg r "$r/vault" '{provider:"anti-ransomware-vault",access:"local-archive-write",root:$r}' > "$writer"
  jq -n --arg r "$r/vault" '{provider:"anti-ransomware-vault",access:"local-recovery-read",root:$r}' > "$reader"
  chmod 600 "$writer" "$reader"
  req=$(jq -n --arg p "$writer" --arg a "$pub" --arg c "LOCAL-INIT:$r/vault:$pub" '{operation:"local-vault-init-v1",profile:$p,recipient:$a,confirm:$c}')
  mb_worm_lab_task b-out "$req" | jq -e '.local_append_only_preview and (.external_worm_verified==false) and (.result.external_worm_verified==false)' >/dev/null || return 1
  req=$(jq -n --arg p "$writer" --arg s "$r/source" --arg c "LOCAL-BACKUP:$r/vault:$r/source" '{operation:"local-vault-backup-v1",profile:$p,source:$s,confirm:$c}')
  if mb_worm_lab_task r-in "$req" >/dev/null 2>&1;then echo 'FAIL local preview reader invoked backup';return 1;fi
  out=$(mb_worm_lab_task b-out "$req") || return 1
  id=$(jq -er 'select(.external_worm_verified==false)|.result.id' <<<"$out") || return 1
  req=$(jq -n --arg p "$reader" --arg i "$id" --arg k "$r/keys/identity" --arg c "LOCAL-VERIFY:$r/vault:$id:$r/keys/identity" '{operation:"local-vault-verify-v1",profile:$p,id:$i,identity:$k,confirm:$c}')
  mb_worm_lab_task r-in "$req" | jq -e '.result.files==1 and (.external_worm_verified==false)' >/dev/null || return 1
  req=$(jq -n --arg p "$reader" --arg i "$id" --arg k "$r/keys/identity" --arg d "$r/exports/new" --arg c "LOCAL-RESTORE:$r/vault:$id:$r/keys/identity:$r/exports/new" '{operation:"local-vault-restore-v1",profile:$p,id:$i,identity:$k,destination:$d,confirm:$c}')
  mb_worm_lab_task r-in "$req" | jq -e '.local_append_only_preview and (.external_worm_verified==false)' >/dev/null || return 1
  cmp "$r/source/proof.txt" "$r/exports/new/multi-backup/vault/$id/proof.txt" || return 1
  if mb_worm_lab_task r-in "$req" >/dev/null 2>&1;then echo 'FAIL local preview overwrite';return 1;fi
  # Same installed module through compatibility CLI aliases, no static execution.
  jq -n --arg r "$r/vault" --arg m "$S3_LAB/worm-runtime/modules" --arg p "$S3_LAB/worm-runtime/policy.json" \
      --arg h "$MB_TASK_HOST" --arg w "$writer" --arg k "$reader" \
      --arg d "$(jq -er '.approved["anti-ransomware-vault"].sha256' "$S3_LAB/worm-runtime/policy.json")" \
      '{root:$r,module_root:$m,policy:$p,host:$h,module_digest:$d,writer_profile:$w,recovery_profile:$k,timeout_seconds:120}' > "$r/profiles/provision.json"
  chmod 600 "$r/profiles/provision.json"
  MULTI_BACKUP_LOCAL_VAULT_SIGNED_CONFIG="$r/profiles/provision.json" "$CLI" vault-store status --root "$r/vault" | jq -e '.external_worm_verified==false' >/dev/null || return 1
  MULTI_BACKUP_LOCAL_VAULT_SIGNED_CONFIG="$r/profiles/provision.json" "$CLI" vault-store list --root "$r/vault" | jq -e --arg id "$id" 'length==1 and .[0].id==$id' >/dev/null || return 1
  if env -u MULTI_BACKUP_LOCAL_VAULT_SIGNED_CONFIG "$CLI" vault-store backup --root "$r/vault" --source "$r/source" >/dev/null 2>&1;then echo 'FAIL static vault fallback';return 1;fi
  echo 'PASS signed local append-only preview, independent content restore and no overwrite; no WORM claim'
}
