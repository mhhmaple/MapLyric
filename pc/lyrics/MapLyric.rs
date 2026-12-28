// VI: Windows chạy ngầm, không mở cửa sổ console.
// EN: Run in the background on Windows without opening a console window.
#![cfg_attr(windows, windows_subsystem = "windows")]

// VI: Thư viện giao tiếp Discord Rich Presence qua IPC.
// EN: Discord Rich Presence IPC client library.
use discord_rich_presence::{activity::*, DiscordIpc, DiscordIpcClient};
use regex::Regex;
use serde_json::Value;
use std::collections::VecDeque;
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs};

// VI: Điền Application ID của ứng dụng Discord tại đây trước khi chạy.
// EN: Set your Discord application's Application ID here before running.
const CLIENT_ID: &str = "";
const LEAD: f64 = 1.5; // VI: Gửi lyric sớm bao nhiêu giây.
// EN: How many seconds early to publish the lyric.
const MERGE_GAP: f64 = 4.0;
const INTERLUDE_GAP: f64 = 11.0;
const INTERLUDE_AFTER: f64 = 6.0;
const INSTRUMENTAL: &str = "🎵🎶🎵🎶";

const CACHE_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600); // VI: Cache cũ hơn thời hạn này sẽ bị xóa.
// EN: Cache files older than this limit are removed.
const POLL: Duration = Duration::from_secs(2); // VI: Poll ứng dụng nhạc; vị trí phát được tự ước tính giữa hai lần poll.
// EN: Poll the music app; playback position is estimated between polls.

// VI: Thông tin bài hát và mốc thời gian lấy được từ trình phát media.
// EN: Track metadata and playback timing read from the media player.
struct Track {
    title: String,
    artist: String,
    position: f64,
    duration: f64,
    source: &'static str,
    read_at: Instant,
}

#[cfg(windows)]
// VI: Thư mục lưu cấu hình, lyric cục bộ và cache.
// EN: Directory used for settings, local lyrics, and cache files.
fn data_dir() -> PathBuf {
    PathBuf::from(env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("MapLyric")
}

#[cfg(not(windows))]
fn data_dir() -> PathBuf {
    let home = env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Library/Application Support/MapLyric")
}

/// VI: Tên hiển thị dựa trên ID của ứng dụng đang phát.
/// EN: Return a display name based on the playing app's identifier.
fn source_name(app: &str) -> &'static str {
    let app = app.to_lowercase();
    let known: [(&[&str], &'static str); 7] = [
        (&["esound"], "eSound"),
        (&["spotify"], "Spotify"),
        (&["applemusic", "com.apple.music"], "Apple Music"),
        (&["chrome", "msedge", "firefox", "safari", "brave", "opera", "browser"], "trình duyệt"),
        (&["vlc"], "VLC"),
        (&["foobar"], "foobar2000"),
        (&["tidal"], "TIDAL"),
    ];
    known
        .iter()
        .find(|(keys, _)| keys.iter().any(|k| app.contains(k)))
        .map_or("máy tính", |(_, name)| *name)
}

/// VI: `ignore.txt`: mỗi dòng là một phần ID ứng dụng cần bỏ qua (ví dụ: `chrome`).
/// EN: `ignore.txt`: each line is an app ID fragment to ignore (for example, `chrome`).
fn ignored(app: &str) -> bool {
    let app = app.to_lowercase();
    fs::read_to_string(data_dir().join("ignore.txt"))
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_lowercase())
        .any(|l| !l.is_empty() && app.contains(&l))
}

fn is_music_app(source: &str) -> bool {
    source == "Spotify" || source == "Apple Music" || source == "eSound"
}

