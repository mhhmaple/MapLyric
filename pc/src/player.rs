//! Finds out what is playing, on any music app or browser.
use crate::data_dir;
#[cfg(not(windows))]
use serde_json::Value;
use std::fs;
#[cfg(not(windows))]
use std::process::Command;
use std::sync::atomic::AtomicBool;
#[cfg(not(windows))]
use std::sync::atomic::Ordering;
use std::sync::mpsc::{sync_channel, Receiver};
use std::thread;
use std::time::{Duration, Instant};
#[cfg(windows)]
use std::time::{SystemTime, UNIX_EPOCH};

/// How often the player is asked; the position is estimated in between.
const POLL: Duration = Duration::from_millis(if cfg!(windows) { 1000 } else { 2000 });

#[derive(Clone)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub position: f64,
    pub duration: f64,
    pub source: &'static str,
    pub read_at: Instant,
}

impl Track {
    pub fn is_music_app(&self) -> bool {
        is_music_app(self.source)
    }

    pub fn now(&self) -> f64 {
        self.position + self.read_at.elapsed().as_secs_f64()
    }
}

/// Asks the player again and again on its own thread, because a busy player can take
/// seconds to answer.
pub fn watch() -> Receiver<Option<Track>> {
    let (send, receive) = sync_channel(1);
    thread::spawn(move || {
        while send.send(now_playing()).is_ok() {
            thread::sleep(POLL);
        }
    });
    receive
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
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    fn read(session: &Session) -> Option<Track> {
        let app = session.SourceAppUserModelId().ok()?.to_string();
        if session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()? != Status::Playing || ignored(&app) {
            return None;
        }
        let media = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let title = media.Title().ok()?.to_string().trim().to_string();
        if title.is_empty() {
            return None;
        }
        let mut artist = media.Artist().map(|a| a.to_string()).unwrap_or_default();
        // Apple Music on Windows reports "Artist — Album"
        if let Some((name, _)) = artist.split_once(" — ") {
            artist = name.to_string();
        }
        let timeline = session.GetTimelineProperties().ok();
        let seconds = |ticks: i64| ticks as f64 / 1e7;
        let (mut position, mut duration) = (0.0, 0.0);
        if let Some(t) = timeline {
            position = seconds(t.Position().ok()?.Duration);
            duration = seconds(t.EndTime().ok()?.Duration);
            // Windows updates the position irregularly, so add the elapsed time
            let updated = seconds(t.LastUpdatedTime().ok()?.UniversalTime) - 11_644_473_600.0;
            let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
            if updated > 0.0 {
                position += (now - updated).max(0.0);
            }
        }
        if duration > 0.0 {
            position = position.min(duration);
        }
        Some(Track { title, artist, position, duration, source: source_name(&app), read_at: Instant::now() })
    }
    let manager = Manager::RequestAsync().ok()?.get().ok()?;
    let mut sessions: Vec<_> = manager.GetSessions().ok()?.into_iter().collect();
    sessions.sort_by_key(|s| {
        let app = s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default();
        !is_music_app(source_name(&app))
    });
    // one app that cannot be read must not hide the others
    sessions.iter().find_map(read)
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
pub static DENIED: AtomicBool = AtomicBool::new(false);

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
