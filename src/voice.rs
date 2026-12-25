//! Voice: what a person says while they hold a key, as words. The page sends sound while it is made, `whisper-server` from
//! whisper.cpp turns it into text on this computer, and it is kept warm for the next time. Nothing is stored or sent away.
//!
//! What makes it fast is learned from Opensky (MIT, Saad Kamal and Opensky contributors): one silent run before the first
//! real one, a shorter window for short clips, and starting to read during the pause at the end of a sentence.

use crate::house::House;
use crate::hub::Hub;
use crate::web::Page;
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

/// Sound arrives as 16 kHz mono in blocks of 20 ms.
const RATE: usize = 16_000;
const BLOCK: usize = RATE / 50;
/// The speech program goes away when nobody has talked for this long.
const REST: Duration = Duration::from_secs(10 * 60);
const LONGEST: usize = 5 * 60 * 50;

static CHOSEN: OnceLock<PathBuf> = OnceLock::new();
/// `--voice-model <file>`
pub fn use_model(file: PathBuf) {
    let _ = CHOSEN.set(file);
}

pub fn routes() -> Router<Arc<House>> {
    Router::new()
        .route("/voice", get(|Page(hub): Page, up: WebSocketUpgrade| async move { up.protocols([crate::web::PROTOCOL]).on_upgrade(move |s| listen(hub, s)) }))
}
/// Part of the page itself, the same for everybody.
pub fn tap_route() -> Router<Arc<House>> {
    Router::new().route("/voice-tap.js", get(tap))
}
async fn tap() -> Response {
    let head = [(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")];
    (head, include_str!("../assets/page/voice-tap.js")).into_response()
}

// Hearing: loud or quiet

/// What was said so far, and where in it somebody was talking.
#[derive(Default)]
struct Ear {
    sound: Vec<i16>,
    levels: Vec<f32>,
    /// Blocks with speech in them, and the end of the last one.
    loud: usize,
    last: usize,
}

const AUDIBLE: f32 = 380.0;

impl Ear {
    fn hear(&mut self, more: &[i16]) {
        self.sound.extend_from_slice(more);
        while (self.levels.len() + 1) * BLOCK <= self.sound.len() {
            let from = self.levels.len() * BLOCK;
            let sum: f64 = self.sound[from..from + BLOCK].iter().map(|s| f64::from(*s).powi(2)).sum();
            self.levels.push((sum / BLOCK as f64).sqrt() as f32);
            if self.levels[self.levels.len() - 1] > self.limit() {
                self.loud += 1;
                self.last = self.levels.len();
            }
        }
    }
    /// The room itself: the quietest moments of the last three seconds. A fan never counts as speech that way.
    fn room(&self) -> f32 {
        let mut recent = self.levels[self.levels.len().saturating_sub(150)..].to_vec();
        if recent.len() < 25 {
            return 0.0;
        }
        recent.sort_by(f32::total_cmp);
        recent[recent.len() / 20]
    }
    fn limit(&self) -> f32 {
        (self.room() * 3.0).clamp(AUDIBLE, 4000.0)
    }
    fn spoke(&self) -> bool {
        self.loud >= 5
    }
    /// How many blocks it has been quiet.
    fn quiet(&self) -> usize {
        self.levels.len() - self.last
    }
    /// Whether nothing was said after this many blocks, not even softly.
    fn nothing_after(&self, blocks: usize) -> bool {
        let soft = (self.room() * 2.0).clamp(AUDIBLE * 0.7, 3000.0);
        self.levels[blocks.min(self.levels.len())..].iter().filter(|l| **l > soft).count() < 2
    }
    /// Forgets all but the last moments, so the beginning of the next word is not cut off.
    fn keep_last(&mut self, blocks: usize) {
        let cut = self.levels.len().saturating_sub(blocks);
        self.sound.drain(..cut * BLOCK);
        self.levels.drain(..cut);
        self.last = self.last.saturating_sub(cut);
    }
}

// Talking with one page

enum News {
    Ready(Result<(), Trouble>),
    /// Words for the first so many blocks of a clip.
    Words { clip: u64, blocks: usize, words: Result<String, String> },
}

#[derive(Default)]
struct Talk {
    ear: Ear,
    clip: u64,
    on: bool,
    /// Hands-free: every sentence is a clip of its own.
    free: bool,
    talking: bool,
    language: String,
    /// The key was let go, and the last sound has arrived.
    let_go: Option<Instant>,
    all_here: bool,
    /// The newest reading: how much of the clip it covers, and its words once they are there.
    reading: Option<(usize, Option<String>)>,
}

async fn listen(hub: Arc<Hub>, mut socket: WebSocket) {
    let (tell, mut news) = mpsc::unbounded_channel::<News>();
    let mut t = Talk::default();
    let mut clips = 0;
    loop {
        let mut say: Vec<Value> = vec![];
        tokio::select! {
            got = socket.recv() => match got {
                Some(Ok(Message::Binary(bytes))) if t.on => {
                    let more: Vec<i16> = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                    t.ear.hear(&more);
                }
                Some(Ok(Message::Text(text))) => {
                    let v: Value = serde_json::from_str(&text).unwrap_or_default();
                    match v["t"].as_str().unwrap_or("") {
                        "start" => {
                            clips += 1;
                            t = Talk { clip: clips, on: true, free: v["free"] == json!(true), language: language(v["language"].as_str().unwrap_or("")), ..Talk::default() };
                            let tell = tell.clone();
                            tokio::spawn(async move { let _ = tell.send(News::Ready(engine().await.map(|_| ()))); });
                        }
                        "let go" => t.let_go = Some(Instant::now()),
                        "all" => t.all_here = true,
                        "stop" => t = Talk::default(),
                        _ => {}
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => {}
            },
            Some(n) = news.recv() => match n {
                News::Ready(Ok(())) => say.push(json!({ "t": "ready" })),
                News::Ready(Err(e)) => {
                    t = Talk::default();
                    say.push(e.json());
                }
                News::Words { clip, blocks, words } if clip == t.clip && t.on => match words {
                    Ok(words) => {
                        if t.let_go.is_none() && !words.is_empty() {
                            say.push(json!({ "t": "part", "text": words }));
                        }
                        if t.reading.as_ref().is_some_and(|r| r.0 == blocks) {
                            t.reading = Some((blocks, Some(words)));
                        }
                    }
                    Err(e) => {
                        t = Talk::default();
                        say.push(json!({ "t": "wrong", "text": e }));
                    }
                },
                News::Words { .. } => {}
            },
        }
        if let Some(blocks) = t.next(&mut say) {
            let (clip, language, hint, tell) = (t.clip, t.language.clone(), hint(&hub), tell.clone());
            let wav = wav(&t.ear.sound[..blocks * BLOCK]);
            tokio::spawn(async move {
                let words = read(wav, blocks, &language, &hint).await;
                let _ = tell.send(News::Words { clip, blocks, words });
            });
        }
        for v in say {
            if socket.send(Message::Text(v.to_string().into())).await.is_err() {
                return;
            }
        }
    }
}

impl Talk {
    /// What to do now. Gives how much of the clip to read, if some of it should be read.
    fn next(&mut self, say: &mut Vec<Value>) -> Option<usize> {
        if !self.on {
            return None;
        }
        let here = self.ear.levels.len();
        if self.free && !self.talking {
            let recent = &self.ear.levels[here.saturating_sub(8)..];
            let limit = self.ear.limit();
            if recent.iter().filter(|l| **l > limit).count() >= 4 {
                self.talking = true;
                say.push(json!({ "t": "heard" }));
            } else {
                self.ear.keep_last(150);
                return None;
            }
        }
        // Hands-free, seven tenths of a second of quiet end a sentence. Otherwise letting go does.
        if self.free && self.ear.quiet() >= 35 || here > LONGEST {
            self.let_go.get_or_insert_with(Instant::now);
            self.all_here = true;
        }
        if !self.ear.spoke() {
            if self.all_here {
                self.done(String::new(), say);
            }
            return None;
        }
        let covered = self.reading.as_ref().is_some_and(|r| self.ear.nothing_after(r.0));
        if self.let_go.is_some() {
            match &self.reading {
                Some((_, Some(words))) if covered => self.done(words.clone(), say),
                Some(_) if covered => {}
                _ if self.all_here => return self.start_reading(here),
                _ => {}
            }
            return None;
        }
        // A pause is often the end. Read now, and the words are there when the key comes up.
        let busy = self.reading.as_ref().is_some_and(|r| r.1.is_none());
        if self.ear.quiet() >= 8 && !busy && !covered { self.start_reading(here) } else { None }
    }

    fn start_reading(&mut self, blocks: usize) -> Option<usize> {
        self.reading = Some((blocks, None));
        Some(blocks)
    }

    fn done(&mut self, words: String, say: &mut Vec<Value>) {
        let ms = self.let_go.map_or(0, |t| t.elapsed().as_millis() as u64);
        say.push(json!({ "t": "words", "text": words, "ms": ms }));
        if self.free {
            // Listen on. The room is still the same room.
            self.ear.keep_last(20);
            self.ear.loud = 0;
            (self.talking, self.let_go, self.all_here, self.reading) = (false, None, false, None);
            self.clip += 1 << 32;
        } else {
            *self = Talk::default();
        }
    }
}

/// Names from the board, what is selected first, so "Kafka" is not heard as "Kafkar".
fn hint(hub: &Hub) -> String {
    let s = hub.state();
    let chosen = s.selection();
    let items = chosen.iter().filter_map(|i| s.board.get(i)).chain(s.board.items.values().filter(|i| i.is_solid()));
    let mut out: Vec<String> = vec![];
    let mut room = 240;
    for i in items {
        let name: String = i.text.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()).take(40).collect();
        let name = name.trim().to_string();
        if name.is_empty() || out.contains(&name) {
            continue;
        }
        if name.len() + 2 > room {
            break;
        }
        room -= name.len() + 2;
        out.push(name);
    }
    out.join(", ")
}

// Reading: whisper-server

/// Why there is no voice yet, and what a person can type to get it.
#[derive(Clone, Debug)]
struct Trouble {
    say: String,
    run: Vec<String>,
}
impl Trouble {
    fn new(say: impl Into<String>) -> Trouble {
        Trouble { say: say.into(), run: vec![] }
    }
    fn json(&self) -> Value {
        json!({ "t": "no", "say": self.say, "run": self.run })
    }
}

struct Engine {
    port: u16,
    /// Other websites can reach a port on this computer, so the path is a secret.
    path: String,
    child: Mutex<Child>,
    used: Mutex<Instant>,
}

static ENGINE: tokio::sync::Mutex<Option<Arc<Engine>>> = tokio::sync::Mutex::const_new(None);

/// The running speech program. Starts it when needed, which takes about a second.
async fn engine() -> Result<Arc<Engine>, Trouble> {
    let mut now = ENGINE.lock().await;
    if let Some(e) = now.as_ref() {
        if e.child.lock().unwrap().try_wait().is_ok_and(|end| end.is_none()) {
            *e.used.lock().unwrap() = Instant::now();
            return Ok(e.clone());
        }
    }
    *now = None;
    let e = Arc::new(start(&program(), model()?).await?);
    *now = Some(e.clone());
    tokio::spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let mut now = ENGINE.lock().await;
            match now.as_ref() {
                Some(e) if e.used.lock().unwrap().elapsed() < REST => {}
                _ => {
                    *now = None;
                    return;
                }
            }
        }
    });
    Ok(e)
}

