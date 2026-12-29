#!/bin/sh
# Build MapLyric.app, put it in ~/Applications, start it now and at every login
set -e
cd "$(dirname "$0")"
cargo build --release

# stop and clean up older versions
launchctl bootout "gui/$(id -u)/com.maple.maplyric" 2>/dev/null || true
pkill -x maplyric 2>/dev/null || true
rm -f "$HOME/Library/Application Support/MapLyric/maplyric" "$HOME/Applications/MapLyric.command"

mkdir -p "$HOME/Applications"
sh mac/bundle.sh target/release/maplyric "$HOME/Applications"
APP="$HOME/Applications/MapLyric.app"
# sign the whole app for this Mac, so that permissions stay after an update
codesign --force --sign - "$APP"
"$APP/Contents/MacOS/maplyric" --autostart-on
open "$APP"
echo "Đã cài MapLyric vào ~/Applications. / Installed MapLyric in ~/Applications."
