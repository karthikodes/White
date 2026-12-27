//! Puts new words into a file that others write, too: git, an editor, a program that syncs folders, another White. Between
//! looking into the file and putting ours there somebody may have written. So the two files change places in one step where the
//! system can do that, and what comes out must be what was known. If it is not, it goes back, and whoever asked hears of it. Windows
//! cannot do that. There the old one steps aside under another name and the new one takes its place, two steps that never take the place of
//! anything. If White ends between the two, the old one is put back as soon as somebody looks for it (`is_there`).
//!
//! Where the disk cannot do that, such as some network folders, there is a second look right before ours goes there. That leaves a gap of some
//! microseconds.

use crate::home;
use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// What a file looks like from outside: when it was written, how long it is, and which one it is. If this did not change,
/// neither did the file.
pub type Stamp = Option<(SystemTime, u64, u64)>;
pub fn stamp(path: &Path) -> Stamp {
    of(&std::fs::metadata(path).ok()?)
}
fn of(m: &std::fs::Metadata) -> Stamp {
    #[cfg(unix)]
    let which = std::os::unix::fs::MetadataExt::ino(m);
    #[cfg(not(unix))]
    let which = 0;
    Some((m.modified().ok()?, m.len(), which))
}

pub enum Put {
    /// Ours is in the file.
    Done { stamp: Stamp, late: Option<Late> },
    /// Somebody else has written meanwhile. Theirs is in the file, and nothing of it was touched. If several came one
    /// after the other, `older` are those that nobody would find any more.
    Other { there: String, stamp: Stamp, older: Vec<String> },
    /// The file is not there any more.
    Gone,
}

/// The file that was in this place before. Somebody who had it open can still write into it, although it has no name now.
pub struct Late {
    file: File,
    stamp: Stamp,
    holds: String,
    since: Instant,
}
impl Late {
    /// Nobody holds a file open for longer than this before writing into it.
    pub fn is_over(&self) -> bool {
        self.since.elapsed() > Duration::from_secs(5)
    }
    /// What it held before and what it holds now, if somebody wrote and has finished.
    pub fn news(&mut self, is_whole: impl Fn(&str) -> bool) -> Option<(String, String)> {
        let now = of(&self.file.metadata().ok()?);
        if now == self.stamp {
            return None;
        }
        let mut words = String::new();
        self.file.seek(SeekFrom::Start(0)).and_then(|_| self.file.read_to_string(&mut words)).ok()?;
        if !is_whole(&words) {
            return None;
        }
        self.stamp = now;
        (words != self.holds).then(|| (std::mem::replace(&mut self.holds, words.clone()), words))
    }
}

