#!/bin/sh
# Build và cài MapLyric chạy nền, tự mở khi đăng nhập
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
  <key>KeepAlive</key><true/>
</dict></plist>
XML
launchctl bootstrap "gui/$(id -u)" "$PLIST"
echo "Đã cài. MapLyric đang chạy nền."
