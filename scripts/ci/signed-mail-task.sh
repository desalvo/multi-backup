#!/usr/bin/env bash
# Sourced by disposable native mail labs after ephemeral signing.
mail_task_setup(){
    MB_TASK_ROOT="$1"; MB_TASK_ID=mail-server
    MB_TASK_HOST="$(realpath rust/target/debug/multi-backup-plugin-host)"
}
mail_backup(){
    local profile="$1" root="$2" identity="$3" label="$4"
    mb_task b-in "$(jq -n --arg profile "$profile" --arg root "$root" --arg identity "$identity" --arg label "$label" '{profile:$profile,root:$root,identity:$identity,label:$label}')"
}
mail_stage(){
    local profile="$1" config="$2" filename="$3" root="$4" identity="$5" id="$6" confirm="$7"
    mb_task r-out "$(jq -n --arg profile "$profile" --arg config "$config" --arg new_filename "$filename" --arg root "$root" --arg identity "$identity" --arg id "$id" --arg confirm "$confirm" '{profile:$profile,config:$config,new_filename:$new_filename,root:$root,identity:$identity,id:$id,confirm:$confirm}')"
}
