#!/bin/sh
# Build MapLyric, run it in the background and start it at login
set -e
cd "$(dirname "$0")"
cargo build --release
DIR="$HOME/Library/Application Support/MapLyric"
PLIST="$HOME/Library/LaunchAgents/com.maple.maplyric.plist"
mkdir -p "$DIR" "$HOME/Library/LaunchAgents"
launchctl bootout "gui/$(id -u)" "$PLIST" 2>/dev/null || true
cp target/release/maplyric "$DIR/maplyric"
cat > "$PLIST" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.maple.maplyric</string>
  <key>ProgramArguments</key><array><string>$DIR/maplyric</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
</dict></plist>
XML
launchctl bootstrap "gui/$(id -u)" "$PLIST"
mkdir -p "$HOME/Applications"
cat > "$HOME/Applications/MapLyric.command" <<CMD
#!/bin/sh
launchctl kickstart "gui/$(id -u)/com.maple.maplyric"
sleep 1
open http://127.0.0.1:47653
CMD
chmod +x "$HOME/Applications/MapLyric.command"
open "$HOME/Applications/MapLyric.command"
echo "Đã cài, MapLyric đang chạy nền. / Installed, MapLyric is running in the background."
