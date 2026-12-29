//! Finds synced lyrics and turns them into the lines shown on Discord.
use crate::{data_dir, player::Track};
use regex::Regex;
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use std::{fs, thread};

pub type Lines = Vec<(f64, String)>;

/// Lines closer than this are joined. Five of them take just over 20 seconds, which is
/// as often as Discord accepts updates.
const MERGE_GAP: f64 = 4.2;
const INTERLUDE_GAP: f64 = 11.0;
const INTERLUDE_AFTER: f64 = 6.0;
const CACHE_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 3600); // older cached lyrics are deleted

pub enum Lookup {
    Found(Lines),
    NotFound,
    /// The network failed, so it is worth trying again.
    Failed,
}

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[(\d+):(\d+(?:[.:]\d+)?)\]").unwrap());
static OFFSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?mi)^\s*\[offset:\s*([+-]?\d+)\s*\]").unwrap());
static WORD_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<\d+:\d+(?:\.\d+)?>").unwrap());
/// "Composer: ..." lines at the top of NetEase lyrics.
static CREDIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\S{1,8}\s*[:：]\s*\S").unwrap());

pub fn parse_lrc(synced: &str) -> Lines {
    // a positive offset shows the lyrics earlier
    let offset = OFFSET.captures(synced).and_then(|c| c[1].parse::<f64>().ok()).unwrap_or(0.0) / 1000.0;
    let mut lines: Lines = Vec::new();
    for line in synced.lines() {
        let (mut rest, mut times) = (line.trim_start_matches('\u{feff}'), Vec::new());
        // one line can have several times
        while let Some(c) = TAG.captures(rest) {
            if let (Ok(minutes), Ok(seconds)) = (c[1].parse::<f64>(), c[2].replace(':', ".").parse::<f64>()) {
                times.push((minutes * 60.0 + seconds - offset).max(0.0));
            }
            rest = &rest[c[0].len()..];
        }
        let text = WORD_TAG.replace_all(rest, "").trim().to_string();
        lines.extend(times.into_iter().map(|t| (t, text.clone())));
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));

    // insert interludes and merge lines that are close together
    let mut groups: Lines = Vec::new();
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
    let mut kept: Lines = Vec::new();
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

/// The name, without .lrc, that a song's lyric file must have.
pub fn file_name(title: &str, artist: &str) -> String {
    format!("{title} - {artist}")
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .take(60) // macOS file names are limited to 255 bytes
        .collect()
}

fn cache_file(t: &Track) -> PathBuf {
    data_dir().join("cache").join(format!("{} {}.lrc", file_name(&t.title, &t.artist), t.duration.round()))
}

/// Order: your lyrics/*.lrc, the cache, LRCLIB, then NetEase. Runs on its own thread, so a slow
/// site does not hold up Discord.
pub fn find(t: &Track) -> Receiver<Lookup> {
    let (send, receive) = channel();
    // anything longer than 15 minutes is not a song
    if t.duration > 900.0 {
        let _ = send.send(Lookup::NotFound);
        return receive;
    }
    let local = data_dir().join("lyrics").join(format!("{}.lrc", file_name(&t.title, &t.artist)));
    let cache = cache_file(t);
    if let Some(lines) = [&local, &cache].iter().find_map(|f| fs::read_to_string(f).ok()).map(|s| parse_lrc(&s)) {
        if !lines.is_empty() {
            let _ = send.send(Lookup::Found(lines));
            return receive;
        }
    }
    let (title, artist, duration, strict) = (t.title.clone(), t.artist.clone(), t.duration, !t.is_music_app());
    thread::spawn(move || {
        let result = match search(&title, &artist, duration, strict, &get) {
            Ok(Some(synced)) => {
                let _ = fs::write(&cache, &synced);
                Lookup::Found(parse_lrc(&synced))
            }
            Ok(None) => Lookup::NotFound,
            Err(()) => Lookup::Failed,
        };
        let _ = send.send(result);
    });
    receive
}

/// Recent answers, so that searching again with the right length does not download again.
static RECENT: Mutex<VecDeque<(String, Value)>> = Mutex::new(VecDeque::new());

