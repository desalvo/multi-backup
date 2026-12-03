#!/usr/bin/env bash
# Build the small native Hadoop recovery helper using the installed trusted SDK.
set -euo pipefail
umask 077
target="${1:?Absolute new output jar required}"
[[ "$target" == /* && "$target" == *.jar && ! -e "$target" && ! -L "$target" ]]
source="$(cd "$(dirname "$0")" && pwd)/MultiBackupHdfsRestore.java"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
javac -source 8 -target 8 -classpath "$(hadoop classpath --glob)" -d "$work" "$source"
jar cf "$work/helper.jar" -C "$work" MultiBackupHdfsRestore.class
ln -T "$work/helper.jar" "$target" 2>/dev/null || (set -o noclobber; cat "$work/helper.jar" > "$target")
chmod 0600 "$target"
sha256sum "$target"