async fn start(program: &Option<PathBuf>, model: Option<PathBuf>) -> Result<Engine, Trouble> {
    let (Some(program), Some(model)) = (program, &model) else { return Err(missing(program.is_some(), model.is_some())) };
    let free = TcpListener::bind(("127.0.0.1", 0)).await.and_then(|l| l.local_addr());
    let port = free.map_err(|e| Trouble::new(format!("No free port for the speech program: {e}")))?.port();
    let secret = || RandomState::new().build_hasher().finish();
    let path = format!("/{:016x}{:016x}", secret(), secret());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().clamp(2, 8) / 2 + 2);
    let args = ["--host", "127.0.0.1", "--port", &port.to_string(), "--request-path", &path, "--threads", &threads.to_string(), "--no-timestamps", "--model"];
    let mut run = if cfg!(unix) {
        // It ends when this program does, even after a crash: then the pipe closes and the shell stops it.
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "exec 3<&0; \"$@\" 3<&- </dev/null & p=$!; (read _ <&3; kill $p 2>/dev/null) & wait $p", "sh"]).arg(program);
        c
    } else {
        Command::new(program)
    };
    run.args(args).arg(model);
    run.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(!cfg!(unix));
    let child = run.spawn().map_err(|e| Trouble::new(format!("Could not start {}: {e}", program.display())))?;
    let e = Engine { port, path, child: Mutex::new(child), used: Mutex::new(Instant::now()) };
    let began = Instant::now();
    while !e.get("health").await.is_some_and(|b| b.contains("ok")) {
        let gone = e.child.lock().unwrap().try_wait().map_or(true, |end| end.is_some());
        if gone || began.elapsed() > Duration::from_secs(60) {
            return Err(Trouble::new(format!("The speech program does not start with {}. Is the file whole? Another one can be given with --voice-model.", model.display())));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // The first run is slow while the graphics code loads. Better now, on silence, than on the first words.
    let _ = e.read(wav(&[0; RATE]), 50, "en", "").await;
    Ok(e)
}

impl Engine {
    async fn send(&self, head: &str, body: &[u8]) -> std::io::Result<Vec<u8>> {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).await?;
        s.set_nodelay(true)?;
        s.write_all(head.as_bytes()).await?;
        s.write_all(body).await?;
        let mut all = vec![];
        s.read_to_end(&mut all).await?;
        Ok(all)
    }
    async fn get(&self, what: &str) -> Option<String> {
        let head = format!("GET {}/{what} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n", self.path);
        let all = tokio::time::timeout(Duration::from_secs(5), self.send(&head, &[])).await.ok()?.ok()?;
        Some(String::from_utf8_lossy(&all).into_owned())
    }
    async fn read(&self, wav: Vec<u8>, blocks: usize, language: &str, hint: &str) -> Result<String, String> {
        *self.used.lock().unwrap() = Instant::now();
        const EDGE: &str = "white-7d1c0e5b";
        let mut body = vec![];
        let mut field = |name: &str, value: &str| {
            body.extend(format!("--{EDGE}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").bytes());
        };
        field("response_format", "json");
        field("temperature", "0");
        field("language", language);
        // Whisper looks at 30 seconds, 1500 steps of 20 ms, however short the clip is. A clip and ten seconds after it is
        // enough. Less makes it invent words.
        let window = 1024.max(blocks + 512);
        if window < 1500 {
            field("audio_ctx", &window.to_string());
        }
        if !hint.is_empty() {
            field("prompt", hint);
        }
        body.extend(format!("--{EDGE}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"talk.wav\"\r\nContent-Type: audio/wav\r\n\r\n").bytes());
        body.extend(wav);
        body.extend(format!("\r\n--{EDGE}--\r\n").bytes());
        let head = format!(
            "POST {}/inference HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: multipart/form-data; boundary={EDGE}\r\nContent-Length: {}\r\n\r\n",
            self.path,
            body.len()
        );
        let all = tokio::time::timeout(Duration::from_secs(60), self.send(&head, &body)).await;
        let all = all.map_err(|_| "Turning that into words took too long.".to_string())?.map_err(|e| format!("The speech program stopped: {e}. Try again."))?;
        let text = String::from_utf8_lossy(&all);
        let body = text.split_once("\r\n\r\n").map_or("", |t| t.1);
        let v: Value = serde_json::from_str(body).map_err(|_| "The speech program gave an answer I do not understand.".to_string())?;
        v["text"].as_str().map(clean).ok_or_else(|| "The speech program could not read that.".into())
    }
}

