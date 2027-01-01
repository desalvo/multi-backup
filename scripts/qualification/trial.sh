#!/usr/bin/env bash
# No deployment, external services, release artifacts or persistent keys.
set -Eeuo pipefail
umask 077
[[ $# == 0 && $EUID != 0 && $GITHUB_ACTIONS == true && $RUNNER_ENVIRONMENT == github-hosted ]]
[[ $GITHUB_REPOSITORY == desalvo/multi-backup && $GITHUB_EVENT_NAME == push ]]
[[ $GITHUB_REF == refs/heads/feature/r423-independent-virtual-storage && $(git rev-parse HEAD) == "$GITHUB_SHA" ]]
git diff --exit-code --quiet HEAD --
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
unset CARGO_TARGET_DIR
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
base=scripts/qualification
mkdir "$work/records" "$work/variants" "$work/recovered"
openssl rand -hex 16 > "$work/nonce"
cargo build --locked --manifest-path rust/Cargo.toml --bin multi-backup-native --bin multi-backup-plugin-host
cargo build --locked --manifest-path rust-server/Cargo.toml
CLI=$(realpath rust/target/debug/multi-backup-native)
MB_TASK_HOST=$(realpath rust/target/debug/multi-backup-plugin-host)
"$CLI" plugins list --json > "$work/catalog.json"
python3 -I scripts/ci/check-provider-expansion.py --catalog "$work/catalog.json" --out "$work"
python3 -I "$base/evidence.py" plan "$work" > "$work/plan"
stock=()
models=()
while IFS=$'\t' read -r id roles mode; do
    [[ $id =~ ^[a-z0-9-]+$ && $mode =~ ^(model|stock)$ ]]
    stock+=(-p "multi-backup-plugin-$id")
    if [[ $mode == model ]]; then models+=(-p "multi-backup-plugin-$id"); fi
done < "$work/plan"
[[ ${#stock[@]} == 70 && ${#models[@]} == 16 ]]
cargo build --locked --release --manifest-path rust/Cargo.toml "${stock[@]}"
# Separate source AND Cargo target. A shared cache could replace identically named .so files.
git archive "$GITHUB_SHA" rust packaging/linux/age-helper/age-sigsum-key.pub | tar -xf - -C "$work"
python3 -I "$base/storage-prepare.py" "$work/rust"
python3 -I "$base/expansion-prepare.py" "$work/rust"
cargo build --locked --offline --manifest-path "$work/rust/Cargo.toml" --target-dir "$work/build" "${models[@]}"
source scripts/ci/signed-task-fixture.sh
uid=$(id -u)
gid=$(id -g)
parent_net=$(readlink /proc/self/ns/net)
parent_mnt=$(readlink /proc/self/ns/mnt)
while IFS=$'\t' read -r id roles mode; do
    root=$(mktemp -d "$work/$id.XXXXXXXX")
    cp "$work/nonce" "$root/nonce"
    approval=$roles
    if [[ $id == afs || $id == icloud ]]; then
        approval=$(jq -ce '. + ["b-out-isolated","r-out-isolated"]' <<< "$roles")
    fi
    library=libmulti_backup_plugin_${id//-/_}.so
    lib=rust/target/release/$library
    if [[ $mode == model ]]; then
        mkdir "$root/original"
        mb_sign_fixture "$id" "$lib" "$root/original" "$roles" "$approval"
        python3 -I "$base/post-recovery.py" "$root/original" "$id"
        mv "$root/original/reinstall.json" "$work/recovered/$id.json"
        cp "$work/build/debug/$library" "$work/variants/$id.so"
        lib=$work/variants/$id.so
    fi
    mb_sign_fixture "$id" "$lib" "$root" "$roles" "$approval"
    python3 -I "$base/post-recovery.py" "$root" "$id"
    if [[ $mode == model ]]; then
        mv "$root/reinstall.json" "$work/recovered/$id.model.json"
    else
        mv "$root/reinstall.json" "$work/recovered/$id.json"
    fi
    python3 -I "$base/laboratory.py" prepare "$id" "$root"
    if [[ $id == github ]]; then bash "$base/remote-prepare.sh" "$root"; fi
    sudo -n /usr/bin/unshare --mount --net --propagation private /usr/bin/env -i \
        PATH=/usr/sbin:/usr/bin:/sbin:/bin MB_PARENT_NET="$parent_net" MB_PARENT_MNT="$parent_mnt" \
        /bin/bash "$base/namespace.sh" "$id" "$root" "$uid" "$gid" </dev/null
    [[ -f $root/observed.json && ! -L $root/observed.json ]]
    mv "$root/observed.json" "$work/records/$id.json"
    rm -rf -- "$root"
done < "$work/plan"
python3 -I "$base/evidence.py" verify "$work"
mkdir role-evidence
mv "$work/verified.json" role-evidence/
