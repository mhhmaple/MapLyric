//! Start at login: a registry entry on Windows, a launch agent on macOS.
use std::path::Path;

#[cfg(windows)]
mod imp {
    use windows_registry::CURRENT_USER;
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "MapLyric";

    pub fn enabled() -> bool {
        CURRENT_USER.open(KEY).and_then(|k| k.get_string(NAME)).is_ok()
    }

    pub fn write(exe: &str) {
        if let Ok(key) = CURRENT_USER.create(KEY) {
            let _ = key.set_string(NAME, format!("\"{exe}\" --background"));
        }
    }

    pub fn remove() {
        if let Ok(key) = CURRENT_USER.create(KEY) {
            let _ = key.remove_value(NAME);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::PathBuf;
    use std::{env, fs};

    fn file() -> PathBuf {
        PathBuf::from(env::var("HOME").unwrap_or_default()).join("Library/LaunchAgents/com.maple.maplyric.plist")
    }

    pub fn enabled() -> bool {
        file().exists()
    }

    /// macOS reads the file at the next login.
    pub fn write(exe: &str) {
        let _ = fs::create_dir_all(file().with_file_name(""));
        let _ = fs::write(file(), super::launch_agent(exe));
    }

    pub fn remove() {
        let _ = fs::remove_file(file());
    }
}

pub use imp::enabled;

#[cfg_attr(windows, allow(dead_code))]
fn launch_agent(exe: &str) -> String {
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.maple.maplyric</string>
  <key>ProgramArguments</key><array><string>{exe}</string><string>--background</string></array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Interactive</string>
</dict></plist>
"#
    )
}

/// macOS runs a freshly downloaded app from a temporary place until it is moved to
/// Applications. That path is gone at the next login.
pub fn can_enable() -> bool {
    std::env::current_exe().is_ok_and(|exe| lasting(&exe))
}

fn lasting(exe: &Path) -> bool {
    let exe = exe.to_string_lossy();
    !exe.contains("/AppTranslocation/") && !exe.starts_with("/Volumes/")
}

pub fn set(on: bool) {
    if !on {
        imp::remove();
    } else if can_enable() {
        if let Ok(exe) = std::env::current_exe() {
            imp::write(&exe.to_string_lossy());
        }
    }
}

/// The app may have moved since the last run, so point the entry at this one.
pub fn refresh() {
    if enabled() {
        set(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_launch_agent() {
        let plist = launch_agent("/Applications/A & B.app/Contents/MacOS/maplyric");
        assert!(plist.contains("<string>/Applications/A &amp; B.app/Contents/MacOS/maplyric</string><string>--background</string>"));
    }

    #[test]
    fn knows_temporary_places() {
        assert!(lasting(Path::new("/Applications/MapLyric.app/Contents/MacOS/maplyric")));
        assert!(!lasting(Path::new("/private/var/folders/x/T/AppTranslocation/1/d/MapLyric.app/Contents/MacOS/maplyric")));
        assert!(!lasting(Path::new("/Volumes/MapLyric/MapLyric.app/Contents/MacOS/maplyric")));
    }
}