async fn read(wav: Vec<u8>, blocks: usize, language: &str, hint: &str) -> Result<String, String> {
    let e = engine().await.map_err(|t| t.say)?;
    let words = e.read(wav.clone(), blocks, language, hint).await?;
    // A door that falls shut comes back as one of the names we hinted at. Without the hint it does not.
    let plain = |s: &str| s.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let echo = hint.split(", ").any(|h| !h.is_empty() && plain(h) == plain(&words));
    if echo && e.read(wav, blocks, language, "").await?.is_empty() { Ok(String::new()) } else { Ok(words) }
}

fn wav(sound: &[i16]) -> Vec<u8> {
    let bytes = (sound.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    sound.iter().for_each(|s| out.extend(s.to_le_bytes()));
    out
}

/// One line, without what Whisper writes for sounds that are not words: [BLANK_AUDIO], (music).
fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' if depth > 0 => depth -= 1,
            '♪' | '\u{266b}' => {}
            c if depth == 0 => out.push(if c.is_whitespace() { ' ' } else { c }),
            _ => {}
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // What it makes of a knock or a cough.
    let bare: String = out.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    if matches!(bare.trim(), "" | "you" | "thanks for watching" | "thank you for watching") { String::new() } else { out }
}

fn language(said: &str) -> String {
    const KNOWN: &[&str] = &[
        "en", "de", "es", "fr", "it", "pt", "nl", "pl", "ru", "uk", "tr", "ar", "he", "fa", "hi", "te", "ta", "kn", "ml", "mr", "bn", "gu", "pa", "ur",
        "ja", "ko", "zh", "vi", "th", "id", "ms", "sv", "da", "no", "fi", "cs", "sk", "hu", "ro", "bg", "el", "hr", "sr", "ca",
    ];
    let short = said.split(['-', '_']).next().unwrap_or("").to_lowercase();
    if KNOWN.contains(&short.as_str()) { short } else { "auto".into() }
}