fn get(url: &str) -> Result<Value, ()> {
    if let Some((_, answer)) = RECENT.lock().map_err(|_| ())?.iter().find(|(u, _)| u == url) {
        return Ok(answer.clone());
    }
    let answer = download(url)?;
    let mut recent = RECENT.lock().map_err(|_| ())?;
    recent.push_back((url.to_string(), answer.clone()));
    if recent.len() > 12 {
        recent.pop_front();
    }
    Ok(answer)
}

/// Forgets what was downloaded for this song.
pub fn forget(t: &Track) {
    let _ = fs::remove_file(cache_file(t));
    if let Ok(mut recent) = RECENT.lock() {
        recent.clear();
    }
}

fn download(url: &str) -> Result<Value, ()> {
    let mut request = ureq::get(url)
        .timeout(Duration::from_secs(12))
        .set("User-Agent", concat!("MapLyric/", env!("CARGO_PKG_VERSION"), " (https://github.com/mhhmaple/MapLyric)"));
    if url.contains("music.163.com") {
        request = request.set("Referer", "https://music.163.com/").set("Cookie", "os=pc; appver=2.10.13");
    }
    match request.call() {
        Ok(response) => serde_json::from_str(&response.into_string().map_err(|_| ())?).map_err(|_| ()),
        Err(ureq::Error::Status(404, _)) => Ok(Value::Null),
        Err(_) => Err(()),
    }
}

/// Drops what video titles add to the name of a song.
fn clean_title(title: &str) -> String {
    static BRACKETS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\s*[\(\[【](?:[^\)\]】]*\b(?:feat|ft|clean|radio edit|explicit|remaster(?:ed)?|official|mv|m/v|lyrics?|audio|video|visualizer|live|4k|hd|vietsub|karaoke)\b)[^\)\]】]*[\)\]】]").unwrap()
    });
    static TAIL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\s*(?:[-|｜/]+\s*)?\b(?:official(?:\s+(?:music|lyrics?|audio|video|mv|m/v|visualizer|teaser))*|music video|lyrics? video|m/v|mv|clean|radio edit|explicit|(?:\d{4}\s+)?remaster(?:ed)?(?:\s+\d{4})?)\s*$").unwrap()
    });
    static HASHTAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*#\S+").unwrap());
    let text = BRACKETS.replace_all(title, "");
    let text = HASHTAG.replace_all(&text, "");
    // "Artist | Song | Official MV" and "Song | Official MV | Channel"
    let mut parts = text
        .split(['|', '｜'])
        .map(|part| TAIL.replace(part, "").trim().trim_end_matches(['-', '/']).trim().to_string())
        .filter(|part| !part.is_empty());
    let mut text = parts.next().unwrap_or_default();
    if let (false, Some(second)) = (text.contains(" - "), parts.next()) {
        text = format!("{text} - {second}");
    }
    if text.is_empty() { title.trim().to_string() } else { text }
}

fn clean_artist(artist: &str) -> String {
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s*(?:,|&|;|\bfeat\.?|\bft\.?|\s+x\s+)\s*").unwrap());
    static CHANNEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:\s*-\s*topic|\s*official(?:\s+channel)?|vevo)\s*$").unwrap());
    let first = SPLIT.split(artist).next().unwrap_or(artist).trim();
    let name = CHANNEL.replace(first, "").trim().to_string();
    if name.is_empty() { artist.trim().to_string() } else { name }
}

