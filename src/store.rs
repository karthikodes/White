//! The board file: one readable JSON file with one line for each item, saved so it can never be half written.

use crate::model::{Board, Item};
use crate::swap::{self, Late, Put, Stamp};
pub use crate::swap::stamp;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Says what the file is and not what the program is called, so a new name does not matter.
pub const FORMAT: &str = "board 1";
/// The same with what 0.5.0 and older programs do not know: they say that a newer version made it, and leave the file alone.
const SECOND: &str = "board 2";
const SINCE_SECOND: &[&str] = &["snug", "by_hand", "no", "hue", "tag", "lay", "exact", "fill", "line", "letters", "round", "opacity", "path", "sent"];
/// What version 1 of this program wrote. The same format under another name.
const FIRST: &str = "ai-whiteboard 1";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub at: String,
    pub who: String,
    pub agent: bool,
    pub text: String,
    /// What the person pointed at while saying it, in words.
    pub shown: String,
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Saved {
    /// Stays the same whatever the file or the page is called. Empty in files from before there were pages.
    pub id: String,
    pub title: String,
    pub board: Board,
    pub chat: Vec<Said>,
    /// Items that were in a box that is not there, or in themselves, and lie on the page now.
    pub mended: Vec<String>,
}

/// JSON on one line, with a space after ":" and "," in objects so it reads well.
struct Airy;
impl serde_json::ser::Formatter for Airy {
    fn begin_object_key<W: ?Sized + Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> {
        if first { Ok(()) } else { w.write_all(b", ") }
    }
    fn begin_object_value<W: ?Sized + Write>(&mut self, w: &mut W) -> io::Result<()> {
        w.write_all(b": ")
    }
}
fn line(v: &impl Serialize) -> String {
    let mut out = vec![];
    v.serialize(&mut serde_json::Serializer::with_formatter(&mut out, Airy)).expect("plain JSON");
    String::from_utf8(out).expect("JSON is UTF-8")
}

impl Saved {
    pub fn text(&self) -> String {
        write(&self.id, &self.title, &self.board, &self.chat)
    }
}

/// An id is part of file names, and a file may come from anywhere. So only these.
pub fn is_page_id(id: &str) -> bool {
    (6..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn write(id: &str, title: &str, board: &Board, chat: &[Said]) -> String {
    let rows = |rows: Vec<String>| {
        if rows.is_empty() { "[]".to_string() } else { format!("[\n    {}\n  ]", rows.join(",\n    ")) }
    };
    let items = rows(board.in_order().iter().map(|i| line(&i.fields())).collect());
    let chat = rows(
        chat.iter()
            .map(|c| {
                let mut m = Map::new();
                m.insert("at".into(), json!(c.at));
                m.insert("who".into(), json!(c.who));
                if c.agent {
                    m.insert("agent".into(), json!(true));
                }
                m.insert("text".into(), json!(c.text));
                if !c.shown.is_empty() {
                    m.insert("shown".into(), json!(c.shown));
                }
                line(&m)
            })
            .collect(),
    );
    let id = if id.is_empty() { String::new() } else { format!("  \"id\": {},\n", json!(id)) };
    let form = if board.form.is_empty() { String::new() } else { format!("  \"framework\": {},\n", json!(board.form)) };
    let snug = if board.snug { "  \"snug\": true,\n" } else { "" };
    let palette = if board.palette.is_empty() { String::new() } else { format!("  \"palette\": {},\n", json!(board.palette)) };
    let second = board.snug || !board.palette.is_empty() || board.items.values().any(|i| SINCE_SECOND.iter().any(|f| !i.get(f).is_null()));
    format!(
        "{{\n  \"format\": {},\n{id}  \"title\": {},\n{form}{snug}{palette}  \"items\": {items},\n  \"chat\": {chat}\n}}\n",
        json!(if second { SECOND } else { FORMAT }),
        json!(title)
    )
}

pub fn read(text: &str) -> Result<Saved, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("it is not valid JSON ({e})"))?;
    match v.get("format").and_then(Value::as_str) {
        Some(FORMAT | SECOND | FIRST) => {}
        Some(f) if f.starts_with("board ") || f.starts_with("ai-whiteboard ") => return Err(format!("it was made by a newer version ({f})")),
        _ => return Err("it is not a whiteboard file (no \"format\")".into()),
    }
    let id = v["id"].as_str().filter(|i| is_page_id(i)).unwrap_or("");
    let mut saved = Saved { id: id.into(), title: v["title"].as_str().unwrap_or("").into(), ..Default::default() };
    saved.board.form = v["framework"].as_str().unwrap_or("").into();
    saved.board.snug = v["snug"] == json!(true);
    saved.board.palette = v["palette"].as_str().and_then(crate::palette::read).unwrap_or_default();
    for item in v["items"].as_array().ok_or("it has no \"items\" list")? {
        let item = Item::from_fields(item.as_object().ok_or("an item is not an object")?)?;
        let id = item.id.clone();
        if saved.board.items.insert(id.clone(), item).is_some() {
            return Err(format!("two items have the id \"{id}\""));
        }
    }
    for c in v["chat"].as_array().into_iter().flatten() {
        let word = |k: &str| c[k].as_str().unwrap_or("").to_string();
        saved.chat.push(Said { at: word("at"), who: word("who"), agent: c["agent"] == json!(true), text: word("text"), shown: word("shown") });
    }
    saved.mended = saved.board.mend();
    Ok(saved)
}

