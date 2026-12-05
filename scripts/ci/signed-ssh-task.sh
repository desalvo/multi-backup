#!/usr/bin/env bash
# Sourced only in disposable CI fixtures. Explicit signed role requests.
mb_ssh_setup(){
 SSH_TASK_ROOT="$1"
 mkdir -m 700 "$SSH_TASK_ROOT"
 MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
 source scripts/ci/signed-task-fixture.sh
 mb_sign_fixture ssh rust/target/release/libmulti_backup_plugin_ssh.so "$SSH_TASK_ROOT"
}
mb_ssh_task(){
 ( MB_TASK_ID=ssh;MB_TASK_ROOT="$SSH_TASK_ROOT";mb_task "$@" )
}
mb_ssh_b_in(){
 local profile="$1" root="$2" identity="$3" label="$4" namespace="${5:-}" rate="${6:-null}"
 mb_ssh_task b-in "$(jq -n --arg p "$profile" --arg s "$root" --arg k "$identity" --arg l "$label" --arg n "$namespace" --argjson rate "$rate" '{profile:$p,root:$s,identity:$k,label:$l,namespace:$n,limits:{max_transfer_bytes_per_sec:$rate}}')"
}
mb_ssh_b_out(){
 local p="$1" source="$2" filename="$3" recipient="$4" identity="$5" rate="${6:-null}" confirm
 confirm=$(jq -er --arg n "$filename" '"NEW-SSH:\(.host):\(.port):\(.user):\(.remote_directory)/\($n)"' "$p")
 mb_ssh_task b-out "$(jq -n --arg p "$p" --arg s "$source" --arg n "$filename" --arg r "$recipient" --arg k "$identity" --arg c "$confirm" --argjson rate "$rate" '{profile:$p,source:$s,filename:$n,recipient:$r,identity:$k,confirm:$c,rate:$rate}')"
}
mb_ssh_r_in(){
 local p="$1" n="$2" key="$3" dest="$4" rate="${5:-null}"
 mb_ssh_task r-in "$(jq -n --arg p "$p" --arg n "$n" --arg k "$key" --arg d "$dest" --argjson rate "$rate" '{profile:$p,filename:$n,identity:$k,destination:$d,confirm:("NEW-SSH-LOCAL:"+$d),rate:$rate}')"
}
mb_ssh_r_out(){
 local src="$1" p="$2" n="$3" root="$4" key="$5" id="$6" confirm="$7" ns="${8:-}" rate="${9:-null}"
 mb_ssh_task r-out "$(jq -n --arg p "$p" --arg sp "$src" --arg n "$n" --arg r "$root" --arg k "$key" --arg id "$id" --arg c "$confirm" --arg ns "$ns" --argjson rate "$rate" '{profile:$p,source_profile:$sp,filename:$n,root:$r,identity:$k,id:$id,confirm:$c,namespace:$ns,rate:$rate}')"
}