/// Err when nothing was found and a site could not be reached.
/// `strict` is for browsers, where what plays may not be a song at all.
fn search(title: &str, artist: &str, duration: f64, strict: bool, get: &dyn Fn(&str) -> Result<Value, ()>) -> Result<Option<String>, ()> {
    let (song, singer) = (clean_title(title), clean_artist(artist));
    let encode = |s: &str| urlencoding::encode(s).into_owned();
    let by_name = |t: &str, a: &str| format!("track_name={}&artist_name={}", encode(t), encode(a));

    // "Artist - Title", as in most video titles
    let split = song.split_once(" - ").map(|(a, t)| (a.trim().to_string(), t.trim().to_string()));
    let free_text = if strict && split.is_some() { song.clone() } else { format!("{song} {singer}") };
    let mut queries = vec![by_name(title, artist), by_name(&song, &singer), format!("q={}", encode(&free_text))];
    if let Some((a, t)) = &split {
        queries.insert(if strict { 0 } else { 1 }, by_name(t, a));
        queries.push(by_name(a, t));
    }
    let mut seen = HashSet::new();
    queries.retain(|q| seen.insert(q.clone()));

    static CENSORED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*{2,}|[A-Za-z]\*+").unwrap());
    let mut failed = false;
    let mut best: Option<((i32, usize, u64), String)> = None;
    for query in queries {
        let Ok(items) = get(&format!("https://lrclib.net/api/search?{query}")) else {
            failed = true;
            continue;
        };
        for item in items.as_array().into_iter().flatten() {
            let Some(synced) = item["syncedLyrics"].as_str().filter(|s| !s.is_empty()) else { continue };
            let diff = if duration > 0.0 { item["duration"].as_f64().map_or(0.0, |d| (d - duration).abs()) } else { 0.0 };
            if strict && diff > 15.0 {
                continue;
            }
            // closest length first, then the least censored
            let class = if diff <= 5.0 { 0 } else if diff <= 15.0 { 1 } else { 2 };
            let score = (class, CENSORED.find_iter(synced).count(), diff as u64);
            if best.as_ref().is_none_or(|(b, _)| score < *b) {
                best = Some((score, synced.to_string()));
            }
        }
        // a version of another length is out of time, so keep looking for a better one
        if best.as_ref().is_some_and(|(score, _)| score.0 == 0) {
            break;
        }
    }
    if let Some((_, synced)) = best {
        return Ok(Some(synced));
    }
    let (singer, song) = split.unwrap_or((singer, song));
    match search_netease(&song, &singer, duration, get) {
        Ok(Some(synced)) => Ok(Some(synced)),
        Ok(None) if !failed => Ok(None),
        _ => Err(()),
    }
}

fn words(text: &str) -> HashSet<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// Has songs that LRCLIB lacks. Its search returns loosely related songs, so title, artist
/// and length all have to match.
fn search_netease(song: &str, singer: &str, duration: f64, get: &dyn Fn(&str) -> Result<Value, ()>) -> Result<Option<String>, ()> {
    if duration <= 0.0 {
        return Ok(None);
    }
    let term = urlencoding::encode(&format!("{song} {singer}")).into_owned();
    let found = get(&format!("https://music.163.com/api/search/pc?limit=10&type=1&offset=0&s={term}"))?;
    let (want_song, want_singer) = (words(song), words(singer));
    let id = found["result"]["songs"].as_array().into_iter().flatten().find_map(|item| {
        let name = words(&clean_title(item["name"].as_str()?));
        let artists: HashSet<String> =
            item["artists"].as_array()?.iter().filter_map(|a| a["name"].as_str()).flat_map(words).collect();
        let length = item["duration"].as_f64()? / 1000.0;
        let fits = !name.is_empty() && name == want_song && !artists.is_disjoint(&want_singer) && (length - duration).abs() <= 6.0;
        fits.then(|| item["id"].as_i64()).flatten()
    });
    let Some(id) = id else { return Ok(None) };
    let answer = get(&format!("https://music.163.com/api/song/lyric?id={id}&lv=1"))?;
    let synced: String = answer["lrc"]["lyric"]
        .as_str()
        .unwrap_or("")
        .lines()
        .filter(|l| TAG.captures(l).is_none_or(|c| !CREDIT.is_match(l[c[0].len()..].trim())))
        .map(|l| format!("{l}\n"))
        .collect();
    Ok((parse_lrc(&synced).len() > 3).then_some(synced))
}

