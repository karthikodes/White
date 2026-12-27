//! The few things that only Windows itself can say or do. Nothing else in this program is unsafe there.

use std::ffi::c_void;
use std::io::{self, ErrorKind};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::Duration;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetHandleInformation(handle: *mut c_void, which: u32, to: u32) -> i32;
    fn GetTimeZoneInformation(zone: *mut Zone) -> u32;
    fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn GetFileSecurityW(file: *const u16, what: u32, into: *mut c_void, room: u32, need: *mut u32) -> i32;
    fn SetFileSecurityW(file: *const u16, what: u32, from: *const c_void) -> i32;
}

/// A path as Windows wants it, with a zero at its end. Very long ones need a sign in front.
fn wide(path: &Path) -> io::Result<Vec<u16>> {
    let mut all: Vec<u16> = std::path::absolute(path)?.as_os_str().encode_wide().collect();
    if all.contains(&0) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let begins = |s: &str| all.iter().copied().take(s.len()).eq(s.encode_utf16());
    if all.len() > 240 && !begins(r"\\") {
        all.splice(0..0, r"\\?\".encode_utf16());
    }
    all.push(0);
    Ok(all)
}

/// So often something is tried again that a virus scanner, the search or another writer is in the way of, and so long between.
const TRIES: usize = 40;
const PAUSE: Duration = Duration::from_millis(10);

/// Gives a file or a folder a new name, and never takes the place of something: `AlreadyExists` then.
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (wide(from)?, wide(to)?);
    // Safe: both are words that end with a zero and live until the call is over. With 0 it replaces nothing.
    again(|| if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) })
}

/// A new file gets the rights of the one whose place it takes, if they are others than those of its folder. If that cannot be done, such as on
/// a shared folder where only its owner may say who reads, the file has the rights of its folder, and that is no reason not to save.
pub fn take_rights(of: &Path, to: &Path) {
    let read = |p: &Path| -> Option<Vec<u32>> {
        let p = wide(p).ok()?;
        let mut need = 0;
        // Safe: with room for nothing it only says how much it needs.
        unsafe { GetFileSecurityW(p.as_ptr(), WHO_MAY, std::ptr::null_mut(), 0, &mut need) };
        // As words of four bytes, because Windows wants it to begin at such a place.
        let mut all = vec![0u32; (need as usize).div_ceil(4).max(5)];
        let room = (all.len() * 4) as u32;
        // Safe: it writes at most `room` bytes into what is ours.
        (unsafe { GetFileSecurityW(p.as_ptr(), WHO_MAY, all.as_mut_ptr().cast(), room, &mut need) } != 0).then_some(all)
    };
    const WHO_MAY: u32 = 4;
    let (Some(mut old), Some(new)) = (read(of), read(to)) else { return };
    if old == new {
        return;
    }
    // The upper half of the first word says how these rights came about. Those that come from the folder go on doing so only if one asks for it.
    const INHERITED: u32 = 0x0400 << 16;
    const ASK_FOR_IT: u32 = 0x0100 << 16;
    if old[0] & INHERITED != 0 {
        old[0] |= ASK_FOR_IT;
    }
    if let Ok(to) = wide(to) {
        // Safe: what it reads is what Windows itself has just written there.
        unsafe { SetFileSecurityW(to.as_ptr(), WHO_MAY, old.as_ptr().cast()) };
    }
}
/// Until nobody is in the way any more, or for as long as one waits.
pub fn again<T>(act: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..TRIES {
        match act() {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => std::thread::sleep(PAUSE),
            done => return done,
        }
    }
    act()
}

/// Whether there is no program with this number any more. If Windows does not say, there is one.
pub fn has_ended(pid: u32) -> bool {
    const ASK: u32 = 0x1000;
    const NO_SUCH: i32 = 87;
    const RUNS: u32 = 259;
    // Safe: it gives a handle or nothing, which is looked at first. The handle is closed once, and `code` is ours.
    unsafe {
        let p = OpenProcess(ASK, 0, pid);
        if p.is_null() {
            return io::Error::last_os_error().raw_os_error() == Some(NO_SUCH);
        }
        let mut code = RUNS;
        let told = GetExitCodeProcess(p, &mut code) != 0;
        CloseHandle(p);
        told && code != RUNS
    }
}

