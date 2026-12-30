//! The background part and the window are two processes. They talk over a small
//! JSON API on 127.0.0.1, which also makes sure only one MapLyric runs.
use crate::{autostart, client_id, data_dir, read_offset, sync, update, CLIENT_ID, LEAD};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{self, Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

const ADDR: &str = "127.0.0.1:47653";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Each one is stored in its own <name>.txt.
const FIELDS: [&str; 7] = ["name", "activity", "image", "offset", "client_id", "lang", "auto_update"];

/// What the window shows. Filled by the lyric loop.
pub struct State {
    /// "paused", "no_id", "waiting", "rejected", "denied", "idle" or "playing"
    pub status: &'static str,
    pub now: Option<Now>,
}

pub struct Now {
    pub title: String,
    pub artist: String,
    pub source: &'static str,
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    /// "searching", "retrying" (the network failed), "none" or "found"
    pub search: &'static str,
    /// The line that Discord shows now.
    pub shown: String,
    /// Why Discord refused the last update, or empty.
    pub refused: String,
    /// Index of the line being sung.
    pub heard: Option<usize>,
    /// The images Discord was given.
    pub large: String,
    pub small: Option<String>,
    /// What follows "Listening to".
    pub activity: String,
    /// Autosync shift of this song, in seconds.
    pub shift: f64,
    pub lyrics: Vec<(f64, String)>,
}

pub static STATE: Mutex<State> = Mutex::new(State { status: "waiting", now: None });
static REFETCH: AtomicBool = AtomicBool::new(false);
static FOCUS: AtomicU64 = AtomicU64::new(0);
static WINDOW: Mutex<Option<Child>> = Mutex::new(None);

pub fn set_status(status: &'static str) {
    if let Ok(mut s) = STATE.lock() {
        s.status = status;
        if status != "playing" {
            s.now = None;
        }
    }
}

pub fn has_song() -> bool {
    STATE.lock().is_ok_and(|s| s.now.is_some())
}

/// True once after the user asked to look for the lyrics again.
pub fn take_refetch() -> bool {
    REFETCH.swap(false, Ordering::Relaxed)
}

pub fn paused() -> bool {
    data_dir().join("paused").exists()
}

pub fn set_paused(paused: bool) {
    let flag = data_dir().join("paused");
    let _ = if paused { fs::write(flag, "") } else { fs::remove_file(flag) };
}

pub fn window_open() -> bool {
    WINDOW.lock().is_ok_and(|mut w| w.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None))))
}

/// Shows the window, or brings it to the front if it is already open.
pub fn open_window() {
    let Ok(mut window) = WINDOW.lock() else { return };
    if let Some(child) = window.as_mut() {
        if matches!(child.try_wait(), Ok(None)) {
            allow_foreground();
            FOCUS.fetch_add(1, Ordering::Relaxed);
            return;
        }
    }
    if let Ok(exe) = env::current_exe() {
        *window = Command::new(exe).arg("--window").spawn().ok();
        allow_foreground();
    }
}

#[cfg(any(windows, target_os = "macos"))]
pub fn close_window() {
    if let Ok(mut window) = WINDOW.lock() {
        if let Some(child) = window.as_mut() {
            let _ = child.kill();
        }
    }
}

/// Windows only lets another process come to the front if the active one agrees.
fn allow_foreground() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Starts the server. Returns false if this version is already running, after
/// asking it to show its window when `show` is set.
pub fn start(show: bool) -> bool {
    for _ in 0..20 {
        if let Ok(listener) = TcpListener::bind(ADDR) {
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    thread::spawn(move || handle(stream));
                }
            });
            return true;
        }
        if get().is_some_and(|v| v["version"] == VERSION) {
            if show {
                allow_foreground();
                post(json!({"window": true}));
            }
            return false;
        }
        // an older version is running: replace it
        post(json!({"quit": true}));
        thread::sleep(Duration::from_millis(250));
    }
    true // the port belongs to another program, lyrics still work without the window
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(2)).build()
}

pub fn get() -> Option<Value> {
    agent().get(&format!("http://{ADDR}/api")).call().ok()?.into_json().ok()
}

pub fn post(body: Value) -> bool {
    agent().post(&format!("http://{ADDR}/api")).set("X-MapLyric", "1").send_json(body).is_ok()
}

