//! White's folders on this computer: where new boards go, and where it keeps what does not belong into a project:
//! which pages it knows, earlier versions, work that could not be saved, and the trash.

use crate::name::NAME;
use crate::store::{self, now};
use serde_json::{Value, json};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Of each page, so many earlier versions are kept.
const VERSIONS: usize = 20;
/// A version is kept at most this often while somebody works.
const EVERY: u64 = 600;

#[derive(Clone)]
pub struct Home {
    /// New boards.
    pub boards: PathBuf,
    /// Everything else. Nobody but this person can look inside.
    pub data: PathBuf,
}

fn var(what: &str) -> Option<PathBuf> {
    env(&format!("{}_{what}", NAME.to_uppercase()))
}

fn env(what: &str) -> Option<PathBuf> {
    std::env::var_os(what).filter(|v| !v.is_empty()).map(PathBuf::from)
}
fn user() -> Option<PathBuf> {
    env(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}
/// The folder this person sees: new boards, and their own frameworks.
pub fn boards() -> Option<PathBuf> {
    var("HOME").or_else(|| Some(user()?.join(NAME))).map(|b| real(&b))
}

impl Home {
    pub fn find() -> Result<Home, String> {
        let user = user();
        let data = var("DATA").or_else(|| match std::env::consts::OS {
            "macos" => Some(user.as_ref()?.join("Library/Application Support").join(NAME)),
            "windows" => Some(env("LOCALAPPDATA")?.join(NAME)),
            _ => Some(env("XDG_DATA_HOME").or(Some(user.as_ref()?.join(".local/share")))?.join(NAME.to_lowercase())),
        });
        let (Some(data), Some(boards)) = (data, boards()) else { return Err("I cannot find your home folder.".into()) };
        Ok(Home { boards, data: real(&data) })
    }

    /// Before something is kept here. Only looking at a file leaves nothing behind.
    pub fn make(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.data).map_err(|e| format!("Cannot use {}: {e}", self.data.display()))?;
        only_me(&self.data, 0o700);
        Ok(())
    }

    /// The folder for one page. The id was checked when the page was opened, so it cannot lead anywhere else.
    pub fn page(&self, id: &str) -> PathBuf {
        self.data.join("pages").join(id)
    }

    pub fn read(&self, name: &str) -> Value {
        std::fs::read_to_string(self.data.join(name)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
    }
    /// Changes some of what is kept. Two that come at the same moment do so one after the other, and nothing of either is lost.
    pub fn update(&self, name: &str, change: impl FnOnce(&mut Value)) -> io::Result<Value> {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = self.read(name);
        if !v.is_object() {
            v = json!({});
        }
        change(&mut v);
        self.write(name, &v)?;
        Ok(v)
    }
    pub fn write(&self, name: &str, v: &Value) -> io::Result<()> {
        write_private(&self.data.join(name), &serde_json::to_string_pretty(v).unwrap_or_default())
    }
}

/// The one true name of a path, also if its end does not exist yet. A folder can be reached by several names, and
/// two pages for one file would fight over it.
pub fn real(path: &Path) -> PathBuf {
    if let Ok(p) = true_name(path) {
        return p;
    }
    match (path.parent(), path.file_name()) {
        (Some(up), Some(name)) if !up.as_os_str().is_empty() => real(up).join(name),
        _ => path.to_path_buf(),
    }
}

/// The full name of something that is there, without links. Use this and not `canonicalize`: on Windows that puts `\\?\`
/// before the name, which nobody wants to read and most programs there cannot open.
pub fn true_name(path: &Path) -> io::Result<PathBuf> {
    let full = path.canonicalize()?;
    Ok(if cfg!(windows) { full.to_str().and_then(as_people_write_it).map(PathBuf::from).unwrap_or(full) } else { full })
}
/// `C:\boards` of `\\?\C:\boards`. `None` where the short name would mean something else.
fn as_people_write_it(full: &str) -> Option<&str> {
    let name = full.strip_prefix(r"\\?\")?;
    let on_a_disk = matches!(name.as_bytes(), [d, b':', b'\\', ..] if d.is_ascii_alphabetic());
    // Windows takes dots and spaces off the end of a name, unless it is written in the long way.
    (on_a_disk && !name.split('\\').any(|n| n.ends_with(['.', ' ']))).then_some(name)
}

/// What a project shares with everybody who has it: the nearest `.white/<what>` above a folder.
pub fn shared_folder(near: &Path, what: &str) -> Option<PathBuf> {
    near.ancestors().map(|a| a.join(crate::house::INSIDE).join(what)).find(|p| p.is_dir())
}
/// The files with this ending in such a folder, in order. In a project, links that lead out of it are left alone: a
/// repository from somebody else could have them point at anything on this computer.
pub fn files_in(folder: &Path, ending: &str, project: bool) -> Vec<PathBuf> {
    let real = folder.parent().and_then(|p| true_name(p).ok()).zip(folder.file_name()).map(|(p, n)| p.join(n));
    let ours = |f: &PathBuf| !project || true_name(f).is_ok_and(|c| c.parent() == real.as_deref());
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.retain(|f| f.extension().is_some_and(|e| e == ending) && f.file_stem().is_some_and(|s| !s.to_string_lossy().starts_with('.')) && ours(f));
    all.sort();
    all
}

/// Says something in the terminal or in the log. `eprintln` would end the program if that cannot be written, and then a full disk would
/// take everything with it that is only in memory.
pub fn log(words: impl std::fmt::Display) {
    let _ = io::Write::write_all(&mut io::stderr(), format!("{words}\n").as_bytes());
}

/// Puts a finished file in the place of another, all at once. On Windows a virus scanner or the search may look into one of
/// the two just then, and for that moment it cannot be done.
pub fn swap(from: &Path, to: &Path) -> io::Result<()> {
    // Access denied, and in use by somebody else.
    let for_now = |e: &io::Error| cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32));
    for _ in 0..20 {
        match std::fs::rename(from, to) {
            Err(e) if for_now(&e) => std::thread::sleep(std::time::Duration::from_millis(10)),
            done => return done,
        }
    }
    std::fs::rename(from, to)
}

