//! Puts new words into a file that others write, too: git, an editor, a program that syncs folders, another White. Between
//! looking into the file and putting ours there somebody may have written. So the two files change places in one step where the
//! system can do that, and what comes out must be what was known. If it is not, it goes back, and whoever asked hears of it.
//!
//! Where the system or the disk cannot do that, there is a second look right before ours goes there. That leaves a gap of some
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
    /// Somebody else has written meanwhile. Theirs is in the file, and nothing of it was touched. If two came one after the
    /// other, `older` is the one that nobody would find any more.
    Other { there: String, stamp: Stamp, older: Option<String> },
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
}

/// A name beside a file for writing it, which nobody else in this program uses at the same time.
pub fn beside(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    path.with_file_name(format!(".{name}.tmp-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

/// What programs that ended in the middle of a swap have left beside this file.
pub fn left_beside(path: &Path) -> Vec<PathBuf> {
    let start = format!(".{}.tmp-", path.file_name().and_then(|n| n.to_str()).unwrap_or("file"));
    let left = |p: &PathBuf| {
        let of = p.file_name()?.to_str()?.strip_prefix(&start)?.split('-').next()?.parse().ok()?;
        Some(has_ended(of) && p.symlink_metadata().ok()?.is_file())
    };
    let all = path.parent().and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|e| e.path());
    all.filter(|p| left(p) == Some(true)).collect()
}
#[cfg(unix)]
fn has_ended(pid: i32) -> bool {
    // SAFETY: 0 sends nothing and only asks whether there is such a program.
    pid > 0 && unsafe { libc::kill(pid, 0) } != 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}
/// Nothing is swapped on Windows, so nothing of anybody else can lie there.
#[cfg(not(unix))]
fn has_ended(_: i32) -> bool {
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
            None => match home::rename_new(&temp, path) {
                Ok(()) => Ok(Put::Done { stamp, late: None }),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => other(path, None),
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
    }
    Ok(stamp(temp))
}
/// What stands in the file now. The stamp is taken first, so whoever writes after this is noticed.
fn open(path: &Path) -> io::Result<(File, Stamp, String)> {
    let mut file = File::open(path)?;
    let stamp = of(&file.metadata()?);
    let mut words = String::new();
    file.read_to_string(&mut words)?;
    Ok((file, stamp, words))
}
fn other(path: &Path, older: Option<String>) -> io::Result<Put> {
    match open(path) {
        Ok((_, stamp, there)) => Ok(Put::Other { there, stamp, older }),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Put::Gone),
        Err(e) => Err(e),
    }
}

fn over(temp: &Path, path: &Path, known: &str, ours: &str, made: Stamp) -> io::Result<Put> {
    match exchange(temp, path) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Put::Gone),
        Err(_) => return look_again(temp, path, known, made),
    }
    let out = open(temp);
    if let Ok((file, stamp, holds)) = out {
        if holds == known {
            return Ok(Put::Done { stamp: made, late: Some(Late { file, stamp, holds, since: Instant::now() }) });
        }
        return back(temp, path, (known, ours), (file, stamp, holds), made);
    }
    // It cannot be read, so it is not ours to replace.
    exchange(temp, path)?;
    Err(out.err().unwrap_or(ErrorKind::InvalidData.into()))
}

/// What came out is not what was known: it goes back to its place.
fn back(temp: &Path, path: &Path, (known, ours): (&str, &str), theirs: (File, Stamp, String), made: Stamp) -> io::Result<Put> {
    let (file, stamp, there) = theirs;
    let done = exchange(temp, path).or_else(|e| if e.kind() == ErrorKind::NotFound { home::rename_new(temp, path) } else { Err(e) });
    match done {
        // Ours came out again, or was thrown away meanwhile.
        Ok(()) => match open(temp) {
            Ok((_, _, out)) if out != ours => {
                // One more has written in between, and that is the newest. The one before it is not lost either.
                match exchange(temp, path) {
                    Ok(()) => other(path, Some(there)),
                    Err(_) => Ok(Put::Other { there, stamp, older: Some(out) }),
                }
            }
            _ => Ok(Put::Other { there, stamp, older: None }),
        },
        // Somebody has put a new file there since. That one stays.
        Err(e) if e.kind() == ErrorKind::AlreadyExists => other(path, Some(there)),
        // Ours is in the place now and stays there. Theirs is taken in as something that came late.
        Err(_) => Ok(Put::Done { stamp: made, late: Some(Late { file, stamp: None, holds: known.into(), since: Instant::now() }) }),
    }
}

fn look_again(temp: &Path, path: &Path, known: &str, made: Stamp) -> io::Result<Put> {
    let (file, stamp, holds) = match open(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Put::Gone),
        there => there?,
    };
    if holds != known {
        return Ok(Put::Other { there: holds, stamp, older: None });
    }
    // Windows does not replace a file that is open.
    let file = if cfg!(windows) { drop(file); None } else { Some(file) };
    home::swap(temp, path)?;
    Ok(Put::Done { stamp: made, late: file.map(|file| Late { file, stamp, holds, since: Instant::now() }) })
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
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn rename(_: &Path, _: &Path, _: How) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}