#[cfg(windows)]
fn now_playing() -> Option<Track> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    let manager = Manager::RequestAsync().ok()?.get().ok()?;
    let mut sessions: Vec<_> = manager.GetSessions().ok()?.into_iter().collect();
    sessions.sort_by_key(|s| {
        let app = s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default();
        !is_music_app(source_name(&app))
    });
    for session in sessions {
        let app = session.SourceAppUserModelId().ok()?.to_string().to_lowercase();
        if ignored(&app) {
            continue;
        }
        let source = source_name(&app);
        if session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()? != Status::Playing {
            continue;
        }
        let media = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let title = media.Title().ok()?.to_string();
        if title.is_empty() {
            continue;
        }
        let mut artist = media.Artist().ok()?.to_string();
        // VI: Apple Music trên Windows có thể ghi theo dạng "Nghệ sĩ — Album".
        // EN: Apple Music on Windows may return the value as "Artist — Album".
        if let Some((name, _)) = artist.split_once(" — ") {
            artist = name.to_string();
        }
        let timeline = session.GetTimelineProperties().ok()?;
        let seconds = |ticks: i64| ticks as f64 / 1e7;
        let mut position = seconds(timeline.Position().ok()?.Duration);
        // VI: Windows không cập nhật playback position liên tục, nên cộng thêm thời gian đã trôi qua.
        // EN: Windows does not update playback position continuously, so add the elapsed time.
        let updated = seconds(timeline.LastUpdatedTime().ok()?.UniversalTime) - 11_644_473_600.0;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
        if updated > 0.0 {
            position += (now - updated).max(0.0);
        }
        let duration = seconds(timeline.EndTime().ok()?.Duration);
        return Some(Track { title, artist, position, duration, source, read_at: Instant::now() });
    }
    None
}

/// VI: Đọc thông tin media qua `media-control` (cài bằng Homebrew). `None` nghĩa là chưa tìm thấy công cụ.
/// EN: Read media information through `media-control` (installed with Homebrew). `None` means the tool was not found.
#[cfg(not(windows))]
fn media_control() -> Option<Option<Track>> {
    let tool = ["/opt/homebrew/bin/media-control", "/usr/local/bin/media-control"]
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())?;
    let started = Instant::now();
    let out = Command::new(tool).args(["get", "--now"]).output().ok()?;
    let v: Value = serde_json::from_slice(&out.stdout).ok()?;
    let text = |key: &str| v[key].as_str().unwrap_or("").trim().to_string();
    let app = format!("{} {}", text("parentApplicationBundleIdentifier"), text("bundleIdentifier"));
    let title = text("title");
    if v["playing"].as_bool() != Some(true) || title.is_empty() || ignored(&app) {
        return Some(None);
    }
    let number = |key: &str| v[key].as_f64();
    Some(Some(Track {
        title,
        artist: text("artist"),
        position: number("elapsedTimeNow").or_else(|| number("elapsedTime")).unwrap_or(0.0),
        duration: number("duration").unwrap_or(0.0),
        source: source_name(&app),
        read_at: started + started.elapsed() / 2,
    }))
}

