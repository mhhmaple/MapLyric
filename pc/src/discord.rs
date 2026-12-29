//! Talks to the Discord app on this computer. Every update is numbered, and Discord's answer
//! is read, so an update that Discord refused or lost can be sent again.
use serde_json::{json, Value};
use std::io;
use std::thread::sleep;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub enum Answer {
    Accepted(u64),
    Refused { id: u64, limited: bool, reason: String },
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Connection {
    Ready,
    /// Discord does not know the application ID.
    Rejected,
    NotRunning,
}

#[derive(Default)]
pub struct Discord {
    pipe: Option<pipe::Pipe>,
    buffer: Vec<u8>,
    last_id: u64,
}

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

impl Discord {
    pub fn connected(&self) -> bool {
        self.pipe.is_some()
    }

    pub fn close(&mut self) {
        if self.pipe.is_some() {
            let _ = self.write(CLOSE, &json!({}));
        }
        self.pipe = None;
        self.buffer.clear();
    }

    pub fn connect(&mut self, app_id: &str) -> Connection {
        self.close();
        for pipe in pipe::open() {
            self.pipe = Some(pipe);
            self.buffer.clear();
            if self.write(HANDSHAKE, &json!({"v": 1, "client_id": app_id})).is_ok() {
                let started = Instant::now();
                while started.elapsed() < Duration::from_secs(6) {
                    match self.read_frame() {
                        Ok(Some((FRAME, v))) if v["evt"] == "READY" => return Connection::Ready,
                        Ok(Some((CLOSE, v))) if v["code"] == 4000 => {
                            self.pipe = None;
                            return Connection::Rejected;
                        }
                        Ok(Some((CLOSE, _))) | Err(_) => break,
                        Ok(Some(_)) => {}
                        Ok(None) => sleep(Duration::from_millis(30)),
                    }
                }
            }
            self.pipe = None;
        }
        Connection::NotRunning
    }

    /// Sends an activity, or clears it with Null. Returns the number its answer will have.
    pub fn set_activity(&mut self, activity: Value) -> io::Result<u64> {
        self.last_id += 1;
        let message = json!({
            "cmd": "SET_ACTIVITY",
            "args": {"pid": std::process::id(), "activity": activity},
            "nonce": self.last_id.to_string(),
        });
        let result = self.write(FRAME, &message);
        if result.is_err() {
            self.pipe = None;
        }
        result.map(|_| self.last_id)
    }

    /// The answers that came in since the last call. Never waits.
    pub fn answers(&mut self) -> Vec<Answer> {
        let mut answers = Vec::new();
        while self.pipe.is_some() {
            match self.read_frame() {
                Ok(None) => break,
                Ok(Some((PING, v))) => {
                    let _ = self.write(PONG, &v);
                }
                Ok(Some((FRAME, v))) => answers.extend(parse_answer(&v)),
                Ok(Some((CLOSE, _))) | Err(_) => self.pipe = None,
                Ok(Some(_)) => {}
            }
        }
        answers
    }

    fn write(&mut self, kind: u32, message: &Value) -> io::Result<()> {
        let body = message.to_string();
        let mut frame = Vec::with_capacity(body.len() + 8);
        frame.extend(kind.to_le_bytes());
        frame.extend((body.len() as u32).to_le_bytes());
        frame.extend(body.as_bytes());
        self.pipe.as_mut().ok_or(io::ErrorKind::NotConnected)?.write_all(&frame)
    }

    /// One message if a whole one has arrived.
    fn read_frame(&mut self) -> io::Result<Option<(u32, Value)>> {
        let pipe = self.pipe.as_mut().ok_or(io::ErrorKind::NotConnected)?;
        pipe.read_available(&mut self.buffer)?;
        take_frame(&mut self.buffer)
    }
}

fn take_frame(buffer: &mut Vec<u8>) -> io::Result<Option<(u32, Value)>> {
    if buffer.len() < 8 {
        return Ok(None);
    }
    let number = |i: usize| u32::from_le_bytes([buffer[i], buffer[i + 1], buffer[i + 2], buffer[i + 3]]);
    let (kind, length) = (number(0), number(4) as usize);
    if length > 16_000_000 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if buffer.len() < 8 + length {
        return Ok(None);
    }
    let value = serde_json::from_slice(&buffer[8..8 + length]).unwrap_or_default();
    buffer.drain(..8 + length);
    Ok(Some((kind, value)))
}

fn parse_answer(v: &Value) -> Option<Answer> {
    let id = v["nonce"].as_str()?.parse().ok()?;
    if v["evt"] != "ERROR" {
        return Some(Answer::Accepted(id));
    }
    let reason = v["data"]["message"].as_str().unwrap_or("").to_string();
    let limited = v["data"]["code"] == 5011 || reason.to_lowercase().contains("rate limit");
    Some(Answer::Refused { id, limited, reason })
}

#[cfg(windows)]
mod pipe {
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read, Write};
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Pipes::PeekNamedPipe;

    pub struct Pipe(File);

    pub fn open() -> impl Iterator<Item = Pipe> {
        (0..10).filter_map(|i| {
            OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok().map(Pipe)
        })
    }

    impl Pipe {
        pub fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
            self.0.write_all(data)
        }

        /// Asks how much there is first, because reading an empty pipe would wait.
        pub fn read_available(&mut self, buffer: &mut Vec<u8>) -> io::Result<()> {
            loop {
                let mut waiting = 0u32;
                unsafe { PeekNamedPipe(HANDLE(self.0.as_raw_handle()), None, 0, None, Some(&mut waiting), None) }
                    .map_err(io::Error::other)?;
                if waiting == 0 {
                    return Ok(());
                }
                let mut chunk = vec![0; waiting as usize];
                let n = self.0.read(&mut chunk)?;
                buffer.extend(&chunk[..n]);
            }
        }
    }
}