fn handle(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    // read the whole header and body
    let (head, body) = loop {
        let Ok(n) = stream.read(&mut chunk) else { return };
        if n == 0 || data.len() > 65536 {
            return;
        }
        data.extend_from_slice(&chunk[..n]);
        let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&data[..end]).to_lowercase();
        let length: usize = head
            .lines()
            .find_map(|l| l.strip_prefix("content-length:"))
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let body = &data[end + 4..];
        if body.len() >= length {
            break (head, String::from_utf8_lossy(body).into_owned());
        }
    };

    // block websites: require the right Host, and a custom header on POST
    let local = head.lines().any(|l| l.trim() == format!("host: {ADDR}"));
    let post = head.starts_with("post /api ");
    if !local || (post && !head.contains("x-maplyric: 1")) {
        reply(&mut stream, "403 Forbidden", "{}");
    } else if post {
        let v: Value = serde_json::from_str(&body).unwrap_or_default();
        apply(&v);
        reply(&mut stream, "200 OK", "{}");
        if v["quit"] == true {
            quit();
        }
    } else if head.starts_with("get /api ") {
        reply(&mut stream, "200 OK", &snapshot().to_string());
    } else {
        reply(&mut stream, "404 Not Found", "{}");
    }
}

/// Leaves through the tray loop, so that Windows takes the icon away at once.
fn quit() -> ! {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_NULL};
        crate::QUIT.store(true, Ordering::Relaxed);
        let tray = crate::TRAY_THREAD.load(Ordering::Relaxed);
        // wakes the loop up, which then ends the program
        if tray != 0 && unsafe { PostThreadMessageW(tray, WM_NULL, WPARAM(0), LPARAM(0)) }.is_ok() {
            thread::sleep(Duration::from_millis(1500));
        }
    }
    #[cfg(any(windows, target_os = "macos"))]
    close_window();
    process::exit(0)
}

fn snapshot() -> Value {
    let mut out = json!({
        "version": VERSION,
        "enabled": !paused(),
        "autostart": autostart::enabled(),
        "can_autostart": autostart::can_enable(),
        "app_id": client_id(),
        "built_in_id": CLIENT_ID,
        "delay": LEAD + read_offset(),
        "focus": FOCUS.load(Ordering::Relaxed),
        "update": update::snapshot(),
    });
    if let Ok(s) = STATE.lock() {
        out["status"] = s.status.into();
        if let Some(n) = &s.now {
            out["now"] = json!({
                "title": n.title,
                "artist": n.artist,
                "source": n.source,
                "position": n.position + n.at.elapsed().as_secs_f64(),
                "duration": n.duration,
                "search": n.search,
                "shown": n.shown,
                "refused": n.refused,
                "heard": n.heard,
                "large": n.large,
                "small": n.small,
                "activity": n.activity,
                "shift": n.shift,
                "lyrics": n.lyrics,
            });
        }
    }
    for field in FIELDS {
        out[field] = fs::read_to_string(data_dir().join(format!("{field}.txt")))
            .unwrap_or_default()
            .trim_start_matches('\u{feff}')
            .trim()
            .into();
    }
    out
}

fn apply(v: &Value) {
    for field in FIELDS {
        if let Some(text) = v[field].as_str() {
            let _ = fs::write(data_dir().join(format!("{field}.txt")), text.trim());
        }
    }
    if let Some(on) = v["enabled"].as_bool() {
        set_paused(!on);
    }
    if let Some(on) = v["autostart"].as_bool() {
        autostart::set(on);
    }
    // autosync of the song that is playing: a number of seconds, or the line being sung
    if let Ok(mut s) = STATE.lock() {
        if let Some(n) = &mut s.now {
            let clicked = v["sync_line"].as_u64().and_then(|i| n.lyrics.get(i as usize)).map(|line| {
                sync::shift_for(line.0, n.position + n.at.elapsed().as_secs_f64())
            });
            if let Some(shift) = clicked.or(v["shift"].as_f64()) {
                let key = sync::song_key(&n.title, &n.artist);
                sync::set_shift(&key, shift);
                n.shift = sync::shift(&key);
            }
        }
    }
    if let Some(delay) = v["delay"].as_f64() {
        let _ = fs::write(data_dir().join("offset.txt"), format!("{:.1}", delay - LEAD));
    }
    if let Some(what) = v["update"].as_str() {
        update::ask(what);
    }
    if v["refetch"] == true {
        REFETCH.store(true, Ordering::Relaxed);
    }
    if v["window"] == true {
        open_window();
    }
}

fn reply(stream: &mut TcpStream, status: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}