// Finding the program and a model

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map_or(PathBuf::new(), PathBuf::from)
}
/// Where models for this program go.
fn own_folder() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map_or(home(), PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME").map_or(home().join(".local/share"), PathBuf::from)
    };
    base.join(crate::name::NAME).join("voice")
}

fn program() -> Option<PathBuf> {
    let name = if cfg!(windows) { "whisper-server.exe" } else { "whisper-server" };
    let path = std::env::var_os("PATH").unwrap_or_default();
    // A program started from the Dock does not get the PATH of a terminal.
    let more = ["/opt/homebrew/bin", "/usr/local/bin", "/home/linuxbrew/.linuxbrew/bin"].map(PathBuf::from);
    std::env::split_paths(&path).chain([own_folder()]).chain(more).map(|d| d.join(name)).find(|p| p.is_file())
}

/// Good and quick first. The big ones are too slow to wait for.
fn rank(file: &Path) -> Option<usize> {
    let name = file.file_name()?.to_str()?.strip_prefix("ggml-")?.strip_suffix(".bin")?;
    const ORDER: &[&str] = &["large-v3-turbo-q", "large-v3-turbo", "small", "base", "medium", "tiny", "large"];
    let place = ORDER.iter().position(|o| name.starts_with(o))?;
    // Cut-off downloads and the tiny files whisper.cpp is tested with.
    (file.metadata().ok()?.len() > 20_000_000).then_some(place)
}

