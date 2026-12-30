// Windows: run in the background without a console window
#![cfg_attr(windows, windows_subsystem = "windows")]

mod api;
mod autostart;
mod crop;
mod discord;
mod icons;
mod lyrics;
mod notify;
#[cfg(target_os = "macos")]
mod mac_tray;
mod player;
mod sync;
mod update;
mod window;

use discord::{Answer, Connection, Discord, Pace};
use lyrics::{file_name, Lookup};
use player::Track;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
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
const INSTRUMENTAL: &str = "🎵";

#[cfg(windows)]
fn data_dir() -> PathBuf {
    PathBuf::from(env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("MapLyric")
}

#[cfg(not(windows))]
fn data_dir() -> PathBuf {
    let home = env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Library/Application Support/MapLyric")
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

/// The card for Discord. `line` is empty before the first line and during an interlude.
fn activity(t: &Track, start: i64, line: &str, synced: bool, title: &str, name: &str, large: &str, small: Option<&str>) -> Value {
    let song = clip(&if t.artist.is_empty() { t.title.clone() } else { format!("{} - {}", t.title, t.artist) });
    let query = urlencoding::encode(&format!("{} {}", t.title, t.artist)).into_owned();
    let url = match t.source {
        "Apple Music" => format!("https://music.apple.com/us/search?term={query}"),
        "Spotify" => format!("https://open.spotify.com/search/{query}"),
        _ => format!("https://music.youtube.com/search?q={query}"),
    };
    let mut url: String = url.chars().take(512).collect();
    // do not cut an encoded letter in half
    if let Some(cut) = url.rfind('%').filter(|i| i + 3 > url.len()) {
        url.truncate(cut);
    }
    let place = source_label(t.source);
    let mut card = json!({
        "name": title,
        "type": 2, // listening
        "status_display_type": 2, // the first line is shown next to the user's name
        "details": if line.is_empty() { song.clone() } else { clip(line) },
        "timestamps": {"start": start},
        "assets": {"large_image": large},
        // Discord allows two
        "buttons": [
            {"label": format!("Listening to {place}"), "url": url},
            {"label": tr("MapLyric trên GitHub", "MapLyric on GitHub"), "url": update::REPO},
        ],
    });
    if !line.is_empty() {
        card["state"] = song.into();
    } else if synced {
        card["state"] = clip(INSTRUMENTAL).into();
    }
    if t.duration > 0.0 {
        card["timestamps"]["end"] = (start + t.duration as i64).into();
    }
    if let Some(small) = small {
        card["assets"]["small_image"] = small.into();
        card["assets"]["small_text"] = clip(&format!("{name} {} {place}", tr("đang nghe trên", "is listening on"))).into();
    }
    card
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
    update::watch();
    if show {
        api::open_window();
    }
    #[cfg(windows)]
    {
        std::thread::spawn(run);
        tray();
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

/// The thread that `tray` runs on.
#[cfg(windows)]
static TRAY_THREAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(windows)]
static QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
    TRAY_THREAD.store(unsafe { windows::Win32::System::Threading::GetCurrentThreadId() }, Ordering::Relaxed);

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
                QUIT.store(true, Ordering::Relaxed);
            }
        }
        if QUIT.load(Ordering::Relaxed) {
            api::close_window();
            // removing the icon must not keep the program alive
            std::thread::spawn(|| {
                sleep(Duration::from_millis(1000));
                std::process::exit(0);
            });
            return; // the process exits and Discord clears the activity
        }
    }
}

/// The lyrics of one song and how the search for them is going.
#[derive(Default)]
struct Search {
    lines: lyrics::Lines,
    running: Option<Receiver<Lookup>>,
    /// The song length that was searched with.
    duration: f64,
    failures: u32,
    retry_at: Option<Instant>,
}

impl Search {
    fn start(&mut self, t: &Track) {
        self.duration = t.duration;
        self.retry_at = None;
        self.running = Some(lyrics::find(t));
    }

