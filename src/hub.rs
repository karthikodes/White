//! The one place where the order of changes is decided. Pages and agents both come here.

use crate::change::{self, Context, Report};
use crate::inside::{Level, can_hold};
use crate::model::{Board, Fields, Item, Kind, PLACE, Rect, WORDS, check_id};
use crate::chalk::{Numbered, Reader};
use crate::rescue::{Cause, Trouble, Work};
use crate::store::{self, Keeper, Said, Saved, Saving};
use crate::words::Untold;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, broadcast, watch};

/// How long the board must be still before a person's change is passed on. A drag is one event.
pub const QUIET: Duration = Duration::from_millis(1500);
/// A person who never stops is passed on after this long anyway.
const BUSY: Duration = Duration::from_secs(12);

/// Tells this run of the program from every other one.
pub static RUN: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    store::short_hash(format!("{now} {}", std::process::id()).as_bytes())
});

/// Stands for the title of the board where an edit needs an id. No item can have it.
/// What the board itself says, for a page: its title, its palette, and the looks that go with it.
fn board_says(s: &State) -> Value {
    let looks = match (s.board.palette.as_str(), s.board.snug) {
        ("", false) => json!({}),
        ("", true) => json!({ "day": crate::palette::value("day"), "night": crate::palette::value("night") }),
        (p, _) => json!({ "all": crate::palette::value(p) }),
    };
    json!({ "t": "title", "title": s.title, "snug": s.board.snug, "palette": s.board.palette, "looks": looks })
}
pub const TITLE: &str = "#";
fn titled(title: &str, board: &Board) -> Fields {
    Fields::from_iter([("title".to_string(), json!(title)), ("palette".to_string(), json!(board.palette)), ("snug".to_string(), json!(board.snug))])
}

impl Said {
    /// A chat line as an agent reads it.
    pub fn words(&self) -> String {
        let shown = if self.shown.is_empty() { String::new() } else { format!(" (pointing at {})", self.shown) };
        format!("{}: {}{shown}", self.who, self.text)
    }
}

/// How a piece of Chalk is drawn.
#[derive(Default)]
pub struct Draw {
    /// The same for all parts of one drawing, so they become one step.
    pub more: Option<String>,
    pub at: Option<(f64, f64)>,
    pub down: bool,
    /// The box a person is in while pasting.
    pub level: Level,
}

/// What came of it.
#[derive(Default)]
pub struct Drawn {
    pub report: Report,
    pub step: u64,
    pub items: usize,
    pub arrows: usize,
    pub problems: Vec<(usize, String)>,
    pub notes: Vec<(usize, String)>,
    /// Names for the ids in the report.
    pub names: HashMap<String, String>,
    /// An agent's step: how the board was before it, and after.
    pub boards: Option<(Board, Board)>,
}
impl Drawn {
    /// The next part of the same drawing. `made` is what the parts before made: changing that is no change to the board.
    pub fn add(&mut self, d: Drawn, made: &HashSet<String>) {
        self.items += d.items;
        self.arrows += d.arrows;
        self.step = self.step.max(d.step);
        self.problems.extend(d.problems);
        self.notes.extend(d.notes);
        self.names.extend(d.names);
        let r = &mut self.report;
        for id in d.report.edited {
            if !made.contains(&id) && !r.edited.contains(&id) {
                r.edited.push(id);
            }
        }
        r.added.extend(d.report.added);
        r.removed.extend(d.report.removed);
        r.refused.extend(d.report.refused);
        r.notes.extend(d.report.notes);
        r.pushed.extend(d.report.pushed);
    }
}

/// New things first, a box before what is in it, then changes, so that something can move into a new box or out of one
/// that goes. Removals of arrows before the items they hang on, and new arrows after what they join.
fn in_order(edits: &mut [Edit], after: &Board) {
    let is_arrow = |e: &Edit| e.after.as_ref().or(e.before.as_ref()).is_some_and(|f| f.get("kind") == Some(&json!("arrow")));
    let tree = after.tree();
    edits.sort_by_cached_key(|e| match (&e.before, &e.after) {
        // A box that gets an inside of its own has it before anything goes in, and one that shares another's comes when that is there.
        (Some(_), Some(f)) if f.get("same").is_some_and(Value::is_null) => (0, 0),
        (None, Some(f)) if !is_arrow(e) => (1, tree.depth(&e.id) + if f.contains_key("same") { 1000 } else { 0 }),
        (Some(_), Some(f)) => (2, usize::from(f.contains_key("same"))),
        (_, None) if is_arrow(e) => (3, 0),
        (_, None) => (4, 0),
        _ => (5, 0),
    });
}

/// In the page's folder outside the project: work that could not be written into its file, and the undo history.
pub const UNSAVED: &str = "unsaved.json";
const HISTORY: &str = "history.json";
/// Also in our own folder, together with what the file held before, so that both can come together later. True if that worked.
fn keep_unsaved(aside: &Path, base: &str, ours: &str, copy: Option<(&PathBuf, String)>) -> bool {
    let v = json!({ "base": base, "ours": ours, "copy": copy.as_ref().map(|c| c.0), "copy_is": copy.as_ref().map(|c| &c.1) }).to_string();
    let path = aside.join(UNSAVED);
    std::fs::read_to_string(&path).is_ok_and(|t| t == v) || std::fs::create_dir_all(aside).and_then(|()| crate::home::write_private(&path, &v)).is_ok()
}

/// "web-shop.board.json" is called "Web shop" until somebody gives it a title.
pub fn title_from(file: &Path) -> String {
    let stem = store::stem(file).replace(['-', '_'], " ");
    stem.chars().take(1).flat_map(char::to_uppercase).chain(stem.chars().skip(1)).collect()
}

/// One item in one change. `before: None` means it did not exist, `after: None` means it is gone.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Edit {
    pub id: String,
    pub before: Option<Fields>,
    pub after: Option<Fields>,
}