#[cfg(not(windows))]
mod pipe {
    use std::io::{self, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;
    use std::time::Duration;

    pub struct Pipe(UnixStream);

    pub fn open() -> impl Iterator<Item = Pipe> {
        let mut folders: Vec<PathBuf> =
            ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
        folders.push("/tmp".into());
        folders.dedup();
        folders.into_iter().flat_map(|folder| (0..10).map(move |i| folder.join(format!("discord-ipc-{i}")))).filter_map(|path| {
            let stream = UnixStream::connect(path).ok()?;
            stream.set_read_timeout(Some(Duration::from_millis(1))).ok()?;
            stream.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
            Some(Pipe(stream))
        })
    }

    impl Pipe {
        pub fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
            self.0.write_all(data)
        }

        pub fn read_available(&mut self, buffer: &mut Vec<u8>) -> io::Result<()> {
            let mut chunk = [0; 8192];
            loop {
                match self.0.read(&mut chunk) {
                    Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                    Ok(n) => buffer.extend(&chunk[..n]),
                    Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => return Ok(()),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e) => return Err(e),
                }
            }
        }
    }
}

/// Decides when the next update may go out. Discord allows about 5 in 20 seconds; the
/// window is a little longer here because its clock and ours do not start together.
pub struct Pace {
    sent: std::collections::VecDeque<Instant>,
    slots: usize,
    slowed: Option<Instant>,
    not_before: Option<Instant>,
    failures: u32,
}

impl Default for Pace {
    fn default() -> Self {
        Pace { sent: Default::default(), slots: 5, slowed: None, not_before: None, failures: 0 }
    }
}

impl Pace {
    const WINDOW: Duration = Duration::from_millis(20_800);
    const APART: Duration = Duration::from_millis(1200);

    pub fn ready(&mut self, now: Instant) -> bool {
        while self.sent.front().is_some_and(|s| now.duration_since(*s) >= Self::WINDOW) {
            self.sent.pop_front();
        }
        if self.slowed.is_some_and(|s| now.duration_since(s) >= Duration::from_secs(180)) {
            self.slowed = None;
            self.slots = 5;
        }
        self.sent.len() < self.slots
            && self.sent.back().is_none_or(|s| now.duration_since(*s) >= Self::APART)
            && self.not_before.is_none_or(|t| now >= t)
    }

    /// Only one slot left: not worth spending on something unimportant.
    pub fn tight(&self) -> bool {
        self.sent.len() + 1 >= self.slots
    }

    pub fn sent(&mut self, now: Instant) {
        self.sent.push_back(now);
    }

    pub fn accepted(&mut self) {
        self.failures = 0;
        self.not_before = None;
    }

