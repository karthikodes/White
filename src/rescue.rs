//! When a board cannot be saved. What is on it then goes into a board of its own beside the file, "Shop (not saved)", which opens
//! like any other. As soon as the file has everything, that one goes again, unless somebody went on in it. And whoever draws
//! meanwhile is told: nobody may think that something is saved while it is not.

use crate::home;
use crate::name::NAME;
use crate::store::{self, Keeper, Saved, Saving};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const MARK: &str = "(not saved)";
/// Begins the answer to an agent. `white draw` ends with an error when it reads this.
pub const FIRST: &str = "NOT SAVED.";

/// Why it cannot be saved, and what helps.
#[derive(Clone, Debug, PartialEq)]
pub struct Cause {
    pub why: String,
    pub help: String,
}
impl Cause {
    /// The file could not be written.
    pub fn of(e: &io::Error, file: &Path) -> Cause {
        let folder = file.parent().unwrap_or(file).display();
        let (why, help) = match e.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge => ("the disk is full".into(), "Make room on the disk"),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => (format!("{NAME} may not write in {folder}"), "Allow it to write there"),
            _ => (format!("the file could not be written ({e})"), "Look at that folder"),
        };
        Cause { why, help: format!("{help}, and it is saved by itself.") }
    }
    /// Something is in the file that this program cannot read, so it does not write over it.
    pub fn unreadable(there: &str, error: &str) -> Cause {
        let why = store::why(there, error);
        let (why, help) = if why != error {
            (format!("in its file {why}"), "Then both come together.".into())
        } else if store::is_newer(there) {
            (format!("a newer {NAME} has written its file"), format!("Update {NAME}, and both come together."))
        } else {
            (format!("its file cannot be read: {error}"), "Once it can be read again, both come together.".into())
        };
        Cause { why, help }
    }
}

/// What has become of the work.
#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    /// Nothing on the board is missing in the file.
    Safe,
    /// It is in this file.
    Kept(PathBuf),
    /// It could be written nowhere.
    Memory,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub cause: Cause,
    pub work: Work,
}
impl Trouble {
    pub fn is_unsaved(&self) -> bool {
        self.work != Work::Safe
    }
    /// Why, where everything is, and what helps, for the person. `file` is where the board belongs.
    pub fn words(&self, file: &Path) -> String {
        let Cause { why, help } = &self.cause;
        let why = format!("{}{}.", why[..1].to_uppercase(), &why[1..]);
        let kept = match &self.work {
            Work::Safe => return format!("{why} {help}"),
            Work::Kept(p) => {
                let place = if p.parent() == file.parent() { "beside it".into() } else { format!("in {}", p.parent().unwrap_or(p).display()) };
                format!("Everything on it is kept in \"{}\" {place}.", p.file_name().unwrap_or_default().to_string_lossy())
            }
            Work::Memory => format!("What is new is only in the memory of {NAME}, so leave {NAME} running."),
        };
        format!("{why} {kept} {help}")
    }
    /// For an agent, before everything else in its answer.
    pub fn first_line(&self, file: &Path) -> String {
        let also = if matches!(self.work, Work::Kept(_)) { " Or they press \"Save as a new board\" on the page." } else { "" };
        format!("{FIRST} This board is not being saved. {} Tell the user this now.{also}", self.words(file))
    }
}

/// The copy that is kept while a board cannot be saved.
#[derive(Default)]
pub struct Rescue {
    /// Never writes over what somebody else has put there, like the one of the board itself.
    copy: Option<Box<Keeper>>,
}
impl Rescue {
    /// Keeps all of it, beside the file or, if that does not work, among the person's boards. `None` if neither works.
    pub fn keep(&mut self, file: &Path, boards: Option<&Path>, ours: &Saved) -> Option<PathBuf> {
        let text = |path: &Path| Saved { id: id_for(path), title: format!("{} {MARK}", ours.title), ..ours.clone() }.text();
        if let Some(k) = &mut self.copy {
            let done = k.save(&text(&k.path.clone()));
            let path = k.path.clone();
            match done {
                Ok(Saving::Done) => {
                    pictures(file, &path);
                    return Some(path);
                }
                Ok(Saving::Same) if path.exists() => return Some(path),
                // Also this one cannot be written now. What it holds is older.
                Err(_) => {}
                // Somebody went on in it, or threw it away.
                Ok(_) => self.copy = None,
            }
        }
        let name = format!("{} {MARK}", store::stem(file));
        let among = boards.map(|b| b.join(&name));
        for folder in [file.parent(), among.as_deref()].into_iter().flatten() {
            let path = home::free_name(&folder.join(format!("{name}.board.json")));
            let Ok((mut k, _)) = Keeper::open(&path) else { continue };
            if k.save(&text(&path)).is_ok() {
                pictures(file, &path);
                self.copy = Some(Box::new(k));
                return Some(path);
            }
        }
        // Only if it is empty.
        let _ = among.map(std::fs::remove_dir);
        None
    }