/// Whether this program is probably too old for it: it is a board, only not one that it understands.
pub fn is_newer(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|v| v["format"].as_str().is_some_and(|f| f.starts_with("board ") || f.starts_with("ai-whiteboard ")))
}

/// Not a whole file, as it is while somebody writes it. The marks of git are no such thing.
pub fn is_half(text: &str) -> bool {
    !text.contains("<<<<<<< ") && serde_json::from_str::<Value>(text).is_err()
}

/// "shop" for shop.board.json, shop.json and shop.
pub fn stem(path: &Path) -> String {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("board");
    let name = name.strip_suffix(".json").unwrap_or(name);
    name.strip_suffix(".board").unwrap_or(name).to_string()
}

/// The folder for a board's pictures, next to the file.
pub fn files_of(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}.files", stem(path)))
}

/// Sixteen letters that stand for some bytes. Not for secrets.
pub fn short_hash(bytes: &[u8]) -> String {
    let mut h = std::hash::DefaultHasher::new();
    std::hash::Hasher::write(&mut h, bytes);
    format!("{:016x}", std::hash::Hasher::finish(&h))
}

/// Saves a page, and never writes over something that somebody else put into the file.
pub struct Keeper {
    pub path: PathBuf,
    /// What the file held when this program last read or wrote it.
    pub known: Option<String>,
    stamp: Stamp,
    /// Taken just before the file was read or swapped in, so a change right after it is noticed.
    seen: Stamp,
    /// The page as this program would write it, when it last said the same as the file.
    pub same: String,
    /// The folder outside the project for earlier versions and for work that cannot be saved.
    pub aside: Option<PathBuf>,
    /// Where the person's own boards are, for a copy that cannot lie beside the file.
    pub boards: Option<PathBuf>,
    /// The copy while the file cannot be written.
    pub rescue: crate::rescue::Rescue,
    /// Files that were in this place a moment ago.
    late: Vec<Late>,
    /// What came into the file and out of it again while this program saved, and is not among the earlier versions yet.
    pub older: Vec<String>,
}

pub enum Saving {
    /// The file says the same already.
    Same,
    Done,
    /// Something else is in the file. Nothing was written.
    Outside(String),
}

