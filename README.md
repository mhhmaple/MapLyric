# MapLyric

**Tiếng Việt** | [English](README.en.md)

Hiện lyric của bài bạn đang nghe lên trạng thái Discord, chạy theo nhạc từng câu.

```
Listening to MapLyric
┌────────┐  Câu lyric đang hát
│  ảnh   │  Tên bài - Nghệ sĩ
└────────┘  02:19 ━━━━━━━───── 03:22
```

Chọn bản hợp với máy của bạn:

| | Chạy trên | Tải |
| --- | --- | --- |
| **Windows** (Rust) | Windows 10 trở lên | [**Tải maplyric.exe**](https://github.com/mhhmaple/MapLyric/releases/latest), rồi xem [hướng dẫn PC](#bản-pc) |
| **macOS** (Rust) | macOS 11 trở lên | [**Tải MapLyric-macOS.zip**](https://github.com/mhhmaple/MapLyric/releases/latest), rồi xem [hướng dẫn PC](#bản-pc) |
| **Android** (Kotlin) | Android 8 trở lên | [**Tải MapLyric.apk**](https://github.com/mhhmaple/MapLyric/releases/latest), rồi xem [hướng dẫn Android](#bản-android) |

MapLyric không cần mật khẩu hay token Discord. Nó nói chuyện với app Discord đang mở trên cùng máy.

**Trước khi bắt đầu**, trong Discord vào Cài đặt, tìm mục Activity Privacy hoặc Activity Sharing rồi bật **Share my activity**. Tắt mục này thì không ai thấy trạng thái.

---

## Bản PC

App có cửa sổ riêng, viết hoàn toàn bằng Rust. Đọc được Spotify, Apple Music, eSound và các trình phát khác như trình duyệt, VLC, TIDAL.

Cần có app Discord cho máy tính, đang mở và đã đăng nhập. Discord mở bằng trình duyệt không dùng được.

### Cài trên Windows

1. Mở [**trang tải bản Windows**](https://github.com/mhhmaple/MapLyric/releases/latest), bấm **maplyric.exe** ở mục **Assets**.
2. Để file ở một thư mục cố định rồi bấm đúp để mở. Windows có thể cảnh báo vì app chưa được ký: bấm **More info**, rồi **Run anyway**.
3. Muốn app tự mở cùng máy thì vào **Cài đặt**, bật **Tự chạy khi mở máy**.

Đang dùng bản cũ thì chỉ cần mở file mới, nó tự thay bản đang chạy và giữ nguyên cài đặt.

### Cài trên macOS

Cần macOS 11 trở lên, chạy được cả máy chip Apple lẫn Intel.

1. Mở [**trang tải bản macOS**](https://github.com/mhhmaple/MapLyric/releases/latest), bấm **MapLyric-macOS.zip** ở mục **Assets**, rồi bấm đúp file zip để giải nén.
2. Kéo **MapLyric** vào thư mục **Applications** (Ứng dụng).
3. Mở MapLyric. App chưa được Apple xác minh nên lần đầu macOS sẽ chặn: bấm **Done**, vào **System Settings**, **Privacy & Security**, kéo xuống và bấm **Open Anyway**. Nếu máy báo app bị hỏng, chạy lệnh này trong Terminal rồi mở lại:

   ```bash
   xattr -dr com.apple.quarantine /Applications/MapLyric.app
   ```

4. Khi macOS hỏi quyền điều khiển Spotify hoặc Music thì bấm **OK**. Lỡ bấm từ chối thì app có nút mở đúng trang để bật lại.
5. Muốn app tự mở cùng máy thì vào **Cài đặt**, bật **Tự chạy khi mở máy**.

Mặc định chỉ đọc được Spotify và Music. Muốn đọc cả trình duyệt và app khác thì cài thêm [media-control](https://github.com/ungive/media-control):

```bash
brew tap ungive/media-control
brew install media-control
```

### Sử dụng

Mở Discord, phát nhạc là lyric tự lên. Dừng nhạc thì trạng thái biến mất.

- **Đang phát:** xem trước trạng thái Discord và lyric chạy theo nhạc. Bấm **Tìm lại lyric** nếu muốn tải lại, **Autosync** hoặc **Chỉnh tay** nếu lyric bị lệch.
- **Cài đặt:** đổi tên, tên trạng thái, ảnh lớn, Application ID và ngôn ngữ (Tiếng Việt hoặc English).
- **Hướng dẫn:** cách dùng, xem ngay trong app.
- **Công tắc ở góc trên:** bật, tắt hiện lên Discord.

Đóng cửa sổ thì MapLyric vẫn chạy ngầm. Muốn mở lại, bấm icon tròn màu hồng ở khay hệ thống (Windows, có thể nằm trong mũi tên `^`) hoặc trên thanh menu (macOS). Muốn tắt hẳn, chọn **Thoát** ở icon đó hoặc trong **Cài đặt**.

### Căn lyric cho khớp

**Autosync**, dùng khi lyric lệch, ví dụ nghe video có đoạn mở đầu dài:

1. Bấm **Autosync** ở trang **Đang phát**.
2. Ca sĩ vừa cất giọng ở câu nào thì bấm ngay câu đó trong danh sách.
3. Câu tô hồng chạy đúng theo nhạc thì bấm **Xong**. Chưa đúng thì **Căn lại** hoặc **Hoàn tác**.

App nhớ cho từng bài, lần sau tự khớp. App cũng tự chọn bản lyric có độ dài khớp nhất và tự giữ nhịp khi trình phát báo sai vị trí.

**Chỉnh tay**, dùng khi chỉ còn lệch một chút:

| Bạn thấy | Bấm |
| --- | --- |
| Lyric chạy trước nhạc | −0,5 hoặc −0,1 |
| Lyric chạy sau nhạc | +0,5 hoặc +0,1 |
| Trong app đúng nhưng trên Discord tới muộn | tăng **Độ trễ của Discord** |
| Trong app đúng nhưng trên Discord tới sớm | giảm **Độ trễ của Discord** |

**Độ trễ của Discord** dùng cho mọi bài, mặc định 1,5 giây. Discord giới hạn số lần cập nhật nên bài hát nhanh có thể bị bỏ bớt vài câu.

### Đổi tên và ảnh

**Tên trạng thái:** phần sau chữ "Listening to" trên Discord. Có thể ghi `{song}`, `{artist}` hoặc `{app}` để tự điền theo bài đang nghe.

**Đổi ảnh lớn:** trong **Cài đặt**, bấm **Chọn ảnh từ máy**, kéo và phóng to cho vừa khung rồi bấm **Tải lên và dùng**. Ảnh GIF vẫn chuyển động. Bạn cũng có thể dán link ảnh, hoặc ghi tên ảnh trong ứng dụng Discord của bạn.

> [!WARNING]
> Discord chỉ hiện ảnh có link công khai, nên ảnh chọn từ máy sẽ được đưa lên freeimage.host (dự phòng là catbox.moe, pomf.lain.la, qu.ax) và đi qua wsrv.nl. Ai có link đều xem được và bạn không tự xoá được. Đừng dùng ảnh riêng tư.

**Logo app đang nghe** hiện ở góc ảnh lớn. Có sẵn logo cho Spotify, Apple Music, eSound, YouTube Music, SoundCloud, Deezer, TIDAL và các trình duyệt phổ biến.

### Cập nhật

MapLyric tự kiểm tra bản mới trên GitHub mỗi 6 giờ và báo khi có. App tự cài lúc bạn không phát nhạc và cửa sổ đang đóng, xong sẽ có thông báo. Muốn cài ngay thì bấm **Cập nhật ngay** trong app. Muốn tự quyết định thì tắt **Tự cài bản mới** trong **Cài đặt**.

Trên macOS, sau mỗi lần cập nhật máy có thể hỏi lại quyền điều khiển Spotify hoặc Music, vì app chưa được Apple xác minh.

### Tự build

**Windows:** cài [Rust](https://www.rust-lang.org/tools/install) (nếu trình cài hỏi thêm Visual Studio C++ Build Tools thì đồng ý), [tải mã nguồn](../../archive/refs/heads/main.zip), mở thư mục `pc` rồi bấm đúp `install.bat`.

**macOS:** mở Terminal và chạy các lệnh sau. Xong thì MapLyric nằm trong `~/Applications` và tự chạy khi đăng nhập.

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
# mở lại Terminal, tải và giải nén mã nguồn, rồi vào thư mục macos
sh install.sh
```

Bản tự build chưa có Application ID: dán vào **Cài đặt** trong app, hoặc điền vào `CLIENT_ID` ở đầu file `src/main.rs` trước khi build.

### Tuỳ chỉnh

Những thứ thường dùng đều đổi được trong app. Chúng được lưu thành file trong thư mục cài đặt:

- Windows: `%APPDATA%\MapLyric`
- macOS: `~/Library/Application Support/MapLyric`

File nào chưa có thì tự tạo. Sửa xong lưu lại là có hiệu lực, không cần mở lại MapLyric.

| File | Dùng để |
| --- | --- |
| `name.txt` | Tên hiện khi rê chuột vào icon nhỏ, ví dụ "Mình đang nghe trên Spotify". Tối đa 32 ký tự. |
| `image.txt` | Ảnh lớn: link `https` tới ảnh PNG, JPG, GIF, hoặc tên ảnh trong ứng dụng Discord của bạn. Để trống thì dùng ảnh `logo`. |
| `activity.txt` | Tên trạng thái, phần sau chữ "Listening to". |
| `sync.json` | Độ lệch autosync đã nhớ của từng bài. |
| `lang.txt` | Ngôn ngữ: `vi` (mặc định) hoặc `en`. |
| `client_id.txt` | Application ID dùng thay cho ID có sẵn trong app. |
| `offset.txt` | Cộng thêm vào **Độ trễ của Discord**, tính bằng giây. `1` là gửi sớm hơn 1 giây. |
| `ignore.txt` | Không bắt buộc. App mà bạn không muốn MapLyric đọc, mỗi dòng một tên, ví dụ `chrome` để video trên Chrome không hiện lên Discord. |
| `lyrics/Tên bài - Nghệ sĩ.lrc` | Lyric của riêng bạn. Thay các ký tự `\ / : * ? " < > \|` bằng `_`. Phần tên trước `.lrc` dài quá 60 ký tự thì cắt còn 60. Phát lại bài để nạp. |
| `cache/` | Lyric đã tải, tự xoá sau 7 ngày. Nút **Tìm lại lyric** xoá file của bài đang phát rồi tải lại. |

### Lỗi thường gặp

| Hiện tượng | Cách xử lý |
| --- | --- |
| Không hiện gì trên Discord | Kiểm tra theo thứ tự: app Discord đang mở, app không báo thiếu Application ID, công tắc ở góc trên đang bật, **Share my activity** đã bật, trạng thái không để Ẩn. |
| App ghi "Chưa tải được lyric" | Mạng chập chờn hoặc trang lyric đang chậm. App tự thử lại sau vài giây, không cần làm gì. |
| Hiện tên bài mà không có lyric | LRCLIB và NetEase chưa có lyric đồng bộ cho bài đó, bạn có thể tự thêm file `.lrc`. Nội dung dài hơn 15 phút không được tìm lyric. |
| Ảnh ra dấu "?" hoặc trống | Chờ khoảng 10 giây. Nếu vẫn vậy, chọn lại ảnh từ máy hoặc dùng link khác. Ảnh mới thêm vào ứng dụng Discord có thể mất vài phút mới dùng được. |
| Không tải ảnh lên được | App ghi lý do từng trang từ chối. Thử lại sau, hoặc tự tải ảnh lên một trang chứa ảnh rồi dán link vào **Cài đặt**. |
| App báo Discord không nhận Application ID | Kiểm tra lại ID trong **Cài đặt**, hoặc xoá đi để dùng ID có sẵn. |
| Không mở được cửa sổ | Cập nhật driver card màn hình. Phần chạy ngầm vẫn gửi lyric bình thường. |
| Báo không tìm thấy `cargo` | Cài Rust, rồi mở lại cửa sổ hoặc khởi động lại máy. |
| Lỗi khi build | Chạy `rustup update` rồi cài lại. |

### Gỡ cài đặt

**Windows:** tắt **Tự chạy khi mở máy**, bấm **Thoát**, xoá `maplyric.exe` và thư mục `%APPDATA%\MapLyric`. Nếu cài bằng `install.bat` thì xoá thêm lối tắt trong Start Menu. Hoặc bấm **Thoát** rồi chạy trong PowerShell:

```powershell
Remove-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" MapLyric
Remove-Item "$env:APPDATA\MapLyric" -Recurse
```

**macOS:** tắt **Tự chạy khi mở máy**, bấm **Thoát MapLyric**, rồi kéo MapLyric trong Applications vào Thùng rác. Muốn xoá cả cài đặt thì chạy:

```bash
rm -f ~/Library/LaunchAgents/com.maple.maplyric.plist
rm -r ~/Library/Application\ Support/MapLyric
```

Các lệnh trên xoá luôn cài đặt và file `.lrc` của bạn.

---

## Bản Android

### Cần có

- Android 8 trở lên
- App Discord bản mới, cài trên cùng điện thoại và đã đăng nhập
- Một trong các app nhạc: Spotify, Apple Music, YouTube Music, eSound, SoundCloud, Deezer, TIDAL, Zing MP3, NhacCuaTui

### Cài đặt

1. Trên điện thoại, mở [**trang tải bản Android**](https://github.com/mhhmaple/MapLyric/releases/latest), bấm **MapLyric.apk** ở mục **Assets**, tải xong thì mở file để cài. Nếu máy hỏi, cho phép trình duyệt cài ứng dụng không rõ nguồn gốc. Play Protect có thể cảnh báo vì app không đến từ CH Play.
2. Mở MapLyric và gạt công tắc trên cùng.
3. Ở mục **Đọc bài đang phát**, bấm **Cấp quyền**. Android gọi quyền này là "truy cập thông báo". MapLyric chỉ dùng nó để biết bài đang phát, không đọc nội dung thông báo.
4. Ở mục **Chạy khi tắt màn hình**, bấm **Cho phép**.
5. Nếu thấy nút **Mở Discord và kết nối**, bấm vào và chờ khoảng 10 giây.
6. Bấm **Gửi thử lên Discord** rồi mở hồ sơ Discord để xem.

**Công tắc quyền bị mờ (Android 13 trở lên)?** Thử gạt công tắc một lần để Android báo bị chặn, rồi vào Thông tin ứng dụng của MapLyric, bấm dấu ⋮ ở góc trên, chọn **Cho phép cài đặt bị hạn chế** và cấp quyền lại.

**Máy Xiaomi, Redmi, POCO, OPPO, vivo** hay tự tắt app chạy nền. Bật **Tự khởi chạy** và chọn pin **Không hạn chế** cho cả MapLyric lẫn Discord.

### Sử dụng

Phát nhạc là lyric tự lên Discord. Dừng nhạc khoảng 3 giây thì trạng thái biến mất.

- **Lyric bị lệch:** bấm **Lyric lệch? Căn lại**, rồi bấm **Autosync** và chạm vào câu đang hát. App nhớ cho từng bài. Còn lệch một chút thì chỉnh tay bằng −0,5, −0,1, +0,1, +0,5 như [bản PC](#căn-lyric-cho-khớp).
- **Trong app đúng nhưng trên Discord tới muộn hoặc sớm:** cũng ở màn hình đó, tăng hoặc giảm **Độ trễ của Discord**.
- **Lyric sai bài:** bấm **Tìm lại lyric**, hoặc **Nhập file .lrc** trong lúc bài đó đang phát.
- **Đổi ảnh:** bấm **Ảnh trên Discord**, có 3 kiểu:
  - ảnh bìa của bài đang phát, tự đổi theo bài
  - ảnh trong máy (cắt ngay trong app, GIF vẫn chuyển động) hoặc ảnh từ link
  - ảnh trong ứng dụng Discord của bạn
- **Tên trạng thái:** đổi phần sau chữ "Listening to". Ghi `{song}`, `{artist}` hoặc `{app}` để tự điền theo bài.
- **English:** bật ở cuối mục Tuỳ chọn để đổi app sang tiếng Anh.

> [!WARNING]
> Discord chỉ hiện ảnh có link công khai, nên ảnh chọn từ máy sẽ được đưa lên freeimage.host (dự phòng là catbox.moe, pomf.lain.la, qu.ax) và đi qua wsrv.nl để thu nhỏ. Ai có link đều xem được và bạn không tự xoá được. Đừng dùng ảnh riêng tư.

### Lỗi thường gặp

**App ghi "Discord đã nhận" nhưng hồ sơ không hiện gì**

Discord cho Android từ bản 358 có [lỗi](https://github.com/kawaiiDango/pano-scrobbler/issues/1085): nếu bị tắt rồi được đánh thức dưới nền, nó vẫn báo thành công nhưng không hiện trạng thái. Cách gỡ:

1. Trong MapLyric, bấm **Không hiện trên Discord?**, rồi **Cài đặt Discord**, rồi **Buộc dừng**.
2. Quay lại MapLyric, bấm **Mở Discord và kết nối**.
3. Chờ khoảng 10 giây rồi phát nhạc.

Sau đó đừng vuốt tắt Discord khỏi danh sách ứng dụng gần đây.

**Ảnh ra dấu "?"**

Vào **Ảnh trên Discord**, bấm **Discord hiện dấu "?": thử cách khác**, chờ khoảng 10 giây rồi xem lại. Có 3 cách gửi, bấm thêm để thử lần lượt. Nếu vẫn không được, dùng ảnh trong ứng dụng Discord của bạn.

**Lỗi khác**

Bấm **Xem nhật ký**, **Sao chép**, rồi [mở issue](../../issues) và dán vào.

---

## Tạo ứng dụng Discord

Bản tự build bắt buộc có. Các bản tải về có sẵn rồi, chỉ cần làm khi bạn muốn dùng bộ ảnh riêng.

1. Vào [Discord Developer Portal](https://discord.com/developers/applications), bấm **New Application** và đặt tên.
2. Ở trang **General Information**, chép **Application ID**.
3. Vào **Rich Presence**, **Art Assets**, tải ảnh lên. Bản PC tự có ảnh dự phòng, muốn thay bằng ảnh của bạn thì đặt đúng các tên này:

   | Tên ảnh | Dùng làm |
   | --- | --- |
   | `logo` | ảnh lớn mặc định, và icon nhỏ khi nghe bằng app chưa có logo |
   | `spotify` | icon nhỏ khi nghe Spotify |
   | `applemusic` | icon nhỏ khi nghe Apple Music |
   | `esound` | icon nhỏ khi nghe eSound |

   Bản Android dùng tên nào cũng được, bạn chọn ảnh trong app.
4. Dán Application ID vào **Cài đặt** trong app (PC), hoặc vào mục **Discord Client ID** trong app (Android).

Application ID không phải mật khẩu, để lộ cũng không sao.

## Lyric lấy từ đâu

Theo thứ tự: file `.lrc` của bạn, bản đã lưu trên máy, rồi [LRCLIB](https://lrclib.net), cuối cùng là NetEase. Các trang này nhận tên bài và nghệ sĩ để tìm. Muốn góp lyric cho bài còn thiếu thì đăng lên LRCLIB.

## Phát hành bản mới

1. Tăng số phiên bản ở `pc/Cargo.toml`, `macos/Cargo.toml` và `android/app/build.gradle.kts` (cả `versionCode`), rồi build ba file `maplyric.exe`, `MapLyric-macOS.zip`, `MapLyric.apk`.
2. Sửa mục `notes` trong `version.json` thành các thay đổi của bản mới.
3. Để ba file trong cùng một thư mục rồi chạy `python make-version.py <thư mục đó>`. Lệnh này ghi phiên bản và mã SHA-256 của từng file vào `version.json`.
4. Tạo release mới, đính kèm đúng ba file đó, giữ nguyên tên.
5. Đẩy mã nguồn lên nhánh `main`, có cả `version.json`.

App chỉ báo có bản mới khi `version.json` ghi phiên bản cao hơn và trong các release có file đúng mã SHA-256. File sai hoặc cũ thì app bỏ qua.

## Cấu trúc kho

```
pc/         bản Windows, viết bằng Rust
macos/      bản macOS, viết bằng Rust, cách build ở macos/README.md
android/    bản Android, viết bằng Kotlin, cách build ở android/README.md
version.json     phiên bản mới nhất, app đọc file này để biết có bản mới
make-version.py  cập nhật version.json khi phát hành
```

MapLyric là dự án cá nhân, không liên quan đến Discord, Spotify hay Apple.