fn models_in(dir: &Path, depth: usize, out: &mut Vec<(usize, PathBuf)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, kind) = (e.path(), e.file_type());
        if kind.as_ref().is_ok_and(|k| k.is_dir()) && depth > 0 {
            models_in(&path, depth - 1, out);
        } else if let Some(r) = rank(&path) {
            out.push((r, path));
        }
    }
}

/// The model to use: the one that was asked for, one in this program's own folder, or one that is on this computer already.
fn model() -> Result<Option<PathBuf>, Trouble> {
    if let Some(m) = CHOSEN.get() {
        return if m.is_file() { Ok(Some(m.clone())) } else { Err(Trouble::new(format!("There is no speech model at {}, the place given with --voice-model.", m.display()))) };
    }
    let known = ["/opt/homebrew/share/whisper-cpp", "/usr/local/share/whisper-cpp", "/usr/share/whisper-cpp"].map(PathBuf::from);
    let places = [(own_folder(), 1)].into_iter().chain(known.map(|k| (k, 2))).chain([(home().join("whisper.cpp/models"), 0), (home().join(".cache"), 3)]);
    for (dir, depth) in places {
        let mut found = vec![];
        models_in(&dir, depth, &mut found);
        found.sort();
        if let Some((_, m)) = found.into_iter().next() {
            return Ok(Some(m));
        }
    }
    Ok(None)
}