    pub fn refused(&mut self, now: Instant, limited: bool) {
        self.failures += 1;
        if limited {
            self.slots = 4;
            self.slowed = Some(now);
        }
        self.not_before = Some(now + Duration::from_secs((1 << self.failures.min(4)).min(15)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_answers() {
        let ok = json!({"cmd": "SET_ACTIVITY", "evt": null, "nonce": "7", "data": {}});
        assert_eq!(parse_answer(&ok), Some(Answer::Accepted(7)));
        let limit = json!({"evt": "ERROR", "nonce": "8", "data": {"code": 5011, "message": "x"}});
        assert_eq!(parse_answer(&limit), Some(Answer::Refused { id: 8, limited: true, reason: "x".into() }));
        assert_eq!(parse_answer(&json!({"evt": "READY", "nonce": null})), None);
    }

    #[test]
    fn waits_for_whole_frames() {
        let mut buffer = vec![1, 0, 0, 0, 2, 0, 0, 0, b'{'];
        assert_eq!(take_frame(&mut buffer).unwrap(), None);
        buffer.extend(b"}\x01\0");
        assert_eq!(take_frame(&mut buffer).unwrap(), Some((1, json!({}))));
        assert_eq!(buffer, b"\x01\0");
    }

    #[test]
    fn keeps_to_the_limit() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut pace = Pace::default();
        let mut times = Vec::new();
        for ms in (0..60_000).step_by(100) {
            if pace.ready(at(ms)) {
                pace.sent(at(ms));
                times.push(ms);
            }
        }
        assert!(times.windows(6).all(|w| w[5] - w[0] > 20_500), "{times:?}");
        pace.refused(at(60_000), true);
        assert!(!pace.ready(at(61_000)) && pace.slots == 4);
        assert!(pace.ready(at(90_000)));
        pace.ready(at(300_000));
        assert_eq!(pace.slots, 5);
    }

    /// Plays Discord on a real named pipe.
    #[cfg(windows)]
    #[test]
    fn talks_over_a_windows_pipe() {
        use std::fs::File;
        use std::io::{Read, Write};
        use std::os::windows::io::FromRawHandle;
        use windows::core::w;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE};

        fn read(pipe: &mut File) -> Value {
            let mut head = [0; 8];
            pipe.read_exact(&mut head).unwrap();
            let mut body = vec![0; u32::from_le_bytes(head[4..].try_into().unwrap()) as usize];
            pipe.read_exact(&mut body).unwrap();
            serde_json::from_slice(&body).unwrap()
        }
        fn write(pipe: &mut File, kind: u32, message: Value) {
            let body = message.to_string();
            pipe.write_all(&kind.to_le_bytes()).unwrap();
            pipe.write_all(&(body.len() as u32).to_le_bytes()).unwrap();
            pipe.write_all(body.as_bytes()).unwrap();
        }

        let name = w!(r"\\.\pipe\discord-ipc-0");
        let server = unsafe { CreateNamedPipeW(name, PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE, 1, 65536, 65536, 0, None) };
        assert!(!server.is_invalid());
        let address = server.0 as usize;
        let server = std::thread::spawn(move || {
            let handle = address as *mut std::ffi::c_void;
            let _ = unsafe { ConnectNamedPipe(HANDLE(handle), None) };
            let mut pipe = unsafe { File::from_raw_handle(handle) };
            assert_eq!(read(&mut pipe)["client_id"], "123");
            write(&mut pipe, 1, json!({"evt": "READY"}));
            let update = read(&mut pipe);
            assert_eq!(update["args"]["activity"]["details"], "lời");
            write(&mut pipe, 3, json!({"ping": 1}));
            assert_eq!(read(&mut pipe)["ping"], 1);
            write(&mut pipe, 1, json!({"evt": null, "nonce": update["nonce"]}));
            sleep(Duration::from_millis(300)); // then Discord closes
        });

        let mut discord = Discord::default();
        assert_eq!(discord.connect("123"), Connection::Ready);
        assert_eq!(discord.answers(), []); // must not wait
        let id = discord.set_activity(json!({"details": "lời"})).unwrap();
        let started = Instant::now();
        let mut answers = Vec::new();
        while answers.is_empty() && started.elapsed() < Duration::from_secs(5) {
            answers = discord.answers();
            sleep(Duration::from_millis(20));
        }
        assert_eq!(answers, [Answer::Accepted(id)]);
        server.join().unwrap();
        discord.answers();
        assert!(!discord.connected());
    }
}