    /// Goes on with the copy from before this program was started, if it is still as it was.
    pub fn adopt(&mut self, path: &Path, hash: &str) {
        let as_it_was = std::fs::read_to_string(path).ok().filter(|t| store::short_hash(t.as_bytes()) == hash);
        if let (Some(text), Ok((mut k, _))) = (as_it_was, Keeper::open(path)) {
            k.agree(text.clone(), text);
            self.copy = Some(Box::new(k));
        }
    }
    /// What the copy holds, to know it again.
    pub fn hash(&self) -> Option<String> {
        self.copy.as_ref().map(|k| store::short_hash(k.same.as_bytes()))
    }

    /// Everything is where it belongs, so the copy goes. One that somebody changed stays.
    pub fn done(&mut self) {
        let Some(k) = self.copy.take() else { return };
        if std::fs::read_to_string(&k.path).is_ok_and(|t| t == k.same) && std::fs::remove_file(&k.path).is_ok() {
            let _ = std::fs::remove_dir_all(store::files_of(&k.path));
            // A folder that was made for it goes too, if it is empty.
            if let Some(folder) = k.path.parent().filter(|f| f.ends_with(store::stem(&k.path))) {
                let _ = std::fs::remove_dir(folder);
            }
        }
    }
}

fn id_for(path: &Path) -> String {
    store::short_hash(path.display().to_string().as_bytes())
}

/// Writes a board that cannot be saved into a new file with a name of its own: "Shop 2", beside the old one or among the boards.
pub fn anew(file: &Path, boards: Option<&Path>, ours: &Saved) -> Result<PathBuf, String> {
    let name = home::safe_name(&ours.title);
    let mut wrong = String::new();
    for folder in [file.parent().map(Path::to_path_buf), boards.map(|b| b.join(&name))].into_iter().flatten() {
        let path = home::free_name(&folder.join(format!("{name}.board.json")));
        let own = store::stem(&path);
        let title = if own == name { ours.title.clone() } else { own };
        let new = Saved { id: id_for(&path), title, ..ours.clone() };
        match Keeper::open(&path).and_then(|(mut k, _)| k.save(&new.text()).map_err(|e| Cause::of(&e, &path).why)) {
            Ok(_) if pictures(file, &path) => return Ok(path),
            Ok(_) => wrong = "its pictures could not be copied".into(),
            Err(e) => wrong = e,
        }
    }
    Err(format!("A new board could not be made either: {wrong}."))
}