#[cfg(not(windows))]
fn now_playing() -> Option<Track> {
    if let Some(result) = media_control() {
        return result;
    }
    for (app, source) in [("Spotify", "Spotify"), ("Music", "Apple Music")] {
        // VI: Chỉ truy vấn ứng dụng đang mở để AppleScript không tự khởi chạy ứng dụng.
        // EN: Query only an already-running app so AppleScript does not launch it.
        let running = Command::new("pgrep").args(["-x", app]).output();
        if !running.map(|o| o.status.success()).unwrap_or(false) {
            continue;
        }
        let script = format!(
            "tell application \"{app}\"\nif player state is playing then\n\
             return (name of current track) & linefeed & (artist of current track) & linefeed & \
             (player position as text) & linefeed & (duration of current track as text)\n\
             end if\nend tell"
        );
        let started = Instant::now();
        let Ok(out) = Command::new("osascript").args(["-e", &script]).output() else {
            continue;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        let p: Vec<&str> = text.trim_end().split('\n').collect();
        if p.len() != 4 {
            continue;
        }
        let number = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok();
        let (Some(position), Some(mut duration)) = (number(p[2]), number(p[3])) else {
            continue;
        };
        if app == "Spotify" {
            duration /= 1000.0;
        }
        return Some(Track {
            title: p[0].trim().into(),
            artist: p[1].trim().into(),
            position,
            duration,
            source,
            read_at: started + started.elapsed() / 2,
        });
    }
    None
}

// VI: Phân tích timestamp LRC, gộp câu gần nhau và chèn mốc nhạc dạo.
// EN: Parse LRC timestamps, merge nearby lines, and insert instrumental markers.
fn parse_lrc(synced: &str) -> Vec<(f64, String)> {
    let re = Regex::new(r"\[(\d+):(\d+(?:\.\d+)?)\](.*)").unwrap();
    let mut lines: Vec<(f64, String)> = re
        .captures_iter(synced)
        .filter_map(|c| {
            let time = c[1].parse::<f64>().ok()? * 60.0 + c[2].parse::<f64>().ok()?;
            Some((time, c[3].trim().to_string()))
        })
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));

    // VI: Chèn mốc nhạc dạo, sau đó gộp các câu lyric có timestamp gần nhau.
    // EN: Insert instrumental-break markers, then merge lyric lines with nearby timestamps.
    let mut groups: Vec<(f64, String)> = Vec::new();
    for (i, (time, text)) in lines.iter().enumerate() {
        match groups.last_mut() {
            Some((start, joined))
                if !text.is_empty()
                    && !joined.is_empty()
                    && time - *start < MERGE_GAP
                    && joined.chars().count() + text.chars().count() + 2 <= 128 =>
            {
                joined.push_str(", ");
                joined.push_str(text);
            }
            _ => groups.push((*time, text.clone())),
        }
        let next = lines.get(i + 1).map(|l| l.0);
        if !text.is_empty() && next.is_some_and(|n| n - time >= INTERLUDE_GAP) {
            groups.push((time + INTERLUDE_AFTER, String::new()));
        }
    }

    // VI: Bỏ các mốc dòng trống quá ngắn vì chúng tiêu tốn lượt cập nhật Discord.
    // EN: Remove very short blank markers because they consume Discord update slots.
    let mut kept: Vec<(f64, String)> = Vec::new();
    for (i, (time, text)) in groups.iter().enumerate() {
        if text.is_empty() {
            let previous = kept.last().map_or(0.0, |k| k.0);
            if let Some((next, _)) = groups.get(i + 1) {
                if time - previous < MERGE_GAP || next - time < MERGE_GAP {
                    continue;
                }
            }
        }
        kept.push((*time, text.clone()));
    }
    kept
}

/// VI: Chọn kết quả LRCLIB: ưu tiên khớp thời lượng, sau đó ưu tiên lyric ít bị che.
/// EN: Select an LRCLIB result by preferring duration matches, then less-censored lyrics.
fn search_lrclib(title: &str, artist: &str, duration: f64, strict: bool) -> Option<String> {
    let censored = Regex::new(r"\*{2,}|[A-Za-z]\*+").unwrap();
    let extra = Regex::new(r"(?i)\s*([\(\[](feat|ft|clean|radio edit|explicit|remaster|official|mv|m/v|lyric|audio)[^\)\]]*[\)\]]|-\s*(clean|radio edit|explicit|remaster).*$)").unwrap();
    let clean_title = extra.replace_all(title, "").to_string();
    let main_artist = artist.split([',', '&']).next().unwrap_or(artist).trim();
    let main_artist = main_artist.trim_end_matches(" - Topic");
    // VI: Tiêu đề YouTube thường đã chứa tên nghệ sĩ.
    // EN: YouTube titles often already contain the artist name.
    let query = if strict && clean_title.contains(" - ") {
        clean_title.clone()
    } else {
        format!("{clean_title} {main_artist}")
    };

    let attempts: [Vec<(&str, &str)>; 2] = [
        vec![("track_name", title), ("artist_name", artist)],
        vec![("q", &query)],
    ];
    for params in attempts {
        let mut request = ureq::get("https://lrclib.net/api/search").timeout(Duration::from_secs(10));
        for (key, value) in params {
            request = request.query(key, value);
        }
        let Some(items) = request.call().ok().and_then(|r| r.into_json::<Vec<Value>>().ok()) else {
            continue;
        };
        let best = items
            .iter()
            .filter_map(|item| {
                let synced = item["syncedLyrics"].as_str().filter(|s| !s.is_empty())?;
                let diff = item["duration"].as_f64().map_or(0.0, |d| (d - duration).abs());
                let class = if diff <= 5.0 { 0 } else if diff <= 15.0 { 1 } else { 2 };
                if strict && duration > 0.0 && diff > 15.0 {
                    return None;
                }
                Some(((class, censored.find_iter(synced).count(), diff as u64), synced))
            })
            .min_by_key(|(score, _)| *score);
        if let Some((_, synced)) = best {
            return Some(synced.to_string());
        }
    }
    None
}