impl Edit {
    fn inverse(&self) -> Edit {
        Edit { id: self.id.clone(), before: self.after.clone(), after: self.before.clone() }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Who {
    /// Stays the same for one person or one agent connection. Undo belongs to it.
    pub key: String,
    pub name: String,
    pub agent: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Step {
    id: u64,
    who: Who,
    label: String,
    edits: Vec<Edit>,
    gesture: Option<String>,
    undone: bool,
}

pub struct Log {
    pub seq: u64,
    pub who: Who,
    pub edits: Vec<Edit>,
    /// Set when this was an undo or redo of a step: what it did, in words.
    pub about: Option<String>,
}

/// A line in the chat, or the record of an agent's step with its undo.
#[derive(Clone)]
pub struct Line {
    pub n: u64,
    pub said: Said,
    pub step: Option<u64>,
    pub undone: bool,
    pub choices: Vec<String>,
    /// An agent has received it.
    pub heard: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Idle,
    Working,
    Listening,
}

pub struct Agent {
    pub who: Who,
    pub mood: Mood,
    pub doing: String,
    pub at: Option<(f64, f64)>,
    /// The frameworks it asked for, the last one at the end.
    pub forms: Vec<String>,
    last: Instant,
    /// Everything up to here has been told to this agent.
    seen: u64,
    /// Grows with each wait, so a new wait replaces a forgotten one.
    waits: u64,
}

#[derive(Default)]
struct Page {
    who: Option<Who>,
    holds: HashSet<String>,
    view: Option<Rect>,
    /// The box they have gone into.
    level: Level,
    selection: Vec<String>,
    used: u64,
}

pub struct State {
    pub title: String,
    pub board: Board,
    pub lines: Vec<Line>,
    pub log: VecDeque<Log>,
    pub agents: HashMap<String, Agent>,
    /// Agents that the person has just taken to another page.
    moved: HashSet<String>,
    /// The title that the file is named after, if White named it.
    named: Option<String>,
    /// What agents that left had been told, by name.
    gone: HashMap<String, u64>,
    pages: HashMap<u64, Page>,
    steps: VecDeque<Step>,
    undo: HashMap<String, Vec<u64>>,
    redo: HashMap<String, Vec<u64>>,
    seq: u64,
    next: u64,
    last_person_change: Option<Instant>,
    pub trouble: Option<Trouble>,
    /// Something to tell the first person who opens the page.
    notice: Option<String>,
}

/// A message for one page, or for all of them.
#[derive(Clone)]
pub struct Out {
    pub only: Option<u64>,
    pub text: Arc<str>,
}

pub struct Hub {
    state: Mutex<State>,
    out: broadcast::Sender<Out>,
    pulse: watch::Sender<u64>,
    dirty: Notify,
    keeper: Mutex<Keeper>,
    /// Stays the same whatever the page or its file is called.
    pub id: String,
    /// The file as it is now: a page can get another name.
    place: RwLock<PathBuf>,
    /// The folder with the work this page is about, if the page is not kept in it.
    pub about: std::sync::OnceLock<PathBuf>,
    /// What the welcome has asked, the same for all boards.
    pub shared: std::sync::OnceLock<Arc<crate::setup::Shared>>,
    /// It is in the trash. Nothing is saved any more.
    trashed: AtomicBool,
    /// Nobody has it open. It was saved and let go of, and is read from its file when somebody comes.
    rests: AtomicBool,
    /// The look the person has chosen last, for pictures.
    pub look: Mutex<String>,
}

/// What `wait` came back with.
pub enum Heard {
    Something { lines: Vec<String>, changes: Vec<String>, selected: Vec<String> },
    Nothing,
    Replaced,
    /// The person took the agent to another page.
    Moved,
    /// The page is in the trash.
    Gone,
}

impl State {
    pub fn saved(&self, id: &str) -> Saved {
        let chat = self.lines.iter().filter(|l| l.step.is_none()).map(|l| l.said.clone()).collect();
        Saved { id: id.into(), title: self.title.clone(), board: self.board.clone(), chat, mended: vec![] }
    }
    fn fresh(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    pub fn held(&self) -> HashSet<String> {
        self.pages.values().flat_map(|p| p.holds.iter().cloned()).collect()
    }

    /// The page somebody used last.
    fn page(&self) -> Option<&Page> {
        self.pages.values().max_by_key(|p| p.used)
    }
    /// What they see, in the coordinates of the level they are on.
    pub fn view(&self) -> Option<Rect> {
        self.page().and_then(|p| p.view)
    }
    /// The box the person who did something last is in.
    pub fn level(&self) -> Level {
        self.page()?.level.clone().filter(|b| self.board.get(b).is_some())
    }
    fn level_of(&self, conn: u64) -> Level {
        self.pages.get(&conn)?.level.clone().filter(|b| self.board.get(b).is_some())
    }
    pub fn selection(&self) -> Vec<String> {
        self.page().map(|p| p.selection.iter().filter(|i| self.board.items.contains_key(*i)).cloned().collect()).unwrap_or_default()
    }
    pub fn person(&self) -> String {
        self.page().and_then(|p| p.who.as_ref()).map_or("the person".into(), |w| w.name.clone())
    }

    /// Applies one edit to the board. With `guard`, fields that somebody changed since are left alone.
    /// Returns what really happened.
    fn apply(&mut self, edit: &Edit, guard: bool) -> Vec<Edit> {
        let id = &edit.id;
        if id == TITLE {
            // The title, the palette and the way of laying out: what the board itself says.
            let (Some(from), Some(to)) = (&edit.before, &edit.after) else { return vec![] };
            let was = titled(&self.title, &self.board);
            for (k, v) in to.iter().filter(|(k, v)| from.get(*k) != Some(v) && (!guard || from.get(*k) == was.get(*k))) {
                match (k.as_str(), v) {
                    ("title", Value::String(t)) => self.title = t.clone(),
                    ("palette", Value::String(p)) => self.board.palette = p.clone(),
                    ("snug", v) => self.board.snug = v == true,
                    _ => {}
                }
            }
            let is = titled(&self.title, &self.board);
            return if is == was { vec![] } else { vec![Edit { id: TITLE.into(), before: Some(was), after: Some(is) }] };
        }
        match (&edit.before, &edit.after) {
            (_, None) => {
                if self.board.get(id).is_none() {
                    return vec![];
                }
                // If others share its inside, that moves to one of them first.
                let mut all: Vec<Edit> = self.board.hand_over(id).into_iter().map(|(id, b, a)| Edit { id, before: Some(b), after: Some(a) }).collect();
                // The other way round when it comes back: the box, what is in it, and then the arrows.
                let gone = change::remove(&mut self.board, id);
                all.extend(gone.into_iter().map(|i| Edit { id: i.id.clone(), before: Some(i.fields()), after: None }));
                all
            }
            (None, Some(fields)) => {
                if self.board.get(id).is_some() {
                    return vec![];
                }
                let Ok(mut item) = Item::from_fields(fields) else { return vec![] };
                self.real_box(&mut item);
                if item.same.as_ref().is_some_and(|s| self.board.no_share(id, s).is_some()) {
                    item.same = None;
                }
                // Its box has gone meanwhile. Better on the page than lost.
                if item.inside.as_ref().is_some_and(|b| !self.board.takes(b, id)) {
                    item.inside = None;
                }
                if [&item.from, &item.to].into_iter().flatten().any(|e| self.board.get(e).is_none()) {
                    return vec![];
                }
                let after = Some(item.fields());
                self.board.items.insert(id.clone(), item);
                vec![Edit { id: id.clone(), before: None, after }]
            }
            (Some(before), Some(after)) => {
                let Some(now) = self.board.get(id) else { return vec![] };
                let mut item = now.clone();
                for (field, v) in after {
                    if guard && before.get(field).is_some_and(|b| *b != now.get(field)) {
                        continue;
                    }
                    let _ = item.set(field, v);
                }
                if item.inside != now.inside {
                    self.real_box(&mut item);
                }
                if item.same != now.same && item.same.as_ref().is_some_and(|s| self.board.no_share(id, s).is_some()) {
                    item.same = now.same.clone();
                }
                if [&item.from, &item.to].into_iter().flatten().any(|e| self.board.get(e).is_none()) {
                    return vec![];
                }
                // Into a box that has gone or that is in this one, or a kind that would hide what is inside.
                if item.inside != now.inside && item.inside.as_ref().is_some_and(|b| !self.board.takes(b, id))
                    || item.kind != now.kind && !can_hold(item.kind) && self.board.items.values().any(|i| i.inside.as_ref() == Some(id))
                {
                    return vec![];
                }
                let (before, after) = now.difference(&item);
                if after.is_empty() {
                    return vec![];
                }
                self.board.items.insert(id.clone(), item);
                vec![Edit { id: id.clone(), before: Some(before), after: Some(after) }]
            }
        }
    }

    /// A drawing is as large as its pieces. One that has lost the last one goes.
    fn enclose_drawings(&mut self, edits: &mut Vec<Edit>) {
        if !self.board.has_drawings() {
            return;
        }
        let home = |f: &Option<Fields>| f.as_ref().and_then(|f| f.get("inside")).and_then(Value::as_str).map(str::to_string);
        let mut all: Vec<String> = edits.iter().flat_map(|e| [home(&e.before), home(&e.after), self.board.get(&e.id).and_then(|i| i.inside.clone())]).flatten().collect();
        all.sort();
        all.dedup();
        for id in all {
            let Some(old) = self.board.get(&id).filter(|d| d.kind == Kind::Drawing) else { continue };
            let mut new = old.clone();
            if !crate::free::enclose(&mut new, self.board.items.values().filter(|i| i.inside.as_ref() == Some(&id))) {
                edits.extend(self.apply(&Edit { id, before: Some(Map::new()), after: None }, false));
                continue;
            }
            let (before, after) = self.board.items[&id].difference(&new);
            if !after.is_empty() {
                self.board.items.insert(id.clone(), new);
                edits.push(Edit { id, before: Some(before), after: Some(after) });
            }
        }
    }

    /// What goes into a box that shares its inside goes to where that inside is.
    fn real_box(&self, item: &mut Item) {
        if let Some(b) = item.inside.as_deref() {
            item.inside = Some(self.board.source(b).to_string());
        }
    }

    fn step(&mut self, id: u64) -> Option<&mut Step> {
        self.steps.iter_mut().find(|s| s.id == id)
    }
}

fn wire(edits: &[Edit]) -> Vec<Value> {
    edits
        .iter()
        .map(|e| match (&e.before, &e.after) {
            (_, None) => json!({ "remove": e.id }),
            (None, Some(f)) => json!({ "add": f }),
            (Some(_), Some(f)) => json!({ "set": e.id, "to": f }),
        })
        .collect()
}

/// Joins a new edit onto earlier ones of the same gesture, so a drag undoes in one go.
fn merge(all: &mut Vec<Edit>, new: &[Edit]) {
    for e in new {
        let last = all.iter_mut().rev().find(|o| o.id == e.id);
        match (last, &e.before, &e.after) {
            (Some(Edit { before, after: Some(after), .. }), Some(b), Some(a)) => {
                if let Some(before) = before {
                    for (k, v) in b {
                        before.entry(k.clone()).or_insert(v.clone());
                    }
                }
                for (k, v) in a {
                    if v.is_null() && before.is_none() { after.shift_remove(k); } else { after.insert(k.clone(), v.clone()); }
                }
            }
            _ => all.push(e.clone()),
        }
    }
}

impl Hub {
    pub fn new(mut keeper: Keeper, saved: Saved, id: &str) -> Arc<Hub> {
        let mut next = 0;
        let lines = saved
            .chat
            .into_iter()
            .map(|said| {
                next += 1;
                Line { n: next, said, step: None, undone: false, choices: vec![], heard: true }
            })
            .collect();
        let names: Vec<String> = saved.mended.iter().take(5).map(|i| crate::chalk::name_of(&saved.board, i)).collect();
        let mended = (!names.is_empty()).then(|| match &names[..] {
            [one] => format!("{one} was in a box that is not there, or in itself. It is on the page now."),
            many => format!("{} were in a box that is not there, or in themselves. They are on the page now.", many.join(" and ")),
        });
        let title = if saved.title.is_empty() { title_from(&keeper.path) } else { saved.title };
        let state = State {
            title,
            board: saved.board,
            lines,
            log: VecDeque::new(),
            agents: HashMap::new(),
            moved: HashSet::new(),
            named: None,
            gone: HashMap::new(),
            pages: HashMap::new(),
            steps: VecDeque::new(),
            undo: HashMap::new(),
            redo: HashMap::new(),
            seq: 0,
            next,
            last_person_change: None,
            trouble: None,
            notice: mended,
        };
        // A file that is only looked at is not written, whatever its format was.
        keeper.same = state.saved(id).text();
        Arc::new(Hub {
            state: Mutex::new(state),
            out: broadcast::channel(4096).0,
            pulse: watch::channel(0).0,
            dirty: Notify::new(),
            place: RwLock::new(keeper.path.clone()),
            about: Default::default(),
            shared: Default::default(),
            keeper: Mutex::new(keeper),
            id: id.into(),
            trashed: AtomicBool::new(false),
            rests: AtomicBool::new(false),
            look: Mutex::default(),
        })
    }

    pub fn file(&self) -> PathBuf {
        self.place.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    /// Where the page's pictures are.
    pub fn files(&self) -> PathBuf {
        store::files_of(&self.file())
    }
    /// The page follows this framework from now on.
    pub fn follow(&self, form: &str) {
        let mut s = self.state();
        if s.board.form != form {
            s.board.form = form.into();
            self.dirty.notify_one();
        }
    }
    /// How many tabs show this page.
    pub fn tabs(&self) -> usize {
        self.state().pages.len()
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn tell(&self, only: Option<u64>, message: Value) {
        let _ = self.out.send(Out { only, text: message.to_string().into() });
    }
    fn wake(&self) {
        self.pulse.send_modify(|n| *n += 1);
    }

    // Saving

    // The file

    pub async fn keep_saving(self: Arc<Self>) {
        loop {
            self.dirty.notified().await;
            if self.rests.load(Ordering::Relaxed) {
                return;
            }
            // At once, so a crash takes as little as possible, and then a few times a second at most.
            let hub = self.clone();
            let _ = tokio::task::spawn_blocking(move || hub.save()).await;
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    pub fn save(&self) {
        // The keeper is locked first, so two saves cannot overtake each other with older text.
        let mut keeper = self.keeper.lock().unwrap_or_else(|e| e.into_inner());
        if self.trashed.load(Ordering::Relaxed) {
            return;
        }
        self.take_late(&mut keeper);
        let mut cause = None;
        for round in 0..5 {
            let text = self.state().saved(&self.id).text();
            match keeper.save(&text) {
                Ok(Saving::Same | Saving::Done) => break,
                Ok(Saving::Outside(there)) => {
                    let half = store::is_half(&there);
                    cause = self.take_in(&mut keeper, there);
                    if cause.is_some() {
                        // Somebody may be in the middle of writing it.
                        if half && round < 3 && !self.is_unsaved() {
                            std::thread::sleep(Duration::from_millis(40));
                            continue;
                        }
                        break;
                    }
                }
                Err(e) => {
                    cause = Some(Cause::of(&e, &keeper.path));
                    break;
                }
            }
        }
        self.follow_name(&keeper);
        self.came_of(&mut keeper, cause);
    }
    /// Somebody gave the file another name, and saving went there.
    fn follow_name(&self, keeper: &Keeper) {
        if keeper.path == self.file() {
            return;
        }
        *self.place.write().unwrap_or_else(|e| e.into_inner()) = keeper.path.clone();
        self.tell(None, json!({ "t": "place", "file": keeper.path.display().to_string() }));
    }
    /// What somebody wrote into the file that was replaced under his hands. It is on the board now, like any change from outside.
    fn take_late(&self, keeper: &mut Keeper) {
        for (before, late) in keeper.late() {
            let (Ok(base), Ok(theirs)) = (store::read(&before), store::read(&late)) else { continue };
            let mut s = self.state();
            let merged = crate::merge::merge(&base, &s.saved(&self.id), &theirs);
            if let Some(aside) = keeper.aside.as_ref().filter(|_| merged.clashes > 0) {
                let _ = crate::home::keep_version(aside, &late, "outside");
            }
            if self.become_like(&mut s, merged.saved, &Who { key: "file".into(), name: "Another program".into(), agent: false }, None) {
                self.dirty.notify_one();
            }
        }
    }

    /// What came of trying to save. If it did not work, everything is kept somewhere else, and everybody hears it.
    fn came_of(&self, keeper: &mut Keeper, cause: Option<Cause>) {
        let Some(cause) = cause else {
            if self.is_unsaved() {
                keeper.rescue.done();
                self.forget_unsaved(keeper);
            }
            return self.set_trouble(None);
        };
        let ours = self.state().saved(&self.id);
        let text = ours.text();
        let work = if text == keeper.same {
            Work::Safe
        } else {
            let copy = keeper.rescue.keep(&keeper.path, keeper.boards.as_deref(), &ours);
            let known = copy.as_ref().zip(keeper.rescue.hash());
            let aside = keeper.aside.as_ref().filter(|a| keep_unsaved(a, keeper.known.as_deref().unwrap_or(""), &text, known));
            copy.clone().or(aside.map(|a| a.join(UNSAVED))).map_or(Work::Memory, Work::Kept)
        };
        self.set_trouble(Some(Trouble { cause, work }));
    }
    fn forget_unsaved(&self, keeper: &Keeper) {
        if let Some(aside) = &keeper.aside {
            let _ = std::fs::remove_file(aside.join(UNSAVED));
        }
    }
    /// Whether something on this board is not in its file, because that does not work.
    pub fn is_unsaved(&self) -> bool {
        self.state().trouble.as_ref().is_some_and(Trouble::is_unsaved)
    }
    /// What an agent has to hear before anything else.
    pub fn not_saved(&self) -> Option<String> {
        let t = self.state().trouble.clone().filter(Trouble::is_unsaved)?;
        Some(t.first_line(&self.file()))
    }
    /// Whether something would be lost if the program ended now. Says it in words.
    pub fn only_in_memory(&self) -> Option<String> {
        let t = self.state().trouble.clone().filter(|t| t.work == Work::Memory)?;
        Some(t.words(&self.file()))
    }

    /// Goes on in a new file, because this one cannot be written. This page is over then, and its file stays as it is.
    pub fn save_as_new(&self) -> Result<PathBuf, String> {
        let mut keeper = self.keeper.lock().unwrap_or_else(|e| e.into_inner());
        if !self.is_unsaved() {
            return Err("This board is saved.".into());
        }
        let ours = self.state().saved(&self.id);
        let new = crate::rescue::anew(&keeper.path, keeper.boards.as_deref(), &ours)?;
        self.trashed.store(true, Ordering::Relaxed);
        keeper.rescue.done();
        self.forget_unsaved(&keeper);
        Ok(new)
    }
    /// Everybody goes on with another page.
    pub fn moved_to(&self, page: &str) {
        self.tell(None, json!({ "t": "moved", "page": page }));
        self.wake();
    }

    /// Looks whether git, a sync program or an editor changed the file, and takes that in.
    pub fn look_at_file(&self) {
        let Ok(mut keeper) = self.keeper.try_lock() else { return };
        if self.trashed.load(Ordering::Relaxed) {
            return;
        }
        self.take_late(&mut keeper);
        match keeper.outside() {
            // Somebody is in the middle of writing it. There is another look in a second.
            Ok(Some(there)) if store::is_half(&there) && keeper.is_fresh() => {}
            Ok(Some(there)) => {
                match self.take_in(&mut keeper, there) {
                    // What only this side had is written into it.
                    None => self.dirty.notify_one(),
                    cause => self.came_of(&mut keeper, cause),
                }
            }
            // It did not work before, so it is tried again.
            _ if self.is_unsaved() => self.dirty.notify_one(),
            Ok(None) if keeper.is_gone() => {
                let cause = Cause { why: format!("the file was moved or removed outside {}", crate::name::NAME), help: "Your next change writes it again.".into() };
                self.set_trouble(Some(Trouble { cause, work: Work::Safe }));
            }
            Ok(None) => self.set_trouble(None),
            Err(_) => {}
        }
    }
    /// Whether the ideas of this one are drawn right away.
    fn is_firm(&self, who: &Who) -> bool {
        who.agent && self.shared.get().is_some_and(|s| s.firm.load(std::sync::atomic::Ordering::Relaxed))
    }
    pub fn is_gone(&self) -> bool {
        self.keeper.try_lock().is_ok_and(|k| k.is_gone())
    }

    /// Somebody else wrote the file. What does not clash comes together, otherwise ours stays and theirs is kept aside.
    /// Returns what is wrong if the file cannot be read. Then it is left alone.
    fn take_in(&self, keeper: &mut Keeper, there: String) -> Option<Cause> {
        let mut s = self.state();
        let ours = s.saved(&self.id);
        let theirs = match store::read(&there) {
            Ok(t) => t,
            Err(e) => return Some(Cause::unreadable(&there, &e)),
        };
        let base = keeper.known.as_deref().and_then(|k| store::read(k).ok()).unwrap_or_default();
        let untouched = ours.text() == keeper.same;
        // Fields that this version does not write, such as a title made from the file name, are no change of ours.
        let base = if untouched { ours.clone() } else { base };
        let merged = crate::merge::merge(&base, &ours, &theirs);
        if merged.clashes > 0 {
            if let Some(aside) = &keeper.aside {
                let _ = crate::home::keep_version(aside, &there, "outside");
            }
        }
        let mut as_written = Saved { id: self.id.clone(), ..theirs };
        if as_written.title.is_empty() {
            as_written.title = title_from(&keeper.path);
        }
        keeper.agree(there, as_written.text());
        let clashes = merged.clashes;
        let changed = self.become_like(&mut s, merged.saved, &Who { key: "file".into(), name: "Another program".into(), agent: false }, None);
        drop(s);
        if clashes > 0 {
            self.say_note("The file was changed outside while you changed the same things here. Yours stayed. The other one is under Earlier versions.");
        } else if changed {
            self.say_note("The file was changed outside. That is on the board now.");
        }
        None
    }

    /// Makes the board the same as `other`, as a change like any other: everybody sees it, and it can be undone.
    fn become_like(&self, s: &mut State, other: Saved, who: &Who, gesture: Option<String>) -> bool {
        let mut edits = vec![];
        if other.board.form != s.board.form {
            s.board.form = other.board.form.clone();
            self.dirty.notify_one();
        }
        if !other.title.is_empty() && other.title != s.title {
            edits.push(Edit { id: TITLE.into(), before: Some(titled(&s.title, &s.board)), after: Some(titled(&other.title, &s.board)) });
        }
        for (id, old) in &s.board.items {
            match other.board.items.get(id) {
                None => edits.push(Edit { id: id.clone(), before: Some(old.fields()), after: None }),
                Some(new) if new != old => {
                    let (b, a) = old.difference(new);
                    if !a.is_empty() {
                        edits.push(Edit { id: id.clone(), before: Some(b), after: Some(a) });
                    }
                }
                _ => {}
            }
        }
        let fresh = other.board.items.iter().filter(|(id, _)| !s.board.items.contains_key(*id));
        edits.extend(fresh.map(|(id, i)| Edit { id: id.clone(), before: None, after: Some(i.fields()) }));
        in_order(&mut edits, &other.board);
        let mut done = vec![];
        for e in edits {
            done.extend(s.apply(&e, false));
        }
        let said: Vec<Said> = other.chat.into_iter().filter(|c| !s.lines.iter().any(|l| l.said == *c)).collect();
        for said in said {
            let n = s.fresh();
            let line = Line { n, said, step: None, undone: false, choices: vec![], heard: true };
            self.tell(None, json!({ "t": "line", "line": line_wire(&line) }));
            s.lines.push(line);
        }
        !done.is_empty() && self.record(s, who, "", done, gesture, None).is_some()
    }

    /// Goes back to an earlier version. How it is now is kept as a version first.
    pub fn go_back(&self, conn: u64, at: u64) -> Result<(), String> {
        let keeper = self.keeper.lock().unwrap_or_else(|e| e.into_inner());
        let aside = keeper.aside.clone().ok_or("There are no earlier versions.")?;
        let mut old = crate::home::version(&aside, at).ok_or("That version is not there any more.").and_then(|t| store::read(&t).map_err(|_| "That version cannot be read."))?;
        let mut s = self.state();
        let who = s.pages.get(&conn).and_then(|p| p.who.clone()).ok_or("Who are you?")?;
        crate::home::keep_version(&aside, &s.saved(&self.id).text(), "before").map_err(|e| e.to_string())?;
        // What was said is not taken back.
        old.chat.clear();
        self.become_like(&mut s, old, &who, None);
        Ok(())
    }

    /// Joins work that could not be saved before the program stopped.
    pub fn recover(&self) {
        let mut keeper = self.keeper.lock().unwrap_or_else(|e| e.into_inner());
        let Some(aside) = keeper.aside.clone() else { return };
        let Some(v) = std::fs::read_to_string(aside.join(UNSAVED)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
        let page = |k: &str| v[k].as_str().and_then(|t| store::read(t).ok());
        let Some(ours) = page("ours") else { return };
        if let (Some(copy), Some(hash)) = (v["copy"].as_str(), v["copy_is"].as_str()) {
            keeper.rescue.adopt(Path::new(copy), hash);
        }
        let mut s = self.state();
        let theirs = s.saved(&self.id);
        let merged = crate::merge::merge(&page("base").unwrap_or_default(), &ours, &theirs);
        if merged.clashes > 0 {
            let _ = crate::home::keep_version(&aside, &theirs.text(), "outside");
        }
        self.become_like(&mut s, merged.saved, &Who { key: "file".into(), name: "Before".into(), agent: false }, None);
        drop(s);
        // Gone only when it is in the file.
        let text = self.state().saved(&self.id).text();
        match keeper.save(&text) {
            Ok(Saving::Same | Saving::Done) => {
                keeper.rescue.done();
                self.forget_unsaved(&keeper);
            }
            Ok(Saving::Outside(_)) => {}
            Err(e) => {
                let cause = Cause::of(&e, &keeper.path);
                self.came_of(&mut keeper, Some(cause));
            }
        }
    }

    /// White, or the whole computer, went down in the middle of saving this board. What still lies beside it can be somebody else's words
    /// that were never looked at. They go to the earlier versions, and the next person who comes hears of it.
    pub fn take_what_was_left(&self) {
        let keeper = self.keeper.lock().unwrap_or_else(|e| e.into_inner());
        let Some(aside) = keeper.aside.clone() else { return };
        let mut kept = false;
        for file in crate::swap::left_beside(&keeper.path) {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            // Half a board says nothing, and is not ours to throw away.
            if text.trim().is_empty() || store::read(&text).is_err() {
                continue;
            }
            let is_kept = || crate::home::versions(&aside).iter().any(|v| crate::home::version(&aside, v.at).as_ref() == Some(&text));
            if keeper.known.as_ref() != Some(&text) && !is_kept() {
                if crate::home::keep_version(&aside, &text, "outside").is_err() {
                    continue;
                }
                kept = true;
            }
            let _ = std::fs::remove_file(file);
        }
        if kept {
            let words = "White was stopped in the middle of saving this board. What still lay beside the file is under Earlier versions.";
            crate::home::log(format_args!("{}: {words}", keeper.path.display()));
            let mut s = self.state();
            s.notice = Some(s.notice.take().map_or(words.into(), |n| format!("{n} {words}")));
        }
    }
    /// Whether this is the file of this board under another name.
    pub fn is_this(&self, file: &Path) -> bool {
        self.keeper.lock().unwrap_or_else(|e| e.into_inner()).is_this(file)
    }

    /// The file and the folder of its pictures got another name, by `act`, which nobody can disturb meanwhile.
    pub fn relocate(&self, act: impl FnOnce(&Path) -> std::io::Result<PathBuf>) -> std::io::Result<()> {
        let mut keeper = self.keeper.lock().unwrap_or_else(|e| e.into_inner());
        let new = act(&keeper.path)?;
        keeper.path = new.clone();
        *self.place.write().unwrap_or_else(|e| e.into_inner()) = new;
        drop(keeper);
        let file = self.file().display().to_string();
        self.tell(None, json!({ "t": "place", "file": file }));
        Ok(())
    }

    /// Whether this is a live page of a person on this board.
    pub fn has_page(&self, conn: u64) -> bool {
        self.state().pages.contains_key(&conn)
    }

    /// Saves for the last time and lets go of the file.
    pub fn retire(&self) {
        self.save();
        self.trashed.store(true, Ordering::Relaxed);
        self.tell(None, json!({ "t": "gone" }));
        self.wake();
    }
    /// Saves for the last time, with what can be undone. False if it could not, and then it stays.
    pub fn rest(&self) -> bool {
        self.save();
        if self.state().trouble.is_some() {
            return false;
        }
        self.keep_history();
        self.rests.store(true, Ordering::Relaxed);
        self.dirty.notify_one();
        true
    }
    /// How often it was changed since it was opened.
    pub fn changes(&self) -> u64 {
        self.state().seq
    }
    pub fn is_retired(&self) -> bool {
        self.trashed.load(Ordering::Relaxed)
    }

    /// Everything that may still name a file: the board, and what undoing would bring back.
    pub fn names_files(&self) -> Vec<String> {
        let s = self.state();
        vec![s.saved(&self.id).text(), json!(s.steps).to_string()]
    }

    /// The steps that can be undone, for the next start. Only worth something if the file is the same then.
    pub fn keep_history(&self) {
        let keeper = self.keeper.lock().unwrap_or_else(|e| e.into_inner());
        let (Some(aside), Some(known)) = (&keeper.aside, &keeper.known) else { return };
        let s = self.state();
        if s.steps.is_empty() || s.saved(&self.id).text() != *known {
            return;
        }
        let from = s.steps.len().saturating_sub(300);
        let steps: Vec<&Step> = s.steps.iter().skip(from).collect();
        let v = json!({ "file": store::short_hash(known.as_bytes()), "steps": steps, "undo": s.undo, "redo": s.redo, "next": s.next });
        let _ = std::fs::create_dir_all(aside).and_then(|()| crate::home::write_private(&aside.join(HISTORY), &v.to_string()));
    }
    pub fn read_history(&self) {
        let keeper = self.keeper.lock().unwrap_or_else(|e| e.into_inner());
        let (Some(aside), Some(known)) = (&keeper.aside, &keeper.known) else { return };
        let path = aside.join(HISTORY);
        let Some(v) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
        let _ = std::fs::remove_file(path);
        if v["file"] != store::short_hash(known.as_bytes()) {
            return;
        }
        let read = |k: &str| serde_json::from_value(v[k].clone()).unwrap_or_default();
        let mut s = self.state();
        s.steps = serde_json::from_value(v["steps"].clone()).unwrap_or_default();
        (s.undo, s.redo) = (read("undo"), read("redo"));
        s.next = s.next.max(v["next"].as_u64().unwrap_or(0));
        // Steps that were too old to keep.
        let there: HashSet<u64> = s.steps.iter().map(|s| s.id).collect();
        s.undo.values_mut().for_each(|l| l.retain(|i| there.contains(i)));
        s.redo.values_mut().for_each(|l| l.retain(|i| there.contains(i)));
    }

    /// As the page gets it.
    fn trouble_wire(&self, trouble: &Option<Trouble>) -> Value {
        trouble.as_ref().map_or(Value::Null, |t| json!({ "text": t.words(&self.file()), "unsaved": t.is_unsaved() }))
    }
    fn set_trouble(&self, trouble: Option<Trouble>) {
        let changed = {
            let mut s = self.state();
            std::mem::replace(&mut s.trouble, trouble.clone()) != trouble
        };
        if changed {
            if let Some(t) = &trouble {
                crate::home::log(format_args!("{}: {}", self.file().display(), t.words(&self.file())));
            }
            self.tell(None, json!({ "t": "trouble", "trouble": self.trouble_wire(&trouble) }));
        }
    }
    fn say_note(&self, text: &str) {
        self.tell(None, json!({ "t": "note", "text": text }));
    }

    /// The one place where a change becomes a step, and everybody hears of it.
    fn record(&self, s: &mut State, who: &Who, label: &str, mut edits: Vec<Edit>, gesture: Option<String>, origin: Option<(u64, u64)>) -> Option<u64> {
        s.enclose_drawings(&mut edits);
        let mut message = Map::new();
        message.insert("t".into(), json!("change"));
        message.insert("who".into(), json!(who.name));
        message.insert("agent".into(), json!(who.agent));
        if who.agent {
            message.insert("label".into(), json!(label));
        }
        if let Some((conn, n)) = origin {
            message.insert("origin".into(), json!([conn, n]));
        }
        message.insert("ops".into(), json!(wire(&edits)));
        if edits.is_empty() {
            // Still an answer: the page is waiting to hear that its message arrived.
            if let Some((conn, _)) = origin {
                self.tell(Some(conn), Value::Object(message));
            }
            return None;
        }
        // What another program wrote into the file is there already, and must not make a new change of it.
        for e in edits.iter().filter(|_| who.key != "file") {
            if e.before.is_some() {
                if let Some(i) = s.board.items.get_mut(&e.id) {
                    i.edited_by = who.name.clone();
                }
            }
        }
        let edits_title = edits.iter().any(|e| e.id == TITLE);
        s.seq += 1;
        let seq = s.seq;
        s.log.push_back(Log { seq, who: who.clone(), edits: edits.clone(), about: None });
        if s.log.len() > 8000 {
            s.log.pop_front();
        }
        // More of the same: the rest of a drag, or further lines of a drawing. Somebody else may have done something in between.
        let same = s.steps.iter_mut().rev().take(40).find(|l| gesture.is_some() && l.gesture == gesture && l.who.key == who.key && !l.undone);
        let id = if let Some(last) = same {
            merge(&mut last.edits, &edits);
            last.id
        } else {
            let id = s.fresh();
            s.steps.push_back(Step { id, who: who.clone(), label: label.into(), edits, gesture, undone: false });
            if s.steps.len() > 1000 {
                s.steps.pop_front();
            }
            s.undo.entry(who.key.clone()).or_default().push(id);
            id
        };
        s.redo.remove(&who.key);
        message.insert("step".into(), json!(id));
        self.tell(None, Value::Object(message));
        if edits_title {
            self.tell(None, board_says(s));
        }
        if !who.agent {
            s.last_person_change = Some(Instant::now());
            self.tell_undo(s, &who.key);
        }
        self.dirty.notify_one();
        self.wake();
        Some(id)
    }

    /// A change from a page: `[{add: item}, {set: id, to: fields}, {remove: id}]`.
    pub fn person_change(&self, conn: u64, n: u64, ops: &[Value], gesture: Option<String>) {
        let mut s = self.state();
        let Some(who) = s.pages.get(&conn).and_then(|p| p.who.clone()) else { return };
        let mut edits = vec![];
        for op in ops {
            let edit = if let Some(f) = op["add"].as_object() {
                let mut f = f.clone();
                let id = f.get("id").and_then(Value::as_str).unwrap_or("").to_string();
                if check_id(&id).is_err() {
                    continue;
                }
                if s.board.get(&id).is_some() {
                    // The page sends unanswered changes again after a lost connection.
                    f.shift_remove("id");
                    f.shift_remove("by");
                    Edit { id, before: Some(Map::new()), after: Some(f) }
                } else {
                    f.insert("by".into(), json!(who.name));
                    if f.get("z").and_then(Value::as_i64).is_none() {
                        f.insert("z".into(), json!(s.board.top() + 1));
                    }
                    Edit { id, before: None, after: Some(f) }
                }
            } else if let (Some(id), Some(f)) = (op["set"].as_str(), op["to"].as_object()) {
                let mut f = f.clone();
                f.retain(|k, _| !matches!(k.as_str(), "id" | "by" | "edited_by"));
                Edit { id: id.into(), before: Some(Map::new()), after: Some(f) }
            } else if let Some(id) = op["remove"].as_str() {
                Edit { id: id.into(), before: Some(Map::new()), after: None }
            } else {
                continue;
            };
            edits.extend(s.apply(&edit, false));
        }
        // What was tidied says itself that nobody has put it there.
        let tidied: HashSet<&str> = ops.iter().filter(|op| op["to"].get("by_hand").is_some()).filter_map(|op| op["set"].as_str()).collect();
        self.after_hand(&mut s, &mut edits, &tidied);
        self.record(&mut s, &who, "", edits, gesture, Some((conn, n)));
    }
    /// On a compact board what a person moves stays where it is put, and steps and lists get their numbers anew. A board whose things
    /// were tidied the compact way is a compact one from then on.
    fn after_hand(&self, s: &mut State, edits: &mut Vec<Edit>, tidied: &HashSet<&str>) {
        let said = |e: &Edit, k: &str| e.after.as_ref().is_some_and(|f| f.contains_key(k));
        if !s.board.snug && edits.iter().any(|e| e.before.is_some() && e.after.as_ref().is_some_and(|f| f.get("snug") == Some(&json!(true)))) {
            let now = titled(&s.title, &s.board);
            let mut to = now.clone();
            to.insert("snug".into(), json!(true));
            edits.extend(s.apply(&Edit { id: TITLE.into(), before: Some(now), after: Some(to) }, false));
        }
        if !s.board.snug {
            return;
        }
        let moved: Vec<String> = edits.iter().filter(|e| e.id != TITLE && !tidied.contains(e.id.as_str())).filter(|e| said(e, "x") || said(e, "y") || (said(e, "w") || said(e, "h")) && !["text", "tag", "facts", "shape", "size", "kind", "font", "letters", "lay"].iter().any(|k| said(e, k))).map(|e| e.id.clone()).collect();
        for id in moved {
            if s.board.get(&id).is_some_and(|i| i.snug && !i.by_hand && i.is_solid()) {
                edits.extend(s.apply(&Edit { id, before: Some(Map::new()), after: Some(Fields::from_iter([("by_hand".to_string(), json!(true))])) }, false));
            }
        }
        // A part that becomes a list has lines in it.
        for id in edits.iter().filter(|e| e.before.is_some() && said(e, "lay")).map(|e| e.id.clone()).collect::<Vec<_>>() {
            let mut to = s.board.clone();
            crate::compact::as_list(&mut to, &id);
            for (id, i) in to.items.iter().filter(|(id, i)| s.board.get(id).is_some_and(|o| o.style != i.style)).map(|(id, i)| (id.clone(), i.style)).collect::<Vec<_>>() {
                edits.extend(s.apply(&Edit { id, before: Some(Map::new()), after: Some(Fields::from_iter([("style".to_string(), json!(i.word()))])) }, false));
            }
        }
        // A drag alone changes no order but that of a list.
        let order = edits.iter().any(|e| e.after.is_none() || e.before.is_none() || ["from", "to", "inside", "lay", "style", "kind", "text", "tag", "facts"].iter().any(|k| said(e, k)));
        if !order && !s.board.items.values().any(|i| i.lay == "list") {
            return;
        }
        let tree = s.board.tree();
        let new: Vec<(String, String)> = s.board.levels().iter().flat_map(|l| crate::compact::numbers(&s.board.level(&tree, l.as_deref()))).collect();
        for (id, no) in new {
            edits.extend(s.apply(&Edit { id, before: Some(Map::new()), after: Some(Fields::from_iter([("no".to_string(), json!(no))])) }, false));
        }
    }

    /// A change worked out for an agent on a copy of the board. `work` gets the board as it is now.
    pub fn agent_change(
        &self, who: &Who, doing: &str,
        work: impl FnOnce(&Board, &Context) -> Result<(Board, Report), Vec<String>>,
    ) -> Result<(Report, u64), Vec<String>> {
        let forms = crate::frame::rows(self, &who.key);
        let mut s = self.state();
        let (held, untold) = self.others(&s, who);
        let person = s.person();
        let view = s.view().filter(|_| s.level().is_none());
        let ctx = Context { agent: &who.name, person: &person, held: &held, untold: &untold, view, forms: &forms, firm: self.is_firm(who), ..Default::default() };
        let (after, report) = work(&s.board, &ctx)?;
        Ok(self.put_in_place(&mut s, who, doing, None, None, after, report, &held, &untold))
    }

    /// What people hold, and what they did that this agent has not been told. For a person's own work: nothing.
    /// Worked out under the same lock as the change itself, so nothing can slip in between.
    fn others(&self, s: &State, who: &Who) -> (HashSet<String>, HashMap<String, Untold>) {
        if !who.agent {
            return (HashSet::new(), HashMap::new());
        }
        let seen = s.agents.get(&who.key).map_or(s.seq, |a| a.seen);
        (s.held(), crate::words::untold(s, seen))
    }

    /// Lines of Chalk become one step. Lines that do not work are left out and come back with a hint.
    /// With `more`, further lines from the same reader join the same step.
    pub fn draw(&self, who: &Who, reader: &mut Reader, lines: Vec<Numbered>, how: Draw) -> Drawn {
        let forms = crate::frame::rows(self, &who.key);
        let mut s = self.state();
        let (held, untold) = self.others(&s, who);
        let person = s.person();
        // While lines are still coming, what somebody else has touched since is theirs.
        let mine = reader.made();
        let changed = |id: &str| {
            let strange = |id: &str| held.contains(id) || untold.contains_key(id);
            strange(id) || s.board.contents(id).iter().any(|c| strange(c) || !mine.contains(c))
                || s.board.parent(id).is_some_and(|p| !mine.contains(&p.id) || strange(&p.id))
        };
        let work = reader.take(&s.board, lines, &changed);
        let palette = work.palette.clone();
        let mut drawn = Drawn { problems: work.problems, notes: work.notes, ..Default::default() };
        let ctx = Context {
            agent: &who.name,
            by_person: false,
            person: &person,
            held: &held,
            untold: &untold,
            view: s.view().filter(|_| s.level() == how.level),
            level: how.level,
            again: work.again,
            down: how.down,
            at: how.at,
            forms: &forms,
            firm: self.is_firm(who),
        };
        let (after, mut report) = if work.input.is_empty() {
            (s.board.clone(), Report::default())
        } else {
            match change::change(&s.board, &work.input, &ctx) {
                Ok(done) => done,
                Err(errors) => {
                    drawn.problems.extend(errors.into_iter().map(|e| (0, e)));
                    return drawn;
                }
            }
        };
        report.added.retain(|id| !ctx.again.contains(id));
        // Big drawings are laid out by the program itself, and small mistakes in them are not worth the time.
        let mut after = after;
        if let Some(p) = palette {
            after.palette = p;
        }
        for (id, i) in after.items.iter().filter(|(id, i)| crate::compact::hidden(i) && s.board.get(id).is_none_or(|o| !crate::compact::hidden(o))) {
            let _ = id;
            drawn.notes.push((0, format!("the heading \"{}\" has nothing below it yet, so it is not shown until something is", change::short(&i.text, 60))));
        }
        // A first line that has become the title of the board names a page that has no name yet.
        let named = after.items.values().find(|i| i.inside.is_none() && crate::snug::is_title(i)).filter(|i| work.title.is_none() && s.title.starts_with("New ") && s.board.get(&i.id).is_none_or(|o| !crate::snug::is_title(o)));
        let title = work.title.or_else(|| Some(crate::office::words(named?.text.split('\n').next()?)));
        let before = (who.agent && how.more.is_none() && !work.input.is_empty() && after.items.len() < 1500).then(|| s.board.clone());
        let doing = work.doing.unwrap_or_default();
        let (report, step) = self.put_in_place(&mut s, who, &doing, title, how.more, after, report, &held, &untold);
        let kind = |id: &String| s.board.get(id).map(|i| i.kind);
        let (arrows, items) = report.added.iter().filter(|i| kind(i) != Some(Kind::Legend)).partition::<Vec<&String>, _>(|i| kind(i) == Some(Kind::Arrow));
        (drawn.items, drawn.arrows) = (items.len(), arrows.len());
        if !report.refused.is_empty() || !report.notes.is_empty() {
            drawn.names = crate::chalk::names(&s.board);
        }
        drawn.boards = before.filter(|_| step != 0).map(|b| (b, s.board.clone()));
        (drawn.report, drawn.step) = (report, step);
        drawn
    }

    /// Applies what was worked out, as one step, and tells everybody.
    #[allow(clippy::too_many_arguments)]
    fn put_in_place(
        &self, s: &mut State, who: &Who, doing: &str, title: Option<String>, gesture: Option<String>, after: Board, mut report: Report,
        held: &HashSet<String>, untold: &HashMap<String, Untold>,
    ) -> (Report, u64) {
        let person = s.person();
        let mut edits = vec![];
        let to = titled(&title.map(|t| change::short(&t, 80)).filter(|t| !t.is_empty()).unwrap_or(s.title.clone()), &after);
        let from = titled(&s.title, &s.board);
        if from != to {
            edits.push(Edit { id: TITLE.into(), before: Some(from), after: Some(to) });
        }
        for id in report.added.iter().filter(|id| s.board.get(id).is_none()) {
            edits.push(Edit { id: id.clone(), before: None, after: Some(after.items[id].fields()) });
        }
        for (id, old) in &s.board.items {
            match after.items.get(id) {
                None => edits.push(Edit { id: id.clone(), before: Some(old.fields()), after: None }),
                Some(new) if new != old => {
                    let (mut b, mut a) = old.difference(new);
                    if held.contains(id) {
                        // The rule that a person wins is enforced here as well, whatever happened above.
                        for f in PLACE.iter().chain(WORDS) {
                            if a.shift_remove(*f).is_some() {
                                b.shift_remove(*f);
                                let line = format!("\"{id}\": {person} is holding it, so `{f}` was left alone.");
                                if !report.refused.iter().any(|r| r.starts_with(&format!("\"{id}\""))) {
                                    report.refused.push(line);
                                }
                            }
                        }
                    }
                    // So is the rule for moves the agent has not heard of. A section may still grow around new things.
                    if old.kind != Kind::Section && untold.get(id).is_some_and(|u| u.any_of(&["x", "y"])) {
                        for f in ["x", "y"] {
                            a.shift_remove(f);
                            b.shift_remove(f);
                        }
                    }
                    if !a.is_empty() {
                        edits.push(Edit { id: id.clone(), before: Some(b), after: Some(a) });
                    }
                }
                _ => {}
            }
        }
        in_order(&mut edits, &after);
        let mut done = vec![];
        for e in edits {
            done.extend(s.apply(&e, false));
        }
        if done.is_empty() {
            return (report, 0);
        }
        let middle = |f: &Fields| Some((f.get("x")?.as_f64()? + f.get("w")?.as_f64()? / 2.0, f.get("y")?.as_f64()? + f.get("h")?.as_f64()? / 2.0));
        let at = done.iter().rev().find_map(|e| e.after.as_ref().and_then(middle));
        let label = if doing.is_empty() { summary(&report) } else { doing.to_string() };
        let step = self.record(s, who, &label, done, gesture, None).unwrap_or(0);
        if let Some(a) = s.agents.get_mut(&who.key) {
            a.at = at.or(a.at);
        }
        let known = s.lines.iter().any(|l| l.step == Some(step));
        if who.agent && !known {
            self.add_line(s, who, label, Some(step), vec![]);
        } else if who.agent && doing.is_empty() {
            self.count_again(s, step);
        }
        (report, step)
    }

    /// Further lines have joined a step: what is said about it is about all of it.
    fn count_again(&self, s: &mut State, id: u64) {
        let Some(step) = s.step(id) else { return };
        let mut all = Report::default();
        for e in step.edits.iter().filter(|e| e.id != TITLE) {
            match (&e.before, &e.after) {
                (None, Some(_)) => all.added.push(e.id.clone()),
                (Some(_), Some(_)) => all.edited.push(e.id.clone()),
                (Some(_), None) => all.removed.push(e.id.clone()),
                (None, None) => {}
            }
        }
        let label = summary(&all);
        if step.label != label {
            step.label = label.clone();
            if let Some(l) = s.lines.iter_mut().find(|l| l.step == Some(id)) {
                l.said.text = label;
                self.tell(None, json!({ "t": "line", "line": line_wire(l) }));
            }
        }
    }

    /// Undoes or redoes one step. Fields that were changed by somebody since stay as they are.
    fn turn(&self, s: &mut State, who: &Who, id: u64, undo: bool) -> bool {
        let Some(step) = s.step(id).filter(|st| st.undone != undo) else { return false };
        let (label, owner) = (step.label.clone(), step.who.clone());
        let edits: Vec<Edit> = step.edits.iter().rev().map(Edit::inverse).collect();
        let mut done = vec![];
        for e in &edits {
            done.extend(s.apply(e, true));
        }
        if let Some(step) = s.step(id) {
            step.undone = undo;
            if !done.is_empty() {
                step.edits = done.clone();
            }
        }
        for l in s.lines.iter_mut().filter(|l| l.step == Some(id)) {
            l.undone = undo;
        }
        s.seq += 1;
        let about = owner.agent.then(|| format!("{} your step \"{label}\"", if undo { "undid" } else { "brought back" }));
        let seq = s.seq;
        s.log.push_back(Log { seq, who: who.clone(), edits: done.clone(), about });
        s.last_person_change = Some(Instant::now());
        self.tell(None, json!({
            "t": "change", "who": who.name, "agent": false, "ops": wire(&done), "turned": { "step": id, "undone": undo },
        }));
        if done.iter().any(|e| e.id == TITLE) {
            self.tell(None, board_says(s));
        }
        self.dirty.notify_one();
        self.wake();
        true
    }

    /// Undo or redo of the person's own last step, or of one given step (an agent's).
    /// Takes back what one gesture made, and nothing else: a new item nobody wrote anything in.
    /// It does not come back with redo, because there is nothing in it.
    pub fn person_takes_back(&self, conn: u64, gesture: &str) {
        let mut s = self.state();
        let Some(who) = s.pages.get(&conn).and_then(|p| p.who.clone()) else { return };
        let step = s.steps.iter().rev().find(|l| l.gesture.as_deref() == Some(gesture) && l.who.key == who.key && !l.undone).map(|l| l.id);
        if let Some(id) = step {
            self.turn(&mut s, &who, id, true);
            s.undo.entry(who.key.clone()).or_default().retain(|i| *i != id);
            self.tell_undo(&s, &who.key);
        }
    }

    pub fn person_undo(&self, conn: u64, undo: bool, step: Option<u64>) {
        let mut s = self.state();
        let Some(who) = s.pages.get(&conn).and_then(|p| p.who.clone()) else { return };
        if let Some(id) = step {
            self.turn(&mut s, &who, id, undo);
        } else {
            let (from, to) = if undo { (&mut s.undo, 0) } else { (&mut s.redo, 1) };
            let id = from.get_mut(&who.key).and_then(Vec::pop);
            if let Some(id) = id {
                self.turn(&mut s, &who, id, undo);
                let other = if to == 0 { &mut s.redo } else { &mut s.undo };
                other.entry(who.key.clone()).or_default().push(id);
            }
        }
        self.tell_undo(&s, &who.key);
    }

    fn tell_undo(&self, s: &State, key: &str) {
        let has = |m: &HashMap<String, Vec<u64>>| m.get(key).is_some_and(|v| !v.is_empty());
        for (conn, p) in &s.pages {
            if p.who.as_ref().is_some_and(|w| w.key == key) {
                self.tell(Some(*conn), json!({ "t": "undo", "undo": has(&s.undo), "redo": has(&s.redo) }));
            }
        }
    }

    // Pages

    pub fn join(&self, conn: u64, key: &str, name: &str, elsewhere: Value) -> broadcast::Receiver<Out> {
        let mut s = self.state();
        let who = Who { key: format!("person:{key}"), name: name.into(), agent: false };
        s.pages.insert(conn, Page { who: Some(who.clone()), used: conn, ..Default::default() });
        let feed = self.out.subscribe();
        let has = |m: &HashMap<String, Vec<u64>>| m.get(&who.key).is_some_and(|v| !v.is_empty());
        let from = s.lines.len().saturating_sub(200);
        self.tell(Some(conn), json!({
            "t": "hello",
            "conn": conn,
            "board": self.id,
            "run": *RUN,
            "title": s.title,
            "about": board_says(&s),
            "look": self.shared.get().and_then(|s| s.look()),
            "file": self.file().display().to_string(),
            "items": s.board.in_order().iter().map(|i| i.fields()).collect::<Vec<_>>(),
            "lines": s.lines[from..].iter().map(line_wire).collect::<Vec<_>>(),
            "agents": agents_wire(&s),
            "elsewhere": elsewhere,
            "program": std::env::current_exe().map_or(crate::name::PROGRAM.into(), |p| p.display().to_string()),
            "undo": has(&s.undo),
            "redo": has(&s.redo),
            "trouble": self.trouble_wire(&s.trouble),
        }));
        if let Some(n) = s.notice.take() {
            self.tell(Some(conn), json!({ "t": "note", "text": n }));
        }
        feed
    }

    pub fn leave(&self, conn: u64) {
        self.state().pages.remove(&conn);
        self.wake();
    }

    fn page(&self, conn: u64, act: impl FnOnce(&mut Page)) {
        let mut s = self.state();
        let used = s.fresh();
        if let Some(p) = s.pages.get_mut(&conn) {
            p.used = used;
            act(p);
        }
    }
    pub fn hold(&self, conn: u64, ids: HashSet<String>) {
        self.page(conn, |p| p.holds = ids);
        // Letting go counts as the last moment of the drag.
        self.wake();
    }
    pub fn view(&self, conn: u64, view: Rect, level: Level) {
        self.page(conn, |p| (p.view, p.level) = (Some(view), level));
    }
    pub fn select(&self, conn: u64, ids: Vec<String>) {
        self.page(conn, |p| p.selection = ids);
    }
    /// An agent's own step, as if it had not been.
    pub fn take_back(&self, who: &Who, step: u64) {
        let mut s = self.state();
        if self.turn(&mut s, who, step, true) {
            s.lines.retain(|l| l.step != Some(step));
            self.tell(None, json!({ "t": "unsaid", "step": step }));
        }
    }
    pub fn rename(&self, conn: u64, name: &str) {
        self.page(conn, |p| if let Some(w) = &mut p.who { w.name = name.into() });
    }
    /// The person's own name for the board. One undo step like any other change.
    pub fn set_title(&self, conn: u64, title: &str) {
        let mut s = self.state();
        let Some(who) = s.pages.get(&conn).and_then(|p| p.who.clone()) else { return };
        self.title_is(&mut s, &who, title);
    }
    pub fn call_it(&self, who: &Who, title: &str) {
        self.title_is(&mut self.state(), who, title);
    }
    fn title_is(&self, s: &mut State, who: &Who, title: &str) {
        let edit = Edit { id: TITLE.into(), before: Some(titled(&s.title, &s.board)), after: Some(titled(title, &s.board)) };
        if s.title != title {
            let done = s.apply(&edit, false);
            self.record(s, who, "", done, None, None);
        }
    }

    /// The palette of the whole board, for everybody who sees it. One undo step.
    pub fn set_palette(&self, conn: u64, palette: &str) {
        let mut s = self.state();
        let Some(who) = s.pages.get(&conn).and_then(|p| p.who.clone()) else { return };
        let Some(palette) = (if palette.is_empty() { Some(String::new()) } else { crate::palette::read(palette) }) else { return };
        if s.board.palette != palette {
            let now = titled(&s.title, &s.board);
            let mut to = now.clone();
            to.insert("palette".into(), json!(palette));
            let done = s.apply(&Edit { id: TITLE.into(), before: Some(now), after: Some(to) }, false);
            // Dragging over a wheel of colours is one step.
            self.record(&mut s, &who, "", done, None, None);
        }
    }

    // What a page asks for and the program works out, because it knows where there is room

    /// Pasted text becomes items if it is a chart, a list or lines of our own. Otherwise the page makes a note of it.
    pub fn person_paste(&self, conn: u64, n: u64, text: &str, at: Option<(f64, f64)>) {
        let (who, level) = {
            let s = self.state();
            (s.pages.get(&conn).and_then(|p| p.who.clone()), s.level_of(conn))
        };
        let Some(who) = who else { return };
        let styles = crate::styles::Styles::of_page(self);
        let _at_hand = styles.at_hand();
        let Some(pasted) = crate::paste::read(text, self.state().board.snug) else {
            return self.tell(Some(conn), json!({ "t": "answer", "n": n, "words": true }));
        };
        let mut reader = Reader::apart();
        reader.snug = self.state().board.snug;
        reader.base = level.clone();
        let drawn = self.draw(&who, &mut reader, pasted.lines, Draw { more: None, at, down: pasted.down, level });
        self.tell(Some(conn), json!({ "t": "answer", "n": n, "made": drawn.report.added, "problems": drawn.problems.len() }));
    }

    /// A new item joined to `from`, or beside it on the same arrow (`next`), empty and ready for words.
    /// It goes on the `side` the person clicked ("below"), or else the way the arrows run.
    pub fn person_branch(&self, conn: u64, n: u64, from: &str, next: bool, side: &str, gesture: &str) {
        let mut s = self.state();
        let Some(who) = s.pages.get(&conn).and_then(|p| p.who.clone()) else { return };
        let Some(old) = s.board.get(from).filter(|i| i.is_solid()).cloned() else { return };
        // The way the arrows run here: down if the one that leads here comes from above.
        let into = |id: &str| s.board.arrows().find(|a| a.to.as_deref() == Some(id) && a.from.is_some()).and_then(|a| s.board.get(a.from.as_ref()?));
        let parent = into(from).cloned();
        let runs_down = |a: &Item, b: &Item| b.y >= a.rect().bottom() && b.x < a.rect().right() && b.rect().right() > a.x;
        let down = parent.as_ref().is_some_and(|p| runs_down(p, &old));
        let source = if next { parent } else { Some(old.clone()) };
        let place = match (next, down) {
            _ if ["left of", "above", "below", "right of"].contains(&side) => side,
            (false, false) | (true, true) => "right of",
            _ => "below",
        };
        let kind = if matches!(old.kind, Kind::Section | Kind::Image | Kind::Pen | Kind::Table) { Kind::Box } else { old.kind };
        let id = (1..).map(|k| format!("{}-{k}", if gesture.is_empty() { "new" } else { gesture })).find(|i| !s.board.items.contains_key(i)).unwrap();
        let mut item = json!({ "id": id, "kind": kind.word(), "text": "", "color": old.color, "style": old.style.word(), "size": old.size.word(), "font": old.font.word(), "place": format!("{place} {from}"), "level": old.inside });
        if kind == Kind::Box {
            item["shape"] = json!(if old.kind == Kind::Box { old.shape.word() } else { "rounded" });
        }
        if old.kind != kind {
            item["color"] = json!("ink");
            item["style"] = json!("outline");
        }
        if let Some(m) = old.meaning {
            item["meaning"] = json!(m.word());
        }
        let mut add = vec![item];
        if let Some(p) = &source {
            add.push(json!({ "id": format!("{id}-to"), "kind": "arrow", "from": p.id, "to": id }));
        }
        let input = Fields::from_iter([("add".to_string(), json!(add))]);
        let (held, untold) = self.others(&s, &who);
        let ctx = Context { agent: &who.name, person: &who.name, held: &held, untold: &untold, ..Default::default() };
        match change::change(&s.board, &input, &ctx) {
            Ok((after, report)) => {
                self.put_in_place(&mut s, &who, "", None, Some(gesture.into()), after, report, &held, &untold);
                self.tell(Some(conn), json!({ "t": "answer", "n": n, "made": [id] }));
            }
            Err(e) => self.tell(Some(conn), json!({ "t": "note", "text": e.join(" ") })),
        }
    }

    /// Somebody has written into something on a compact board, and it may be larger or smaller now: the rest makes room, in the same step.
    pub fn person_wrote(&self, conn: u64, id: &str, gesture: &str) {
        let mut s = self.state();
        let Some(who) = s.pages.get(&conn).and_then(|p| p.who.clone()) else { return };
        if !s.board.snug || s.board.get(id).is_none_or(|i| !i.snug || i.by_hand) || s.board.is_piece(id) {
            return;
        }
        let level = s.board.tree().home(id).map(str::to_string);
        let mut after = s.board.clone();
        crate::compact::settle(&s.board, &mut after, &HashSet::new(), &[], &HashSet::new(), &HashSet::from([level]));
        let edited: Vec<String> = after.items.iter().filter(|(id, i)| s.board.get(id) != Some(i)).map(|(id, _)| id.clone()).collect();
        if !edited.is_empty() {
            self.put_in_place(&mut s, &who, "", None, Some(gesture.into()), after, Report { edited, ..Default::default() }, &HashSet::new(), &HashMap::new());
        }
    }

    /// Where things would go if they were tidied. Nothing moves before the person says so.
    pub fn person_tidy(&self, conn: u64, n: u64, ids: &[String], how: &str) {
        let forms = crate::frame::rows(self, "");
        let s = self.state();
        let input = Fields::from_iter([("items".to_string(), json!(ids)), ("as".to_string(), json!(how))]);
        let ctx = Context { level: s.level_of(conn), forms: &forms, by_person: true, ..Default::default() };
        let answer = match change::tidy(&s.board, &input, &ctx) {
            Ok((after, _)) => {
                let moved = after.items.iter().filter(|(id, i)| s.board.get(id).is_some_and(|o| o != *i));
                let places: Map<String, Value> = moved.map(|(id, i)| (id.clone(), Value::Object(s.board.items[id].difference(i).1))).collect();
                json!({ "t": "answer", "n": n, "places": places })
            }
            Err(e) => json!({ "t": "note", "text": e.join(" ") }),
        };
        self.tell(Some(conn), answer);
    }

    // Chat

    fn add_line(&self, s: &mut State, who: &Who, text: String, step: Option<u64>, choices: Vec<String>) {
        self.add_said(s, who, text, String::new(), step, choices);
    }
    fn add_said(&self, s: &mut State, who: &Who, text: String, shown: String, step: Option<u64>, choices: Vec<String>) {
        let n = s.fresh();
        let said = Said { at: store::now().1, who: who.name.clone(), agent: who.agent, text, shown };
        let line = Line { n, said, step, undone: false, choices, heard: who.agent };
        self.tell(None, json!({ "t": "line", "line": line_wire(&line) }));
        s.lines.push(line);
        if s.lines.len() > 2000 {
            s.lines.remove(0);
        }
        self.dirty.notify_one();
    }

    /// `shown` is what the person pointed at while writing, and `spot` where, if there was nothing.
    pub fn person_says(&self, conn: u64, text: &str, shown: &[String], spot: Option<(f64, f64)>) {
        let mut s = self.state();
        let Some(who) = s.pages.get(&conn).and_then(|p| p.who.clone()) else { return };
        let names: Vec<String> = shown.iter().filter(|i| s.board.get(i).is_some()).take(60).map(|i| crate::chalk::name_of(&s.board, i)).collect();
        let shown = match (names.is_empty(), spot) {
            (false, _) => names.join(", "),
            (true, Some((x, y))) => format!("an empty spot at {x:.0},{y:.0}"),
            _ => String::new(),
        };
        self.add_said(&mut s, &who, text.into(), shown, None, vec![]);
        drop(s);
        self.wake();
    }

    pub fn agent_says(&self, who: &Who, text: &str, choices: Vec<String>) {
        let mut s = self.state();
        self.add_line(&mut s, who, text.into(), None, choices);
    }

    // Agents

    /// Notes that an agent is here and what it is doing.
    pub fn agent(&self, who: &Who, mood: Mood, doing: &str) {
        let mut s = self.state();
        // An agent that comes back on a new connection still has its old picture of the board.
        let before = s.agents.values().filter(|a| a.who.name == who.name).max_by_key(|a| a.last).map(|a| a.seen);
        let seen = before.or(s.gone.get(&who.name).copied()).unwrap_or(s.seq);
        let a = s.agents.entry(who.key.clone()).or_insert_with(|| Agent {
            who: who.clone(),
            mood,
            doing: String::new(),
            at: None,
            forms: vec![],
            last: Instant::now(),
            seen,
            waits: 0,
        });
        a.last = Instant::now();
        (a.mood, a.doing) = (mood, doing.into());
        s.agents.retain(|_, a| a.last.elapsed() < Duration::from_secs(4 * 3600));
        self.tell(None, json!({ "t": "agents", "agents": agents_wire(&s) }));
    }

    pub fn agent_left(&self, key: &str) {
        let mut s = self.state();
        if let Some(a) = s.agents.remove(key) {
            s.gone.insert(a.who.name, a.seen);
            self.tell(None, json!({ "t": "agents", "agents": agents_wire(&s) }));
        }
    }

    /// Lets go of an agent that goes on at another page. Wakes it if it is listening here.
    pub fn agent_moves(&self, key: &str) -> Option<Who> {
        let mut s = self.state();
        let a = s.agents.remove(key)?;
        if a.mood == Mood::Listening {
            s.moved.insert(key.into());
        }
        s.gone.insert(a.who.name.clone(), a.seen);
        self.tell(None, json!({ "t": "agents", "agents": agents_wire(&s) }));
        drop(s);
        self.wake();
        Some(a.who)
    }
    pub fn agent_arrives(&self, who: &Who, to: &str) {
        self.agent(who, Mood::Working, &format!("Coming to {to}"));
    }
    fn around(s: &State) -> impl Iterator<Item = &Agent> {
        s.agents.values().filter(|a| !a.who.key.starts_with("visit:") && a.last.elapsed() < Duration::from_secs(3 * 3600))
    }
    pub fn has_agent(&self) -> bool {
        Self::around(&self.state()).next().is_some()
    }
    /// Whether somebody hears what is written now: an agent that listens, or one that is at work and hears it with its next
    /// answer.
    pub fn is_heard(&self) -> bool {
        Self::around(&self.state()).any(|a| a.mood == Mood::Listening || a.last.elapsed() < Duration::from_secs(60))
    }
    /// Lines that no agent has read, by their number.
    pub fn unread(&self) -> Vec<u64> {
        self.state().lines.iter().filter(|l| !l.heard).map(|l| l.n).collect()
    }
    pub fn waits_for_answer(&self) -> bool {
        !self.unread().is_empty()
    }
    /// They were read, but nobody could answer.
    pub fn give_back(&self, lines: &[u64]) {
        self.state().lines.iter_mut().filter(|l| lines.contains(&l.n)).for_each(|l| l.heard = false);
    }
    pub fn agent_names(&self) -> Vec<String> {
        Self::around(&self.state()).map(|a| a.who.name.clone()).collect()
    }
    /// The agent that would hear a call first: one that listens, or did something last.
    pub fn best_agent(&self) -> Option<(String, (bool, Instant))> {
        Self::around(&self.state()).map(|a| (a.who.key.clone(), (a.mood == Mood::Listening, a.last))).max_by_key(|a| a.1)
    }
    pub fn agents_for_others(&self) -> Vec<Value> {
        let s = self.state();
        let mut all: Vec<Value> = Self::around(&s)
            .map(|a| json!({ "key": a.who.key, "name": a.who.name, "listening": a.mood == Mood::Listening, "page": self.id, "title": s.title }))
            .collect();
        all.sort_by_key(|a| a["key"].to_string());
        all
    }
    pub fn tell_one(&self, conn: u64, message: &Value) {
        self.tell(Some(conn), message.clone());
    }
    pub fn tell_all(&self, message: &Value) {
        self.tell(None, message.clone());
    }
    /// The file is named after this title.
    pub fn is_named(&self, title: &str) {
        self.state().named = Some(title.into());
    }
    pub fn named_after(&self) -> Option<String> {
        self.state().named.clone()
    }

    /// What people wrote and changed that this agent has not been told yet. Marks it as told.
    pub fn news(&self, key: &str) -> (Vec<String>, Vec<String>) {
        let mut s = self.state();
        let seen = s.agents.get(key).map_or(s.seq, |a| a.seen);
        let changes = crate::words::changes(&s, seen, Some(key));
        let lines = self.unheard(&mut s);
        let seq = s.seq;
        if let Some(a) = s.agents.get_mut(key) {
            a.seen = seq;
        }
        (lines, changes)
    }

    fn unheard(&self, s: &mut State) -> Vec<String> {
        let mut out = vec![];
        let mut told = vec![];
        for l in s.lines.iter_mut().filter(|l| !l.heard) {
            l.heard = true;
            told.push(l.n);
            out.push(l.said.words());
        }
        if !told.is_empty() {
            self.tell(None, json!({ "t": "heard", "lines": told }));
        }
        out
    }

    /// Waits until a person writes or changes something this agent has not been told, or time is up.
    pub async fn wait(&self, who: &Who, limit: Duration) -> Heard {
        self.agent(who, Mood::Listening, "");
        let mut pulse = self.pulse.subscribe();
        let start = Instant::now();
        let mine = {
            let mut s = self.state();
            let a = s.agents.get_mut(&who.key).expect("the agent was just noted");
            a.waits += 1;
            a.waits
        };
        // Somebody who wrote after an older wait must wake that one, so it can step back.
        self.wake();
        let mut first_change: Option<Instant> = None;
        loop {
            pulse.borrow_and_update();
            let pause = {
                let mut s = self.state();
                if self.is_retired() {
                    return Heard::Gone;
                }
                if s.moved.remove(&who.key) {
                    return Heard::Moved;
                }
                let Some(a) = s.agents.get(&who.key) else { return Heard::Replaced };
                if a.waits != mine {
                    return Heard::Replaced;
                }
                let seen = a.seen;
                let lines = self.unheard(&mut s);
                let changes = crate::words::changes(&s, seen, None);
                let still = s.last_person_change.map_or(QUIET, |t| t.elapsed());
                let busy = first_change.is_some_and(|t| t.elapsed() > BUSY);
                let settled = s.held().is_empty() && (still >= QUIET || busy);
                if !lines.is_empty() || (!changes.is_empty() && settled) {
                    let seq = s.seq;
                    if let Some(a) = s.agents.get_mut(&who.key) {
                        a.seen = seq;
                    }
                    return Heard::Something { lines, changes, selected: s.selection() };
                }
                if changes.is_empty() {
                    first_change = None;
                    Duration::from_secs(10)
                } else {
                    first_change.get_or_insert_with(Instant::now);
                    QUIET.saturating_sub(still).max(Duration::from_millis(60))
                }
            };
            let left = limit.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Heard::Nothing;
            }
            tokio::select! {
                _ = pulse.changed() => {}
                _ = tokio::time::sleep(pause.min(left)) => {}
            }
        }
    }

    /// Stops a wait that its caller gave up on.
    pub fn stop_waiting(&self, who: &Who) {
        self.agent(who, Mood::Idle, "");
    }
}

fn summary(r: &Report) -> String {
    let mut parts = vec![];
    for (n, word) in [(r.added.len(), "Added"), (r.edited.len(), "changed"), (r.removed.len(), "removed")] {
        if n > 0 {
            parts.push(format!("{word} {n}"));
        }
    }
    let text = parts.join(", ");
    text.chars().take(1).flat_map(char::to_uppercase).chain(text.chars().skip(1)).collect::<String>()
        + if r.added.len() + r.edited.len() + r.removed.len() == 1 { " item" } else { " items" }
}

fn line_wire(l: &Line) -> Value {
    json!({
        "n": l.n, "at": l.said.at, "who": l.said.who, "agent": l.said.agent, "text": l.said.text, "shown": l.said.shown,
        "step": l.step, "undone": l.undone, "choices": l.choices, "heard": l.heard,
    })
}

fn agents_wire(s: &State) -> Value {
    let mut all: Vec<&Agent> = s.agents.values().collect();
    all.sort_by(|a, b| a.last.cmp(&b.last).reverse());
    json!(
        all.iter()
            .map(|a| json!({
                "key": a.who.key, "name": a.who.name, "doing": a.doing, "ago": a.last.elapsed().as_secs(),
                "mood": match a.mood { Mood::Idle => "idle", Mood::Working => "working", Mood::Listening => "listening" },
                "at": a.at.map(|p| json!([p.0, p.1])),
            }))
            .collect::<Vec<_>>()
    )
}