pub fn clean_cache() {
    let Ok(files) = fs::read_dir(data_dir().join("cache")) else { return };
    for file in files.flatten() {
        let age = file.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a > CACHE_MAX_AGE) {
            let _ = fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    #[test]
    fn groups_and_interlude() {
        let out = parse_lrc("[00:01.00]a\n[00:30.00]b\n[00:32.00]c");
        let want = [(1.0, "a"), (7.0, ""), (30.0, "b, c")];
        assert_eq!(out, want.map(|(t, s)| (t, s.to_string())));
    }

    #[test]
    fn reads_unusual_files() {
        let out = parse_lrc("[ti:x]\n[offset:500]\r\n[00:10.50][01:00.50]<00:10.50>hey <00:11.00>you\r\n");
        assert_eq!(out[0], (10.0, "hey you".into()));
        assert_eq!(out.last().unwrap(), &(60.0, "hey you".into()));
    }

    #[test]
    fn cleans_video_titles() {
        for (title, want) in [
            ("Ngọt - Cho Tôi Đi Theo", "Ngọt - Cho Tôi Đi Theo"),
            ("Ngọt - LẦN CUỐI (đi bên em xót xa người ơi) (Official Music Video)", "Ngọt - LẦN CUỐI (đi bên em xót xa người ơi)"),
            ("SƠN TÙNG M-TP | CHÚNG TA CỦA HIỆN TẠI | OFFICIAL MUSIC VIDEO", "SƠN TÙNG M-TP - CHÚNG TA CỦA HIỆN TẠI"),
            ("Ngọt - Cá Hồi | Album 3", "Ngọt - Cá Hồi"),
            ("Bài Hát [Lyrics Video] #nhac #viet", "Bài Hát"),
            ("Song - Official MV", "Song"),
            ("Alive", "Alive"),
            ("Song - 2011 Remaster", "Song"),
        ] {
            assert_eq!(clean_title(title), want);
        }
        assert_eq!(clean_artist("Ngọt - Topic"), "Ngọt");
        assert_eq!(clean_artist("AdeleVEVO"), "Adele");
        assert_eq!(clean_artist("Vũ. ft. Hà Anh Tuấn"), "Vũ.");
        assert_eq!(clean_artist("Alex"), "Alex");
    }

    fn lrclib(duration: f64, text: &str) -> Value {
        json!([{"duration": duration, "syncedLyrics": format!("[00:01.00]{text}")}])
    }

    #[test]
    fn asks_until_the_length_fits() {
        let asked = RefCell::new(Vec::new());
        let get = |url: &str| {
            asked.borrow_mut().push(url.to_string());
            Ok(if url.contains("q=") { lrclib(180.0, "right") } else { lrclib(192.0, "wrong") })
        };
        let found = search("Ngọt - Cho Tôi Đi Theo", "Ngọt", 180.0, true, &get).unwrap().unwrap();
        assert!(found.ends_with("right"));
        assert!(asked.borrow()[0].contains(&format!("track_name={}", urlencoding::encode("Cho Tôi Đi Theo"))));
    }

    #[test]
    fn tells_missing_from_unreachable() {
        assert_eq!(search("a", "b", 100.0, false, &|_| Ok(json!([]))), Ok(None));
        assert_eq!(search("a", "b", 100.0, false, &|_| Err(())), Err(()));
        let get = |url: &str| if url.contains("q=") { Ok(lrclib(100.0, "x")) } else { Err(()) };
        assert!(search("a", "b", 100.0, false, &get).unwrap().is_some());
        // a browser video of another length is not the song
        assert_eq!(search("a", "b", 300.0, true, &|u| Ok(if u.contains("163") { Value::Null } else { lrclib(100.0, "x") })), Ok(None));
    }

    #[test]
    fn checks_netease_results() {
        let get = |url: &str| {
            Ok(if url.contains("search/pc") {
                json!({"result": {"songs": [
                    {"id": 1, "name": "Other", "artists": [{"name": "Singer"}], "duration": 200000},
                    {"id": 2, "name": "My Song", "artists": [{"name": "Singer"}], "duration": 201000}]}})
            } else if url.contains("song/lyric?id=2") {
                json!({"lrc": {"lyric": "[00:00.00]作词 : X\n[00:10.00]a\n[00:20.00]b\n[00:30.00]c\n[00:40.00]d"}})
            } else {
                json!([])
            })
        };
        let found = search("My Song", "Singer", 200.0, false, &get).unwrap().unwrap();
        assert!(found.starts_with("[00:10.00]a"));
        assert_eq!(search("My Song", "Someone", 200.0, false, &get), Ok(None));
    }
}
