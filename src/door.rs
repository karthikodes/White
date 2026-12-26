//! The one running White of this person: how it is found, started and replaced, and who gets in.
//! A running White holds a lock, and only then is the note with its port and key valid. The key is new each time,
//! so nobody who takes over the port later can use what an old tab or an old note still knows.

use crate::home::{Home, write_private};
use crate::store::now;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{File, TryLockError};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Running {
    pub port: u16,
    pub key: String,
    pub pid: u32,
    pub version: String,
    /// When the program file was made, so a fresh build of the same version counts as newer.
    pub built: u64,
    /// Set when it stopped to make way for a newer one, which goes on with the same port and key.
    #[serde(default)]
    pub left: u64,
}

const NOTE: &str = "running.json";
const LOCK: &str = "running.lock";
/// How long an address with a ticket in it works, once.
const TICKET: Duration = Duration::from_secs(60);

pub fn secret() -> String {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).expect("this computer can make random numbers");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Takes the same time wherever the first difference is.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && !a.is_empty() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// Which program this is: its version, and when it was built.
pub fn stamp() -> (String, u64) {
    // For the test in which a newer one takes over.
    if let Some((v, b)) = std::env::var(format!("{}_STAMP", crate::name::NAME.to_uppercase())).ok().and_then(|s| s.split_once(' ').map(|(v, b)| (v.to_string(), b.parse().unwrap_or(0)))) {
        return (v, b);
    }
    let made = std::env::current_exe().and_then(std::fs::metadata).and_then(|m| m.modified()).ok();
    let built = made.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    (env!("CARGO_PKG_VERSION").into(), built)
}
fn older(than_me: &Running) -> bool {
    let parts = |v: &str| v.split(['.', '-']).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (version, built) = stamp();
    (parts(&than_me.version), than_me.built) < (parts(&version), built)
}

// Inside the running one

