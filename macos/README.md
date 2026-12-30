# MapLyric cho macOS

Mã nguồn bản macOS, viết bằng Rust. Cần macOS 11 trở lên. Chỉ muốn dùng app thì [tải bản dựng sẵn](https://github.com/mhhmaple/MapLyric/releases/latest), không cần build.

## Build và cài vào máy

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
# mở lại Terminal rồi chạy
git clone https://github.com/mhhmaple/MapLyric.git
cd MapLyric/macos
sh install.sh
```

MapLyric được cài vào `~/Applications` và tự chạy khi đăng nhập.

## Tạo file zip để phát hành

```bash
MAPLYRIC_CLIENT_ID=<Application ID> sh package.sh
```

Lệnh này tạo `MapLyric-macOS.zip`, chạy được cả máy chip Apple lẫn Intel. Đưa file đó vào release, đừng đưa vào mã nguồn, rồi chạy `make-version.py` như hướng dẫn ở [README chính](../README.md#phát-hành-bản-mới) để app của mọi người biết có bản mới. Bỏ `MAPLYRIC_CLIENT_ID` thì app vẫn chạy, nhưng người dùng phải tự nhập Application ID trong **Cài đặt**.

App chỉ được ký tạm (ad-hoc), chưa được Apple xác minh, nên lần đầu mở macOS sẽ chặn. Cách mở nằm trong [README chính](../README.md#cài-trên-macos).

## Trong thư mục này

| File | Dùng để |
| --- | --- |
| `src/` | Mã nguồn. Riêng macOS có `mac_tray.rs` (icon trên thanh menu), `autostart.rs` (tự chạy khi đăng nhập) và phần đọc nhạc trong `player.rs`. |
| `assets/` | Phông chữ và icon |
| `Info.plist` | Thông tin app: tên, icon, quyền đọc Spotify và Music |
| `bundle.sh` | Ghép file chạy, icon và `Info.plist` thành `MapLyric.app` |
| `install.sh` | Build rồi cài vào máy |
| `package.sh` | Build rồi tạo file zip để phát hành |

`src/` giống hệt `../pc/src`. Sửa một bên thì chép sang bên kia để hai bản không lệch nhau.
