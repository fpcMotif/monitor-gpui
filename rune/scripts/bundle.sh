#!/bin/sh
set -eu
profile=${1:-debug}
case "$profile" in debug|release) ;; *) echo 'Expected debug or release' >&2; exit 2;; esac
cd "$(dirname "$0")/.."
binary="target/$profile/monitor-rune"
test -x "$binary" || { echo "Build missing: $binary" >&2; exit 1; }
bundle="target/Monitor Rune.app"
mkdir -p "$bundle/Contents/MacOS"
install -m 755 "$binary" "$bundle/Contents/MacOS/monitor-rune"
install -m 644 packaging/Info.plist "$bundle/Contents/Info.plist"
echo "$PWD/$bundle"
