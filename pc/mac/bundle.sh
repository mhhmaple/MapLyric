#!/bin/sh
# Usage: sh mac/bundle.sh <maplyric binary> <folder>   puts MapLyric.app in the folder
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$2/MapLyric.app"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$HERE/../Cargo.toml" | head -1)"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$1" "$APP/Contents/MacOS/maplyric"
chmod 755 "$APP/Contents/MacOS/maplyric"
cp "$HERE/icon.icns" "$APP/Contents/Resources/icon.icns"
sed "s/VERSION/$VERSION/g" "$HERE/Info.plist" > "$APP/Contents/Info.plist"
