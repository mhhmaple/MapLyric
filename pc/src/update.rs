//! Finds new versions on GitHub, installs them and starts again.
//!
//! version.json in the repository names the newest version and the SHA-256 of its files.
//! A version only counts once a release really has the file with that hash, so a release
//! that is not finished, or that got the wrong file, is never offered.
use crate::{api, data_dir, notify, tr};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

pub const REPO: &str = "https://github.com/mhhmaple/MapLyric";
pub const RELEASES: &str = "https://github.com/mhhmaple/MapLyric/releases/latest";
const VERSION_FILE: &str = "https://raw.githubusercontent.com/mhhmaple/MapLyric/main/version.json";
const RELEASE_LIST: &str = "https://api.github.com/repos/mhhmaple/MapLyric/releases?per_page=10";
const DOWNLOADS: &str = "https://github.com/mhhmaple/MapLyric/releases/download/";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const PLATFORM: &str = if cfg!(target_os = "macos") { "macos" } else { "windows" };

const EVERY: Duration = Duration::from_secs(6 * 3600);
const AFTER_ERROR: Duration = Duration::from_secs(15 * 60);
const MAX_SIZE: usize = 100_000_000;

#[derive(Clone, Debug, PartialEq)]
struct Found {
    version: String,
    url: String,
    sha256: String,
    notes: Value,
}

struct State {
    /// "", "checking", "current", "offline", "available", "downloading", "restarting" or "failed"
    name: &'static str,
    found: Option<Found>,
    progress: f64,
    error: String,
}

static STATE: Mutex<State> = Mutex::new(State { name: "", found: None, progress: 0.0, error: String::new() });
static ASKED: Mutex<Option<Ask>> = Mutex::new(None);

#[derive(PartialEq, Clone, Copy)]
enum Ask {
    Check,
    Install,
}

fn set(name: &'static str) {
    if let Ok(mut s) = STATE.lock() {
        s.name = name;
    }
}

/// auto_update.txt: "off" to only be told about new versions.
fn automatic() -> bool {
    fs::read_to_string(data_dir().join("auto_update.txt")).map_or(true, |s| s.trim() != "off")
}

/// For the window.
pub fn snapshot() -> Value {
    let mut out = json!({"automatic": automatic()});
    if let Ok(s) = STATE.lock() {
        out["state"] = s.name.into();
        out["progress"] = s.progress.into();
        out["error"] = s.error.as_str().into();
        if let Some(f) = &s.found {
            out["version"] = f.version.as_str().into();
            out["notes"] = f.notes.clone();
        }
    }
    if let Some(done) = read_done() {
        out["done"] = done;
    }
    out
}

/// What the window asks for: "check", "install" or "seen".
pub fn ask(what: &str) {
    let ask = match what {
        "check" => Ask::Check,
        "install" => Ask::Install,
        "seen" => return drop(fs::remove_file(done_file())),
        _ => return,
    };
    let Ok(mut state) = STATE.lock() else { return };
    if ask == Ask::Install && state.found.is_none() {
        return;
    }
    state.name = if ask == Ask::Check { "checking" } else { "downloading" };
    drop(state);
    if let Ok(mut asked) = ASKED.lock() {
        *asked = Some(ask);
    }
}

/// Runs for as long as the app does.
pub fn watch() {
    thread::spawn(|| {
        clean_up();
        announce();
        let mut check_at = Instant::now() + Duration::from_secs(4);
        let mut found: Option<Found> = None;
        let mut gave_up = String::new();
        loop {
            thread::sleep(Duration::from_millis(500));
            let asked = ASKED.lock().ok().and_then(|mut a| a.take());
            if asked == Some(Ask::Check) || Instant::now() >= check_at {
                let result = check();
                check_at = Instant::now() + if result.is_ok() { EVERY } else { AFTER_ERROR };
                match result {
                    Ok(newer) => {
                        found = newer;
                        if let Ok(mut s) = STATE.lock() {
                            s.name = if found.is_some() { "available" } else { "current" };
                            s.found.clone_from(&found);
                        }
                    }
                    // keep what an earlier check found
                    Err(()) => set(if found.is_some() { "available" } else { "offline" }),
                }
                if asked == Some(Ask::Check) {
                    gave_up.clear();
                }
            }
            let Some(new) = &found else { continue };

            let by_user = asked == Some(Ask::Install);
            let busy = api::window_open() || api::has_song();
            if by_user || (automatic() && !busy && gave_up != new.version) {
                if let Err(e) = install(new, by_user) {
                    gave_up.clone_from(&new.version);
                    if let Ok(mut s) = STATE.lock() {
                        s.name = "failed";
                        s.error = e;
                    }
                } else {
                    thread::sleep(Duration::from_secs(20)); // the new version stops this one
                    set("available");
                }
            }
            if !by_user && (!automatic() || busy || gave_up == new.version) {
                tell(new);
            }
        }
    });
}

