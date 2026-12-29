//! Local settings page: http://127.0.0.1:47653
use crate::data_dir;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::time::Duration;
use std::{fs, process, thread};

pub const URL: &str = "http://127.0.0.1:47653";
const ADDR: &str = "127.0.0.1:47653";
const FIELDS: [&str; 6] = ["name", "image", "offset", "ignore", "client_id", "lang"];
pub static STATUS: Mutex<String> = Mutex::new(String::new());

pub fn set_status(text: &str) {
    if let Ok(mut s) = STATUS.lock() {
        *s = text.to_string();
    }
}

pub fn paused() -> bool {
    data_dir().join("paused").exists()
}

pub fn open_browser() {
    let tool = if cfg!(windows) { "explorer" } else { "open" };
    let _ = process::Command::new(tool).arg(URL).spawn();
}

/// Starts the server. Returns false if another MapLyric is already running.
pub fn start() -> bool {
    match TcpListener::bind(ADDR) {
        Ok(listener) => {
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    thread::spawn(move || handle(stream));
                }
            });
            true
        }
        Err(_) => TcpStream::connect(ADDR).is_err(),
    }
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
        let text = String::from_utf8_lossy(&data).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let head = head.to_lowercase();
            let length: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            if body.len() >= length {
                break (head, body.to_string());
            }
        }
    };

    // block other websites: require the right Host, and a custom header on POST
    let local = head.lines().any(|l| l.trim() == format!("host: {ADDR}"));
    let post = head.starts_with("post /api ");
    if !local || (post && !head.contains("x-maplyric: 1")) {
        return reply(&mut stream, "403 Forbidden", "text/plain", "");
    }
    if post {
        save(&body);
        reply(&mut stream, "200 OK", "application/json", "{}");
        if body.contains("\"quit\":true") {
            process::exit(0);
        }
    } else if head.starts_with("get /api ") {
        let mut out = json!({
            "enabled": !paused(),
            "status": STATUS.lock().map(|s| s.clone()).unwrap_or_default(),
        });
        for field in FIELDS {
            out[field] = fs::read_to_string(data_dir().join(format!("{field}.txt")))
                .unwrap_or_default()
                .trim_start_matches('\u{feff}')
                .trim()
                .into();
        }
        reply(&mut stream, "200 OK", "application/json", &out.to_string());
    } else {
        reply(&mut stream, "200 OK", "text/html; charset=utf-8", include_str!("ui.html"));
    }
}

fn save(body: &str) {
    let Ok(v) = serde_json::from_str::<Value>(body) else { return };
    for field in FIELDS {
        if let Some(text) = v[field].as_str() {
            let _ = fs::write(data_dir().join(format!("{field}.txt")), text.trim());
        }
    }
    match v["enabled"].as_bool() {
        Some(true) => drop(fs::remove_file(data_dir().join("paused"))),
        Some(false) => drop(fs::write(data_dir().join("paused"), "")),
        None => {}
    }
}

fn reply(stream: &mut TcpStream, status: &str, kind: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}