/// VI: Thứ tự ưu tiên: file `lyrics/*.lrc` của người dùng, cache, rồi LRCLIB.
/// EN: Lookup order: user `lyrics/*.lrc` files, cache, then LRCLIB.
fn get_lyrics(t: &Track) -> Vec<(f64, String)> {
    // VI: Bỏ qua nội dung dài hơn 15 phút vì thường không phải một bài hát.
    // EN: Ignore media longer than 15 minutes because it is usually not a song.
    if t.duration > 900.0 {
        return Vec::new();
    }
    let name: String = format!("{} - {}", t.title, t.artist)
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .take(60) // VI: Giới hạn độ dài tên file để tránh vượt giới hạn tên file trên macOS.
    // EN: Limit the filename length to avoid exceeding macOS filename limits.
        .collect();
    let local = data_dir().join("lyrics").join(format!("{name}.lrc"));
    let cache = data_dir().join("cache").join(format!("{name} {}.lrc", t.duration.round()));
    if let Ok(text) = fs::read_to_string(&local).or_else(|_| fs::read_to_string(&cache)) {
        return parse_lrc(&text);
    }
    let Some(synced) = search_lrclib(&t.title, &t.artist, t.duration, !is_music_app(t.source)) else {
        return Vec::new();
    };
    let _ = fs::write(&cache, &synced);
    parse_lrc(&synced)
}

