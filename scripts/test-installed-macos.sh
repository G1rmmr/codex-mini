#!/bin/bash
# Install the release DMG and exercise Finder's reopen event in the runner's GUI session.
set -euo pipefail
image=$1
test -s "$image"
work=$(mktemp -d)
mount="$work/image"
app="/Applications/Codex Mini.app"
test ! -e "$app"
mkdir "$mount"
pid=
installed=false
cleanup() {
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then kill "$pid" || true; fi
    if $installed; then rm -rf "$app"; fi
    if mount | grep -Fq " on $mount "; then hdiutil detach "$mount"; fi
    rm -rf "$work"
}
trap cleanup EXIT
swiftc scripts/macos-window-check.swift -o "$work/window-check"
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$image"
ditto "$mount/Codex Mini.app" "$app"
installed=true
hdiutil detach "$mount"
codesign --verify --deep --strict "$app"
open -a "$app" --env "XDG_CONFIG_HOME=$work/profile" --env "CODEX_MINI_CODEX=$work/unused-cli"
for _ in {1..120}; do
    pid=$(pgrep -x codex-mini || true)
    if [[ "$pid" =~ ^[0-9]+$ ]]; then
        initial=$("$work/window-check" visible "$pid")
        [[ -n "$initial" ]] && break
    fi
    sleep 0.25
done
test -n "${initial:-}"
"$work/window-check" close "$pid"
for _ in {1..80}; do
    [[ -z $("$work/window-check" visible "$pid") ]] && break
    sleep 0.25
done
test -z "$("$work/window-check" visible "$pid")"
kill -0 "$pid"
open -a "$app"
for _ in {1..80}; do
    [[ $("$work/window-check" visible "$pid") == "$initial" ]] && break
    sleep 0.25
done
test "$(pgrep -x codex-mini)" = "$pid"
test "$("$work/window-check" visible "$pid")" = "$initial"
echo "Restored installed application PID $pid and window $initial"
kill "$pid"
for _ in {1..80}; do kill -0 "$pid" 2>/dev/null || break; sleep 0.25; done
! kill -0 "$pid" 2>/dev/null || exit 1
pid=
rm -rf "$app"
test ! -e "$app"
installed=false
echo "DMG installed, GUI closed and restored, application removed"
