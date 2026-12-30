[Tiếng Việt](README.md) | **English**

# MapLyric

Shows the lyrics of the song you're listening to on your Discord status, line by line, in time with the music.

```
Listening to MapLyric
┌────────┐  Current lyric line
│ image  │  Song title - Artist
└────────┘  02:19 ━━━━━━━───── 03:22
```

Pick the one for your device:

| | Runs on | Download |
| --- | --- | --- |
| **Windows** (Rust) | Windows 10 and later | [**maplyric.exe**](https://github.com/mhhmaple/MapLyric/releases/latest), then see the [PC guide](#pc-version) |
| **macOS** (Rust) | macOS 11 and later | [**MapLyric-macOS.zip**](https://github.com/mhhmaple/MapLyric/releases/latest), then see the [PC guide](#pc-version) |
| **Android** (Kotlin) | Android 8 and later | [**MapLyric.apk**](https://github.com/mhhmaple/MapLyric/releases/latest), then see the [Android guide](#android-version) |

MapLyric doesn't need your Discord password or token. It talks to the Discord app running on the same device.

**Before you start**, open Discord's settings, find Activity Privacy or Activity Sharing, and turn on **Share my activity**. If it's off, nobody can see your status.

> Both apps start in Vietnamese. To switch to English: on PC, open **Cài đặt** (Settings) and choose English. On Android, scroll down to **Tuỳ chọn** (Options) and turn on **English**. This guide uses the English labels.

---

## PC version

An app with its own window, written entirely in Rust. It can read Spotify, Apple Music, eSound and other players such as browsers, VLC and TIDAL.

You need the Discord desktop app, open and logged in. Discord in a web browser won't work.

### Install on Windows

1. Open the [**Windows download page**](https://github.com/mhhmaple/MapLyric/releases/latest) and click **maplyric.exe** under **Assets**.
2. Keep the file in a permanent folder and double-click it. Windows may warn you because the app isn't signed: click **More info**, then **Run anyway**.
3. To start it with your computer, open **Settings** and turn on **Start when the computer starts**.

Already using an older version? Just open the new file. It replaces the running one and keeps your settings.

### Install on macOS

You need macOS 11 or later. It runs on both Apple silicon and Intel Macs.

1. Open the [**macOS download page**](https://github.com/mhhmaple/MapLyric/releases/latest), click **MapLyric-macOS.zip** under **Assets**, then double-click the zip to unpack it.
2. Drag **MapLyric** into the **Applications** folder.
3. Open MapLyric. The app isn't verified by Apple, so macOS blocks it the first time: click **Done**, go to **System Settings**, **Privacy & Security**, scroll down and click **Open Anyway**. If it says the app is damaged, run this in Terminal and open it again:

   ```bash
   xattr -dr com.apple.quarantine /Applications/MapLyric.app
   ```

4. When macOS asks for permission to control Spotify or Music, click **OK**. If you declined by mistake, the app has a button that opens the right settings page.
5. To start it with your computer, open **Settings** and turn on **Start when the computer starts**.

By default only Spotify and Music are read. To read browsers and other apps too, install [media-control](https://github.com/ungive/media-control):

```bash
brew tap ungive/media-control
brew install media-control
```

### Usage

Open Discord and play some music, and the lyrics appear by themselves. When the music stops, the status disappears.

- **Playing:** a preview of your Discord status, and the lyrics moving with the music. Click **Search again** to download them again, **Autosync** or **Adjust** if they are out of time.
- **Settings:** your name, the activity name, the large image, Application ID and language (Vietnamese or English).
- **Guide:** how to use the app, inside the app.
- **The switch at the top:** turns the Discord status on or off.

MapLyric keeps running when you close the window. To open it again, click the pink round icon in the system tray (Windows, it may be hidden under the `^` arrow) or in the menu bar (macOS). To stop it completely, choose **Quit** from that icon or in **Settings**.

### Getting the lyrics on time

**Autosync**, for lyrics that are off, for example with a video that has a long intro:

1. Click **Autosync** on the **Playing** page.
2. Click a line in the list right when the singer starts it.
3. If the pink line follows the music, click **Done**. If not, use **Try again** or **Undo**.

MapLyric remembers each song. It also picks the lyrics whose length fits best, and keeps time when a player reports the wrong position.

**Adjust**, for lyrics that are only slightly off:

| What you see | Click |
| --- | --- |
| Lyrics ahead of the music | −0.5 or −0.1 |
| Lyrics behind the music | +0.5 or +0.1 |
| Right in the app, but late on Discord | raise **Discord's delay** |
| Right in the app, but early on Discord | lower **Discord's delay** |

**Discord's delay** applies to every song and is 1.5 seconds by default. Discord limits how often a status can change, so fast songs may skip a few lines.

### Name and images

**Activity name:** what follows "Listening to" on Discord. Use `{song}`, `{artist}` or `{app}` to fill in the current song.

**Changing the large image:** in **Settings**, click **Choose from computer**, move and zoom the image to fit, then click **Upload and use**. GIFs stay animated. You can also paste an image link, or type the name of an image in your Discord application.

> [!WARNING]
> Discord only shows images with a public link, so an image from your computer is uploaded to freeimage.host (or catbox.moe, pomf.lain.la, qu.ax) and served through wsrv.nl. Anyone with the link can see it, and you can't delete it yourself. Don't use private pictures.

**The logo of the player** shows in the corner of the large image. Logos are included for Spotify, Apple Music, eSound, YouTube Music, SoundCloud, Deezer, TIDAL and common browsers.

### Updates

MapLyric looks for a new version on GitHub every 6 hours and tells you when there is one. It installs itself while no music plays and the window is closed, then shows a notification. To install it right away, click **Update now** in the app. To decide yourself, turn off **Install new versions by itself** in **Settings**.

On macOS you may be asked again for permission to control Spotify or Music after an update, because the app isn't verified by Apple.

### Build it yourself

**Windows:** install [Rust](https://www.rust-lang.org/tools/install) (accept if it asks to add Visual Studio C++ Build Tools), [download the source code](../../archive/refs/heads/main.zip), open the `pc` folder and double-click `install.bat`.

**macOS:** open Terminal and run these commands. When it finishes, MapLyric is in `~/Applications` and starts when you log in.

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
# reopen Terminal, download and unzip the source code, then go to the macos folder
sh install.sh
```

A build of your own has no Application ID: paste one into **Settings** in the app, or fill in `CLIENT_ID` at the top of `src/main.rs` before building.

### Customization

The common options can all be changed in the app. They are stored as files in the settings folder:

- Windows: `%APPDATA%\MapLyric`
- macOS: `~/Library/Application Support/MapLyric`

Create any file that isn't there yet. Changes apply as soon as you save, with no restart.

| File | Purpose |
| --- | --- |
| `name.txt` | The name shown when hovering over the small icon, e.g. "Mình đang nghe trên Spotify" ("Mình is listening on Spotify"). Up to 32 characters. |
| `image.txt` | The large image: an `https` link to a PNG, JPG or GIF, or the name of an image in your Discord application. Leave it empty to use `logo`. |
| `activity.txt` | The activity name, what follows "Listening to". |
| `sync.json` | The remembered autosync shift of each song. |
| `lang.txt` | Language: `vi` (default) or `en`. |
| `client_id.txt` | Application ID used instead of the built-in one. |
| `offset.txt` | Added to **Discord's delay**, in seconds. `1` sends lyrics 1 second earlier. |
| `ignore.txt` | Optional. Apps MapLyric should not read, one name per line, e.g. `chrome` to keep Chrome videos off Discord. |
| `lyrics/Song title - Artist.lrc` | Your own lyrics. Replace the characters `\ / : * ? " < > \|` with `_`. If the name before `.lrc` is longer than 60 characters, cut it to 60. Play the song again to load it. |
| `cache/` | Downloaded lyrics, deleted automatically after 7 days. **Search again** deletes the file of the current song and downloads it again. |

### Troubleshooting

| Problem | Solution |
| --- | --- |
| Nothing shows on Discord | Check in order: the Discord app is open, the app doesn't say the Application ID is missing, the switch at the top is on, **Share my activity** is on, your status isn't set to Invisible. |
| The app says "Could not download the lyrics" | The network is unstable or the lyrics site is slow. The app tries again by itself after a few seconds. |
| The song title shows but no lyrics | LRCLIB and NetEase have no synced lyrics for that song yet. You can add your own `.lrc` file. Lyrics aren't searched for anything longer than 15 minutes. |
| The image shows "?" or is blank | Wait about 10 seconds. If it stays that way, choose the image again or use another link. Images just added to a Discord application can take a few minutes to work. |
| The image can't be uploaded | The app shows why each site refused. Try again later, or upload the image to an image host yourself and paste the link in **Settings**. |
| The app says Discord does not know the Application ID | Check the ID in **Settings**, or clear it to use the built-in one. |
| The window doesn't open | Update your graphics driver. The background part keeps sending lyrics. |
| `cargo` not found | Install Rust, then reopen the window or restart your computer. |
| Build errors | Run `rustup update` and install again. |

### Uninstall

**Windows:** turn off **Start when the computer starts**, choose **Quit**, then delete `maplyric.exe` and the `%APPDATA%\MapLyric` folder. If you used `install.bat`, delete the Start Menu shortcut too. Or choose **Quit** and run in PowerShell:

```powershell
Remove-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" MapLyric
Remove-Item "$env:APPDATA\MapLyric" -Recurse
```

**macOS:** turn off **Start when the computer starts**, click **Quit MapLyric**, then drag MapLyric from Applications to the Trash. To delete the settings too, run:

```bash
rm -f ~/Library/LaunchAgents/com.maple.maplyric.plist
rm -r ~/Library/Application\ Support/MapLyric
```

These commands also delete your settings and `.lrc` files.

---

## Android version

### Requirements

- Android 8 or later
- A recent Discord app on the same phone, logged in
- One of these music apps: Spotify, Apple Music, YouTube Music, eSound, SoundCloud, Deezer, TIDAL, Zing MP3, NhacCuaTui

### Installation

1. On your phone, open the [**Android download page**](https://github.com/mhhmaple/MapLyric/releases/latest), tap **MapLyric.apk** under **Assets**, then open the downloaded file to install it. If asked, allow your browser to install unknown apps. Play Protect may warn you because the app isn't from Google Play.
2. Open MapLyric and turn on the switch at the top.
3. Under **Read the current song**, tap **Allow**. Android calls this "notification access". MapLyric only uses it to know what's playing and doesn't read your notifications.
4. Under **Run with the screen off**, tap **Allow**.
5. If you see **Open Discord and connect**, tap it and wait about 10 seconds.
6. Tap **Send a test**, then open your Discord profile to check.

**Permission switch greyed out (Android 13 and later)?** Tap the switch once so Android reports that it's blocked. Then open MapLyric's App info, tap ⋮ in the top corner, choose **Allow restricted settings** and grant the permission again.

**Xiaomi, Redmi, POCO, OPPO and vivo phones** often stop background apps. Turn on **Autostart** and set battery use to **No restrictions** for both MapLyric and Discord.

### Usage

Play some music and the lyrics appear on Discord. About 3 seconds after the music stops, the status disappears.

- **Lyrics out of time:** tap **Lyrics off? Fix them**, then **Autosync**, and tap the line being sung. MapLyric remembers each song. For small differences use −0.5, −0.1, +0.1 and +0.5, as in the [PC version](#getting-the-lyrics-on-time).
- **Right in the app but late or early on Discord:** on the same screen, raise or lower **Discord's delay**.
- **Wrong lyrics:** tap **Search again**, or **Import .lrc file** while the song is playing.
- **Change the image:** tap **Image on Discord**. There are 3 options:
  - the cover of the current song, changing with each song
  - an image from your phone (cropped in the app, GIFs stay animated) or from a link
  - an image from your Discord application
- **Activity name:** changes what follows "Listening to". Use `{song}`, `{artist}` or `{app}` to fill in the current song.

> [!WARNING]
> Discord only shows images with a public link, so images picked from your phone are uploaded to freeimage.host (or catbox.moe, pomf.lain.la, qu.ax) and resized through wsrv.nl. Anyone with the link can see them, and you can't delete them yourself. Don't use private photos.

### Troubleshooting

**The app says "Discord accepted this status" but your profile shows nothing**

Discord for Android since version 358 has a [bug](https://github.com/kawaiiDango/pano-scrobbler/issues/1085): if it was closed and then woken in the background, it reports success but shows no status. To fix it:

1. In MapLyric, tap **Not showing on Discord?**, then **Discord settings**, then **Force stop**.
2. Go back to MapLyric and tap **Open Discord and connect**.
3. Wait about 10 seconds, then play music.

After that, don't swipe Discord away from your recent apps.

**The image shows "?"**

Go to **Image on Discord**, tap **Discord shows "?": try another way**, wait about 10 seconds and check again. There are 3 sending methods, and each tap tries the next. If none works, use an image from your Discord application.

**Other problems**

Tap **View log**, then **Copy**, [open an issue](../../issues) and paste it there.

---

## Create a Discord application

A build of your own requires this. The downloads already include one, so you only need it to use your own images.

1. Go to the [Discord Developer Portal](https://discord.com/developers/applications), click **New Application** and give it a name.
2. On the **General Information** page, copy the **Application ID**.
3. Go to **Rich Presence**, then **Art Assets**, and upload your images. The PC version has fallback images. To use your own instead, give them these exact names:

   | Image name | Used as |
   | --- | --- |
   | `logo` | default large image, and small icon for players without a logo |
   | `spotify` | small icon for Spotify |
   | `applemusic` | small icon for Apple Music |
   | `esound` | small icon for eSound |

   The Android version accepts any names, since you pick the image in the app.
4. Paste the Application ID into **Settings** in the app (PC), or into **Discord Client ID** in the app (Android).

An Application ID isn't a password, so it's fine if others see it.

## Where lyrics come from

In this order: your `.lrc` file, the copy saved on your device, then [LRCLIB](https://lrclib.net), and finally NetEase. These services receive the song title and artist to run the search. To contribute lyrics for a missing song, publish them on LRCLIB.

## Publishing a new version

1. Raise the version in `pc/Cargo.toml`, `macos/Cargo.toml` and `android/app/build.gradle.kts` (`versionCode` too), then build `maplyric.exe`, `MapLyric-macOS.zip` and `MapLyric.apk`.
2. Change `notes` in `version.json` to what is new.
3. Put the three files in one folder and run `python make-version.py <that folder>`. It writes the version and the SHA-256 of each file to `version.json`.
4. Create a new release and attach exactly those three files, without renaming them.
5. Push the source code to `main`, including `version.json`.

The apps only announce a new version when `version.json` has a higher version and a release has the file with the right SHA-256. A wrong or old file is ignored.

## Repository layout

```
pc/         Windows version, written in Rust
macos/      macOS version, written in Rust (build steps in macos/README.md)
android/    Android version, written in Kotlin (build steps in android/README.md)
version.json     the newest version, read by the apps to find updates
make-version.py  refreshes version.json for a release
```

MapLyric is a personal project, not affiliated with Discord, Spotify or Apple.