    /// Returns true when something changed.
    fn update(&mut self, t: &Track) -> bool {
        // browsers often report the length of the previous video for the first seconds
        if t.duration > 0.0 && (t.duration - self.duration).abs() > 3.0 {
            self.failures = 0;
            self.start(t);
            return true;
        }
        if self.retry_at.is_some_and(|at| Instant::now() >= at) {
            self.start(t);
        }
        let result = match self.running.as_ref().map(|r| r.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => return false,
            Some(result) => result.unwrap_or(Lookup::Failed),
        };
        self.running = None;
        match result {
            Lookup::Found(lines) => {
                self.lines = lines;
                self.failures = 0;
            }
            Lookup::NotFound => {
                self.lines.clear();
                self.failures = 0;
            }
            Lookup::Failed => {
                let wait = [3, 8, 20, 40][self.failures.min(3) as usize];
                self.failures += 1;
                self.retry_at = Some(Instant::now() + Duration::from_secs(wait));
            }
        }
        true
    }

    fn progress(&self) -> &'static str {
        match (self.lines.is_empty(), self.failures, &self.running) {
            (false, ..) => "found",
            (_, 1.., _) => "retrying",
            (_, _, Some(_)) => "searching",
            _ => "none",
        }
    }
}

/// Hands the song and its lyrics to the window.
fn show_track(t: &Track, search: &Search) {
    if let Ok(mut state) = api::STATE.lock() {
        state.status = "playing";
        state.now = Some(api::Now {
            title: t.title.clone(),
            artist: t.artist.clone(),
            source: t.source,
            position: t.position,
            duration: t.duration,
            at: t.read_at,
            search: search.progress(),
            shown: String::new(),
            refused: String::new(),
            heard: None,
            large: icons::large(&client_id(), &read_image()),
            small: icons::small(&client_id(), t.source),
            activity: read_activity(t),
            shift: sync::shift(&sync::song_key(&t.title, &t.artist)),
            lyrics: search.lines.clone(),
        });
    }
}

/// What Discord was last told.
#[derive(Clone, PartialEq)]
struct Shown {
    song: String,
    line: String,
    synced: bool,
    /// Everything else: name, images, length and start.
    rest: String,
}

/// Whether to send now. When only one update is left for the next seconds, it is kept for
/// a line that is about to come.
fn worth_sending(next: &Shown, last: Option<&Shown>, tight: bool, until_next_line: f64) -> bool {
    let Some(last) = last else { return true };
    if next == last {
        return false;
    }
    if !tight || next.song != last.song {
        return true;
    }
    let only_looks = next.line == last.line && next.synced == last.synced;
    let wait = if only_looks || next.line.is_empty() { 8.0 } else { 1.5 };
    until_next_line > wait
}