/// Gives a file or a folder a new name, and never takes the place of something. `AlreadyExists` if somebody has that name.
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use crate::swap::{How, rename};
    match rename(from, to, How::New) {
        // Windows has said all there is to say. The ways below are for systems that do not know such a renaming.
        Err(e) if !cfg!(windows) && !matches!(e.kind(), ErrorKind::AlreadyExists | ErrorKind::NotFound) => {}
        done => return done,
    }
    // A second name and then without the first is the same in two steps, also on systems that know nothing else.
    match std::fs::hard_link(from, to) {
        Ok(()) => return std::fs::remove_file(from),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Err(e),
        Err(_) => {}
    }
    if to.symlink_metadata().is_ok() { Err(ErrorKind::AlreadyExists.into()) } else { swap(from, to) }
}

/// Only for this person. Elsewhere than on Unix the folder in the user's profile is private already.
fn only_me(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

/// A whole new file or none, readable for nobody else from its first moment on.
pub fn write_private(path: &Path, text: &str) -> io::Result<()> {
    use std::io::Write;
    let temp = crate::swap::beside(path);
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    let done = how.open(&temp).and_then(|mut f| f.write_all(text.as_bytes())).and_then(|()| swap(&temp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    done
}

// Earlier versions

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub at: u64,
    /// Why it was kept: "" for now and then, "outside" when another program wrote it, "before" ahead of going back.
    pub why: String,
}

fn version_file(page: &Path, v: &Version) -> PathBuf {
    page.join("versions").join(format!("{}-{}.board.json", v.at, v.why))
}

/// Newest first.
pub fn versions(page: &Path) -> Vec<Version> {
    let names = std::fs::read_dir(page.join("versions")).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok());
    let mut all: Vec<Version> = names
        .filter_map(|n| {
            let (at, why) = n.strip_suffix(".board.json")?.split_once('-')?;
            Some(Version { at: at.parse().ok()?, why: why.into() })
        })
        .collect();
    all.sort_by_key(|v| std::cmp::Reverse(v.at));
    all
}
pub fn version(page: &Path, at: u64) -> Option<String> {
    let v = versions(page).into_iter().find(|v| v.at == at)?;
    std::fs::read_to_string(version_file(page, &v)).ok()
}

/// Now and then, or always if there is a reason.
pub fn keep_version(page: &Path, text: &str, why: &str) -> io::Result<()> {
    let old = versions(page);
    let mut at = now().0;
    if let Some(last) = old.first() {
        if why.is_empty() && at < last.at + EVERY || std::fs::read_to_string(version_file(page, last)).is_ok_and(|t| t == text) {
            return Ok(());
        }
        at = at.max(last.at + 1);
    }
    std::fs::create_dir_all(page.join("versions"))?;
    write_private(&version_file(page, &Version { at, why: why.into() }), text)?;
    let mut all = versions(page);
    while all.len() > VERSIONS {
        // Leave out the one that is missed least: close to its neighbours, for how long ago it is.
        let miss = |k: usize| (all[k - 1].at - all[k + 1].at) as f64 / (at + 60 - all[k].at) as f64;
        let least = (1..all.len() - 1).min_by(|a, b| miss(*a).total_cmp(&miss(*b))).unwrap_or(all.len() - 1);
        std::fs::remove_file(version_file(page, &all.remove(least)))?;
    }
    Ok(())
}

// Trash

/// Moves a page and its pictures out of the project. Returns the name to bring it back with.
pub fn to_trash(home: &Home, file: &Path, id: &str, title: &str) -> Result<String, String> {
    let fail = |e: io::Error| format!("The page could not be moved to the trash: {e}");
    let name = format!("{}-{id}", now().0);
    let folder = home.data.join("trash").join(&name);
    std::fs::create_dir_all(&folder).map_err(fail)?;
    let info = json!({ "file": file.display().to_string(), "title": title, "id": id, "at": now().0 });
    write_private(&folder.join("info.json"), &info.to_string()).map_err(fail)?;
    move_over(file, &folder.join("page.board.json")).map_err(fail)?;
    let pictures = store::files_of(file);
    if pictures.is_dir() {
        move_over(&pictures, &folder.join("page.files")).map_err(fail)?;
    }
    Ok(name)
}

pub fn trash(home: &Home) -> Vec<Value> {
    let mut all: Vec<Value> = std::fs::read_dir(home.data.join("trash"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let mut v: Value = serde_json::from_str(&std::fs::read_to_string(e.path().join("info.json")).ok()?).ok()?;
            v["name"] = json!(e.file_name().to_str()?);
            v["size"] = json!(size(&e.path()));
            e.path().join("page.board.json").is_file().then_some(v)
        })
        .collect();
    all.sort_by_key(|v| std::cmp::Reverse(v["at"].as_u64()));
    all
}

/// How many bytes are in a folder. Links are not followed.
pub fn size(folder: &Path) -> u64 {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    all.filter_map(|e| Some((e.metadata().ok()?, e.path()))).map(|(m, p)| if m.is_dir() { size(&p) } else { m.len() }).sum()
}

/// One thing that `trash` listed, gone for good.
pub fn remove_for_good(home: &Home, listed: &Value) -> Result<(), String> {
    let name = listed["name"].as_str().filter(|n| !n.is_empty() && !n.contains(['/', '\\']) && !n.starts_with('.')).ok_or("That is not in the trash.")?;
    std::fs::remove_dir_all(home.data.join("trash").join(name)).map_err(|e| format!("The trash could not be emptied: {e}"))
}

/// Puts a page back where it was, or beside something that took its place. Returns its file.
pub fn from_trash(home: &Home, name: &str) -> Result<PathBuf, String> {
    let info = trash(home).into_iter().find(|v| v["name"] == name).ok_or("It is not in the trash any more.")?;
    let folder = home.data.join("trash").join(info["name"].as_str().unwrap_or(""));
    let fail = |e: io::Error| format!("The page could not be put back: {e}");
    let was = PathBuf::from(info["file"].as_str().unwrap_or(""));
    std::fs::create_dir_all(was.parent().ok_or("It has no folder to go back to.")?).map_err(fail)?;
    let file = free_name(&was);
    move_over(&folder.join("page.board.json"), &file).map_err(fail)?;
    if folder.join("page.files").is_dir() {
        move_over(&folder.join("page.files"), &store::files_of(&file)).map_err(fail)?;
    }
    let _ = std::fs::remove_file(folder.join("info.json"));
    let _ = std::fs::remove_dir(folder);
    Ok(file)
}

/// The same name, or with a number if there is something by that name.
pub fn free_name(file: &Path) -> PathBuf {
    let stem = store::stem(file);
    (1..).map(|k| if k == 1 { file.to_path_buf() } else { file.with_file_name(format!("{stem} {k}.board.json")) }).find(|p| !is_taken(p) && !is_taken(&store::files_of(p))).unwrap()
}

/// Whether something goes by that name already. "shop" and "Shop" are two names on Linux and one on most Macs and on Windows,
/// so for us they are one everywhere: boards are carried from one computer to another.
pub fn is_taken(p: &Path) -> bool {
    p.exists() || p.parent().is_some_and(|at| std::fs::read_dir(at).into_iter().flatten().flatten().any(|e| is_but_capitals(&at.join(e.file_name()), p)))
}
fn is_but_capitals(a: &Path, b: &Path) -> bool {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
    a.parent() == b.parent() && name(a).is_some() && name(a) == name(b)
}

/// Whether both names lead to the same file or folder. "shop" and "Shop" do, unless there really are two.
pub fn is_same(a: &Path, b: &Path) -> bool {
    // On Linux nothing lies at the new name yet.
    if is_but_capitals(a, b) && a.exists() && !b.exists() {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let id = |p: &Path| std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()));
        id(a).is_some() && id(a) == id(b)
    }
    #[cfg(not(unix))]
    {
        b.exists() && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    }
}

