# MapLyric

**Tiếng Việt** | [English](README.en.md)

Hiện lyric của bài bạn đang nghe lên trạng thái Discord, chạy theo nhạc từng câu.

```
Listening to MapLyric
┌────────┐  Câu lyric đang hát
│  ảnh   │  Tên bài - Nghệ sĩ
└────────┘  02:19 ━━━━━━━───── 03:22
```

Có hai bản, dùng bản nào cũng được:

| | Chạy trên | Tải |
| --- | --- | --- |
| **PC** (Rust) | Windows, macOS | [Tải mã nguồn (.zip)](../../archive/refs/heads/main.zip), rồi xem [hướng dẫn PC](#bản-pc) |
| **Android** (Kotlin) | Android 8 trở lên | [**Tải MapLyric.apk**](https://github.com/mhhmaple/MapLyric/releases/tag/Android) (bản 1.5.1), rồi xem [hướng dẫn Android](#bản-android) |

MapLyric không cần mật khẩu hay token Discord. Nó nói chuyện với app Discord đang mở trên cùng máy.

**Trước khi bắt đầu**, trong Discord vào Cài đặt, tìm mục Activity Privacy hoặc Activity Sharing rồi bật **Share my activity**. Tắt mục này thì không ai thấy trạng thái.

---

## Bản PC

Chạy ngầm, tự mở khi đăng nhập máy. Đọc được Spotify, Apple Music, eSound và các trình phát khác như trình duyệt, VLC, TIDAL.

### Cần có

- Windows hoặc macOS
- App Discord cho máy tính, đang mở và đã đăng nhập. Discord mở bằng trình duyệt không dùng được.
- [Rust](https://www.rust-lang.org/tools/install) bản mới, để build
  - Windows: nếu trình cài Rust hỏi cài thêm Visual Studio C++ Build Tools thì đồng ý.
  - macOS: chạy `xcode-select --install` trước.
- Application ID của một ứng dụng Discord, tạo miễn phí theo [hướng dẫn này](#tạo-ứng-dụng-discord)

### Cài đặt

1. [Tải mã nguồn](../../archive/refs/heads/main.zip), giải nén, mở thư mục `pc`.
2. Mở `src/main.rs` bằng Notepad hoặc TextEdit, tìm dòng dưới đây, dán Application ID vào giữa hai dấu nháy rồi lưu:

   ```rust
   const CLIENT_ID: &str = "";
   ```

   Bạn cũng có thể bỏ qua bước này và dán ID vào trang cài đặt sau khi cài. Chưa có ID thì không hiện gì lên Discord.
3. Cài:
   - **Windows:** bấm đúp `install.bat`.
   - **macOS:** mở Terminal tại thư mục `pc`, chạy `sh install.sh`.

Lần đầu build mất vài phút. Xong sẽ có dòng báo đã cài và MapLyric chạy luôn. Muốn cập nhật hoặc đổi Application ID thì làm lại từ bước 2.

**Trên macOS**, nếu máy hỏi quyền điều khiển Spotify hoặc Music thì bấm **OK**. Mặc định chỉ đọc được hai app này. Muốn đọc cả trình duyệt và app khác thì cài thêm [media-control](https://github.com/ungive/media-control):

```bash
brew tap ungive/media-control
brew install media-control
```

### Cài trên Mac từng bước

1. Mở Terminal và cài công cụ (chỉ lần đầu):

   ```bash
   xcode-select --install
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   Khi trình cài Rust hỏi thì nhấn Enter để chọn mặc định. Xong thì đóng Terminal rồi mở lại.
2. [Tải mã nguồn](../../archive/refs/heads/main.zip) và giải nén.
3. Mở `pc/src/main.rs` bằng TextEdit, dán Application ID vào `CLIENT_ID` rồi lưu.
4. Trong Terminal, gõ `cd ` (có dấu cách), kéo thư mục `pc` vào cửa sổ, nhấn Enter, rồi chạy:

   ```bash
   sh install.sh
   ```

5. Mở app Discord và phát nhạc. Nếu macOS hỏi quyền điều khiển Music hoặc Spotify thì bấm **OK**.

### Sử dụng

Mở Discord, phát nhạc là lyric tự lên. Dừng nhạc thì trạng thái biến mất.

MapLyric có icon tròn màu hồng:

- **Windows:** ở khay hệ thống, cạnh đồng hồ (có thể nằm trong mũi tên `^`). Menu có **Cài đặt**, **Đổi tên**, **Đổi ảnh**, **Mở thư mục** và **Thoát**.
- **macOS:** trên thanh menu, kèm dấu ♪. Menu có **Cài đặt**, **Bật, tắt** và **Thoát**.

### Trang cài đặt

Chọn **Cài đặt** từ icon, hoặc mở `http://127.0.0.1:47653` trên chính máy đó. Tại đây bạn có thể:

- bật, tắt hiện lên Discord
- chọn ngôn ngữ (Tiếng Việt hoặc English)
- đổi tên, ảnh lớn, độ lệch lyric, app cần ẩn và Application ID
- thoát MapLyric

Ảnh dán bằng link được xem trước ngay. Link không tải được thì trang báo lỗi và không cho lưu. Ảnh xem được trên trang vẫn có thể không hiện trên Discord, lúc đó hãy dùng link khác.

Mở lại sau khi thoát: **Windows** mở **MapLyric** trong Start Menu, **macOS** mở `MapLyric.command` trong thư mục `~/Applications`.

### Tuỳ chỉnh

Mọi thứ nằm trong thư mục cài đặt:

- Windows: `%APPDATA%\MapLyric`
- macOS: `~/Library/Application Support/MapLyric`

File nào chưa có thì tự tạo. Sửa xong lưu lại là có hiệu lực, không cần mở lại MapLyric.

| File | Dùng để |
| --- | --- |
| `name.txt` | Tên hiện khi rê chuột vào icon nhỏ, ví dụ "Mình đang nghe trên Spotify". Tối đa 32 ký tự. |
| `image.txt` | Ảnh lớn: link `https` tới ảnh PNG, JPG, GIF, hoặc tên ảnh trong ứng dụng Discord của bạn. Để trống thì dùng ảnh `logo`. |
| `lang.txt` | Ngôn ngữ: `vi` (mặc định) hoặc `en`. |
| `client_id.txt` | Application ID dùng thay cho ID trong mã nguồn. |
| `offset.txt` | Chỉnh lệch lyric, tính bằng giây. `1` là sớm hơn 1 giây, `-1` là trễ hơn. |
| `ignore.txt` | App không muốn hiện, mỗi dòng một tên, ví dụ `chrome` hoặc `vlc`. |
| `lyrics/Tên bài - Nghệ sĩ.lrc` | Lyric của riêng bạn. Thay các ký tự `\ / : * ? " < > \|` bằng `_`. Phần tên trước `.lrc` dài quá 60 ký tự thì cắt còn 60. Phát lại bài để nạp. |
| `cache/` | Lyric đã tải, tự xoá sau 7 ngày. Lyric sai bài thì xoá file tương ứng rồi phát lại. |

### Lỗi thường gặp

| Hiện tượng | Cách xử lý |
| --- | --- |
| Không hiện gì trên Discord | Kiểm tra theo thứ tự: đã điền `CLIENT_ID` và cài lại, app Discord đang mở, **Share my activity** đã bật, trạng thái không để Ẩn. |
| Hiện tên bài mà không có lyric | LRCLIB chưa có lyric đồng bộ cho bài đó, bạn có thể tự thêm file `.lrc`. Nội dung dài hơn 15 phút không được tìm lyric. |
| Ảnh ra dấu "?" hoặc trống | Ứng dụng Discord của bạn thiếu ảnh, xem [bảng tên ảnh](#tạo-ứng-dụng-discord). Ảnh mới tải lên có thể mất vài phút mới dùng được. |
| Báo không tìm thấy `cargo` | Cài Rust, rồi mở lại cửa sổ hoặc khởi động lại máy. |
| Lỗi khi build | Chạy `rustup update` rồi cài lại. |

### Gỡ cài đặt

**Windows:** bấm **Thoát** ở icon khay hệ thống, xoá lối tắt MapLyric trong Start Menu, rồi chạy trong PowerShell:

```powershell
Remove-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" MapLyric
Remove-Item "$env:APPDATA\MapLyric" -Recurse
```

**macOS:**

```bash
launchctl bootout "gui/$(id -u)" ~/Library/LaunchAgents/com.maple.maplyric.plist
rm ~/Library/LaunchAgents/com.maple.maplyric.plist
rm ~/Applications/MapLyric.command
rm -r ~/Library/Application\ Support/MapLyric
```

Cả hai cách đều xoá luôn cài đặt và file `.lrc` của bạn.

---

## Bản Android

### Cần có

- Android 8 trở lên
- App Discord bản mới, cài trên cùng điện thoại và đã đăng nhập
- App Spotify hoặc Apple Music

### Cài đặt

1. Trên điện thoại, mở [**trang tải bản Android**](https://github.com/mhhmaple/MapLyric/releases/tag/Android), bấm **MapLyric.apk** ở mục **Assets**, tải xong thì mở file để cài. Nếu máy hỏi, cho phép trình duyệt cài ứng dụng không rõ nguồn gốc. Play Protect có thể cảnh báo vì app không đến từ CH Play.
2. Mở MapLyric và gạt công tắc trên cùng.
3. Ở mục **Đọc bài đang phát**, bấm **Cấp quyền**. Android gọi quyền này là "truy cập thông báo". MapLyric chỉ dùng nó để biết bài đang phát, không đọc nội dung thông báo.
4. Ở mục **Chạy khi tắt màn hình**, bấm **Cho phép**.
5. Nếu thấy nút **Mở Discord và kết nối**, bấm vào và chờ khoảng 10 giây.
6. Bấm **Gửi thử lên Discord** rồi mở hồ sơ Discord để xem.

**Công tắc quyền bị mờ (Android 13 trở lên)?** Thử gạt công tắc một lần để Android báo bị chặn, rồi vào Thông tin ứng dụng của MapLyric, bấm dấu ⋮ ở góc trên, chọn **Cho phép cài đặt bị hạn chế** và cấp quyền lại.

**Máy Xiaomi, Redmi, POCO, OPPO, vivo** hay tự tắt app chạy nền. Bật **Tự khởi chạy** và chọn pin **Không hạn chế** cho cả MapLyric lẫn Discord.

### Sử dụng

Phát nhạc là lyric tự lên Discord. Dừng nhạc khoảng 3 giây thì trạng thái biến mất.

- **Lyric bị lệch:** bấm **Sớm hơn** hoặc **Trễ hơn** ở mục Độ lệch lyric.
- **Lyric sai bài:** bấm **Tìm lại lyric**, hoặc **Nhập file .lrc** trong lúc bài đó đang phát.
- **Đổi ảnh:** bấm **Ảnh trên Discord**, có 3 kiểu:
  - ảnh bìa của bài đang phát, tự đổi theo bài
  - ảnh trong máy (cắt ngay trong app) hoặc ảnh từ link
  - ảnh trong ứng dụng Discord của bạn

> [!WARNING]
> Discord chỉ hiện ảnh có link công khai, nên ảnh chọn từ máy sẽ được đưa lên catbox.moe (dự phòng là x0.at) và đi qua wsrv.nl để thu nhỏ. Ai có link đều xem được và bạn không tự xoá được. Đừng dùng ảnh riêng tư.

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

Bản PC bắt buộc có. Bản Android có sẵn rồi, chỉ cần làm khi bạn muốn đổi tên ở dòng "Listening to ..." hoặc dùng bộ ảnh riêng.

1. Vào [Discord Developer Portal](https://discord.com/developers/applications), bấm **New Application** và đặt tên.
2. Ở trang **General Information**, chép **Application ID**.
3. Vào **Rich Presence**, **Art Assets**, tải ảnh lên. Bản PC cần đúng các tên này:

   | Tên ảnh | Dùng làm |
   | --- | --- |
   | `logo` | ảnh lớn, và icon nhỏ khi nghe bằng app khác |
   | `spotify` | icon nhỏ khi nghe Spotify |
   | `applemusic` | icon nhỏ khi nghe Apple Music |
   | `esound` | icon nhỏ khi nghe eSound |

   Bản Android dùng tên nào cũng được, bạn chọn ảnh trong app.
4. Dán Application ID vào `CLIENT_ID` trong `pc/src/main.rs` (PC), hoặc vào mục **Discord Client ID** trong app (Android).

Application ID không phải mật khẩu, để lộ cũng không sao.

## Lyric lấy từ đâu

Theo thứ tự: file `.lrc` của bạn, bản đã lưu trên máy, rồi [LRCLIB](https://lrclib.net). Bản Android tìm thêm ở NetEase nếu LRCLIB không có. Các trang này nhận tên bài và nghệ sĩ để tìm. Muốn góp lyric cho bài còn thiếu thì đăng lên LRCLIB.

## Cấu trúc kho

```
pc/         bản Windows và macOS, viết bằng Rust
android/    bản Android, viết bằng Kotlin, cách build ở android/README.md
```

MapLyric là dự án cá nhân, không liên quan đến Discord, Spotify hay Apple.