fn clean_cache() {
    let Ok(files) = fs::read_dir(data_dir().join("cache")) else {
        return;
    };
    for file in files.flatten() {
        let age = file.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a > CACHE_MAX_AGE) {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// VI: Tên hiển thị trên Discord; file được đọc lại thường xuyên nên thay đổi có hiệu lực ngay.
/// EN: The display name shown on Discord; the file is reread frequently, so edits apply immediately.
fn read_name() -> String {
    let name: String = fs::read_to_string(data_dir().join("name.txt"))
        .unwrap_or_default()
        .trim_start_matches('\u{feff}')
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .chars()
        .take(32)
        .collect();
    if name.is_empty() { "Mình".into() } else { name }
}

/// VI: `image.txt`: URL ảnh HTTPS (PNG/JPG/GIF) hoặc tên asset Discord. Để trống sẽ dùng `logo`.
/// EN: `image.txt`: an HTTPS image URL (PNG/JPG/GIF) or a Discord asset name. Defaults to `logo` when empty.
fn read_image() -> String {
    let text = fs::read_to_string(data_dir().join("image.txt")).unwrap_or_default();
    let image = text.trim_start_matches('\u{feff}').lines().next().unwrap_or("").trim();
    // VI: Discord chỉ nhận tối đa 256 ký tự cho trường ảnh.
    // EN: Discord accepts up to 256 characters for the image field.
    if image.is_empty() || image.len() > 256 { "logo".into() } else { image.to_string() }
}

fn read_offset() -> f64 {
    fs::read_to_string(data_dir().join("offset.txt"))
        .ok()
        .and_then(|s| s.trim().replace(',', ".").parse().ok())
        .unwrap_or(0.0)
}

fn clip(text: &str) -> String {
    let mut s: String = text.chars().take(128).collect();
    while s.chars().count() < 2 {
        s.push(' ');
    }
    s
}

// VI: Tạo và gửi Discord Activity cho bài hát/lyric hiện tại.
// EN: Build and publish the Discord Activity for the current track and lyric.
fn send(rpc: &mut DiscordIpcClient, t: &Track, position: f64, line: &str, synced: bool, name: &str, image: &str) -> bool {
    let song = clip(&format!("{} - {}", t.title, t.artist));
    let (details, state) = if line.is_empty() {
        (song, synced.then(|| INSTRUMENTAL.to_string()))
    } else {
        (clip(line), Some(song))
    };
    let query = urlencoding::encode(&format!("{} {}", t.title, t.artist)).into_owned();
    let (url, icon) = match t.source {
        "Apple Music" => (format!("https://music.apple.com/us/search?term={query}"), Some("applemusic")),
        "Spotify" => (format!("https://open.spotify.com/search/{query}"), Some("spotify")),
        "eSound" => (format!("https://music.youtube.com/search?q={query}"), Some("esound")),
        _ => (format!("https://music.youtube.com/search?q={query}"), None),
    };
    let url: String = url.chars().take(512).collect();
    let hover = clip(&format!("{name} đang nghe trên {}", t.source));
    let label = format!("Listening to {}", t.source);
    let start = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
        - position as i64;

    let mut times = Timestamps::new().start(start);
    if t.duration > 0.0 {
        times = times.end(start + t.duration as i64);
    }
    let mut activity = Activity::new()
        .name("MapLyric")
        .activity_type(ActivityType::Listening)
        .status_display_type(StatusDisplayType::Details)
        .details(&details)
        .timestamps(times)
        .assets(Assets::new().large_image(image).small_image(icon.unwrap_or("logo")).small_text(&hover))
        .buttons(vec![Button::new(&label, &url)]);
    if let Some(state) = &state {
        activity = activity.state(state);
    }
    rpc.set_activity(activity).is_ok()
}

#[cfg(not(windows))]
fn main() {
    run();
}

/// VI: Windows dùng icon khay hệ thống; vòng lặp cập nhật Rich Presence chạy trên luồng riêng.
/// EN: Windows uses a system-tray icon; the Rich Presence loop runs on a separate thread.
#[cfg(windows)]
fn main() {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, TrayIconBuilder};
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, TranslateMessage, MSG};

    let _ = fs::create_dir_all(data_dir());
    let name_file = data_dir().join("name.txt");
    let open_notepad = |path: &PathBuf| {
        let _ = std::process::Command::new("notepad").arg(path).spawn();
    };
    // VI: Lần chạy đầu tiên, tạo file tên mặc định và mở Notepad để người dùng chỉnh sửa.
    // EN: On first launch, create the default name file and open it in Notepad for editing.
    if !name_file.exists() {
        let _ = fs::write(&name_file, "Mình");
        open_notepad(&name_file);
    }
    let image_file = data_dir().join("image.txt");
    std::thread::spawn(run);

    let rename = MenuItem::new("Đổi tên", true, None);
    let picture = MenuItem::new("Đổi ảnh (dán link)", true, None);
    let folder = MenuItem::new("Mở thư mục cài đặt", true, None);
    let quit = MenuItem::new("Thoát", true, None);
    let menu = Menu::new();
    menu.append_items(&[&rename, &picture, &folder, &quit]).expect("menu");

    // VI: Tạo icon khay hệ thống hình tròn màu hồng.
    // EN: Create a pink circular system-tray icon.
    let mut pixels = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32i32 {
        for x in 0..32i32 {
            let inside = (x - 16).pow(2) + (y - 16).pow(2) <= 225;
            pixels.extend_from_slice(&[235, 90, 140, if inside { 255 } else { 0 }]);
        }
    }
    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("MapLyric")
        .with_icon(Icon::from_rgba(pixels, 32, 32).expect("icon"))
        .build()
        .expect("tray");

    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == rename.id() {
                open_notepad(&name_file);
            } else if event.id == picture.id() {
                if !image_file.exists() {
                    let _ = fs::write(&image_file, "");
                }
                open_notepad(&image_file);
            } else if event.id == folder.id() {
                let _ = std::process::Command::new("explorer").arg(data_dir()).spawn();
            } else if event.id == quit.id() {
                return; // tiến trình thoát, Discord tự xóa activity
            }
        }
    }
}