/// Held as long as the program runs. The system lets go of it whatever happens to the program.
pub struct Held(#[allow(dead_code)] File);

pub fn hold(home: &Home) -> Result<Option<Held>, String> {
    home.make()?;
    let file = File::options().create(true).truncate(false).write(true).open(home.data.join(LOCK)).map_err(|e| format!("Cannot use {}: {e}", home.data.display()))?;
    for _ in 0..40 {
        match file.try_lock() {
            Ok(()) => return Ok(Some(Held(file))),
            // Somebody may only be looking whether there is one. If there is one, waiting would be wrong: when it is told
            // to stop just now, this one would take its place.
            Err(TryLockError::WouldBlock) if file.try_lock_shared().is_err() => return Ok(None),
            Err(TryLockError::WouldBlock) => {
                let _ = file.unlock();
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(TryLockError::Error(e)) => return Err(format!("Cannot lock {}: {e}", home.data.display())),
        }
    }
    Ok(None)
}

/// The note of one that made way a moment ago, if any. Removes the note: from now on it would be wrong.
pub fn before(home: &Home) -> Option<Running> {
    let old = note(home);
    let _ = std::fs::remove_file(home.data.join(NOTE));
    old.filter(|r| r.left > 0 && now().0.abs_diff(r.left) < 20)
}
pub fn write_note(home: &Home, r: &Running) -> std::io::Result<()> {
    write_private(&home.data.join(NOTE), &serde_json::to_string(r).unwrap_or_default())
}
/// `handing_over`: a newer one waits to go on with the same port and key.
pub fn leave(home: &Home, r: &Running, handing_over: bool) {
    if handing_over {
        let _ = write_note(home, &Running { left: now().0, ..r.clone() });
    } else {
        let _ = std::fs::remove_file(home.data.join(NOTE));
    }
}
fn note(home: &Home) -> Option<Running> {
    serde_json::from_str(&std::fs::read_to_string(home.data.join(NOTE)).ok()?).ok()
}

/// Addresses that open the page once. The key itself is never part of an address, because every user of a
/// computer can see how programs were started.
#[derive(Default)]
pub struct Tickets(HashMap<String, Instant>);
impl Tickets {
    pub fn give(&mut self) -> String {
        self.0.retain(|_, t| t.elapsed() < TICKET);
        let t = secret();
        self.0.insert(t.clone(), Instant::now());
        t
    }
    pub fn take(&mut self, ticket: &str) -> bool {
        self.0.remove(ticket).is_some_and(|t| t.elapsed() < TICKET)
    }
}

// From outside, by the same person's other programs

/// The running one, if there is one. An old note is not trusted: its port may belong to anybody now.
pub fn running(home: &Home) -> Option<Running> {
    let file = File::options().read(true).write(true).open(home.data.join(LOCK)).ok()?;
    match file.try_lock_shared() {
        Ok(()) => {
            let _ = file.unlock();
            None
        }
        Err(_) => note(home).filter(|r| r.left == 0),
    }
}

/// The running one, or a new one. A newer program asks an older one to save and make way.
pub async fn reach(home: &Home, port: Option<u16>, more: &[String]) -> Result<Running, String> {
    let mut asked = false;
    let mut started: Option<(Instant, Child)> = None;
    let from = Instant::now();
    loop {
        match running(home) {
            Some(r) if !older(&r) => {
                if ask(&r, "GET", "/hello", None).await.is_ok() {
                    if let Some((_, mut child)) = started {
                        // Somebody else was quicker. Ours must not wake up later, when that one was told to stop.
                        if child.id() != r.pid {
                            let _ = child.kill();
                        }
                        std::thread::spawn(move || child.wait());
                    }
                    return Ok(r);
                }
            }
            Some(r) if !asked => {
                asked = true;
                // It goes on if something would be lost.
                if let Err(Lost::No(why)) = ask(&r, "POST", "/stop?for=newer", None).await {
                    return Err(why);
                }
            }
            Some(_) => {}
            // The first start after an update can take seconds, because the system looks at the program. Only one that
            // ended is started again.
            None if started.as_mut().is_none_or(|(t, c)| t.elapsed() > Duration::from_secs(1) && !matches!(c.try_wait(), Ok(None))) => {
                started = Some((Instant::now(), start(home, port, more)?));
            }
            None => {}
        }
        if from.elapsed() > Duration::from_secs(12) {
            return Err(format!("I could not start {}. Look into {}.", crate::name::NAME, home.data.join("log.txt").display()));
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
}

/// Starts a White that goes on when this program and its terminal are gone.
fn start(home: &Home, port: Option<u16>, more: &[String]) -> Result<Child, String> {
    home.make()?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let log = File::create(home.data.join("log.txt")).map_or(Stdio::null(), Stdio::from);
    let mut c = Command::new(exe);
    c.arg("serve").args(more).current_dir(&home.data).stdin(Stdio::null()).stdout(Stdio::null()).stderr(log);
    if let Some(p) = port {
        c.args(["--port", &p.to_string()]);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    #[cfg(windows)]
    // Without a console window, and not part of this one.
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 | 0x0000_0200);
    c.spawn().map_err(|e| format!("I could not start {}: {e}", crate::name::NAME))
}

/// Why a question got no answer.
#[derive(Debug)]
pub enum Lost {
    /// Nobody was there. It was never asked.
    Nobody,
    /// It was asked, and the connection broke.
    Broken,
    /// An answer, but a refusal.
    No(String),
}

/// Ends one that does not answer. Only for one that `running` has just found: then the note is about the one that is there.
pub fn end(r: &Running) -> Result<(), String> {
    let pid = r.pid.to_string();
    let done = if cfg!(windows) { Command::new("taskkill").args(["/F", "/PID", &pid]).output() } else { Command::new("kill").args(["-KILL", &pid]).output() };
    match done {
        Ok(o) if o.status.success() => Ok(()),
        _ => Err(format!("It does not answer, and could not be ended. Its process has the number {pid}.")),
    }
}

/// One question to the running White.
pub async fn ask(r: &Running, method: &str, path: &str, body: Option<&Value>) -> Result<Vec<u8>, Lost> {
    let mut s = TcpStream::connect(("127.0.0.1", r.port)).await.map_err(|_| Lost::Nobody)?;
    let body = body.map(Value::to_string).unwrap_or_default();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-Key: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        r.port, r.key, body.len()
    );
    s.write_all(format!("{head}{body}").as_bytes()).await.map_err(|_| Lost::Broken)?;
    let mut all = vec![];
    s.read_to_end(&mut all).await.map_err(|_| Lost::Broken)?;
    let at = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or(Lost::Broken)?;
    let head = String::from_utf8_lossy(&all[..at]).to_lowercase();
    let status: u16 = head.split(' ').nth(1).and_then(|c| c.parse().ok()).ok_or(Lost::Broken)?;
    let rest = all.split_off(at + 4);
    // A shorter answer than promised is a broken one.
    let promised = head.lines().find_map(|l| l.strip_prefix("content-length: ")?.trim().parse::<usize>().ok());
    if promised.is_some_and(|n| n != rest.len()) {
        return Err(Lost::Broken);
    }
    if status == 200 { Ok(rest) } else { Err(Lost::No(String::from_utf8_lossy(&rest).into_owned())) }
}

/// For the end of an address.
pub fn encode(words: &str) -> String {
    words.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Sends what comes in on stdin and prints what comes back, until the other side is done.
pub async fn pour(r: &Running, path: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Lost the board: {e}");
    let mut s = TcpStream::connect(("127.0.0.1", r.port)).await.map_err(fail)?;
    let head = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-Key: {}\r\nConnection: Upgrade\r\nUpgrade: {}\r\n\r\n", r.port, r.key, crate::web::LINES);
    s.write_all(head.as_bytes()).await.map_err(fail)?;
    let mut head = vec![];
    while !head.ends_with(b"\r\n\r\n") {
        head.push(s.read_u8().await.map_err(fail)?);
        if head.len() > 8192 {
            return Err("The board gave an answer I do not understand".into());
        }
    }
    if !head.starts_with(b"HTTP/1.1 101") {
        // As much as is promised and no more: the connection stays open after it.
        let head = String::from_utf8_lossy(&head).to_lowercase();
        let long = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0).min(64 * 1024);
        let mut why = vec![0; long];
        let _ = tokio::time::timeout(Duration::from_secs(5), s.read_exact(&mut why)).await;
        let why = String::from_utf8_lossy(&why).trim_matches(['\0', ' ', '\n']).to_string();
        return Err(if why.is_empty() { "The board did not let me in, and gave no reason.".into() } else { why });
    }
    let (mut read, mut write) = s.into_split();
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut tokio::io::stdin(), &mut write).await;
        let _ = write.shutdown().await;
    });
    let (mut out, mut buffer, mut unsaved) = (tokio::io::stdout(), vec![0u8; 64 * 1024], false);
    loop {
        let n = read.read(&mut buffer).await.map_err(fail)?;
        if n == 0 {
            return if unsaved { Err("What you drew is on the board, but the board is not saved.".into()) } else { Ok(()) };
        }
        // It is the first line of the last answer, which comes in one piece.
        unsaved |= String::from_utf8_lossy(&buffer[..n]).lines().any(|l| l.starts_with(crate::rescue::FIRST));
        out.write_all(&buffer[..n]).await.map_err(fail)?;
        out.flush().await.map_err(fail)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_works_once_and_keys_are_compared_whole() {
        let mut t = Tickets::default();
        let one = t.give();
        assert!(!t.take("x") && t.take(&one) && !t.take(&one));
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab") && !same("", ""));
        assert!(secret().len() == 48 && secret() != secret());
    }

    #[test]
    fn a_note_counts_only_while_somebody_holds_the_lock() {
        let d = std::env::temp_dir().join(format!("board-test-{}-door", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let home = Home { boards: d.clone(), data: d.clone() };
        let me = Running { port: 1, key: "k".into(), pid: 1, version: "0.1.0".into(), built: 5, left: 0 };
        write_note(&home, &me).unwrap();
        assert_eq!(running(&home), None);
        let held = hold(&home).unwrap().unwrap();
        assert_eq!((running(&home), hold(&home).unwrap().is_none()), (Some(me.clone()), true));
        leave(&home, &me, true);
        assert_eq!(running(&home), None);
        drop(held);
        assert_eq!(before(&home).map(|r| r.key), Some("k".into()));
        assert_eq!(before(&home), None);
        assert!(older(&me));
        std::fs::remove_dir_all(d).unwrap();
    }
}
