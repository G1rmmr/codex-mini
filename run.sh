#!/bin/sh
set -eu
app_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -x "$app_dir/dist/moru" ]; then
    exec "$app_dir/dist/moru" "$@"
fi
if [ -x "$app_dir/target/release/moru" ]; then
    exec "$app_dir/target/release/moru" "$@"
fi
printf '%s\n' 'Build first: cargo build --release --locked' >&2
exit 1