impl Keeper {
    pub fn open(path: &Path) -> Result<(Keeper, Saved), String> {
        // The real file is written, and a link to it stays one. One that leads nowhere is not followed: in somebody else's repository it
        // could lead anywhere.
        let path = &if path.is_symlink() { crate::home::real(path) } else { path.into() };
        crate::swap::is_there(path);
        if path.is_symlink() && !path.exists() {
            return Err(format!("{} is a link to a file that is not there.", path.display()));
        }
        let before = stamp(path);
        let new = |known: Option<String>| Keeper { path: path.into(), known, stamp: before, seen: before, same: String::new(), aside: None, boards: None, rescue: Default::default(), late: vec![], older: vec![] };
        match std::fs::read_to_string(path) {
            Ok(text) if text.trim().is_empty() => Ok((new(Some(text)), Saved::default())),
            Ok(text) => {
                let saved = read(&text).map_err(|e| format!("Cannot open {}: {}. The file was not changed.", path.display(), why(&text, &e)))?;
                Ok((new(Some(text)), saved))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok((new(None), Saved::default())),
            Err(e) => Err(format!("Cannot open {}: {e}", path.display())),
        }
    }

    /// What is in the file now, if that is not what this program knows. Cheap when nothing happened.
    pub fn outside(&mut self) -> io::Result<Option<String>> {
        self.keep_older();
        let now = stamp(&self.path);
        self.seen = now;
        if now == self.stamp {
            return Ok(None);
        }
        match std::fs::read_to_string(&self.path) {
            Ok(there) if self.known.as_ref() == Some(&there) => {
                self.stamp = now;
                Ok(None)
            }
            Ok(there) => Ok(Some(there)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    /// What cannot be kept now is tried again at the next look.
    fn keep_older(&mut self) {
        if let Some(aside) = &self.aside {
            self.older.retain(|words| crate::home::keep_version(aside, words, "outside").is_err());
        }
    }
    /// Whether somebody wrote it less than a second ago.
    pub fn is_fresh(&self) -> bool {
        stamp(&self.path).is_some_and(|s| s.0.elapsed().is_ok_and(|e| e < std::time::Duration::from_secs(1)))
    }
    /// True if there was a file and somebody removed or moved it.
    pub fn is_gone(&self) -> bool {
        self.known.is_some() && !crate::swap::is_there(&self.path) && !self.path.exists()
    }

    pub fn save(&mut self, text: &str) -> io::Result<Saving> {
        if self.same == text {
            return Ok(Saving::Same);
        }
        for _ in 0..5 {
            self.seen = stamp(&self.path);
            let known = match std::fs::read_to_string(&self.path) {
                Ok(there) if there == text => {
                    self.agree(text.into(), text.into());
                    return Ok(Saving::Done);
                }
                Ok(there) if self.known.as_ref() == Some(&there) => {
                    // A page with nothing on it is not worth going back to.
                    let something = ["\"text\": \"", "\"points\": ", "\"src\": "].iter().any(|f| there.contains(f));
                    if let (Some(aside), true) = (&self.aside, something) {
                        // Not worth failing for: the page itself is what matters.
                        let _ = crate::home::keep_version(aside, &there, "");
                    }
                    Some(there)
                }
                Ok(there) => return Ok(Saving::Outside(there)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if swap::is_there(&self.path) {
                        continue;
                    }
                    if let Some(new) = self.other_name() {
                        self.path = new;
                        continue;
                    }
                    if let Some(folder) = self.path.parent() {
                        std::fs::create_dir_all(folder)?;
                    }
                    None
                }
                Err(e) => return Err(e),
            };
            match swap::put(&self.path, known.as_deref(), text)? {
                Put::Done { stamp, late } => {
                    self.seen = stamp;
                    self.late.retain(|l| !l.is_over());
                    self.late.extend(late);
                    self.agree(text.into(), text.into());
                    return Ok(Saving::Done);
                }
                Put::Other { there, stamp, older } => {
                    self.seen = stamp;
                    self.older.extend(older);
                    self.keep_older();
                    return Ok(Saving::Outside(there));
                }
                // It went in this moment. Perhaps it has another name now.
                Put::Gone => {}
            }
        }
        Err(io::Error::other("it comes and goes all the time"))
    }

    /// Whether `there` is the very file this one was, under another name: the same number on the disk, and nobody has written it since. A
    /// copy says the same and is another file. Windows is not asked for such a number, so nothing counts as renamed there.
    pub fn is_this(&self, there: &Path) -> bool {
        cfg!(unix) && self.stamp.is_some() && stamp(there) == self.stamp
    }
    /// The name that somebody gave the file meanwhile, in the same folder.
    fn other_name(&self) -> Option<PathBuf> {
        let fits = |p: &PathBuf| p.extension().is_some_and(|e| e == "json") && !p.is_symlink() && self.is_this(p);
        std::fs::read_dir(self.path.parent()?).ok()?.flatten().map(|e| e.path()).find(fits)
    }

    /// What somebody wrote into the file that was here before, because he had it open: what it held before, and what it holds now.
    pub fn late(&mut self) -> Vec<(String, String)> {
        let news = self.late.iter_mut().filter_map(|l| l.news(|t| serde_json::from_str::<Value>(t).is_ok())).collect();
        self.late.retain(|l| !l.is_over());
        news
    }

    /// The file holds `known`, and that means the same as `same`.
    pub fn agree(&mut self, known: String, same: String) {
        (self.known, self.same) = (Some(known), same);
        self.stamp = self.seen;
    }
}

/// Why a file cannot be read, in words for the person.
pub fn why(text: &str, error: &str) -> String {
    let marks = text.lines().any(|l| l.starts_with("<<<<<<< ")) && text.lines().any(|l| l.starts_with(">>>>>>> "));
    if marks { "two versions meet in it that git could not join. Settle that first".into() } else { error.into() }
}

/// Seconds since 1970, and the same moment as "2026-12-25T14:03:00Z".
pub fn now() -> (u64, String) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = ((secs / 86400) as i64, secs % 86400);
    // Days to a calendar date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    (secs, format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60))
}
