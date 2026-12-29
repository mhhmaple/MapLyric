//! Picks the images for the Discord card, so that nothing is blank when the user's own
//! Discord application lacks one. Discord accepts an asset name or a public https link.
use serde_json::Value;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// Images of the MapLyric application on Discord, used as a fallback.
const BUILT_IN: [(&str, &str); 4] = [
    ("spotify", "https://cdn.discordapp.com/app-assets/722347787085283418/1586734013026930748.png"),
    ("applemusic", "https://cdn.discordapp.com/app-assets/722347787085283418/1586733725826154696.png"),
    ("esound", "https://cdn.discordapp.com/app-assets/722347787085283418/1587308648529399950.png"),
    ("logo", "https://cdn.discordapp.com/app-assets/722347787085283418/1586740569567269056.png"),
];
/// Logos of other players: https://github.com/homarr-labs/dashboard-icons
const LOGOS: &str = "https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons@a3b1928ca23eb004d33577c7473474aeb0d58bef/png";

/// The asset name of a player, which is also the file name in LOGOS for the ones not built in.
fn asset_name(source: &str) -> Option<&'static str> {
    Some(match source {
        "Spotify" => "spotify",
        "Apple Music" => "applemusic",
        "eSound" => "esound",
        "YouTube Music" => "youtube-music",
        "Chrome" => "google-chrome",
        "Edge" => "microsoft-edge",
        "Firefox" => "firefox",
        "Brave" => "brave",
        "Opera" => "opera",
        "Vivaldi" => "vivaldi",
        "Safari" => "safari",
        "TIDAL" => "tidal",
        "Deezer" => "deezer",
        "SoundCloud" => "soundcloud",
        _ => return None,
    })
}

fn fallback(name: &str) -> String {
    match BUILT_IN.iter().find(|(n, _)| *n == name) {
        Some((_, url)) => url.to_string(),
        None => format!("{LOGOS}/{name}.png"),
    }
}

/// The large image for what the user typed in the settings.
pub fn large(app_id: &str, image: &str) -> String {
    if image.contains('/') {
        return image.to_string();
    }
    let known = has(app_id, image);
    pick_large(image, known, has(app_id, "logo"))
}

fn pick_large(image: &str, known: Option<bool>, logo: Option<bool>) -> String {
    match (image, known) {
        ("" | "logo", _) | (_, Some(false)) => if logo == Some(true) { "logo".into() } else { fallback("logo") },
        _ => image.to_string(),
    }
}

/// The small round image: the logo of the player.
pub fn small(app_id: &str, source: &str) -> Option<String> {
    match asset_name(source) {
        Some(name) if has(app_id, name) == Some(true) => Some(name.to_string()),
        Some(name) => Some(fallback(name)),
        None => (has(app_id, "logo") == Some(true)).then(|| "logo".to_string()),
    }
}

/// Names of the images in the user's Discord application.
struct Book {
    app_id: String,
    names: Option<Vec<String>>,
    next: Option<Instant>,
}

static BOOK: Mutex<Book> = Mutex::new(Book { app_id: String::new(), names: None, next: None });

/// None = not known (yet). Never blocks: the list is loaded on its own thread.
fn has(app_id: &str, name: &str) -> Option<bool> {
    let mut book = BOOK.lock().ok()?;
    if book.app_id != app_id {
        *book = Book { app_id: app_id.to_string(), names: None, next: None };
    }
    if book.next.is_none_or(|t| Instant::now() >= t) {
        book.next = Some(Instant::now() + Duration::from_secs(60));
        let id = app_id.to_string();
        thread::spawn(move || {
            let Some(list) = fetch(&id) else { return };
            if let Ok(mut book) = BOOK.lock() {
                if book.app_id == id {
                    book.names = Some(list.into_iter().map(|(name, _)| name).collect());
                    book.next = Some(Instant::now() + Duration::from_secs(600));
                }
            }
        });
    }
    let name = name.to_lowercase();
    book.names.as_ref().map(|names| names.contains(&name))
}

/// (name, id) of every image in a Discord application.
pub fn fetch(app_id: &str) -> Option<Vec<(String, String)>> {
    let url = format!("https://discord.com/api/v9/oauth2/applications/{app_id}/assets");
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build();
    parse(&agent.get(&url).call().ok()?.into_json().ok()?)
}

fn parse(list: &Value) -> Option<Vec<(String, String)>> {
    Some(
        list.as_array()?
            .iter()
            .filter_map(|a| Some((a["name"].as_str()?.to_lowercase(), a["id"].as_str()?.to_string())))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_asset_list() {
        let list = json!([{"id": "1587062960574955672", "type": 1, "name": "1000019393"}]);
        assert_eq!(parse(&list).unwrap(), [("1000019393".to_string(), "1587062960574955672".to_string())]);
        assert!(parse(&json!({"message": "Unknown Application"})).is_none());
    }

    #[test]
    fn never_sends_a_missing_name() {
        assert_eq!(pick_large("cat", Some(true), Some(false)), "cat");
        assert_eq!(pick_large("cat", None, None), "cat"); // offline: trust the user
        assert_eq!(pick_large("cat", Some(false), Some(true)), "logo");
        assert!(pick_large("cat", Some(false), Some(false)).starts_with("https://"));
        assert!(pick_large("", Some(false), None).starts_with("https://"));
    }

    #[test]
    fn links_fit_discord() {
        for source in ["Spotify", "Apple Music", "eSound", "YouTube Music", "Chrome", "SoundCloud"] {
            assert!(fallback(asset_name(source).unwrap()).len() <= 256);
        }
    }
}