/// Main loop: follow the player, send lyrics to Discord.
fn run() {
    for folder in ["lyrics", "cache"] {
        let _ = fs::create_dir_all(data_dir().join(folder));
    }
    lyrics::clean_cache();
    let mut cleaned = Instant::now();
    let player = player::watch();
    let mut discord = Discord::default();
    let mut pace = Pace::default();
    let mut id = client_id();
    let mut connect_at = Instant::now();
    let mut problem = "waiting";
    let mut track: Option<Track> = None;
    let mut missing_since: Option<Instant> = None;
    let mut clock = sync::Clock::default();
    let mut song = String::new();
    let mut search = Search::default();
    let mut start = 0.0;
    let mut shown: Option<Shown> = None;
    let mut visible = false; // there is a card on Discord
    let mut pending: Option<(u64, Instant)> = None;
    let mut answers_seen = false;
    let mut refusals = 0;

    loop {
        sleep(Duration::from_millis(100));
        if cleaned.elapsed() >= Duration::from_secs(24 * 3600) {
            lyrics::clean_cache();
            cleaned = Instant::now();
        }

        // the player
        while let Ok(reading) = player.try_recv() {
            match reading {
                Some(mut t) => {
                    t.position = clock.read(&sync::song_key(&t.title, &t.artist), t.position, t.read_at);
                    missing_since = None;
                    track = Some(t);
                }
                // between two songs, players report nothing for a moment
                None if track.is_some() => {
                    let since = *missing_since.get_or_insert_with(Instant::now);
                    clock.pause(since);
                    if since.elapsed() >= Duration::from_millis(2500) {
                        track = None;
                    }
                }
                None => {}
            }
        }

        // Discord
        if id != client_id() {
            discord.close();
            id = client_id();
            connect_at = Instant::now();
        }
        for answer in discord.answers() {
            answers_seen = true;
            match answer {
                Answer::Accepted(n) if pending.is_some_and(|p| p.0 == n) => {
                    pending = None;
                    refusals = 0;
                    pace.accepted();
                    set_refused("");
                }
                Answer::Refused { id: n, limited, reason } if pending.is_some_and(|p| p.0 == n) => {
                    pending = None;
                    pace.refused(Instant::now(), limited);
                    if !limited {
                        refusals += 1;
                        set_refused(&reason);
                    }
                    // send it again, unless Discord keeps refusing the same thing
                    if limited || refusals < 3 {
                        shown = None;
                    }
                }
                _ => {}
            }
        }
        // Discord stopped answering: connect again
        if answers_seen && pending.is_some_and(|p| p.1.elapsed() >= Duration::from_secs(10)) {
            discord.close();
        }

        let paused = api::paused();
        if paused || track.is_none() {
            if visible && discord.connected() && discord.set_activity(Value::Null).is_ok() {
                pace.sent(Instant::now());
            }
            visible = false;
            shown = None;
            pending = None;
            song.clear();
        }
        if paused {
            api::set_status("paused");
            continue;
        }
        if !valid_id(&id) {
            api::set_status("no_id");
            continue;
        }
        if !discord.connected() {
            visible = false;
            shown = None;
            pending = None;
            answers_seen = false;
            if Instant::now() >= connect_at {
                problem = match discord.connect(&id) {
                    Connection::Ready => "",
                    Connection::Rejected => "rejected",
                    Connection::NotRunning => "waiting",
                };
                connect_at = Instant::now() + Duration::from_secs(5);
            }
            if !discord.connected() {
                api::set_status(problem);
                continue;
            }
        }
        let Some(t) = &track else {
            api::set_status(if player::DENIED.load(Ordering::Relaxed) { "denied" } else { "idle" });
            continue;
        };

        // the lyrics
        let key = format!("{}\n{}", t.title, t.artist);
        let refetch = api::take_refetch();
        if refetch {
            lyrics::forget(t);
        }
        if key != song || refetch {
            song = key;
            search = Search::default();
            search.start(t);
            show_track(t, &search);
        }
        if search.update(t) || !api::has_song() {
            show_track(t, &search);
        }

        let position = t.now();
        let shift = sync::shift(&sync::song_key(&t.title, &t.artist));
        let line_at = |time: f64| search.lines.iter().take_while(|l| l.0 <= time).count().checked_sub(1);
        let heard = line_at(position + shift);
        let ahead = position + shift + LEAD + read_offset();
        let index = line_at(ahead);
        let line = index.map_or("", |i| search.lines[i].1.as_str());
        let until_next_line = search.lines.get(index.map_or(0, |i| i + 1)).map_or(f64::MAX, |l| l.0 - ahead);

        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64();
        // keep the start steady, so that Discord's progress bar does not jump
        if f64::abs(now - position - start) > 2.0 {
            start = now - position;
        }
        let (name, title) = (read_name(), read_activity(t));
        let (large, small) = (icons::large(&id, &read_image()), icons::small(&id, t.source));
        let next = Shown {
            song: song.clone(),
            line: line.to_string(),
            synced: !search.lines.is_empty(),
            rest: format!("{name}\n{large}\n{small:?}\n{title}\n{}\n{}\n{start}", english(), t.duration.round()),
        };
        if pace.ready(Instant::now()) && worth_sending(&next, shown.as_ref(), pace.tight(), until_next_line) {
            let card = activity(t, start as i64, line, next.synced, &title, &name, &large, small.as_deref());
            if let Ok(number) = discord.set_activity(card) {
                pending = Some((number, Instant::now()));
                shown = Some(next);
                visible = true;
                pace.sent(Instant::now());
            }
        }

        if let Ok(mut state) = api::STATE.lock() {
            state.status = "playing";
            if let Some(now) = &mut state.now {
                (now.heard, now.position, now.duration, now.at) = (heard, t.position, t.duration, t.read_at);
                (now.large, now.small, now.activity, now.shift) = (large, small, title, shift);
                if let Some(s) = shown.as_ref().filter(|s| s.song == song) {
                    now.shown.clone_from(&s.line);
                }
            }
        }
    }
}

