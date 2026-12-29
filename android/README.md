# MapLyric cho Android

Hiện lyric đồng bộ của bài đang phát lên trạng thái Discord.
Viết bằng Kotlin, không dùng thư viện ngoài. Bản cho máy tính nằm ở [`pc/`](../pc).

Chỉ muốn cài và dùng thì xem [hướng dẫn ở trang chính](../README.md#bản-android).

## Build

Mở thư mục này bằng Android Studio rồi bấm Run, hoặc `./gradlew assembleDebug`.
File APK nằm ở `app/build/outputs/apk/debug/`.

Bản tự build được ký bằng khoá debug của máy bạn, khác với APK trong `download/`. Muốn chuyển giữa hai bản
thì gỡ bản cũ trước, cài đặt trong app sẽ mất.

## Cấu trúc code

| File | Việc |
| --- | --- |
| `core/Config.kt` | các hằng số, Client ID mặc định |
| `core/Lrc.kt` | đọc file LRC, gộp câu, chọn câu đang hát |
| `core/Search.kt` | tìm lyric trên LRCLIB và NetEase |
| `core/LyricsRepository.kt` | file `.lrc` riêng và cache |
| `core/Sync.kt`, `SyncActivity.kt` | autosync, độ lệch từng bài, màn hình Căn lyric |
| `core/Players.kt` | các app nhạc được hỗ trợ và logo |
| `core/Activities.kt` | nội dung gửi lên Discord |
| `core/Lang.kt`, `Screen.kt`, `res/values-en` | tiếng Anh |
| `core/Covers.kt`, `core/Uploads.kt`, `core/ExternalImages.kt`, `ImageActivity.kt` | ảnh bìa, ảnh riêng |
| `MediaWatcher.kt` | đọc bài đang phát |
| `DiscordRpc.kt` | kết nối Discord |
| `PresenceService.kt` | vòng lặp chính, chạy nền |

## Kết nối Discord

App nói chuyện với `com.discord.socialsdk.rpc.IDiscordRpcService`, service mà app Discord mở cho
Rich Presence không cần đăng nhập (Social SDK 1.10+, tháng 8/2026). Không dùng token tài khoản.
Discord chỉ công bố tính năng này qua Social SDK chứ không ghi tài liệu cho giao diện Binder, nên một
bản cập nhật Discord có thể làm nó thay đổi. Khi đó chỉ cần sửa `DiscordRpc.kt`.

Discord 358 trở lên bị kẹt nếu tiến trình của nó do app khác đánh thức từ nền
([chi tiết](https://github.com/kawaiiDango/pano-scrobbler/issues/1085)), nên với các bản này MapLyric chỉ kết nối
sau khi người dùng mở Discord, rồi giữ kết nối luôn.