fn missing(program: bool, model: bool) -> Trouble {
    let mut run = vec![];
    if !program {
        run.push(if cfg!(target_os = "macos") { "brew install whisper-cpp".into() } else { "https://github.com/ggml-org/whisper.cpp".to_string() });
    }
    if !model {
        const FILE: &str = "ggml-large-v3-turbo-q5_0.bin";
        run.push(format!(
            "curl -L --create-dirs -o \"{}\" https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{FILE}",
            own_folder().join(FILE).display()
        ));
    }
    let say = match (program, model) {
        (false, false) => "Talking needs whisper.cpp, a free program that turns speech into text on this computer, and a speech model for it (574 MB, once).",
        (false, true) => "Talking needs whisper.cpp, a free program that turns speech into text on this computer.",
        _ => "Talking needs a speech model (574 MB, once). whisper.cpp itself is here.",
    };
    Trouble { say: say.into(), run }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: usize, loud: f32) -> Vec<i16> {
        (0..ms * RATE / 1000).map(|n| ((n as f32 * 0.2).sin() * loud) as i16).collect()
    }
    fn talk(free: bool) -> Talk {
        Talk { on: true, free, ..Talk::default() }
    }
    /// Feeds sound the way the page sends it, and collects what would be read and said.
    fn feed(t: &mut Talk, sound: &[i16], say: &mut Vec<Value>) -> Vec<usize> {
        sound.chunks(BLOCK).filter_map(|b| { t.ear.hear(b); t.next(say) }).collect()
    }

    #[test]
    fn a_pause_is_read_ahead_and_used_when_nothing_follows() {
        let (mut t, mut say) = (talk(false), vec![]);
        assert!(feed(&mut t, &tone(1000, 6000.0), &mut say).is_empty(), "not while somebody talks");
        assert_eq!(feed(&mut t, &tone(300, 0.0), &mut say), [58], "160 ms into the pause, and once");
        t.let_go = Some(Instant::now());
        assert_eq!(t.next(&mut say), None, "already on its way");
        t.reading = Some((58, Some("make it red".into())));
        t.next(&mut say);
        assert_eq!(say[0]["text"], "make it red");
        assert!(!t.on);
    }

    #[test]
    fn words_after_the_pause_are_not_lost() {
        let (mut t, mut say) = (talk(false), vec![]);
        feed(&mut t, &tone(1000, 6000.0), &mut say);
        feed(&mut t, &tone(300, 0.0), &mut say);
        t.reading = Some((58, Some("make it".into())));
        feed(&mut t, &tone(400, 6000.0), &mut say);
        t.let_go = Some(Instant::now());
        assert_eq!(t.next(&mut say), None, "waits for the last sound");
        t.all_here = true;
        assert_eq!(t.next(&mut say), Some(85), "and reads all of it");
        assert!(say.is_empty());
    }

    #[test]
    fn silence_is_not_read_and_a_fan_is_not_speech() {
        let (mut t, mut say) = (talk(false), vec![]);
        assert!(feed(&mut t, &tone(2000, 100.0), &mut say).is_empty());
        t.all_here = true;
        t.next(&mut say);
        assert_eq!(say[0]["text"], "");
        let mut ear = Ear::default();
        ear.hear(&tone(3000, 900.0));
        let before = ear.loud;
        ear.hear(&tone(1000, 900.0));
        assert_eq!(ear.loud, before, "the fan is the room by now");
        ear.hear(&tone(200, 9000.0));
        assert!(ear.loud > before, "and a voice is still heard over it");
    }

    #[test]
    fn hands_free_takes_one_sentence_after_the_other() {
        let (mut t, mut say) = (talk(true), vec![]);
        assert!(feed(&mut t, &tone(5000, 0.0), &mut say).is_empty());
        assert!(t.ear.levels.len() <= 150, "silence is forgotten");
        for _ in 0..2 {
            let read = feed(&mut t, &[tone(900, 6000.0), tone(400, 0.0)].concat(), &mut say);
            assert_eq!(read.len(), 1);
            t.reading = Some((read[0], Some("undo".into())));
            feed(&mut t, &tone(500, 0.0), &mut say);
        }
        let said: Vec<&str> = say.iter().map(|v| v["t"].as_str().unwrap()).collect();
        assert_eq!(said, ["heard", "words", "heard", "words"]);
        assert!(t.on);
    }

    #[test]
    fn tidy_words() {
        assert_eq!(clean(" Put a queue\n between them. [BLANK_AUDIO]\n"), "Put a queue between them.");
        assert_eq!((clean("(upbeat music) ♪"), clean(" .\n"), clean(" you\n")), Default::default());
        assert_eq!((language("en-GB"), language("xx")), ("en".to_string(), "auto".to_string()));
        assert_eq!(wav(&[1, 2]).len(), 48);
    }

    #[test]
    fn what_is_missing_is_said_with_what_to_type() {
        let t = missing(false, false);
        assert_eq!(t.run.len(), 2);
        assert!(t.run[1].contains("--create-dirs"));
        assert_eq!(missing(true, false).run.len(), 1);
    }

    #[test]
    fn the_quick_good_model_first() {
        let dir = std::env::temp_dir().join(format!("voice-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a")).unwrap();
        for (name, size) in [("ggml-base.en.bin", 30_000_000), ("a/ggml-large-v3-turbo-q5_0.bin", 30_000_000), ("ggml-small.bin", 1000), ("notes.bin", 30_000_000)] {
            std::fs::File::create(dir.join(name)).unwrap().set_len(size).unwrap();
        }
        let mut found = vec![];
        models_in(&dir, 2, &mut found);
        found.sort();
        std::fs::remove_dir_all(&dir).unwrap();
        let names: Vec<&str> = found.iter().map(|f| f.1.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(names, ["ggml-large-v3-turbo-q5_0.bin", "ggml-base.en.bin"]);
    }
}