fn set_refused(reason: &str) {
    if let Ok(mut state) = api::STATE.lock() {
        if let Some(now) = &mut state.now {
            now.refused = reason.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_update_for_the_next_line() {
        let shown = |line: &str, rest: &str| Shown { song: "s".into(), line: line.into(), synced: true, rest: rest.into() };
        let last = shown("a", "x");
        assert!(!worth_sending(&last.clone(), Some(&last), false, 99.0));
        assert!(worth_sending(&shown("a", "y"), Some(&last), false, 1.0));
        assert!(!worth_sending(&shown("a", "y"), Some(&last), true, 3.0)); // a new logo can wait
        assert!(!worth_sending(&shown("", "x"), Some(&last), true, 5.0)); // a short interlude too
        assert!(worth_sending(&shown("", "x"), Some(&last), true, 12.0));
        assert!(worth_sending(&shown("b", "x"), Some(&last), true, 4.2));
    }

    fn track() -> Track {
        Track { title: "Bài hát".into(), artist: "Ca sĩ".into(), position: 0.0, duration: 180.0, source: "Chrome", read_at: Instant::now() }
    }

    #[test]
    fn tries_again_after_a_network_error() {
        let t = track();
        let answer = |result: Lookup| {
            let (send, receive) = std::sync::mpsc::channel();
            send.send(result).unwrap();
            Some(receive)
        };
        let mut search = Search { duration: 180.0, running: answer(Lookup::Failed), ..Default::default() };
        assert!(search.update(&t));
        assert_eq!(search.progress(), "retrying");
        assert!(search.retry_at.is_some());
        search.running = answer(Lookup::Found(vec![(1.0, "a".into())]));
        assert!(search.update(&t));
        assert_eq!((search.progress(), search.failures), ("found", 0));
        search.running = answer(Lookup::NotFound);
        search.update(&t);
        assert_eq!(search.progress(), "none");
    }

    #[test]
    fn builds_a_card() {
        let t = track();
        let card = activity(&t, 100, "lời", true, "MapLyric", "Mình", "logo", None);
        assert_eq!((&card["details"], &card["state"]), (&json!("lời"), &json!("Bài hát - Ca sĩ")));
        assert_eq!(card["timestamps"], json!({"start": 100, "end": 280}));
        assert_eq!(card["buttons"][1]["url"], "https://github.com/mhhmaple/MapLyric");
        let labels = card["buttons"].as_array().unwrap().iter().map(|b| b["label"].as_str().unwrap());
        assert!(labels.clone().count() == 2 && labels.clone().all(|l| l.len() <= 32));
        let card = activity(&t, 100, "", true, "MapLyric", "Mình", "logo", Some("x"));
        assert_eq!((&card["details"], &card["state"]), (&json!("Bài hát - Ca sĩ"), &json!("🎵 ")));
        assert_eq!(activity(&t, 1, "", false, "m", "n", "logo", None)["state"], Value::Null);
    }
}