#[cfg(test)]
thread_local! {
    /// Runs once, right before the next swap.
    pub static BEFORE: std::cell::RefCell<Option<Box<dyn FnOnce(&Path)>>> = const { std::cell::RefCell::new(None) };
    /// As on a disk that cannot swap.
    pub static ONLY_LOOK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Runs once, between the two steps.
    pub static BETWEEN: std::cell::RefCell<Option<Box<dyn FnOnce(&Path)>>> = const { std::cell::RefCell::new(None) };
    /// As on Windows.
    pub static TWO_STEPS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A name beside a file for writing it, which nobody else in this program uses at the same time.
pub fn beside(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    path.with_file_name(format!(".{name}.tmp-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

/// What the name of a file ends with that has stepped aside, so that a new one can take its place.
const WAS: &str = "-was";
/// The name of the file that has stepped aside under this one.
pub fn stepped_aside(name: &str) -> Option<&str> {
    name.strip_suffix(WAS)?.strip_prefix('.')?.rsplit_once(".tmp-").map(|n| n.0)
}

/// What lies beside this file under a name that `beside` gave, and the number of the program it is of.
fn all_beside(path: &Path) -> Vec<(PathBuf, u32)> {
    let start = format!(".{}.tmp-", path.file_name().and_then(|n| n.to_str()).unwrap_or("file"));
    let of = |p: PathBuf| {
        let of = p.file_name()?.to_str()?.strip_prefix(&start)?.split('-').next()?.parse().ok()?;
        p.symlink_metadata().ok()?.is_file().then_some((p, of))
    };
    let folder = path.parent().filter(|f| !f.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| of(e.path())).collect()
}
/// What programs that ended in the middle of a swap have left beside this file.
pub fn left_beside(path: &Path) -> Vec<PathBuf> {
    all_beside(path).into_iter().filter(|(_, of)| has_ended(*of)).map(|(p, _)| p).collect()
}

/// Whether there is such a file. If it has only stepped aside for one that takes its place, it is waited for. And if the program that did this has
/// ended in between, or does not go on, it is put back.
pub fn is_there(path: &Path) -> bool {
    /// Longer than any swap waits for somebody who is in the way.
    const WAIT: Duration = Duration::from_millis(1500);
    let since = Instant::now();
    loop {
        if path.is_file() {
            return true;
        }
        let mut aside: Vec<(PathBuf, u32)> = all_beside(path).into_iter().filter(|(p, _)| p.to_string_lossy().ends_with(WAS)).collect();
        if aside.is_empty() {
            // It may have come back while we looked.
            return path.is_file();
        }
        // A number is given to another program some day, so in the end nobody is asked any more. Nothing is lost by it: a name that is taken stays.
        aside.retain(|(_, of)| since.elapsed() > WAIT || has_ended(*of));
        // The last one that was there.
        aside.sort_by_key(|(p, _)| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        if let Some((old, _)) = aside.pop() {
            let _ = home::rename_new(&old, path);
            return path.is_file();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[cfg(unix)]
fn has_ended(pid: u32) -> bool {
    let Ok(pid) = i32::try_from(pid) else { return false };
    // SAFETY: 0 sends nothing and only asks whether there is such a program.
    pid > 0 && unsafe { libc::kill(pid, 0) } != 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}
#[cfg(windows)]
use crate::windows::has_ended;
#[cfg(not(any(unix, windows)))]
fn has_ended(_: u32) -> bool {
    false
}

/// Puts `text` into the file if it still holds `known`. `None`: if there is no such file.
pub fn put(path: &Path, known: Option<&str>, text: &str) -> io::Result<Put> {
    // Beside the real file, so that a link to it stays one.
    let path = &if path.is_symlink() { home::real(path) } else { path.into() };
    let temp = beside(path);
    let done = write(&temp, path, text).and_then(|stamp| {
        #[cfg(test)]
        if let Some(act) = BEFORE.take() {
            act(path);
        }
        match known {
            Some(known) => over(&temp, path, known, text, stamp),
            // Whoever thinks that there is none hears of one that had only stepped aside.
            None if is_there(path) => other(path, vec![]),
            None => match home::rename_new(&temp, path) {
                Ok(()) => Ok(Put::Done { stamp, late: None }),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => other(path, vec![]),
                Err(e) => Err(e),
            },
        }
    });
    // If something went wrong, this may be somebody else's by now. That is left where it is.
    if done.is_ok() || std::fs::read(&temp).is_ok_and(|t| text.as_bytes().starts_with(&t)) {
        let _ = std::fs::remove_file(&temp);
    }
    done
}

/// All of it is on the disk before anybody can see it.
fn write(temp: &Path, path: &Path, text: &str) -> io::Result<Stamp> {
    let mut f = File::create(temp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    if let Ok(old) = std::fs::metadata(path) {
        f.set_permissions(old.permissions())?;
        #[cfg(windows)]
        crate::windows::take_rights(path, temp);
    }
    Ok(stamp(temp))
}
/// What stands in the file now. The stamp is taken first, so whoever writes after this is noticed.
fn open(path: &Path) -> io::Result<(File, Stamp, String)> {
    #[cfg(windows)]
    let mut file = crate::windows::again(|| File::open(path))?;
    #[cfg(not(windows))]
    let mut file = File::open(path)?;
    let stamp = of(&file.metadata()?);
    let mut words = String::new();
    file.read_to_string(&mut words)?;
    Ok((file, stamp, words))
}
fn other(path: &Path, older: Vec<String>) -> io::Result<Put> {
    match open(path) {
        Ok((_, stamp, there)) => Ok(Put::Other { there, stamp, older }),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Put::Gone),
        Err(e) => Err(e),
    }
}

fn over(temp: &Path, path: &Path, known: &str, ours: &str, made: Stamp) -> io::Result<Put> {
    if steps() {
        return in_two_steps(temp, path, known, made);
    }
    match exchange(temp, path) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Put::Gone),
        Err(_) => return look_again(temp, path, known, made),
    }
    match open(temp) {
        Ok((file, stamp, holds)) if holds == known => Ok(Put::Done { stamp: made, late: Some(Late { file, stamp, holds, since: Instant::now() }) }),
        Ok(theirs) => back(temp, path, (known, ours), theirs, made),
        // It cannot be read, so it is not ours to replace.
        Err(why) => exchange(temp, path).and(Err(why)),
    }
}

/// What came out is not what was known: it goes back to its place. What comes out then is ours, or one that is newer still. That one goes back,
/// too, and so on, until what comes out is what went in before.
fn back(temp: &Path, path: &Path, (known, ours): (&str, &str), theirs: (File, Stamp, String), made: Stamp) -> io::Result<Put> {
    let (mut file, mut stamp, mut there) = theirs;
    // What is in the place now, as far as we know, and what was in it before and has no name any more.
    let (mut inside, mut older) = (ours.to_string(), vec![]);
    loop {
        match exchange(temp, path) {
            Ok(()) => {}
            // Somebody has thrown it away meanwhile. Theirs is what counts, and it goes there unless there is a new one again.
            Err(e) if e.kind() == ErrorKind::NotFound => match home::rename_new(temp, path) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                // If it cannot go there, its words are in the answer, and the next save writes them with ours.
                _ => return Ok(Put::Other { there, stamp, older }),
            },
            // Ours is in the place now and stays there. Theirs is taken in as something that came late.
            Err(_) if older.is_empty() => return Ok(Put::Done { stamp: made, late: Some(Late { file, stamp: None, holds: known.into(), since: Instant::now() }) }),
            // The one before is in the place, and the next look finds it. The newest is in the answer.
            Err(_) => return Ok(Put::Other { there, stamp, older }),
        }
        match open(temp) {
            Ok((_, _, out)) if out == inside => return Ok(Put::Other { there, stamp, older }),
            // One more has written in between, and that is the newest. The one before it is not lost either.
            Ok(newer) => {
                older.push(there.clone());
                inside = std::mem::replace(&mut there, newer.2);
                (file, stamp) = (newer.0, newer.1);
            }
            // It cannot be read, so it goes back, and the next look says so. If even that fails it stays beside the file.
            Err(_) => {
                exchange(temp, path)?;
                return Ok(Put::Other { there, stamp, older });
            }
        }
    }
}

/// Where the system cannot swap: the old file steps aside, is read in peace, and only then the new one takes its name, if the old one is what we
/// knew. Nothing here ever takes the place of anything, and nothing is removed before its words are in the answer, or were known.
fn in_two_steps(temp: &Path, path: &Path, known: &str, made: Stamp) -> io::Result<Put> {
    let mut old = beside(path).into_os_string();
    old.push(WAS);
    let old = Path::new(&old);
    let mut tries = 3;
    while let Err(e) = home::rename_new(path, old) {
        tries -= 1;
        match e.kind() {
            // Perhaps only for the moment in which another White puts a new one there.
            ErrorKind::NotFound if tries > 0 && is_there(path) => {}
            ErrorKind::NotFound => return Ok(Put::Gone),
            // Somebody holds it, and does not let go. Nothing has happened.
            _ => return Err(e),
        }
    }
    #[cfg(test)]
    if let Some(act) = BETWEEN.take() {
        act(path);
    }
    let (file, stamp, holds) = match open(old) {
        Ok(was) => was,
        // It cannot be read, so it is not ours to replace.
        Err(why) => return put_back(old, path, known, None, Some(why)),
    };
    if holds != known {
        drop(file);
        return put_back(old, path, known, Some((stamp, holds)), None);
    }
    match home::rename_new(temp, path) {
        Ok(()) => {
            // Its words were known. Who still has it open is heard for a while.
            away(old);
            Ok(Put::Done { stamp: made, late: Some(Late { file, stamp, holds, since: Instant::now() }) })
        }
        Err(why) => {
            drop(file);
            // If somebody has put a new one there, nothing is wrong: `put_back` finds it.
            let wrong = (why.kind() != ErrorKind::AlreadyExists).then_some(why);
            put_back(old, path, known, Some((stamp, holds)), wrong)
        }
    }
}
/// The file that stepped aside gets its name again, unless somebody has put a new one there. `was` is what it holds, if it can be read, and
/// `wrong` is why ours is not there, if that is not because of somebody else's words.
fn put_back(old: &Path, path: &Path, known: &str, was: Option<(Stamp, String)>, wrong: Option<io::Error>) -> io::Result<Put> {
    // More than once only if theirs is gone again whenever we look.
    for _ in 0..20 {
        match home::rename_new(old, path) {
            Ok(()) => {
                return match (wrong, was) {
                    (Some(why), _) => Err(why),
                    (None, Some((stamp, there))) => Ok(Put::Other { there, stamp, older: vec![] }),
                    (None, None) => other(path, vec![]),
                };
            }
            // Another White has waited long enough and put it back.
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let older = was.iter().map(|w| w.1.clone()).filter(|w| w != known).collect();
                return Ok(match (other(path, older)?, was) {
                    // And somebody has taken it away since. Its words are in the answer.
                    (Put::Gone, Some((stamp, there))) => Put::Other { there, stamp, older: vec![] },
                    (told, _) => told,
                });
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            // It stays where it is, with all its words, and `is_there` brings it back.
            Err(e) => return Err(e),
        }
        // Theirs is newer and stays. What cannot be read is not thrown away: it stays beside the file.
        let Some((_, words)) = &was else { return Err(wrong.unwrap_or(ErrorKind::InvalidData.into())) };
        // Once more, because somebody may have had it open and written into it.
        let words = open(old).map_or(words.clone(), |now| now.2);
        match other(path, Some(words).filter(|w| w != known).into_iter().collect())? {
            Put::Gone => {}
            told => {
                away(old);
                return Ok(told);
            }
        }
    }
    Err(io::Error::other("it comes and goes all the time"))
}
/// Removes a file whose words are known or told. If that does not work it lies there until White begins again, which is no loss.
fn away(old: &Path) {
    #[cfg(windows)]
    let _ = crate::windows::again(|| std::fs::remove_file(old));
    #[cfg(not(windows))]
    let _ = std::fs::remove_file(old);
}

fn look_again(temp: &Path, path: &Path, known: &str, made: Stamp) -> io::Result<Put> {
    let (file, stamp, holds) = match open(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Put::Gone),
        there => there?,
    };
    if holds != known {
        return Ok(Put::Other { there: holds, stamp, older: vec![] });
    }
    // Windows does not replace a file that is open.
    let file = if cfg!(windows) { drop(file); None } else { Some(file) };
    home::swap(temp, path)?;
    Ok(Put::Done { stamp: made, late: file.map(|file| Late { file, stamp, holds, since: Instant::now() }) })
}

/// Whether a file is replaced in two steps here.
fn steps() -> bool {
    #[cfg(test)]
    if ONLY_LOOK.get() || TWO_STEPS.get() {
        return !ONLY_LOOK.get();
    }
    cfg!(windows)
}
/// Two files change places, all at once.
fn exchange(a: &Path, b: &Path) -> io::Result<()> {
    #[cfg(test)]
    if ONLY_LOOK.get() {
        return Err(ErrorKind::Unsupported.into());
    }
    rename(a, b, How::Exchange)
}

pub enum How {
    Exchange,
    /// Only if there is nothing by the new name.
    New,
}
/// The renaming that `std` does not have.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn rename(from: &Path, to: &Path, how: How) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::from);
    let (from, to) = (c(from)?, c(to)?);
    #[cfg(target_os = "macos")]
    // SAFETY: both are words that end with a zero and live until the call is over.
    let done = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), if let How::Exchange = how { libc::RENAME_SWAP } else { libc::RENAME_EXCL }) } as libc::c_long;
    // Asked of the system itself, because an old C library does not know it.
    #[cfg(target_os = "linux")]
    // SAFETY: the same.
    let done = unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), if let How::Exchange = how { libc::RENAME_EXCHANGE } else { libc::RENAME_NOREPLACE }) };
    if done == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}
#[cfg(windows)]
pub fn rename(from: &Path, to: &Path, how: How) -> io::Result<()> {
    if let How::New = how { crate::windows::rename_new(from, to) } else { Err(ErrorKind::Unsupported.into()) }
}
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
pub fn rename(_: &Path, _: &Path, _: How) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}