#[repr(C)]
#[derive(Default)]
struct Zone {
    /// Minutes to add to the time here to get UTC. The two others come on top, in winter and in summer.
    bias: i32,
    winter_name: [u16; 32],
    winter_from: [u16; 8],
    winter: i32,
    summer_name: [u16; 32],
    summer_from: [u16; 8],
    summer: i32,
}

/// How many seconds the clock here is ahead of UTC now.
pub fn ahead_of_utc() -> i64 {
    let mut z = Zone::default();
    // Safe: it only fills what it is given, and `Zone` is laid out as Windows describes it.
    let season = unsafe { GetTimeZoneInformation(&mut z) };
    let more = match season {
        1 => z.winter,
        2 => z.summer,
        _ => 0,
    };
    -i64::from(z.bias + more) * 60
}

/// A program that is started gets everything that this one may pass on, and that includes the output of whoever started
/// this one. An agent that reads what `white draw` says to its end would then wait until White itself ends.
pub fn keep_our_output_to_ourselves() {
    const PASS_ON: u32 = 1;
    for h in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] {
        // Safe: it only changes a mark on a handle of our own, and says no to one that is none.
        unsafe { SetHandleInformation(h, PASS_ON, 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_has_ended_is_known() {
        assert!(!has_ended(std::process::id()));
        let mut p = std::process::Command::new("cmd").args(["/C", "exit"]).spawn().unwrap();
        p.wait().unwrap();
        assert!(has_ended(p.id()));
    }

    #[test]
    fn a_new_name_takes_nobodys_place() {
        let d = std::env::temp_dir().join(format!("white-new-name-{}", std::process::id()));
        // A long way as well: more than Windows takes without a sign in front.
        for folder in [d.clone(), d.join("a".repeat(120)).join("b".repeat(120))] {
            std::fs::create_dir_all(&folder).unwrap();
            let [one, two, three] = ["one", "two", "three"].map(|n| folder.join(n));
            assert_eq!(rename_new(&one, &two).unwrap_err().kind(), ErrorKind::NotFound);
            std::fs::write(&one, "ours").unwrap();
            std::fs::write(&two, "theirs").unwrap();
            assert_eq!(rename_new(&one, &two).unwrap_err().kind(), ErrorKind::AlreadyExists);
            rename_new(&one, &three).unwrap();
            let read = |p: &Path| std::fs::read_to_string(p).unwrap();
            assert_eq!((read(&two).as_str(), read(&three).as_str(), one.exists()), ("theirs", "ours", false));
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_keeps_who_may_read_it() {
        let d = std::env::temp_dir().join(format!("white-rights-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (old, new) = (d.join("old"), d.join("new"));
        std::fs::write(&old, "a").unwrap();
        std::fs::write(&new, "b").unwrap();
        let says = |p: &Path| String::from_utf8_lossy(&std::process::Command::new("icacls").arg(p).output().unwrap().stdout).replace(p.to_str().unwrap(), "").split_whitespace().collect::<Vec<_>>().join(" ");
        // Everyone may read it, by the number that this has in every language.
        assert!(std::process::Command::new("icacls").arg(&old).args(["/grant", "*S-1-1-0:(R)"]).output().unwrap().status.success());
        assert_ne!(says(&old), says(&new));
        take_rights(&old, &new);
        assert_eq!(says(&old), says(&new));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_clock_is_at_most_fourteen_hours_away_from_utc() {
        assert!((-12 * 3600..=14 * 3600).contains(&super::ahead_of_utc()));
        assert_eq!(std::mem::size_of::<super::Zone>(), 172);
    }
}