/// Also from one disk to another.
pub fn move_over(from: &Path, to: &Path) -> io::Result<()> {
    match rename_new(from, to) {
        // Somebody took this name a moment ago.
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Err(e),
        Err(_) => {}
        done => return done,
    }
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            move_over(&e.path(), &to.join(e.file_name()))?;
        }
        std::fs::remove_dir(from)
    } else {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)
    }
}

/// A title as the name of a file or folder: no path in it, nothing hidden, nothing a system does not allow.
pub fn safe_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c }).collect();
    let words = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = words.trim_start_matches(['.', ' ', '~', '-']).chars().take(60).collect();
    let name = short.trim_end_matches(['.', ' ']).to_string();
    // Names that mean a device on Windows.
    let device = ["con", "prn", "aux", "nul"].contains(&name.to_lowercase().as_str())
        || name.len() == 4 && ["com", "lpt"].iter().any(|d| name.to_lowercase().starts_with(d)) && name.ends_with(|c: char| c.is_ascii_digit());
    if name.is_empty() { "Board".into() } else if device { format!("{name} board") } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_differ_only_in_capitals_are_one_on_every_system() {
        let at = std::env::temp_dir().join(format!("white-capitals-{}", std::process::id()));
        std::fs::create_dir_all(at.join("shop.files")).unwrap();
        std::fs::write(at.join("shop.board.json"), "{}").unwrap();
        assert!(is_taken(&at.join("Shop.board.json")) && is_taken(&at.join("SHOP.files")) && !is_taken(&at.join("Shop 2.board.json")));
        assert_eq!(free_name(&at.join("Shop.board.json")), at.join("Shop 2.board.json"));
        // A new name for the very same board is no other board.
        assert!(is_same(&at.join("shop.board.json"), &at.join("Shop.board.json")) && !is_same(&at.join("shop.board.json"), &at.join("Shop 2.board.json")));
        assert!(!is_same(&at.join("none.board.json"), &at.join("None.board.json")));
        std::fs::remove_dir_all(at).unwrap();
    }

    fn place(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("board-test-{}-home-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_title_can_never_lead_out_of_its_folder() {
        for (title, name) in [
            ("Web shop", "Web shop"), ("../../etc/passwd", "etc passwd"), ("..", "Board"), ("/", "Board"), (".hidden", "hidden"), ("a/b\\c:d", "a b c d"),
            ("  Müller & Söhne. ", "Müller & Söhne"), ("con", "con board"), ("line\nbreak\0", "line break"), ("~", "Board"),
        ] {
            assert_eq!(safe_name(title), name, "{title:?}");
        }
        assert_eq!(safe_name(&"x".repeat(300)).len(), 60);
    }

    #[test]
    fn twenty_versions_that_reach_back_as_far_as_possible() {
        let d = place("versions");
        std::fs::create_dir_all(d.join("versions")).unwrap();
        let now = now().0;
        for k in 1..=60u64 {
            std::fs::write(version_file(&d, &Version { at: now - k * 700, why: String::new() }), format!("v{k}")).unwrap();
        }
        keep_version(&d, "new", "").unwrap();
        let all = versions(&d);
        assert_eq!((all.len(), all[0].at >= now, all.last().unwrap().at), (20, true, now - 60 * 700));
        // Not again right away, and not the same thing twice, but always if there is a reason.
        keep_version(&d, "newer", "").unwrap();
        assert_eq!(versions(&d)[0], all[0]);
        keep_version(&d, "new", "before").unwrap();
        assert_eq!(versions(&d)[0], all[0]);
        keep_version(&d, "newer", "outside").unwrap();
        assert_eq!((versions(&d)[0].why.as_str(), version(&d, versions(&d)[0].at).unwrap().as_str()), ("outside", "newer"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_trash_gives_back_a_page_with_its_pictures_and_overwrites_nothing() {
        let d = place("trash");
        let home = Home { boards: d.join("boards"), data: d.join("data") };
        let file = d.join("boards/Shop/Shop.board.json");
        std::fs::create_dir_all(store::files_of(&file)).unwrap();
        std::fs::write(&file, "one").unwrap();
        std::fs::write(store::files_of(&file).join("a.png"), "p").unwrap();
        let name = to_trash(&home, &file, "page-1", "Shop").unwrap();
        assert!(!file.exists() && !store::files_of(&file).exists());
        std::fs::write(&file, "two").unwrap();
        assert_eq!(trash(&home)[0]["title"], "Shop");
        let back = from_trash(&home, &name).unwrap();
        assert_eq!((std::fs::read_to_string(&file).unwrap().as_str(), std::fs::read_to_string(&back).unwrap().as_str()), ("two", "one"));
        assert!(back.ends_with("Shop 2.board.json") && store::files_of(&back).join("a.png").exists() && trash(&home).is_empty());
        assert!(from_trash(&home, "../../x").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn windows_paths_are_shown_as_people_write_them() {
        for (full, name) in [
            (r"\\?\C:\Users\Sam\White", Some(r"C:\Users\Sam\White")), (r"\\?\d:\", Some(r"d:\")), (r"C:\a", None), (r"\\?\UNC\server\share", None),
            (r"\\?\C:\ends with a dot.\x", None), (r"\\?\Volume{1}\x", None), ("/Users/sam", None),
        ] {
            assert_eq!(as_people_write_it(full), name, "{full}");
        }
    }

    /// Not on Windows: making a link needs special rights there.
    #[cfg(unix)]
    #[test]
    fn a_file_has_one_name_however_somebody_got_there() {
        let d = real(&place("real"));
        std::fs::create_dir(d.join("there")).unwrap();
        std::os::unix::fs::symlink(d.join("there"), d.join("link")).unwrap();
        assert_eq!(real(&d.join("link/new/plan.board.json")), d.join("there/new/plan.board.json"));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Not on Windows: there the folder of a person is private as a whole, and files have no such marks.
    #[cfg(unix)]
    #[test]
    fn nobody_else_can_read_what_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = place("private");
        write_private(&d.join("key"), "secret").unwrap();
        assert_eq!(std::fs::metadata(d.join("key")).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::remove_dir_all(d).unwrap();
    }
}
