[Tiếng Việt](README.md) | **English**

# MapLyric

Shows the lyrics of the song you're listening to on your Discord status, line by line, in time with the music.

```
Listening to MapLyric
┌────────┐  Current lyric line
│ image  │  Song title - Artist
└────────┘  02:19 ━━━━━━━───── 03:22
```

There are two versions, and you can use either:

| | Runs on | Download |
| --- | --- | --- |
| **PC** (Rust) | Windows, macOS | [Source code (.zip)](../../archive/refs/heads/main.zip), then see the [PC guide](#pc-version) |
| **Android** (Kotlin) | Android 8 and later | [**MapLyric.apk**](https://github.com/mhhmaple/MapLyric/releases/tag/Android) (version 1.5.1), then see the [Android guide](#android-version) |

MapLyric doesn't need your Discord password or token. It talks to the Discord app running on the same device.

**Before you start**, open Discord's settings, find Activity Privacy or Activity Sharing, and turn on **Share my activity**. If it's off, nobody can see your status.

> The PC app supports English: choose it on the settings page. The Android app is in Vietnamese, so its labels are shown as they appear, with their meaning in brackets.

---

## PC version

Runs in the background and starts when you log in. It can read Spotify, Apple Music, eSound and other players such as browsers, VLC and TIDAL.

### Requirements

- Windows or macOS
- The Discord desktop app, open and logged in. Discord in a web browser won't work.
- A recent version of [Rust](https://www.rust-lang.org/tools/install), to build the app
  - Windows: if the Rust installer asks to add Visual Studio C++ Build Tools, accept.
  - macOS: run `xcode-select --install` first.
- A Discord Application ID, free to create with [these steps](#create-a-discord-application)

### Installation

1. [Download the source code](../../archive/refs/heads/main.zip), unzip it and open the `pc` folder.
2. Open `src/main.rs` in Notepad or TextEdit, find the line below, paste your Application ID between the quotes and save:

   ```rust
   const CLIENT_ID: &str = "";
   ```

   You can also skip this step and paste the ID into the settings page after installing. Without an ID, nothing shows on Discord.
3. Install:
   - **Windows:** double-click `install.bat`.
   - **macOS:** open Terminal in the `pc` folder and run `sh install.sh`.

The first build takes a few minutes. When it finishes, you'll see a message saying it's installed, and MapLyric starts right away. To update it or change the Application ID, repeat from step 2.

**On macOS**, if you're asked for permission to control Spotify or Music, click **OK**. By default only these two apps are read. To read browsers and other apps too, install [media-control](https://github.com/ungive/media-control):

```bash
brew tap ungive/media-control
brew install media-control
```

### macOS step by step

1. Open Terminal and install the tools (first time only):

   ```bash
   xcode-select --install
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   When the Rust installer asks, press Enter for the defaults. Then close Terminal and open it again.
2. [Download the source code](../../archive/refs/heads/main.zip) and unzip it.
3. Open `pc/src/main.rs` in TextEdit, paste your Application ID into `CLIENT_ID` and save.
4. In Terminal, type `cd ` (with a space), drag the `pc` folder into the window, press Enter, then run:

   ```bash
   sh install.sh
   ```

5. Open the Discord app and play some music. If macOS asks for permission to control Music or Spotify, click **OK**.

### Usage

Open Discord and play some music, and the lyrics appear by themselves. When the music stops, the status disappears.

MapLyric has a pink round icon:

- **Windows:** in the system tray, next to the clock (it may be hidden under the `^` arrow). The menu has **Settings**, **Change name**, **Change image**, **Open folder** and **Quit**.
- **macOS:** in the menu bar, with a ♪ next to it. The menu has **Settings**, **Turn on, off** and **Quit**.

### Settings page

Choose **Settings** from the icon, or open `http://127.0.0.1:47653` on the same computer. There you can:

- turn the Discord status on or off
- pick the language (Vietnamese or English)
- change your name, the large image, lyric offset, hidden apps and Application ID
- quit MapLyric

An image link is previewed right away. If it can't be loaded, the page shows an error and won't save it. An image that previews fine may still not show on Discord; use another link in that case.

To start it again after quitting: on **Windows** open **MapLyric** from the Start Menu, on **macOS** open `MapLyric.command` in `~/Applications`.

### Customization

Everything is in the settings folder:

- Windows: `%APPDATA%\MapLyric`
- macOS: `~/Library/Application Support/MapLyric`

Create any file that isn't there yet. Changes apply as soon as you save, with no restart.

| File | Purpose |
| --- | --- |
| `name.txt` | The name shown when hovering over the small icon, e.g. "Mình đang nghe trên Spotify" ("Mình is listening on Spotify"). Up to 32 characters. |
| `image.txt` | The large image: an `https` link to a PNG, JPG or GIF, or the name of an image in your Discord application. Leave it empty to use `logo`. |
| `lang.txt` | Language: `vi` (default) or `en`. |
| `client_id.txt` | Application ID used instead of the one in the source code. |
| `offset.txt` | Adjusts lyric timing in seconds. `1` shows lyrics 1 second earlier, `-1` shows them later. |
| `ignore.txt` | Apps you don't want to show, one name per line, e.g. `chrome` or `vlc`. |
| `lyrics/Song title - Artist.lrc` | Your own lyrics. Replace the characters `\ / : * ? " < > \|` with `_`. If the name before `.lrc` is longer than 60 characters, cut it to 60. Play the song again to load it. |
| `cache/` | Downloaded lyrics, deleted automatically after 7 days. If a song gets the wrong lyrics, delete its file and play it again. |

### Troubleshooting

| Problem | Solution |
| --- | --- |
| Nothing shows on Discord | Check in order: `CLIENT_ID` is filled in and you reinstalled, the Discord app is open, **Share my activity** is on, your status isn't set to Invisible. |
| The song title shows but no lyrics | LRCLIB has no synced lyrics for that song yet. You can add your own `.lrc` file. Lyrics aren't searched for anything longer than 15 minutes. |
| The image shows "?" or is blank | Your Discord application is missing the image. See the [image names](#create-a-discord-application). New uploads can take a few minutes to work. |
| `cargo` not found | Install Rust, then reopen the window or restart your computer. |
| Build errors | Run `rustup update` and install again. |

### Uninstall

**Windows:** choose **Quit** from the tray icon, delete the MapLyric shortcut in the Start Menu, then run in PowerShell:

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

Both also delete your settings and `.lrc` files.

---

## Android version

### Requirements

- Android 8 or later
- A recent Discord app on the same phone, logged in
- Spotify or Apple Music

### Installation

1. On your phone, open the [**Android download page**](https://github.com/mhhmaple/MapLyric/releases/tag/Android), tap **MapLyric.apk** under **Assets**, then open the downloaded file to install it. If asked, allow your browser to install unknown apps. Play Protect may warn you because the app isn't from Google Play.
2. Open MapLyric and turn on the switch at the top.
3. Under **Đọc bài đang phát** (read the current song), tap **Cấp quyền** (grant permission). Android calls this "notification access". MapLyric only uses it to know what's playing and doesn't read your notifications.
4. Under **Chạy khi tắt màn hình** (run with the screen off), tap **Cho phép** (allow).
5. If you see **Mở Discord và kết nối** (open Discord and connect), tap it and wait about 10 seconds.
6. Tap **Gửi thử lên Discord** (send a test to Discord), then open your Discord profile to check.

**Permission switch greyed out (Android 13 and later)?** Tap the switch once so Android reports that it's blocked. Then open MapLyric's App info, tap ⋮ in the top corner, choose **Allow restricted settings** and grant the permission again.

**Xiaomi, Redmi, POCO, OPPO and vivo phones** often stop background apps. Turn on **Autostart** and set battery use to **No restrictions** for both MapLyric and Discord.

### Usage

Play some music and the lyrics appear on Discord. About 3 seconds after the music stops, the status disappears.

- **Lyrics out of sync:** under **Độ lệch lyric** (lyric offset), tap **Sớm hơn** (earlier) or **Trễ hơn** (later).
- **Wrong lyrics:** tap **Tìm lại lyric** (search again), or **Nhập file .lrc** (import an .lrc file) while the song is playing.
- **Change the image:** tap **Ảnh trên Discord** (image on Discord). There are 3 options:
  - the cover of the current song, changing with each song
  - an image from your phone (cropped in the app) or from a link
  - an image from your Discord application

> [!WARNING]
> Discord only shows images with a public link, so images picked from your phone are uploaded to catbox.moe (with x0.at as a backup) and resized through wsrv.nl. Anyone with the link can see them, and you can't delete them yourself. Don't use private photos.

### Troubleshooting

**The app says "Discord đã nhận" (Discord received it) but your profile shows nothing**

Discord for Android since version 358 has a [bug](https://github.com/kawaiiDango/pano-scrobbler/issues/1085): if it was closed and then woken in the background, it reports success but shows no status. To fix it:

1. In MapLyric, tap **Không hiện trên Discord?** (not showing on Discord?), then **Cài đặt Discord** (Discord settings), then **Force stop**.
2. Go back to MapLyric and tap **Mở Discord và kết nối** (open Discord and connect).
3. Wait about 10 seconds, then play music.

After that, don't swipe Discord away from your recent apps.

**The image shows "?"**

Go to **Ảnh trên Discord**, tap **Discord hiện dấu "?": thử cách khác** (Discord shows "?": try another way), wait about 10 seconds and check again. There are 3 sending methods, and each tap tries the next. If none works, use an image from your Discord application.

**Other problems**

Tap **Xem nhật ký** (view log), then **Sao chép** (copy), [open an issue](../../issues) and paste it there.

---

## Create a Discord application

The PC version requires this. The Android version already includes one, so you only need it to change the name in "Listening to ..." or to use your own images.

1. Go to the [Discord Developer Portal](https://discord.com/developers/applications), click **New Application** and give it a name.
2. On the **General Information** page, copy the **Application ID**.
3. Go to **Rich Presence**, then **Art Assets**, and upload your images. The PC version needs these exact names:

   | Image name | Used as |
   | --- | --- |
   | `logo` | large image, and small icon for other players |
   | `spotify` | small icon for Spotify |
   | `applemusic` | small icon for Apple Music |
   | `esound` | small icon for eSound |

   The Android version accepts any names, since you pick the image in the app.
4. Paste the Application ID into `CLIENT_ID` in `pc/src/main.rs` (PC), or into **Discord Client ID** in the app (Android).

An Application ID isn't a password, so it's fine if others see it.

## Where lyrics come from

In this order: your `.lrc` file, the copy saved on your device, then [LRCLIB](https://lrclib.net). The Android version also searches NetEase if LRCLIB has nothing. These services receive the song title and artist to run the search. To contribute lyrics for a missing song, publish them on LRCLIB.

## Repository layout

```
pc/         Windows and macOS version, written in Rust
android/    Android version, written in Kotlin (build steps in android/README.md)
```

MapLyric is a personal project, not affiliated with Discord, Spotify or Apple.
