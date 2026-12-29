// Windows: run in the background without a console window
#![cfg_attr(windows, windows_subsystem = "windows")]

mod api;
mod autostart;
mod crop;
mod icons;
#[cfg(target_os = "macos")]
mod mac_tray;
mod sync;
mod window;

use discord_rich_presence::{activity::*, DiscordIpc, DiscordIpcClient};
use regex::Regex;
use serde_json::Value;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(windows))]
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs};

// Paste your Discord application's ID between the quotes, or in the app's settings.
// Setting MAPLYRIC_CLIENT_ID while building works too.
const CLIENT_ID: &str = match option_env!("MAPLYRIC_CLIENT_ID") {
    Some(id) => id,
    None => "PUT YOUR APPLICATION ID HERE",
};
const LEAD: f64 = 1.5; // Discord shows a lyric about this many seconds after it is sent
const MERGE_GAP: f64 = 4.0;
const INTERLUDE_GAP: f64 = 11.0;
const INTERLUDE_AFTER: f64 = 6.0;
const INSTRUMENTAL: &str = "🎵";
const CACHE_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600); // cached lyrics older than this are deleted
const POLL: Duration = Duration::from_secs(2); // how often the player is polled; the position is estimated in between

struct Track {
    title: String,
    artist: String,
    position: f64,
    duration: f64,
    source: &'static str,
    read_at: Instant,
}

