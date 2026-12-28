# MapLyric

Hiện lyric của bài bạn đang nghe trên **Spotify** hoặc **Apple Music** lên trạng thái Discord, chạy theo nhạc từng câu.

```
Listening to MapLyric
┌────────┐  Câu lyric đang hát
│  ảnh   │  Tên bài - Nghệ sĩ
└────────┘  02:19 ━━━━━━━───── 03:22
```

Có hai bản, dùng bản nào cũng được:

| | Chạy trên | Tải |
| --- | --- | --- |
| **PC** | Windows, macOS | [Tải mã nguồn (.zip)](../../archive/refs/heads/main.zip), rồi xem [hướng dẫn PC](#bản-pc) |
| **Android** | Android 8 trở lên | [**Tải MapLyric.apk**](../../raw/main/download/MapLyric.apk) (bản 1.5.1), rồi xem [hướng dẫn Android](#bản-android) |

MapLyric không cần mật khẩu hay token Discord. Nó nói chuyện với app Discord đang mở trên cùng máy.

**Trước khi bắt đầu**, trong Discord vào Cài đặt, tìm mục Activity Privacy hoặc Activity Sharing rồi bật **Share my activity**. Tắt mục này thì không ai thấy trạng thái.

---

## Bản PC

### Cần có

- Windows hoặc macOS
- [Python](https://www.python.org/downloads/) 3.9 trở lên. Trên Windows, lúc cài nhớ tích **Add Python to PATH**.
- App Discord cho máy tính, đang mở và đã đăng nhập. Discord mở bằng trình duyệt không dùng được.
- App Spotify hoặc Apple Music cho máy tính

### Cài đặt

1. [Tải mã nguồn](../../archive/refs/heads/main.zip), giải nén, mở thư mục `pc`.
2. Mở terminal tại thư mục đó. Trên Windows: bấm vào thanh địa chỉ của File Explorer, gõ `cmd` rồi Enter.
3. Cài thư viện:

   ```bash
   # Windows
   pip install -U -r requirements.txt

   # macOS
   pip3 install -U -r requirements.txt
   ```

4. Không bắt buộc: cài thêm nguồn lyric dự phòng NetEase, dùng khi LRCLIB không có bài.

   ```bash
   pip install -U syncedlyrics
   ```

### Sử dụng

```bash
# Windows
python lyricrpc.py

# macOS
python3 lyricrpc.py
```

Thấy dòng `Đã kết nối Discord.` thì phát nhạc và mở hồ sơ Discord để xem. Giữ cửa sổ terminal mở trong lúc dùng, bấm `Ctrl + C` để tắt.

Lần đầu chạy trên macOS, máy sẽ hỏi quyền điều khiển Spotify hoặc Music. Bấm **OK** thì script mới đọc được bài đang phát.

### Tuỳ chỉnh

| Muốn | Cách làm |
| --- | --- |
| Lyric hiện sớm hoặc trễ hơn | Tạo file `offset.txt` cạnh `lyricrpc.py`, ghi số giây. `1` là sớm hơn 1 giây, `-1` là trễ hơn. Sửa lúc đang chạy cũng được. |
| Dùng lyric của mình | Bỏ file `Tên bài - Nghệ sĩ.lrc` vào thư mục `lyrics`. Thay các ký tự `\ / : * ? " < > \|` bằng `_`. |
| Tìm lại lyric bị sai | Xoá thư mục `cache` rồi chạy lại |
| Đổi tên hiện khi rê chuột vào icon nhạc | Sửa chữ `Maple` ở dòng `hover = ...` trong `lyricrpc.py` |
| Dùng ứng dụng Discord riêng | Sửa `CLIENT_ID` ở đầu file, xem [Dùng ứng dụng Discord của riêng bạn](#dùng-ứng-dụng-discord-của-riêng-bạn) |

### Lỗi thường gặp

| Hiện tượng | Cách xử lý |
| --- | --- |
| `Chưa kết nối được Discord` | Mở app Discord trên máy tính. Script tự thử lại mỗi 5 giây. |
| `ModuleNotFoundError` | Chạy lại lệnh cài thư viện ở bước 3 |
| `0 cụm lyric` | Chưa ai đăng lyric đồng bộ cho bài đó. Bạn có thể tự thêm file `.lrc`. |
| Đã kết nối mà không thấy gì | Bật **Share my activity** và để trạng thái Discord là Trực tuyến, không để Ẩn |

---

## Bản Android

### Cần có

- Android 8 trở lên
- App Discord bản mới, cài trên cùng điện thoại và đã đăng nhập
- App Spotify hoặc Apple Music

### Cài đặt

1. Trên điện thoại, tải [**MapLyric.apk**](../../raw/main/download/MapLyric.apk) rồi mở file để cài. Nếu máy hỏi, cho phép trình duyệt cài ứng dụng không rõ nguồn gốc. Play Protect có thể cảnh báo vì app không đến từ CH Play.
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

## Dùng ứng dụng Discord của riêng bạn

Không bắt buộc. Làm khi bạn muốn đổi tên ở dòng "Listening to ..." (bản Android) hoặc dùng bộ ảnh riêng.

1. Vào [Discord Developer Portal](https://discord.com/developers/applications), bấm **New Application** và đặt tên.
2. Vào **Rich Presence**, **Art Assets**, tải ảnh lên. Bản PC cần đúng ba tên này:

   | Tên ảnh | Dùng làm |
   | --- | --- |
   | `logo` | ảnh lớn |
   | `spotify` | icon nhỏ khi nghe Spotify |
   | `applemusic` | icon nhỏ khi nghe Apple Music |

   Bản Android dùng tên nào cũng được, bạn chọn ảnh trong app.
3. Ở trang **General Information**, chép **Application ID**.
4. Dán vào `CLIENT_ID` trong `lyricrpc.py` (PC), hoặc vào mục **Discord Client ID** trong app (Android).

Client ID không phải mật khẩu, để lộ cũng không sao.

## Lyric lấy từ đâu

Theo thứ tự: file `.lrc` của bạn, bản đã lưu trên máy, [LRCLIB](https://lrclib.net), rồi NetEase. Hai nguồn cuối nhận tên bài và nghệ sĩ để tìm. Muốn góp lyric cho bài còn thiếu thì đăng lên LRCLIB.

## Cấu trúc kho

```
pc/         script Python cho Windows và macOS
android/    app Android viết bằng Kotlin, cách build ở android/README.md
download/   file APK cài sẵn
```

MapLyric là dự án cá nhân, không liên quan đến Discord, Spotify hay Apple.
