#!/bin/sh
# Optional. Pinned OSS release. No global hook installation.
set -eu
platform=$(uname -s)
case "$platform-$(uname -m)" in
    Linux-x86_64) target=x86_64-unknown-linux-musl; checksum=a28407dc13038bdc9c2a1f5a047b0c636e0c1d495b15523576e2adb992a06a17 ;;
    Darwin-arm64) target=aarch64-apple-darwin; checksum=1959bd6d89a729ccdee176b7141490bbe750820f032c74f29a752576f2495254 ;;
    *) printf '%s\n' 'Supported: Linux x86_64, macOS arm64.' >&2; exit 1 ;;
esac
case "$#:${1-}" in
    0:)
        app_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
        install_dir="$app_dir/dist"
        ;;
    1:--installed)
        if [ -n "${XDG_CONFIG_HOME:-}" ]; then
            install_dir="$XDG_CONFIG_HOME/codex-mini"
        elif [ "$platform" = Darwin ]; then
            install_dir="${HOME:?HOME is required}/Library/Application Support/codex-mini"
        else
            install_dir="${HOME:?HOME is required}/.config/codex-mini"
        fi
        case "$install_dir" in
            /*) ;;
            *) printf '%s\n' 'The installation directory must be absolute.' >&2; exit 1 ;;
        esac
        ;;
    *) printf '%s\n' 'Usage: install-rtk.sh [--installed]' >&2; exit 1 ;;
esac
staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT HUP INT TERM
asset="rtk-oss-$target.tar.gz"
curl --fail --location --proto '=https' --tlsv1.2 \
    "https://github.com/rtk-ai/rtk/releases/download/v1.2.0/$asset" -o "$staging/$asset"
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$staging/$asset" | cut -d ' ' -f 1)
else
    actual=$(shasum -a 256 "$staging/$asset" | cut -d ' ' -f 1)
fi
[ "$actual" = "$checksum" ] || { printf '%s\n' 'Checksum mismatch.' >&2; exit 1; }
tar -xzf "$staging/$asset" -C "$staging" rtk LICENSE
mkdir -p "$install_dir"
install -m 755 "$staging/rtk" "$install_dir/rtk.new"
mv "$install_dir/rtk.new" "$install_dir/rtk"
install -m 644 "$staging/LICENSE" "$install_dir/RTK-LICENSE"
printf '%s\n' 'RTK installed. Restart Mini. Enable Cargo output > RTK filter in Settings for the current project.'
