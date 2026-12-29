//! Autosync: steadies the clock of the music player, and remembers the shift that each
//! song needs after the user clicked the line being sung.
use crate::data_dir;
use serde_json::{Map, Value};
use std::fs;
use std::sync::Mutex;
use std::time::Instant;

/// People click a moment after they hear the line.
const REACTION: f64 = 0.25;

pub fn song_key(title: &str, artist: &str) -> String {
    format!("{title}\n{artist}").to_lowercase()
}

static SHIFTS: Mutex<Option<Map<String, Value>>> = Mutex::new(None);

fn load() -> Map<String, Value> {
    fs::read_to_string(data_dir().join("sync.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Seconds to show the lyrics of this song earlier.
pub fn shift(key: &str) -> f64 {
    let Ok(mut shifts) = SHIFTS.lock() else { return 0.0 };
    shifts.get_or_insert_with(load).get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn set_shift(key: &str, seconds: f64) {
    let Ok(mut shifts) = SHIFTS.lock() else { return };
    let shifts = shifts.get_or_insert_with(load);
    let seconds = (seconds * 10.0).round() / 10.0;
    if seconds == 0.0 || !seconds.is_finite() {
        shifts.remove(key);
    } else {
        shifts.insert(key.into(), seconds.into());
    }
    if let Ok(text) = serde_json::to_string_pretty(shifts) {
        let _ = fs::write(data_dir().join("sync.json"), text);
    }
}

/// The shift that puts a line starting at `line` on the moment the user clicked it.
pub fn shift_for(line: f64, position: f64) -> f64 {
    line - (position - REACTION)
}

/// Players report their position irregularly, and some not at all while playing.
/// This keeps its own time and only follows the player when that makes sense.
#[derive(Default)]
pub struct Clock {
    key: String,
    last: Option<Reading>,
    paused: bool,
}

struct Reading {
    /// What the player said.
    raw: f64,
    /// Where the song really is, at `at`.
    position: f64,
    at: Instant,
}

impl Clock {
    pub fn read(&mut self, key: &str, raw: f64, at: Instant) -> f64 {
        if self.key != key {
            self.key = key.to_string();
            self.last = None;
        }
        let position = match &self.last {
            None => raw,
            Some(last) => {
                let elapsed = if self.paused { 0.0 } else { at.saturating_duration_since(last.at).as_secs_f64() };
                let expected = last.position + elapsed;
                let stuck = (raw - last.raw).abs() < 0.05;
                let difference = raw - expected;
                if stuck {
                    expected
                } else if difference.abs() < 0.75 {
                    expected + difference * 0.3 // smooth out jitter
                } else {
                    raw // the user moved to another part of the song
                }
            }
        };
        self.paused = false;
        self.last = Some(Reading { raw, position, at });
        position
    }

    pub fn pause(&mut self, now: Instant) {
        if let (false, Some(last)) = (self.paused, &mut self.last) {
            last.position += now.saturating_duration_since(last.at).as_secs_f64();
            last.at = now;
            self.paused = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 0.3, "{a} is not close to {b}");
    }

    #[test]
    fn follows_normal_players_and_jumps() {
        let (mut c, t) = (Clock::default(), Instant::now());
        let at = |s: f64| t + Duration::from_secs_f64(s);
        close(c.read("a", 10.0, at(0.0)), 10.0);
        close(c.read("a", 12.4, at(2.0)), 12.1); // jitter
        close(c.read("a", 90.0, at(4.0)), 90.0); // moved ahead
        close(c.read("a", 5.0, at(6.0)), 5.0); // moved back
        close(c.read("b", 0.5, at(8.0)), 0.5); // next song
    }

    #[test]
    fn keeps_time_when_the_player_does_not() {
        let (mut c, t) = (Clock::default(), Instant::now());
        let at = |s: f64| t + Duration::from_secs_f64(s);
        for s in [0.0, 2.0, 2.2, 4.0, 4.1, 6.0] {
            close(c.read("a", 0.0, at(s)), s);
        }
        c.pause(at(7.0));
        c.pause(at(20.0));
        close(c.read("a", 0.0, at(30.0)), 7.0); // goes on where it stopped
        close(c.read("a", 0.0, at(32.0)), 9.0);
    }

    #[test]
    fn clicking_a_line_puts_it_on_time() {
        // the video has an 8 second intro: the line of 0:20 is heard at 0:28
        let shift = shift_for(20.0, 28.25);
        close(shift, -8.0);
        close(28.0 + shift, 20.0);
    }
}