// VI: Vòng lặp chính: kết nối Discord, theo dõi bài hát và cập nhật lyric.
// EN: Main loop: connect to Discord, monitor playback, and update lyrics.
fn run() {
    for folder in ["lyrics", "cache"] {
        let _ = fs::create_dir_all(data_dir().join(folder));
    }
    clean_cache();
    let mut cleaned = Instant::now();
    let mut rpc = DiscordIpcClient::new(CLIENT_ID);
    let mut connected = false;
    let mut track: Option<Track> = None;
    let mut song = String::new();
    let mut lyrics: Vec<(f64, String)> = Vec::new();
    let mut shown: Option<String> = None;
    let mut sent: VecDeque<Instant> = VecDeque::new();
    let mut polled: Option<Instant> = None;

    loop {
        sleep(Duration::from_millis(200));
        if cleaned.elapsed() >= Duration::from_secs(24 * 3600) {
            clean_cache();
            cleaned = Instant::now();
        }
        if !connected {
            connected = rpc.connect().is_ok();
            if !connected {
                sleep(Duration::from_secs(5));
                continue;
            }
            shown = None;
        }
        if polled.is_none_or(|p| p.elapsed() >= POLL) {
            track = now_playing();
            polled = Some(Instant::now());
        }
        let Some(t) = &track else {
            if shown.take().is_some() {
                connected = rpc.clear_activity().is_ok();
            }
            song.clear();
            continue;
        };

        let key = format!("{}\n{}", t.title, t.artist);
        if key != song {
            song = key;
            lyrics = get_lyrics(t);
            polled = None; // tải xong thì đọc lại vị trí
            continue;
        }

        let position = t.position + t.read_at.elapsed().as_secs_f64();
        let target = position + LEAD + read_offset();
        let line = lyrics.iter().take_while(|l| l.0 <= target).last().map_or("", |l| l.1.as_str());
        let name = read_name();
        let image = read_image();
        let next = format!("{song}\n{line}\n{name}\n{image}");

        // VI: Giới hạn tối đa 5 lần cập nhật trong 20 giây, mỗi lần cách nhau ít nhất 1,5 giây.
        // EN: Allow at most 5 updates per 20 seconds, with at least 1.5 seconds between updates.
        while sent.front().is_some_and(|s| s.elapsed() >= Duration::from_secs(20)) {
            sent.pop_front();
        }
        let ready = sent.len() < 5
            && sent.back().is_none_or(|s| s.elapsed() >= Duration::from_millis(1500));
        if ready && shown.as_ref() != Some(&next) {
            connected = send(&mut rpc, t, position, line, !lyrics.is_empty(), &name, &image);
            shown = Some(next);
            sent.push_back(Instant::now());
        }
    }
}

// VI: Kiểm thử quy tắc gộp lyric và chèn mốc nhạc dạo.
// EN: Tests for lyric grouping and instrumental-marker insertion.
#[cfg(test)]
mod tests {
    #[test]
    fn groups_and_interlude() {
        let out = super::parse_lrc("[00:01.00]a\n[00:30.00]b\n[00:32.00]c");
        let want = [(1.0, "a"), (7.0, ""), (30.0, "b, c")];
        assert_eq!(out, want.map(|(t, s)| (t, s.to_string())));
    }
}