/// Puts the pictures and files of one board beside another one. The same file under two names, where the disk can do that.
fn pictures(from: &Path, to: &Path) -> bool {
    let (from, to) = (store::files_of(from), store::files_of(to));
    let Ok(all) = std::fs::read_dir(&from) else { return true };
    all.flatten().filter(|e| e.path().is_file()).all(|e| {
        let new = to.join(e.file_name());
        new.exists() || std::fs::create_dir_all(&to).is_ok() && (std::fs::hard_link(e.path(), &new).is_ok() || std::fs::copy(e.path(), &new).is_ok())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("white-rescue-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn saved(title: &str, text: &str) -> Saved {
        let mut s = Saved { id: "abcdef123456".into(), title: title.into(), ..Default::default() };
        let mut i = crate::model::Item::new("a", crate::model::Kind::Box);
        i.text = text.into();
        s.board.items.insert("a".into(), i);
        s
    }

    #[test]
    fn the_copy_grows_goes_and_never_takes_anybody_elses_place() {
        let d = place("copy");
        let file = d.join("Shop.board.json");
        std::fs::create_dir_all(d.join("Shop.files")).unwrap();
        std::fs::write(d.join("Shop.files/cat.png"), "cat").unwrap();
        std::fs::write(d.join("Shop (not saved).board.json"), "somebody's").unwrap();
        let mut r = Rescue::default();
        let at = r.keep(&file, None, &saved("Shop", "one")).unwrap();
        assert_eq!(at, d.join("Shop (not saved) 2.board.json"));
        assert_eq!(r.keep(&file, None, &saved("Shop", "two")), Some(at.clone()));
        let read = |p: &Path| store::read(&std::fs::read_to_string(p).unwrap()).unwrap();
        assert_eq!((read(&at).title.as_str(), read(&at).board.items["a"].text.as_str(), read(&at).id != "abcdef123456"), ("Shop (not saved)", "two", true));
        assert_eq!(std::fs::read_to_string(d.join("Shop (not saved) 2.files/cat.png")).unwrap(), "cat");
        // Found again after a new start, by what is in it.
        let hash = r.hash().unwrap();
        let mut again = Rescue::default();
        again.adopt(&at, &hash);
        again.done();
        assert!(!at.exists() && !d.join("Shop (not saved) 2.files").exists() && d.join("Shop.files/cat.png").exists());
        // Somebody went on in the copy: it stays, and the next words go into another one.
        let first = r.keep(&file, None, &saved("Shop", "three")).unwrap();
        std::fs::write(&first, saved("Mine", "mine").text()).unwrap();
        let second = r.keep(&file, None, &saved("Shop", "four")).unwrap();
        r.done();
        assert!(first != second && !second.exists() && read(&first).title == "Mine");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn where_nothing_can_be_written_it_goes_among_the_boards() {
        let d = place("among");
        // A file stands where the folder should be.
        std::fs::write(d.join("wall"), "").unwrap();
        let (file, boards) = (d.join("wall/Shop.board.json"), d.join("White"));
        let mut r = Rescue::default();
        assert_eq!(r.keep(&file, None, &saved("Shop", "one")), None);
        let at = r.keep(&file, Some(&boards), &saved("Shop", "one")).unwrap();
        assert_eq!(at, boards.join("Shop (not saved)/Shop (not saved).board.json"));
        r.done();
        assert_eq!(std::fs::read_dir(&boards).unwrap().count(), 0);
        assert_eq!(anew(&file, Some(&boards), &saved("Shop", "one")).unwrap(), boards.join("Shop/Shop.board.json"));
        assert_eq!(anew(&file, Some(&boards), &saved("Shop", "one")).unwrap(), boards.join("Shop/Shop 2.board.json"));
        assert!(anew(&file, None, &saved("Shop", "one")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn it_is_said_plainly() {
        let file = Path::new("/b/Shop.board.json");
        let newer = Cause::unreadable("{\"format\": \"board 1\", \"items\": [{\"goal\": 1}]}", "item \"a\": there is no field \"goal\"");
        let t = Trouble { cause: newer.clone(), work: Work::Kept("/b/Shop (not saved).board.json".into()) };
        assert_eq!(t.first_line(file), "NOT SAVED. This board is not being saved. A newer White has written its file. Everything on it is kept in \"Shop (not saved).board.json\" beside it. Update White, and both come together. Tell the user this now. Or they press \"Save as a new board\" on the page.");
        assert!(Trouble { cause: newer, work: Work::Safe }.words(file).starts_with("A newer White has written its file"));
        let full = Trouble { cause: Cause::of(&ErrorKind::StorageFull.into(), file), work: Work::Memory };
        assert_eq!(full.words(file), "The disk is full. What is new is only in the memory of White, so leave White running. Make room on the disk, and it is saved by itself.");
        assert!(Cause::unreadable("{ broken", "it is not valid JSON").help.starts_with("Once"));
        assert!(Cause::unreadable("<<<<<<< a\n>>>>>>> b\n", "it is not valid JSON").why.contains("git could not join"));
    }
}
