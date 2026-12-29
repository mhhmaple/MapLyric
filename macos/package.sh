#!/bin/sh
# Make MapLyric-macOS.zip for the release page: one app for Apple silicon and Intel Macs
set -e
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=11.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

OUT=target/package
rm -rf "$OUT" MapLyric-macOS.zip
mkdir -p "$OUT"
lipo -create target/aarch64-apple-darwin/release/maplyric target/x86_64-apple-darwin/release/maplyric -output "$OUT/maplyric"
sh bundle.sh "$OUT/maplyric" "$OUT"
codesign --force --sign - "$OUT/MapLyric.app"
ditto -c -k --keepParent "$OUT/MapLyric.app" MapLyric-macOS.zip
echo "Đã tạo macos/MapLyric-macOS.zip / Created macos/MapLyric-macOS.zip"
