"""Ghi phiên bản và mã SHA-256 của các file phát hành vào version.json.
Writes the version and SHA-256 of the release files to version.json.

python make-version.py <thư mục có maplyric.exe, MapLyric-macOS.zip, MapLyric.apk>
"""
import hashlib
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FILES = {
    "windows": ("maplyric.exe", "pc/Cargo.toml", r'^version = "([\d.]+)"'),
    "macos": ("MapLyric-macOS.zip", "macos/Cargo.toml", r'^version = "([\d.]+)"'),
    "android": ("MapLyric.apk", "android/app/build.gradle.kts", r'versionName = "([\d.]+)"'),
}

if len(sys.argv) != 2:
    sys.exit(__doc__)
folder = Path(sys.argv[1])
target = HERE / "version.json"
data = json.loads(target.read_text(encoding="utf-8")) if target.exists() else {}
for platform, (name, source, pattern) in FILES.items():
    file = folder / name
    if not file.exists():
        print(f"{name}: không có, giữ nguyên / missing, left as it is")
        continue
    version = re.search(pattern, (HERE / source).read_text(encoding="utf-8"), re.M).group(1)
    data[platform] = {"version": version, "file": name, "sha256": hashlib.sha256(file.read_bytes()).hexdigest()}
    print(f"{name}: {version}")
data.setdefault("notes", {"vi": [], "en": []})
target.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
