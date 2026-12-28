# MapLyric cho Android

Hiện lyric đồng bộ của bài đang phát trên Spotify / Apple Music lên trạng thái Discord.
Viết lại từ [`lyricrpc.py`](../pc/lyricrpc.py) bằng Kotlin, không dùng thư viện ngoài.

Chỉ muốn cài và dùng thì xem [hướng dẫn ở trang chính](../README.md#bản-android).

## Build

Mở thư mục này bằng Android Studio rồi bấm Run, hoặc `./gradlew assembleDebug`.
File APK nằm ở `app/build/outputs/apk/debug/`.

Bản tự build được ký bằng khoá debug của máy bạn, khác với APK trong `download/`. Muốn chuyển giữa hai bản
thì gỡ bản cũ trước, cài đặt trong app sẽ mất.

## File Python cũ nằm ở đâu

| Bản Python | Bản Android |
| --- | --- |
| hằng số đầu file | `core/Config.kt` |
| `parse_lrc`, `merge_lyrics`, `get_current_lyric` | `core/Lrc.kt` |
| `search_lrclib`, `score_lyric_candidate`, `search_netease` | `core/Search.kt` |
| `get_lyrics` (file .lrc, cache) | `core/LyricsRepository.kt` |
| nội dung `rpc.update(...)` | `core/Activities.kt` |
| (mới) ảnh album, ảnh riêng | `core/Covers.kt`, `core/Uploads.kt`, `core/ExternalImages.kt`, màn hình `ImageActivity.kt` |
| `now_playing`, `pick_windows_session` | `MediaWatcher.kt` |
| `connect_discord`, pypresence | `DiscordRpc.kt` |
| `main` | `PresenceService.kt` |
| `offset.txt` | mục "Độ lệch lyric" trong app |

## Kết nối Discord

App nói chuyện với `com.discord.socialsdk.rpc.IDiscordRpcService`, service mà app Discord mở cho
Rich Presence không cần đăng nhập (Social SDK 1.10+, tháng 8/2026). Không dùng token tài khoản.
Discord chỉ công bố tính năng này qua Social SDK chứ không ghi tài liệu cho giao diện Binder, nên một
bản cập nhật Discord có thể làm nó thay đổi. Khi đó chỉ cần sửa `DiscordRpc.kt`.

Discord 358 trở lên bị kẹt nếu tiến trình của nó do app khác đánh thức từ nền
([chi tiết](https://github.com/kawaiiDango/pano-scrobbler/issues/1085)), nên với các bản này MapLyric chỉ kết nối
sau khi người dùng mở Discord, rồi giữ kết nối luôn.