/// One notification for each new version.
fn tell(new: &Found) {
    let file = data_dir().join("notified.txt");
    if fs::read_to_string(&file).is_ok_and(|s| s.trim() == new.version) {
        return;
    }
    let _ = fs::write(&file, &new.version);
    let text = if automatic() && !failed() {
        tr("Bản mới tự cài khi bạn dừng nhạc và đóng cửa sổ. Bấm để xem hoặc cài ngay.", "It installs itself once the music stops and the window is closed. Click to see it or install it now.")
    } else {
        tr("Bấm để xem có gì mới và cập nhật.", "Click to see what is new and update.")
    };
    notify::show(&format!("{} {}", tr("Có MapLyric", "New version: MapLyric"), new.version), text);
}

fn failed() -> bool {
    STATE.lock().is_ok_and(|s| s.name == "failed")
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().split('.').map(|p| p.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

fn get(url: &str) -> Result<Value, ()> {
    let response = ureq::get(url)
        .timeout(Duration::from_secs(15))
        .set("User-Agent", concat!("MapLyric/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|_| ())?;
    response.into_json().map_err(|_| ())
}

fn check() -> Result<Option<Found>, ()> {
    let versions = get(VERSION_FILE)?;
    match newer(&versions, VERSION) {
        Some((version, sha256)) => Ok(find_file(&get(RELEASE_LIST)?, &sha256).map(|url| Found {
            version,
            url,
            sha256,
            notes: versions["notes"].clone(),
        })),
        None => Ok(None),
    }
}

/// Version and hash of our file in version.json, if it is newer than `mine`.
fn newer(versions: &Value, mine: &str) -> Option<(String, String)> {
    let entry = &versions[PLATFORM];
    let (version, sha256) = (entry["version"].as_str()?, entry["sha256"].as_str()?.to_lowercase());
    (numbers(version)? > numbers(mine)? && sha256.len() == 64).then(|| (version.trim().to_string(), sha256))
}

/// The download link of the file with this hash, in any release.
fn find_file(releases: &Value, sha256: &str) -> Option<String> {
    let digest = format!("sha256:{sha256}");
    releases
        .as_array()?
        .iter()
        .flat_map(|r| r["assets"].as_array().into_iter().flatten())
        .find(|a| a["digest"].as_str() == Some(&digest))
        .and_then(|a| a["browser_download_url"].as_str())
        .filter(|url| url.starts_with(DOWNLOADS))
        .map(String::from)
}

fn install(new: &Found, show: bool) -> Result<(), String> {
    if let Ok(mut s) = STATE.lock() {
        (s.name, s.progress) = ("downloading", 0.0);
        s.error.clear();
    }
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let target = Target::of(&exe).ok_or_else(|| {
        tr("Hãy kéo MapLyric vào thư mục Applications rồi mở lại.", "Move MapLyric to the Applications folder and open it again.").to_string()
    })?;
    let data = download(new)?;
    set("restarting");
    target.replace(&data).map_err(|e| {
        format!("{} ({e})", tr("Không ghi được vào thư mục chứa MapLyric.", "The folder of MapLyric cannot be written to."))
    })?;
    let _ = fs::write(done_file(), json!({"version": new.version, "notes": new.notes, "announced": show}).to_string());
    target.start(show).map_err(|e| e.to_string())
}

fn download(new: &Found) -> Result<Vec<u8>, String> {
    let broken = || tr("Tải bị gián đoạn. Kiểm tra mạng rồi thử lại.", "The download was interrupted. Check the network and try again.").to_string();
    let response = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build()
        .get(&new.url)
        .call()
        .map_err(|_| broken())?;
    let size = response.header("Content-Length").and_then(|l| l.parse::<usize>().ok()).unwrap_or(0);
    let mut reader = response.into_reader().take(MAX_SIZE as u64);
    let mut data = Vec::with_capacity(size.min(MAX_SIZE));
    let mut chunk = [0; 65536];
    loop {
        let n = reader.read(&mut chunk).map_err(|_| broken())?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..n]);
        if let (true, Ok(mut s)) = (size > 0, STATE.lock()) {
            s.progress = data.len() as f64 / size as f64;
        }
    }
    let hash: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if hash == new.sha256 { Ok(data) } else { Err(broken()) }
}

/// What has to be replaced: the exe on Windows, the whole MapLyric.app on macOS.
struct Target {
    path: PathBuf,
}

impl Target {
    #[cfg(target_os = "macos")]
    fn of(exe: &Path) -> Option<Target> {
        let app = exe.ancestors().nth(3)?;
        let whole = app.extension().is_some_and(|e| e == "app") && crate::autostart::can_enable();
        whole.then(|| Target { path: app.to_path_buf() })
    }

    #[cfg(not(target_os = "macos"))]
    fn of(exe: &Path) -> Option<Target> {
        Some(Target { path: exe.to_path_buf() })
    }

    /// The version before, kept until the new one runs.
    fn old(&self) -> PathBuf {
        self.beside("old")
    }

    /// A hidden neighbour, because only a rename within one disk is safe.
    fn beside(&self, ending: &str) -> PathBuf {
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        self.path.with_file_name(format!(".{name}.{ending}"))
    }

    fn replace(&self, data: &[u8]) -> std::io::Result<()> {
        let new = self.beside("new");
        remove(&new);
        remove(&self.old());
        let ready = self.unpack(data, &new);
        let result = ready.and_then(|ready| {
            fs::rename(&self.path, self.old())?;
            fs::rename(&ready, &self.path).inspect_err(|_| {
                let _ = fs::rename(self.old(), &self.path);
            })
        });
        remove(&new);
        result
    }

    /// Writes the download to disk and returns what goes in place of the old version.
    #[cfg(not(target_os = "macos"))]
    fn unpack(&self, data: &[u8], new: &Path) -> std::io::Result<PathBuf> {
        let mut file = fs::File::create(new)?;
        file.write_all(data)?;
        file.sync_all()?;
        #[cfg(unix)]
        fs::set_permissions(new, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        Ok(new.to_path_buf())
    }

    #[cfg(target_os = "macos")]
    fn unpack(&self, data: &[u8], new: &Path) -> std::io::Result<PathBuf> {
        fs::create_dir_all(new)?;
        let zip = new.join("download.zip");
        fs::File::create(&zip)?.write_all(data)?;
        let done = Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&zip).arg(new).status()?;
        let app = new.join("MapLyric.app");
        if done.success() && app.join("Contents/MacOS/maplyric").exists() {
            Ok(app)
        } else {
            Err(std::io::Error::other("ditto"))
        }
    }

    fn start(&self, show: bool) -> std::io::Result<()> {
        let mut command;
        if cfg!(target_os = "macos") {
            command = Command::new("/usr/bin/open");
            command.arg("-n").arg(&self.path);
            if !show {
                command.args(["--args", "--background"]);
            }
        } else {
            command = Command::new(&self.path);
            if !show {
                command.arg("--background");
            }
        }
        command.spawn().map(drop)
    }
}

fn remove(path: &Path) {
    let _ = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
}

/// The version before may still be closing.
fn clean_up() {
    let Some(target) = env::current_exe().ok().and_then(|exe| Target::of(&exe)) else { return };
    for _ in 0..20 {
        if !target.old().exists() {
            return;
        }
        remove(&target.old());
        thread::sleep(Duration::from_millis(500));
    }
}

/// update.json: the update that was just installed and what is new in it.
fn done_file() -> PathBuf {
    data_dir().join("update.json")
}

fn read_done() -> Option<Value> {
    let done: Value = serde_json::from_str(&fs::read_to_string(done_file()).ok()?).ok()?;
    (done["version"] == VERSION).then_some(done)
}

/// Tells the user about an update that installed itself.
fn announce() {
    let Some(mut done) = read_done().filter(|d| d["announced"] != true) else { return };
    done["announced"] = true.into();
    let _ = fs::write(done_file(), done.to_string());
    let first = done["notes"][tr("vi", "en")][0].as_str().unwrap_or("").to_string();
    notify::show(&format!("{} {VERSION}", tr("Đã cập nhật lên MapLyric", "Updated to MapLyric")), &first);
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "97b45b8181cb3599d5dba60a8ad9e88b3cf9a6b03bb7fd6d17a1d6bc9fb679b1";

    #[test]
    fn compares_versions() {
        let file = |v: &str| json!({"windows": {"version": v, "sha256": HASH}, "macos": {"version": v, "sha256": HASH}});
        assert!(newer(&file("1.10.0"), "1.9.3").is_some());
        assert!(newer(&file("1.9.3"), "1.9.3").is_none());
        assert!(newer(&file("1.9.2"), "1.9.3").is_none());
        assert!(newer(&file("2.0"), "1.9.3").is_none());
        assert!(newer(&json!({}), "1.9.3").is_none());
        assert!(newer(&json!({"windows": {"version": "9.0.0"}, "macos": {"version": "9.0.0"}}), "1.9.3").is_none());
    }

    #[test]
    fn needs_the_right_file_in_a_release() {
        let release = |digest: &str, url: &str| json!([{"assets": []}, {"assets": [{"digest": digest, "browser_download_url": url}]}]);
        let url = format!("{DOWNLOADS}update/maplyric.exe");
        let digest = format!("sha256:{HASH}");
        assert_eq!(find_file(&release(&digest, &url), HASH), Some(url.clone()));
        assert_eq!(find_file(&release("sha256:00", &url), HASH), None);
        assert_eq!(find_file(&release(&digest, "https://example.com/maplyric.exe"), HASH), None);
        assert_eq!(find_file(&json!({"message": "rate limit"}), HASH), None);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn swaps_the_program() {
        let dir = env::temp_dir().join(format!("maplyric-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = Target { path: dir.join("maplyric (1).exe") };
        fs::write(&target.path, "old").unwrap();
        target.replace(b"new").unwrap();
        assert_eq!(fs::read(&target.path).unwrap(), b"new");
        assert_eq!(fs::read(target.old()).unwrap(), b"old");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
        assert!(target.replace(b"new").is_err());
    }
}