#[cfg(windows)]
fn data_dir() -> PathBuf {
    PathBuf::from(env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("MapLyric")
}

#[cfg(not(windows))]
fn data_dir() -> PathBuf {
    let home = env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Library/Application Support/MapLyric")
}

/// Display name for the id of the playing app.
fn source_name(app: &str) -> &'static str {
    let app = app.to_lowercase();
    let known: &[(&[&str], &'static str)] = &[
        (&["esound"], "eSound"),
        (&["spotify"], "Spotify"),
        (&["applemusic", "com.apple.music"], "Apple Music"),
        (&["youtube-music", "youtube music", "youtubemusic", "music.youtube"], "YouTube Music"),
        (&["soundcloud"], "SoundCloud"),
        (&["deezer"], "Deezer"),
        (&["coccoc"], "Cốc Cốc"),
        (&["chrome"], "Chrome"),
        (&["msedge", "microsoftedge", "edgemac"], "Edge"),
        (&["firefox", "308046b0af4a39cb"], "Firefox"),
        (&["brave"], "Brave"),
        (&["vivaldi"], "Vivaldi"),
        (&["opera"], "Opera"),
        (&["safari", "webkit"], "Safari"),
        (&["browser"], "browser"),
        (&["vlc"], "VLC"),
        (&["foobar"], "foobar2000"),
        (&["tidal"], "TIDAL"),
    ];
    known
        .iter()
        .find(|(keys, _)| keys.iter().any(|k| app.contains(k)))
        .map_or("computer", |(_, name)| *name)
}

/// ignore.txt: one app id fragment per line, e.g. chrome.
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
        // Apple Music on Windows reports "Artist — Album"
        if let Some((name, _)) = artist.split_once(" — ") {
            artist = name.to_string();
        }
        let timeline = session.GetTimelineProperties().ok()?;
        let seconds = |ticks: i64| ticks as f64 / 1e7;
        let mut position = seconds(timeline.Position().ok()?.Duration);
        // Windows updates the position irregularly, so add the elapsed time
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

/// Reads any player through `media-control` (brew). None = not installed.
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

/// macOS did not let us read the player.
static DENIED: AtomicBool = AtomicBool::new(false);

#[cfg(not(windows))]
fn now_playing() -> Option<Track> {
    DENIED.store(false, Ordering::Relaxed);
    if let Some(result) = media_control() {
        return result;
    }
    for (app, source) in [("Spotify", "Spotify"), ("Music", "Apple Music")] {
        // only ask running apps so AppleScript does not launch them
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
        // -1743: the user has not allowed MapLyric to ask this app
        let denied = String::from_utf8_lossy(&out.stderr).contains("-1743");
        DENIED.store(denied, Ordering::Relaxed);
        if denied {
            continue;
        }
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

    // insert interludes and merge lines that are close together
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

    // drop very short blank lines because each one uses a rate limit slot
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

/// Picks an LRCLIB result: closest duration first, then least censored.
fn search_lrclib(title: &str, artist: &str, duration: f64, strict: bool) -> Option<String> {
    let censored = Regex::new(r"\*{2,}|[A-Za-z]\*+").unwrap();
    let extra = Regex::new(r"(?i)\s*([\(\[](feat|ft|clean|radio edit|explicit|remaster|official|mv|m/v|lyric|audio)[^\)\]]*[\)\]]|-\s*(clean|radio edit|explicit|remaster).*$)").unwrap();
    let clean_title = extra.replace_all(title, "").to_string();
    let main_artist = artist.split([',', '&']).next().unwrap_or(artist).trim();
    let main_artist = main_artist.trim_end_matches(" - Topic");
    // YouTube titles usually include the artist already
    let query = if strict && clean_title.contains(" - ") {
        clean_title.clone()
    } else {
        format!("{clean_title} {main_artist}")
    };

    // "Artist - Title", as in most video titles
    let split = clean_title.split_once(" - ").map(|(a, t)| (a.trim(), t.trim()));
    let mut attempts: Vec<Vec<(&str, &str)>> = vec![
        vec![("track_name", title), ("artist_name", artist)],
        vec![("q", &query)],
    ];
    if let Some((a, t)) = split {
        attempts.push(vec![("track_name", t), ("artist_name", a)]);
    }
    let mut best: Option<((i32, usize, u64), String)> = None;
    for params in attempts {
        let mut request = ureq::get("https://lrclib.net/api/search").timeout(Duration::from_secs(10));
        for (key, value) in params {
            request = request.query(key, value);
        }
        let Some(items) = request.call().ok().and_then(|r| r.into_json::<Vec<Value>>().ok()) else {
            continue;
        };
        let found = items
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
        // a version of another length is out of time, so look further for a better one
        if let Some((score, synced)) = found {
            if best.as_ref().is_none_or(|(b, _)| score < *b) {
                best = Some((score, synced.to_string()));
            }
        }
        if best.as_ref().is_some_and(|(score, _)| score.0 == 0) {
            break;
        }
    }
    best.map(|(_, synced)| synced)
}

/// The name, without .lrc, that a song's lyric file must have.
fn file_name(title: &str, artist: &str) -> String {
    format!("{title} - {artist}")
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .take(60) // macOS file names are limited to 255 bytes
        .collect()
}

fn cache_file(t: &Track) -> PathBuf {
    data_dir().join("cache").join(format!("{} {}.lrc", file_name(&t.title, &t.artist), t.duration.round()))
}

/// Order: your lyrics/*.lrc, the cache, then LRCLIB.
fn get_lyrics(t: &Track) -> Vec<(f64, String)> {
    // anything longer than 15 minutes is not a song
    if t.duration > 900.0 {
        return Vec::new();
    }
    let local = data_dir().join("lyrics").join(format!("{}.lrc", file_name(&t.title, &t.artist)));
    let cache = cache_file(t);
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

/// Name shown on Discord, re-read continuously so edits apply at once.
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
    if name.is_empty() { tr("Mình", "Me").into() } else { name }
}

/// lang.txt: "vi" (default) or "en".
fn english() -> bool {
    fs::read_to_string(data_dir().join("lang.txt")).is_ok_and(|s| s.trim() == "en")
}

fn tr(vi: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { vi }
}

fn source_label(source: &'static str) -> &'static str {
    match source {
        "browser" => tr("trình duyệt", "browser"),
        "computer" => tr("máy tính", "computer"),
        other => other,
    }
}

/// image.txt: an https image link (png, jpg, gif) or an asset name. Empty means "logo".
fn read_image() -> String {
    let text = fs::read_to_string(data_dir().join("image.txt")).unwrap_or_default();
    let image = text.trim_start_matches('\u{feff}').lines().next().unwrap_or("").trim();
    // Discord accepts at most 256 characters for an image
    if image.len() > 256 { String::new() } else { image.to_string() }
}

/// activity.txt: what follows "Listening to". {song}, {artist} and {app} are filled in.
fn read_activity(t: &Track) -> String {
    let text = fs::read_to_string(data_dir().join("activity.txt")).unwrap_or_default();
    let text = text.trim_start_matches('\u{feff}').lines().next().unwrap_or("").trim();
    let text = text.replace("{song}", &t.title).replace("{artist}", &t.artist).replace("{app}", source_label(t.source));
    if text.trim().is_empty() { "MapLyric".into() } else { clip(text.trim()) }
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

fn send(rpc: &mut DiscordIpcClient, t: &Track, position: f64, line: &str, synced: bool, title: &str, name: &str, large: &str, small: Option<&str>) -> bool {
    let song = clip(&format!("{} - {}", t.title, t.artist));
    let (details, state) = if line.is_empty() {
        (song, synced.then(|| INSTRUMENTAL.to_string()))
    } else {
        (clip(line), Some(song))
    };
    let query = urlencoding::encode(&format!("{} {}", t.title, t.artist)).into_owned();
    let url = match t.source {
        "Apple Music" => format!("https://music.apple.com/us/search?term={query}"),
        "Spotify" => format!("https://open.spotify.com/search/{query}"),
        _ => format!("https://music.youtube.com/search?q={query}"),
    };
    let url: String = url.chars().take(512).collect();
    let place = source_label(t.source);
    let hover = clip(&format!("{name} {} {place}", tr("đang nghe trên", "is listening on")));
    let label = format!("Listening to {place}");
    let start = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
        - position as i64;

    let mut times = Timestamps::new().start(start);
    if t.duration > 0.0 {
        times = times.end(start + t.duration as i64);
    }
    let mut assets = Assets::new().large_image(large);
    if let Some(small) = small {
        assets = assets.small_image(small).small_text(&hover);
    }
    let mut activity = Activity::new()
        .name(title)
        .activity_type(ActivityType::Listening)
        .status_display_type(StatusDisplayType::Details)
        .details(&details)
        .timestamps(times)
        .assets(assets)
        .buttons(vec![Button::new(&label, &url)]);
    if let Some(state) = &state {
        activity = activity.state(state);
    }
    rpc.set_activity(activity).is_ok()
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    if has("--window") {
        return window::run();
    }
    if has("--autostart-on") {
        return autostart::set(true);
    }
    let show = !has("--background");
    if !api::start(show) {
        return; // already running
    }
    let _ = fs::create_dir_all(data_dir());
    autostart::refresh();
    if show {
        api::open_window();
    }
    #[cfg(windows)]
    {
        std::thread::spawn(run);
        tray();
        api::close_window();
    }
    #[cfg(target_os = "macos")]
    {
        std::thread::spawn(run);
        mac_tray::run();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    run();
}

fn client_id() -> String {
    let id = fs::read_to_string(data_dir().join("client_id.txt")).unwrap_or_default();
    let id = id.trim_start_matches('\u{feff}').trim();
    if id.is_empty() { CLIENT_ID.into() } else { id.into() }
}

fn valid_id(id: &str) -> bool {
    id.len() >= 15 && id.bytes().all(|b| b.is_ascii_digit())
}

/// The app icon as RGBA pixels.
fn icon_pixels(size: u32) -> Vec<u8> {
    image::load_from_memory(include_bytes!("../assets/icon.png"))
        .map(|i| i.resize_exact(size, size, image::imageops::FilterType::Lanczos3).into_rgba8().into_raw())
        .unwrap_or_else(|_| vec![255; (size * size * 4) as usize])
}

/// Windows tray icon. Returns when the user quits.
#[cfg(windows)]
fn tray() {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, TranslateMessage, MSG};

    let open = MenuItem::new("Mở MapLyric / Open", true, None);
    let toggle = MenuItem::new("Bật, tắt / Turn on, off", true, None);
    let quit = MenuItem::new("Thoát / Quit", true, None);
    let menu = Menu::new();
    menu.append_items(&[&open, &toggle, &quit]).expect("menu");

    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("MapLyric")
        .with_icon(Icon::from_rgba(icon_pixels(32), 32, 32).expect("icon"))
        .build()
        .expect("tray");

    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                api::open_window();
            }
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == open.id() {
                api::open_window();
            } else if event.id == toggle.id() {
                api::set_paused(!api::paused());
            } else if event.id == quit.id() {
                return; // the process exits and Discord clears the activity
            }
        }
    }
}

/// "idle" when Discord accepted us, "rejected" when it does not know the ID.
fn connect(rpc: &mut DiscordIpcClient) -> &'static str {
    let hello = serde_json::json!({"v": 1, "client_id": rpc.client_id});
    if rpc.connect_ipc().and_then(|_| rpc.send(hello, 0)).is_err() {
        return "waiting";
    }
    match rpc.recv() {
        Ok((1, _)) => "idle",
        Ok((_, answer)) if answer["code"] == 4000 => "rejected",
        _ => "waiting",
    }
}

/// Hands the song and its lyrics to the window.
fn show_track(t: &Track, lyrics: &[(f64, String)], loading: bool) {
    if let Ok(mut state) = api::STATE.lock() {
        state.status = "playing";
        state.now = Some(api::Now {
            title: t.title.clone(),
            artist: t.artist.clone(),
            source: t.source,
            position: t.position,
            duration: t.duration,
            at: t.read_at,
            loading,
            line: None,
            heard: None,
            large: icons::large(&client_id(), &read_image()),
            small: icons::small(&client_id(), t.source),
            activity: read_activity(t),
            shift: sync::shift(&sync::song_key(&t.title, &t.artist)),
            lyrics: lyrics.to_vec(),
        });
    }
}

// Main loop: connect to Discord, follow the player, send lyrics.
fn run() {
    for folder in ["lyrics", "cache"] {
        let _ = fs::create_dir_all(data_dir().join(folder));
    }
    clean_cache();
    let mut cleaned = Instant::now();
    let mut id = client_id();
    let mut rpc = DiscordIpcClient::new(&id);
    let mut connected = false;
    let mut track: Option<Track> = None;
    let mut song = String::new();
    let mut lyrics: Vec<(f64, String)> = Vec::new();
    let mut shown: Option<String> = None;
    let mut sent: VecDeque<Instant> = VecDeque::new();
    let mut polled: Option<Instant> = None;
    let mut clock = sync::Clock::default();

    loop {
        sleep(Duration::from_millis(200));
        if cleaned.elapsed() >= Duration::from_secs(24 * 3600) {
            clean_cache();
            cleaned = Instant::now();
        }
        if id != client_id() {
            let _ = rpc.close();
            id = client_id();
            rpc = DiscordIpcClient::new(&id);
            connected = false;
        }
        if api::paused() {
            if shown.take().is_some() {
                connected = rpc.clear_activity().is_ok();
            }
            api::set_status("paused");
            song.clear();
            continue;
        }
        if !valid_id(&id) {
            api::set_status("no_id");
            continue;
        }
        if !connected {
            let status = connect(&mut rpc);
            connected = status == "idle";
            if !connected {
                api::set_status(status);
                song.clear();
                sleep(Duration::from_secs(5));
                continue;
            }
            shown = None;
        }
        if polled.is_none_or(|p| p.elapsed() >= POLL) {
            track = now_playing();
            match &mut track {
                Some(t) => t.position = clock.read(&sync::song_key(&t.title, &t.artist), t.position, t.read_at),
                None => clock.pause(Instant::now()),
            }
            polled = Some(Instant::now());
        }
        let Some(t) = &track else {
            api::set_status(if DENIED.load(Ordering::Relaxed) { "denied" } else { "idle" });
            if shown.take().is_some() {
                connected = rpc.clear_activity().is_ok();
            }
            song.clear();
            continue;
        };

        let key = format!("{}\n{}", t.title, t.artist);
        if api::take_refetch() {
            let _ = fs::remove_file(cache_file(t));
            song.clear();
        }
        if key != song {
            song = key;
            show_track(t, &[], true);
            lyrics = get_lyrics(t);
            show_track(t, &lyrics, false);
            polled = None; // read the position again after downloading
            continue;
        }

        let position = t.position + t.read_at.elapsed().as_secs_f64();
        let shift = sync::shift(&sync::song_key(&t.title, &t.artist));
        let line_at = |time: f64| lyrics.iter().take_while(|l| l.0 <= time).count().checked_sub(1);
        let heard = line_at(position + shift);
        let index = line_at(position + shift + LEAD + read_offset());
        let line = index.map_or("", |i| lyrics[i].1.as_str());
        if let Ok(mut state) = api::STATE.lock() {
            state.status = "playing";
            if let Some(now) = &mut state.now {
                (now.line, now.heard, now.position, now.at) = (index, heard, t.position, t.read_at);
            }
        }
        let name = read_name();
        let title = read_activity(t);
        let large = icons::large(&id, &read_image());
        let small = icons::small(&id, t.source);
        if let Ok(mut state) = api::STATE.lock() {
            if let Some(now) = &mut state.now {
                now.large.clone_from(&large);
                now.small.clone_from(&small);
                now.activity.clone_from(&title);
                now.shift = shift;
            }
        }
        let next = format!("{song}\n{line}\n{name}\n{large}\n{small:?}\n{title}\n{}", english());

        // at most 5 updates per 20 seconds, at least 1.5 seconds apart
        while sent.front().is_some_and(|s| s.elapsed() >= Duration::from_secs(20)) {
            sent.pop_front();
        }
        let ready = sent.len() < 5
            && sent.back().is_none_or(|s| s.elapsed() >= Duration::from_millis(1500));
        if ready && shown.as_ref() != Some(&next) {
            connected = send(&mut rpc, t, position, line, !lyrics.is_empty(), &title, &name, &large, small.as_deref());
            shown = Some(next);
            sent.push_back(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn groups_and_interlude() {
        let out = super::parse_lrc("[00:01.00]a\n[00:30.00]b\n[00:32.00]c");
        let want = [(1.0, "a"), (7.0, ""), (30.0, "b, c")];
        assert_eq!(out, want.map(|(t, s)| (t, s.to_string())));
    }
}
