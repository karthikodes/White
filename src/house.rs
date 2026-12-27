//! All projects and pages of one person. A project is a folder, a page is one board file in it, and most projects
//! have just one. Knows where every page is, who is looking at what, and on which page each agent works.

use crate::door::Tickets;
use crate::frame::FORMS;
use crate::home::{self, Home, free_name, is_same, safe_name};
use crate::hub::{Hub, Who};
use crate::model::{Board, Fields, Kind, Rect, Style};
use crate::store::{self, Keeper, Saved, now, short_hash};
use crate::styles::STYLES;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;

const KNOWN: &str = "known.json";
const END: &str = ".board.json";
/// In a repository, pages live here if somebody wants them there.
pub const INSIDE: &str = ".white";
/// What a page is called before anybody names it.
const UNNAMED: &str = "New board";
/// The program ends when nobody has used it for so long.
fn idle() -> Duration {
    // Shorter for the test that waits for it.
    seconds("IDLE", 30 * 60)
}
/// A board that nobody has open is let go of after this.
fn rest() -> Duration {
    seconds("REST", 10 * 60)
}
/// The tests cannot wait that long.
fn seconds(what: &str, usual: u64) -> Duration {
    let short = std::env::var(format!("{}_{what}", crate::name::NAME.to_uppercase())).ok().and_then(|s| s.parse().ok());
    Duration::from_secs(short.unwrap_or(usual))
}

/// The person's own frameworks and styles have folders among the boards, and no project takes their names.
fn is_no_project(folder: &Path) -> bool {
    folder.file_name().is_some_and(|n| [FORMS, STYLES].iter().any(|f| n.eq_ignore_ascii_case(f)))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    /// The folder with the pages.
    pub path: PathBuf,
    /// Only this file, opened on its own. Whatever else lies in the folder is not shown.
    pub only: Option<String>,
    /// Files that belong here although they do not end like pages do, from before there were pages.
    also: Vec<String>,
    /// The folder with the work this is about, if the pages are not kept in it.
    of: Option<PathBuf>,
    used: u64,
    /// The page looked at last.
    page: Option<String>,
    /// The pages in the order somebody put them in. Those that are not named come after them, by name.
    order: Vec<String>,
}
impl Project {
    fn new(path: PathBuf) -> Project {
        Project { path, only: None, also: vec![], of: None, used: 0, page: None, order: vec![] }
    }
    pub fn id(&self) -> String {
        short_hash(format!("{}/{}", self.path.display(), self.only.as_deref().unwrap_or("")).as_bytes())
    }
    pub fn name(&self) -> String {
        if let Some(f) = &self.only {
            return crate::hub::title_from(Path::new(f));
        }
        let folder = if self.path.file_name().is_some_and(|n| n == INSIDE) { self.path.parent().unwrap_or(&self.path) } else { &self.path };
        folder.file_name().and_then(|n| n.to_str()).unwrap_or("Boards").into()
    }
    fn same_place(&self, other: &Project) -> bool {
        self.path == other.path && self.only == other.only
    }
    fn holds(&self, file: &Path) -> bool {
        file.parent() == Some(&self.path) && self.only.as_ref().is_none_or(|o| file.file_name().is_some_and(|n| n == o.as_str()))
    }
    /// Its page files. Links that lead out of the folder are left alone: a repository from somebody else could
    /// have them point anywhere.
    fn files(&self) -> Vec<PathBuf> {
        if let Some(f) = &self.only {
            return Some(self.path.join(f)).filter(|p| crate::swap::is_there(p)).into_iter().collect();
        }
        let Ok(real) = home::true_name(&self.path) else { return vec![] };
        let names = std::fs::read_dir(&self.path).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok());
        // One that has only stepped aside is there, too.
        let names: std::collections::BTreeSet<String> = names.map(|n| crate::swap::stepped_aside(&n).map_or(n.clone(), str::to_string)).collect();
        let mut all: Vec<PathBuf> = names
            .into_iter()
            .filter(|n| n.ends_with(END) && !n.starts_with('.') || self.also.contains(n))
            .map(|n| self.path.join(n))
            .filter(|p| crate::swap::is_there(p) && home::true_name(p).is_ok_and(|c| c.parent() == Some(&real)))
            .collect();
        all.sort();
        all
    }
}

/// Where an agent was started, and what it was told to work on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    pub folder: Option<PathBuf>,
    pub project: Option<String>,
    pub file: Option<PathBuf>,
}

/// What the list shows of a page.
#[derive(Clone, Default)]
struct Card {
    id: String,
    title: String,
    items: usize,
    open: usize,
    changed: u64,
    file: PathBuf,
    /// Everything written on it: item, words, what it means.
    words: Vec<(String, String, String)>,
    mini: String,
    trouble: Option<String>,
}

#[derive(Default)]
struct Inner {
    hubs: HashMap<String, Arc<Hub>>,
    /// Every page that was ever seen, and its file.
    files: BTreeMap<String, PathBuf>,
    projects: Vec<Project>,
    /// The page the person looked at last.
    last: Option<String>,
    /// Which page each agent works on.
    bound: HashMap<String, String>,
    tickets: Tickets,
    cards: HashMap<PathBuf, (crate::swap::Stamp, Card)>,
    elsewhere: Value,
    /// Boards that nobody has open, since when, and how far they were changed then.
    alone: HashMap<String, (Instant, u64)>,
}

pub struct House {
    pub home: Home,
    /// What the welcome has asked.
    pub setup: crate::setup::Setup,
    pub key: String,
    inner: Mutex<Inner>,
    pub stop: Notify,
    /// A newer program waits to take over.
    pub for_newer: AtomicBool,
    busy: AtomicUsize,
    used: Mutex<Instant>,
    /// Agents that White itself calls to a board.
    pub asks: crate::ask::Asks,
    port: AtomicU16,
}

/// Counts as use for as long as it lives.
pub struct Busy(Arc<House>);
impl Drop for Busy {
    fn drop(&mut self) {
        self.0.busy.fetch_sub(1, Ordering::Relaxed);
        self.0.touch();
    }
}

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
/// True if a file or folder of this name was called after this title: the same, or with a number behind it.
fn stands_for(name: &str, title: &str) -> bool {
    let safe = safe_name(title);
    name == safe || name.strip_prefix(&safe).and_then(|r| r.strip_prefix(' ')).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
}

impl House {
    pub fn new(home: Home, key: String) -> Arc<House> {
        let known = home.read(KNOWN);
        let word = |v: &Value| v.as_str().map(str::to_string);
        let projects = known["projects"].as_array().into_iter().flatten().filter_map(|p| {
            Some(Project {
                path: home::real(Path::new(&word(&p["path"])?)),
                only: word(&p["only"]),
                also: p["also"].as_array().into_iter().flatten().filter_map(word).collect(),
                of: word(&p["of"]).map(PathBuf::from),
                used: p["used"].as_u64().unwrap_or(0),
                page: word(&p["page"]),
                order: p["order"].as_array().into_iter().flatten().filter_map(word).collect(),
            })
        });
        let files = known["pages"].as_object().into_iter().flatten().filter(|(id, _)| store::is_page_id(id));
        let inner = Inner {
            projects: projects.collect(),
            files: files.filter_map(|(id, p)| Some((id.clone(), home::real(Path::new(&word(p)?))))).collect(),
            last: word(&known["last"]),
            ..Default::default()
        };
        Arc::new(House {
            setup: crate::setup::Setup::begin(&home),
            home,
            key,
            inner: Mutex::new(inner),
            stop: Notify::new(),
            for_newer: AtomicBool::new(false),
            busy: AtomicUsize::new(0),
            used: Mutex::new(Instant::now()),
            asks: Default::default(),
            port: AtomicU16::new(0),
        })
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn ticket(&self) -> String {
        self.inner().tickets.give()
    }
    pub fn take_ticket(&self, ticket: &str) -> bool {
        self.inner().tickets.take(ticket)
    }
    pub fn touch(&self) {
        *self.used.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }
    pub fn busy(self: &Arc<Self>) -> Busy {
        self.busy.fetch_add(1, Ordering::Relaxed);
        Busy(self.clone())
    }

    fn remember(&self, inner: &mut Inner) {
        inner.projects.sort_by_key(|p| std::cmp::Reverse(p.used));
        inner.projects.truncate(200);
        let projects: Vec<Value> = inner
            .projects
            .iter()
            .map(|p| json!({ "path": p.path.display().to_string(), "only": p.only, "also": p.also, "of": p.of.as_ref().map(|o| o.display().to_string()), "used": p.used, "page": p.page, "order": p.order }))
            .collect();
        let pages: serde_json::Map<String, Value> = inner.files.iter().map(|(id, p)| (id.clone(), json!(p.display().to_string()))).collect();
        if let Err(e) = self.home.write(KNOWN, &json!({ "last": inner.last, "projects": projects, "pages": pages })) {
            home::log(format_args!("Could not remember which boards there are: {e}"));
        }
    }

    // Pages

    /// The id for a file: its own, unless another file that is there has it too. That is a copy, and gets one of its own.
    fn identify(inner: &Inner, path: &Path, own: &str) -> String {
        let taken = |id: &str| inner.files.get(id).is_some_and(|p| p != path && p.is_file());
        if !own.is_empty() && !taken(own) {
            return own.into();
        }
        if let Some((id, _)) = inner.files.iter().find(|(id, p)| *p == path && *id != own) {
            return id.clone();
        }
        // Each new board begins at the same place and moves away with its name, which keeps the id it got there.
        let used = |id: &String| inner.files.get(id).is_some_and(|p| p != path) || inner.hubs.get(id).is_some_and(|h| h.file() != path);
        (0..).map(|k| short_hash(format!("{}{}", path.display(), if k == 0 { String::new() } else { format!(" {k}") }).as_bytes())).find(|id| !used(id)).unwrap()
    }

    /// Opens a page file, also one that does not exist yet. That one is written with its first change.
    pub fn open_file(self: &Arc<Self>, path: &Path) -> Result<Arc<Hub>, String> {
        let mut inner = self.inner();
        self.open_in(&mut inner, path, None)
    }
    fn open_in(self: &Arc<Self>, inner: &mut Inner, path: &Path, title: Option<&str>) -> Result<Arc<Hub>, String> {
        let path = &home::real(path);
        if let Some(h) = inner.hubs.values().find(|h| h.file() == *path && !h.is_retired()) {
            return Ok(h.clone());
        }
        let (mut keeper, mut saved) = Keeper::open(path)?;
        let id = Self::identify(inner, path, &saved.id);
        if let Some(h) = inner.hubs.get(&id).filter(|h| !h.is_retired()) {
            // The same page under another name: somebody moved the file.
            h.relocate(|_| Ok(path.to_path_buf())).map_err(|e| e.to_string())?;
            inner.files.insert(id, path.into());
            return Ok(h.clone());
        }
        if let Some(t) = title {
            saved.title = t.into();
        }
        // A board that begins now is a compact one. Those that are there stay as they are.
        if keeper.known.as_deref().is_none_or(|t| t.trim().is_empty()) {
            saved.board.snug = true;
        }
        keeper.aside = Some(self.home.page(&id));
        keeper.boards = Some(self.home.boards.clone());
        let hub = Hub::new(keeper, saved, &id);
        let _ = hub.shared.set(self.setup.shared.clone());
        hub.read_history();
        hub.recover();
        hub.take_what_was_left();
        let title = hub.state().title.clone();
        if stands_for(&store::stem(path), &title) {
            hub.is_named(&title);
        }
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::spawn(hub.clone().keep_saving());
        }
        inner.files.insert(id.clone(), path.into());
        inner.hubs.insert(id, hub.clone());
        if !inner.projects.iter().any(|p| p.holds(path)) {
            let mut p = Project::new(path.parent().unwrap_or(Path::new("/")).into());
            // A file on its own stays on its own. In our own folder, or one meant for boards, it has neighbours.
            if !(p.path.starts_with(&self.home.boards) || p.path.file_name().is_some_and(|n| n == INSIDE)) {
                p.only = path.file_name().and_then(|n| n.to_str()).map(str::to_string);
            }
            inner.projects.push(p);
        }
        if let Some(of) = inner.projects.iter().find(|p| p.holds(path)).and_then(|p| p.of.clone()) {
            let _ = hub.about.set(of);
        }
        // An agent finds its page again even after a crash.
        self.remember(inner);
        Ok(hub)
    }

    pub fn page(self: &Arc<Self>, id: &str) -> Result<Arc<Hub>, String> {
        let mut inner = self.inner();
        if let Some(h) = inner.hubs.get(id).filter(|h| !h.is_retired()) {
            return Ok(h.clone());
        }
        let gone = || "This page is not there any more. It may be in the trash.".to_string();
        let path = inner.files.get(id).cloned().ok_or_else(gone)?;
        if !crate::swap::is_there(&path) {
            // Moved by git or by hand: the id is still in the file.
            let folders: Vec<Project> = inner.projects.iter().filter(|p| p.only.is_none()).cloned().collect();
            let moved = folders.iter().flat_map(Project::files).find(|f| std::fs::read_to_string(f).is_ok_and(|t| store::read(&t).is_ok_and(|s| s.id == id)));
            return self.open_in(&mut inner, &moved.ok_or_else(gone)?, None);
        }
        self.open_in(&mut inner, &path, None)
    }

    /// The page to show when nobody asks for one: the last one, or a new board.
    pub fn last(self: &Arc<Self>) -> Result<Arc<Hub>, String> {
        let last = self.inner().last.clone();
        if let Some(h) = last.and_then(|id| self.page(&id).ok()) {
            return Ok(h);
        }
        let mut recent: Vec<Project> = self.projects(&self.inner());
        recent.sort_by_key(|p| std::cmp::Reverse(p.used));
        match recent.iter().find_map(|p| self.page_of(p)) {
            Some(h) => Ok(h),
            None => self.new_board(),
        }
    }
    /// The page of a project that was looked at last, or changed last.
    fn page_of(self: &Arc<Self>, p: &Project) -> Option<Arc<Hub>> {
        let last = p.page.as_ref().filter(|id| self.inner().files.get(*id).is_some_and(|f| p.holds(f)));
        last.and_then(|id| self.page(id).ok()).or_else(|| {
            let mut files = p.files();
            files.sort_by_key(|f| std::cmp::Reverse(store::stamp(f)));
            // One that is open and has nothing on it yet has no file.
            let open = || self.inner().hubs.values().find(|h| !h.is_retired() && p.holds(&h.file())).cloned();
            files.iter().find_map(|f| self.open_file(f).ok()).or_else(open)
        })
    }

    /// A project of its own with one empty page. Nothing is written before somebody draws.
    pub fn new_board(self: &Arc<Self>) -> Result<Arc<Hub>, String> {
        let mut inner = self.inner();
        // One that nobody has used yet is as good as a new one.
        let unused = inner.hubs.values().find(|h| !h.is_retired() && h.file().starts_with(&self.home.boards) && !h.file().exists() && h.state().board.items.is_empty() && h.state().title == UNNAMED);
        if let Some(h) = unused {
            return Ok(h.clone());
        }
        let taken = |f: &PathBuf| home::is_taken(f) || inner.hubs.values().any(|h| h.file().parent() == Some(f));
        let folder = (1..).map(|k| self.home.boards.join(if k == 1 { UNNAMED.to_string() } else { format!("{UNNAMED} {k}") })).find(|f| !taken(f)).unwrap();
        self.open_in(&mut inner, &folder.join(format!("{UNNAMED}{END}")), Some(UNNAMED))
    }

    /// Another page in the project of `beside`.
    pub fn new_page(self: &Arc<Self>, project: &Project, title: &str) -> Result<Arc<Hub>, String> {
        let title = crate::change::short(title.trim(), 80);
        let title = if title.is_empty() { "New page".to_string() } else { title };
        let mut inner = self.inner();
        // A file on its own that gets a neighbour is a project from now on.
        if let Some(p) = inner.projects.iter_mut().find(|p| p.same_place(project)) {
            p.also.extend(p.only.take().filter(|f| !f.ends_with(END)));
        }
        let first = project.path.join(format!("{}{END}", safe_name(&title)));
        let open: Vec<PathBuf> = inner.hubs.values().map(|h| h.file()).collect();
        let file = (1..).map(|k| if k == 1 { first.clone() } else { project.path.join(format!("{} {k}{END}", safe_name(&title))) });
        let file = file.map(|f| free_name(&f)).find(|f| !open.contains(f)).unwrap();
        self.open_in(&mut inner, &file, Some(&title))
    }

    /// Known projects, and folders that somebody put among our boards.
    fn projects(&self, inner: &Inner) -> Vec<Project> {
        let mut all = inner.projects.clone();
        for e in std::fs::read_dir(&self.home.boards).into_iter().flatten().flatten() {
            let p = Project::new(e.path());
            if e.path().is_dir() && !all.iter().any(|a| a.path == p.path) && !p.files().is_empty() {
                let used = p.files().iter().filter_map(|f| Some(store::stamp(f)?.0.duration_since(UNIX_EPOCH).ok()?.as_secs())).max().unwrap_or(0);
                all.push(Project { used, ..p });
            }
        }
        all.sort_by_key(|p| std::cmp::Reverse(p.used));
        all
    }
    pub fn project_of(&self, hub: &Hub) -> Project {
        let file = hub.file();
        self.inner().projects.iter().find(|p| p.holds(&file)).cloned().unwrap_or_else(|| Project::new(file.parent().unwrap_or(Path::new("/")).into()))
    }

    /// The person looks at this page now.
    pub fn looks_at(&self, hub: &Hub) {
        self.touch();
        let mut inner = self.inner();
        let (file, at) = (hub.file(), now().0);
        let changed = inner.last.as_deref() != Some(&hub.id);
        inner.last = Some(hub.id.clone());
        let Some(p) = inner.projects.iter_mut().find(|p| p.holds(&file)) else { return };
        if changed || at > p.used + 60 {
            (p.used, p.page) = (at, Some(hub.id.clone()));
            self.remember(&mut inner);
        }
    }

    /// What `white <something>` means.
    pub fn open(self: &Arc<Self>, path: Option<&Path>, here: bool) -> Result<Arc<Hub>, String> {
        let Some(path) = path else { return self.last() };
        let path = &home::real(path);
        if !path.is_dir() {
            return self.open_file(path);
        }
        let inside = path.join(INSIDE);
        if here && !inside.is_dir() {
            std::fs::create_dir(&inside).map_err(|e| format!("Cannot make {}: {e}", inside.display()))?;
        }
        let own = Project::new(path.into());
        let project = if here || self.keeps_boards(&inside) {
            Project::new(inside)
        } else if path.starts_with(&self.home.boards) || path.file_name().is_some_and(|n| n == INSIDE) || !own.files().is_empty() {
            own
        } else {
            // Its boards are kept with all others, and it is remembered whose they are.
            let inner = self.inner();
            inner.projects.iter().find(|p| p.of.as_deref() == Some(path)).cloned().unwrap_or_else(|| {
                let name = safe_name(&own.name());
                let taken = |f: &PathBuf| home::is_taken(f) || is_no_project(f) || inner.projects.iter().any(|p| p.path == *f);
                let folder = (1..).map(|k| self.home.boards.join(if k == 1 { name.clone() } else { format!("{name} {k}") })).find(|f| !taken(f)).unwrap();
                Project { of: Some(path.into()), ..Project::new(folder) }
            })
        };
        self.first_page(project)
    }
    /// Whether the boards about a folder are kept in its `.white`. If there is nothing in it but shared frameworks and styles,
    /// nobody has decided that yet, and a private board would end up in everybody's repository.
    fn keeps_boards(&self, inside: &Path) -> bool {
        let p = Project::new(inside.into());
        inside.is_dir() && (![FORMS, STYLES].iter().any(|f| inside.join(f).is_dir()) || !p.files().is_empty() || self.inner().projects.iter().any(|o| o.path == p.path))
    }
    fn first_page(self: &Arc<Self>, project: Project) -> Result<Arc<Hub>, String> {
        let project = {
            let mut inner = self.inner();
            match inner.projects.iter().find(|p| p.same_place(&project)) {
                Some(p) => p.clone(),
                None => {
                    inner.projects.push(project.clone());
                    project
                }
            }
        };
        self.page_of(&project).map_or_else(|| self.new_page(&project, &project.name()), Ok)
    }

    // Agents

    /// The page an agent works on. It stays the same until the agent names another one or the person brings it.
    pub fn page_for(self: &Arc<Self>, who: &Who, start: &Start, args: &Fields, before: Option<&str>) -> Result<Arc<Hub>, String> {
        let word = |k: &str| args.get(k).and_then(Value::as_str).map(str::trim).filter(|w| !w.is_empty());
        let bound = self.inner().bound.get(&who.key).cloned().or(before.map(str::to_string));
        let hub = if let Some(name) = word("page") {
            let near = match bound.as_ref().and_then(|id| self.page(id).ok()) {
                Some(h) => h,
                None => self.start_page(start)?,
            };
            let project = self.project_of(&near);
            let new = args.get("new").is_some_and(|v| v == &json!(true) || v == &json!("true"));
            // Who wants a new page, or named the project, never means a page of another project.
            let only_here = new || start.project.is_some() || start.file.is_some();
            match self.named(&project, name, only_here) {
                // Called from one board, it stays among the pages of that project.
                Ok(h) if crate::ask::is_called(&who.key) && !self.project_of(&h).same_place(&project) => {
                    return Err(format!("\"{name}\" is in another project. You were called to this one."));
                }
                Ok(h) => h,
                Err(_) if new => self.new_page(&project, name)?,
                // In the terminal it is an option.
                Err(e) => return Err(if who.key.starts_with("visit:") { e.replace("add new: true.", "add --new.") } else { e }),
            }
        } else if let Some(id) = bound {
            self.page(&id).map_err(|_| "The page you were on is in the trash now. Name another one with `page`, or leave it out to go where the person is.".to_string()).inspect_err(|_| {
                self.inner().bound.remove(&who.key);
            })?
        } else {
            self.start_page(start)?
        };
        let old = self.inner().bound.insert(who.key.clone(), hub.id.clone());
        if let Some(old) = old.filter(|o| *o != hub.id) {
            self.leaves(&who.key, &old);
        }
        Ok(hub)
    }
    fn leaves(&self, key: &str, page: &str) {
        let hub = self.inner().hubs.get(page).cloned();
        if let Some(h) = hub {
            h.agent_left(key);
        }
    }

    fn start_page(self: &Arc<Self>, start: &Start) -> Result<Arc<Hub>, String> {
        if let Some(f) = &start.file {
            return self.open(Some(f), false);
        }
        if let Some(name) = &start.project {
            let path = Path::new(name);
            if path.is_dir() {
                return self.open(Some(path), false);
            }
            let all = self.projects(&self.inner());
            let found = all.iter().find(|p| norm(&p.name()) == norm(name)).cloned();
            return self.first_page(found.ok_or_else(|| format!("There is no project \"{name}\". There are: {}.", all.iter().take(12).map(|p| format!("\"{}\"", p.name())).collect::<Vec<_>>().join(", ")))?);
        }
        let folder = start.folder.as_deref().map(home::real);
        for folder in folder.iter().flat_map(|f| f.ancestors()) {
            let inside = folder.join(INSIDE);
            if self.keeps_boards(&inside) {
                return self.first_page(Project::new(inside));
            }
            let kept = self.inner().projects.iter().find(|p| p.of.as_deref() == Some(folder)).cloned();
            if let Some(p) = kept {
                return self.first_page(p);
            }
        }
        self.last()
    }

    /// A page by its title or id: in this project first, and then, if that is allowed, in all others if only one has it.
    fn named(self: &Arc<Self>, project: &Project, name: &str, only_here: bool) -> Result<Arc<Hub>, String> {
        let low = norm(name.trim_end_matches(END));
        let mut inner = self.inner();
        let (mut titles, mut others) = (vec![], vec![]);
        let hub_open: Vec<(Project, Card)> = {
            let all = self.projects(&inner);
            all.into_iter().flat_map(|p| self.cards(&mut inner, &p).into_iter().map(move |c| (p.clone(), c)).collect::<Vec<_>>()).collect()
        };
        for (p, c) in hub_open {
            let fits = norm(&c.title) == low || c.id == name;
            if p.same_place(project) {
                if fits {
                    drop(inner);
                    return self.page(&c.id);
                }
                titles.push(c.title);
            } else if fits {
                others.push((c.id, p.name()));
            }
        }
        drop(inner);
        if let ([(one, _)], false) = (others.as_slice(), only_here) {
            return self.page(one);
        }
        let place = if only_here { format!(" in project {}", project.name()) } else { String::new() };
        let there: Vec<&str> = others.iter().map(|o| o.1.as_str()).collect();
        let there = match there.as_slice() {
            [] => String::new(),
            [one] => format!(" Project {one} has a page with this name."),
            many => format!(" Projects {} have a page with this name.", many.join(", ")),
        };
        let titles: Vec<String> = titles.iter().map(|t| format!("\"{t}\"")).collect();
        Err(format!("There is no page \"{name}\"{place}. Pages here: {}.{there} To make it here, add new: true.", titles.join(", ")))
    }

    /// The person brings an agent to a page. It hears that with its next answer, or at once if it is listening.
    pub fn bring(self: &Arc<Self>, key: &str, page: &str) -> Result<(), String> {
        let hub = self.page(page)?;
        let old = self.inner().bound.insert(key.into(), hub.id.clone());
        let Some(old) = old.filter(|o| *o != hub.id) else { return Ok(()) };
        let from = self.inner().hubs.get(&old).cloned();
        if let Some(from) = from {
            if let Some(who) = from.agent_moves(key) {
                hub.agent_arrives(&who, &format!("\"{}\"", hub.state().title));
            }
        }
        self.tell_elsewhere();
        Ok(())
    }
    /// Somebody writes to the agent on a page where there is none: the one that works elsewhere comes over.
    pub fn call_over(self: &Arc<Self>, hub: &Hub) {
        if hub.has_agent() {
            return;
        }
        let hubs: Vec<Arc<Hub>> = self.inner().hubs.values().filter(|h| h.id != hub.id && !h.is_retired()).cloned().collect();
        // One that White called works on what it was called for. And if it can call one, only somebody who listens comes over.
        let chosen = crate::ask::is_chosen(self);
        let near = hubs.iter().filter_map(|h| h.best_agent()).filter(|a| !crate::ask::is_called(&a.0) && (a.1.0 || !chosen)).max_by_key(|a| a.1);
        if let Some((key, _)) = near {
            let _ = self.bring(&key, &hub.id);
        }
    }
    /// An agent belongs to a page before it has said a word.
    pub fn binds(&self, key: &str, page: &str) {
        self.inner().bound.insert(key.into(), page.into());
    }
    /// The folder with the work that a board is about, if it is about one.
    pub fn about(&self, hub: &Hub) -> Option<PathBuf> {
        let file = hub.file();
        let own = file.parent().filter(|p| p.file_name().is_some_and(|n| n == INSIDE)).and_then(Path::parent);
        hub.about.get().cloned().or(own.map(Path::to_path_buf))
    }
    pub fn listens_on(&self, port: u16) {
        self.port.store(port, Ordering::Relaxed);
    }
    pub fn port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }
    pub fn agent_gone(&self, key: &str) {
        let page = self.inner().bound.remove(key);
        if let Some(p) = page {
            self.leaves(key, &p);
        }
    }

    /// Tells every page which agents work on other pages.
    pub fn tell_elsewhere(&self) {
        let hubs: Vec<Arc<Hub>> = self.inner().hubs.values().filter(|h| !h.is_retired()).cloned().collect();
        let all: Vec<Value> = hubs.iter().flat_map(|h| h.agents_for_others()).collect();
        let v = json!(all);
        let changed = {
            let mut inner = self.inner();
            std::mem::replace(&mut inner.elsewhere, v.clone()) != v
        };
        if changed {
            hubs.iter().for_each(|h| h.tell_all(&json!({ "t": "elsewhere", "agents": v })));
        }
    }
    pub fn elsewhere(&self) -> Value {
        let v = self.inner().elsewhere.clone();
        if v.is_null() { json!([]) } else { v }
    }

    // The list

    fn cards(&self, inner: &mut Inner, p: &Project) -> Vec<Card> {
        let mut files = p.files();
        for h in inner.hubs.values().filter(|h| !h.is_retired()) {
            // New ones that nobody has drawn on yet are only shown while somebody looks at them.
            if p.holds(&h.file()) && !files.contains(&h.file()) && (h.tabs() > 0 || h.has_agent()) {
                files.push(h.file());
            }
        }
        let mut all: Vec<Card> = files
            .iter()
            .map(|f| {
                let changed = store::stamp(f).and_then(|s| s.0.duration_since(UNIX_EPOCH).ok()).map_or(now().0, |d| d.as_secs());
                if let Some(h) = inner.hubs.values().find(|h| h.file() == *f && !h.is_retired()) {
                    let s = h.state();
                    return Card { changed, file: f.clone(), ..card(&h.id, &s.title, &s.board, &store::files_of(f)) };
                }
                let stamp = store::stamp(f);
                if let Some((_, c)) = inner.cards.get(f).filter(|(s, _)| *s == stamp) {
                    return c.clone();
                }
                let text = std::fs::read_to_string(f).unwrap_or_default();
                let c = match store::read(&text) {
                    Ok(Saved { id, title, board, .. }) => {
                        let id = Self::identify(inner, f, &id);
                        inner.files.insert(id.clone(), f.clone());
                        let title = if title.is_empty() { crate::hub::title_from(f) } else { title };
                        Card { changed, file: f.clone(), ..card(&id, &title, &board, &store::files_of(f)) }
                    }
                    Err(e) => Card { title: crate::hub::title_from(f), trouble: Some(store::why(&text, &e)), changed, ..Default::default() },
                };
                inner.cards.insert(f.clone(), (stamp, c.clone()));
                c
            })
            .collect();
        // By name, so every page keeps its place in the list while one goes back and forth.
        all.sort_by_key(|c| (p.order.iter().position(|o| *o == c.id).unwrap_or(usize::MAX), c.title.to_lowercase()));
        all
    }

    /// Everything the page list shows. With `find`, also where these words stand.
    pub fn list(&self, here: &Hub, find: &str) -> Value {
        let mut inner = self.inner();
        let mine = here.file();
        let all = self.projects(&inner);
        let working: HashMap<String, Vec<String>> = inner.hubs.values().map(|h| (h.id.clone(), h.agent_names())).filter(|(_, n)| !n.is_empty()).collect();
        let words: Vec<String> = norm(find).split(' ').filter(|w| !w.is_empty()).map(str::to_string).collect();
        let mut found = vec![];
        let mut projects = vec![];
        for p in all {
            let is_here = p.holds(&mine);
            let cards = self.cards(&mut inner, &p);
            if cards.is_empty() {
                continue;
            }
            for c in cards.iter().filter(|_| !words.is_empty()) {
                for (item, text, what) in &c.words {
                    let low = text.to_lowercase();
                    if found.len() < 40 && words.iter().all(|w| low.contains(w)) {
                        found.push(json!({ "page": c.id, "title": c.title, "item": item, "text": near(text, &words), "what": what }));
                    }
                }
            }
            let pages: Vec<Value> = cards
                .iter()
                .map(|c| {
                    json!({
                        "id": c.id, "title": c.title, "items": c.items, "open": c.open, "changed": c.changed, "mini": c.mini,
                        // The board, and the files that belong to it.
                        "size": std::fs::metadata(&c.file).map_or(0, |m| m.len()) + home::size(&store::files_of(&c.file)),
                        "trouble": c.trouble, "agents": working.get(&c.id).cloned().unwrap_or_default(),
                    })
                })
                .collect();
            projects.push(json!({ "id": p.id(), "name": p.name(), "folder": p.path.display().to_string(), "here": is_here, "alone": p.only.is_some(), "used": p.used, "pages": pages }));
        }
        let trash = home::trash(&self.home);
        json!({ "page": here.id, "projects": projects, "found": found, "trash": trash.len(), "trashSize": trash.iter().filter_map(|t| t["size"].as_u64()).sum::<u64>(), "now": now().0 })
    }
    /// The pages beside this one and itself, by name.
    pub fn pages_of(&self, hub: &Hub) -> Vec<String> {
        let project = self.project_of(hub);
        self.cards(&mut self.inner(), &project).into_iter().filter(|c| c.trouble.is_none()).map(|c| c.id).collect()
    }
    pub fn project(&self, id: &str) -> Option<Project> {
        self.projects(&self.inner()).into_iter().find(|p| p.id() == id)
    }

    /// Puts a page before another one (`None`: at the end), and into another project if that is not its own. `None` for the
    /// project makes it a board of its own. Its files go along, its id and its earlier versions stay.
    pub fn move_page(self: &Arc<Self>, id: &str, to: Option<&str>, before: Option<&str>) -> Result<(), String> {
        let hub = self.page(id)?;
        let from = self.project_of(&hub);
        let to = match to {
            Some(t) => Some(self.project(t).ok_or("This project is not there any more.")?),
            None => None,
        };
        if to.as_ref().is_none_or(|t| !t.same_place(&from)) {
            // Somebody opened this very file where it lies. It is theirs, and not ours to carry away.
            if from.only.is_some() {
                return Err("This file was opened on its own, so White leaves it where it is.".into());
            }
            let title = hub.state().title.clone();
            hub.save();
            let old = hub.file();
            let folder = match &to {
                Some(t) => t.path.clone(),
                None => (1..).map(|k| self.home.boards.join(if k == 1 { safe_name(&title) } else { format!("{} {k}", safe_name(&title)) })).find(|f| !home::is_taken(f)).unwrap(),
            };
            let mut inner = self.inner();
            let open: Vec<PathBuf> = inner.hubs.values().map(|h| h.file()).collect();
            let new = (1..).map(|k| folder.join(if k == 1 { format!("{}{END}", safe_name(&title)) } else { format!("{} {k}{END}", safe_name(&title)) })).find(|f| !home::is_taken(f) && !home::is_taken(&store::files_of(f)) && !open.contains(f)).unwrap();
            hub.relocate(|old| {
                std::fs::create_dir_all(&folder)?;
                if crate::swap::is_there(old) {
                    home::move_over(old, &new)?;
                }
                if store::files_of(old).is_dir() {
                    home::move_over(&store::files_of(old), &store::files_of(&new))?;
                }
                Ok(new.clone())
            })
            .map_err(|e| format!("The page could not be moved: {e}"))?;
            hub.is_named(&title);
            inner.files.insert(id.into(), new.clone());
            inner.cards.remove(&old);
            if let Some(t) = &to {
                // One file on its own that gets a neighbour is a project from now on.
                let known = inner.projects.iter().position(|p| p.same_place(t)).unwrap_or_else(|| {
                    inner.projects.push(t.clone());
                    inner.projects.len() - 1
                });
                let p = &mut inner.projects[known];
                p.also.extend(p.only.take().filter(|f| !f.ends_with(END)));
            } else {
                inner.projects.push(Project { used: from.used, ..Project::new(folder) });
            }
            if from.files().is_empty() {
                inner.projects.retain(|p| !p.same_place(&from));
                if from.path.parent() == Some(&self.home.boards) {
                    let _ = std::fs::remove_dir(&from.path);
                }
            }
            self.remember(&mut inner);
        }
        // Now that it is there: everybody in the order one sees, with this one where it was let go.
        let project = self.project_of(&hub);
        let mut order: Vec<String> = self.pages_of(&hub).into_iter().filter(|p| p != id).collect();
        let at = before.and_then(|b| order.iter().position(|p| p == b)).unwrap_or(order.len());
        order.insert(at, id.into());
        let mut inner = self.inner();
        if let Some(p) = inner.projects.iter_mut().find(|p| p.same_place(&project)) {
            p.order = order;
        }
        self.remember(&mut inner);
        Ok(())
    }
    /// The board of a page as it is now, without opening it for that, and the folder with its files.
    pub fn shown(&self, id: &str) -> Option<(Board, PathBuf)> {
        let inner = self.inner();
        if let Some(h) = inner.hubs.get(id).filter(|h| !h.is_retired()).cloned() {
            drop(inner);
            let board = h.state().board.clone();
            return Some((board, h.files()));
        }
        let file = inner.files.get(id)?.clone();
        drop(inner);
        let saved = store::read(&std::fs::read_to_string(&file).ok()?).ok()?;
        Some((saved.board, store::files_of(&file)))
    }

    // Files that nobody uses

    /// What lies beside a page and is needed by nothing any more. `None` if it cannot be said for sure.
    fn spare(&self, id: &str) -> Option<(PathBuf, Vec<(String, u64)>)> {
        let (file, hub) = {
            let inner = self.inner();
            (inner.files.get(id)?.clone(), inner.hubs.get(id).filter(|h| !h.is_retired()).cloned())
        };
        let folder = store::files_of(&file);
        // Most boards have none, and then nothing has to be read.
        if crate::clean::spare(&folder, &[], SystemTime::now()).is_empty() {
            return None;
        }
        let mut texts = crate::clean::texts(&self.home.page(id)).ok()?;
        // `plan.json` and `plan.board.json` have the same folder, so each of them is asked.
        for e in std::fs::read_dir(file.parent()?).ok()? {
            let path = e.ok()?.path();
            if path == file || store::files_of(&path) == folder && path.is_file() {
                texts.push(String::from_utf8_lossy(&std::fs::read(&path).ok()?).into_owned());
            }
        }
        if !file.is_file() {
            return None;
        }
        texts.extend(hub.map(|h| h.names_files()).into_iter().flatten());
        let list = crate::clean::spare(&folder, &texts, SystemTime::now());
        (!list.is_empty()).then_some((folder, list))
    }
    pub fn unused(&self) -> Value {
        let known: Vec<(String, PathBuf)> = self.inner().files.iter().map(|(i, f)| (i.clone(), f.clone())).collect();
        let all = known.iter().filter_map(|(id, file)| Some((id, file, self.spare(id)?.1)));
        let title = |file: &Path| crate::hub::title_from(file);
        json!(all.flat_map(|(id, file, list)| list.into_iter().map(move |(name, size)| json!({ "page": id, "title": title(file), "name": name, "size": size }))).collect::<Vec<_>>())
    }
    /// Removes what the person was shown, if it is still true. Returns how many files went, and how many bytes.
    pub fn remove_unused(&self, asked: &[(String, String)]) -> Result<(usize, u64), String> {
        let (mut gone, mut freed) = (0, 0);
        let pages: std::collections::BTreeSet<&String> = asked.iter().map(|a| &a.0).collect();
        for id in pages {
            let Some((folder, list)) = self.spare(id) else { continue };
            for (name, size) in list.into_iter().filter(|(n, _)| asked.iter().any(|a| a.0 == *id && a.1 == *n)) {
                std::fs::remove_file(folder.join(&name)).map_err(|e| format!("\"{name}\" could not be removed: {e}"))?;
                gone += 1;
                freed += size;
            }
            // Only if nothing is left in it.
            let _ = std::fs::remove_dir(folder);
        }
        Ok((gone, freed))
    }

    /// A board that cannot be saved goes on in a new file. Everybody who is on it goes along.
    pub fn save_as_new(self: &Arc<Self>, id: &str) -> Result<Arc<Hub>, String> {
        let hub = self.page(id)?;
        let new = self.open_file(&hub.save_as_new()?)?;
        {
            let mut inner = self.inner();
            inner.hubs.remove(id);
            inner.cards.remove(&hub.file());
            inner.bound.values_mut().filter(|p| *p == id).for_each(|p| *p = new.id.clone());
            if inner.last.as_deref() == Some(id) {
                inner.last = Some(new.id.clone());
            }
        }
        hub.moved_to(&new.id);
        Ok(new)
    }

    // Trash

    /// Returns the name in the trash, and the page to show instead.
    pub fn trash(self: &Arc<Self>, id: &str) -> Result<(String, Arc<Hub>), String> {
        let hub = self.page(id)?;
        let project = self.project_of(&hub);
        let title = hub.state().title.clone();
        hub.retire();
        let file = hub.file();
        let name = if crate::swap::is_there(&file) { home::to_trash(&self.home, &file, id, &title)? } else { String::new() };
        {
            let mut inner = self.inner();
            inner.hubs.remove(id);
            inner.files.remove(id);
            inner.cards.remove(&file);
            inner.bound.retain(|_, p| p != id);
            if inner.last.as_deref() == Some(id) {
                inner.last = None;
            }
            // A folder of ours with nothing left in it goes too. `remove_dir` only removes an empty one.
            if project.files().is_empty() {
                inner.projects.retain(|p| !p.same_place(&project));
                if project.path.parent() == Some(&self.home.boards) {
                    let _ = std::fs::remove_dir(&project.path);
                }
            }
            self.remember(&mut inner);
        }
        let next = self.page_of(&project).map_or_else(|| self.last(), Ok)?;
        Ok((name, next))
    }
    /// Removes these from the trash for good, with their earlier versions. Only those that the person was shown: what came in
    /// meanwhile stays. Returns how many went.
    pub fn empty_trash(&self, names: &[String]) -> Result<usize, String> {
        let mut gone = 0;
        for t in home::trash(&self.home).iter().filter(|t| names.iter().any(|n| t["name"] == **n)) {
            home::remove_for_good(&self.home, t)?;
            gone += 1;
            // Another copy of the page may still be there, and its versions are the same ones.
            let id = t["id"].as_str().unwrap_or("");
            let left = home::trash(&self.home).iter().any(|o| o["id"] == id);
            if store::is_page_id(id) && !left && !self.inner().files.contains_key(id) {
                let _ = std::fs::remove_dir_all(self.home.page(id));
            }
        }
        Ok(gone)
    }
    pub fn from_trash(self: &Arc<Self>, name: &str) -> Result<Arc<Hub>, String> {
        let file = home::from_trash(&self.home, name)?;
        self.open_file(&file)
    }

    // What has to be done now and then

    /// Every second: changes from outside, names that changed, who works where.
    pub fn tend(self: &Arc<Self>) {
        let hubs: Vec<Arc<Hub>> = self.inner().hubs.values().filter(|h| !h.is_retired()).cloned().collect();
        for h in &hubs {
            h.look_at_file();
            if h.is_gone() {
                // Moved inside its project: go on with it there. A copy is another board, whatever it says.
                let project = self.project_of(h);
                let moved = project.files().into_iter().find(|f| h.is_this(f));
                if let Some(f) = moved.filter(|f| h.relocate(|_| Ok(f.clone())).is_ok()) {
                    self.inner().files.insert(h.id.clone(), f);
                }
            } else {
                // Saving may have followed it to another name.
                if self.inner().files.get(&h.id).is_some_and(|f| *f != h.file()) {
                    self.inner().files.insert(h.id.clone(), h.file());
                }
                self.name_after_title(h);
            }
        }
        drop(hubs);
        self.let_go();
        self.tell_elsewhere();
    }

    pub fn open_hubs(&self) -> Vec<Arc<Hub>> {
        self.inner().hubs.values().filter(|h| !h.is_retired()).cloned().collect()
    }
    /// How many boards are in memory.
    pub fn open_boards(&self) -> usize {
        self.inner().hubs.len()
    }
    /// Closes boards that no person and no agent has had open for a while, so that a long day does not fill the memory.
    fn let_go(&self) {
        let mut inner = self.inner();
        let ids: Vec<String> = inner.hubs.keys().cloned().collect();
        for id in ids {
            let hub = &inner.hubs[&id];
            // Whoever is about to do something with it holds on to it as well. One hand is ours, one is its own for saving.
            let used = Arc::strong_count(hub) > 2 || hub.tabs() > 0 || inner.bound.values().any(|p| *p == id) || !hub.file().is_file();
            let changes = hub.changes();
            if used || inner.alone.get(&id).is_some_and(|a| a.1 != changes) {
                inner.alone.remove(&id);
                continue;
            }
            let since = inner.alone.entry(id.clone()).or_insert((Instant::now(), changes)).0;
            if since.elapsed() >= rest() && inner.hubs[&id].rest() {
                inner.hubs.remove(&id);
                inner.alone.remove(&id);
            }
        }
    }

    /// Files that White named itself follow the title, so one finds them again. Others keep their names.
    fn name_after_title(&self, hub: &Hub) {
        let (file, title) = (hub.file(), hub.state().title.clone());
        let Some(folder) = file.parent().filter(|f| f.parent() == Some(&self.home.boards)) else { return };
        let Some(old) = hub.named_after() else { return };
        if !file.is_file() || old == title {
            return;
        }
        let mut inner = self.inner();
        let folder_name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        let alone = Project::new(folder.into()).files().len() == 1 && stands_for(&folder_name, &old);
        let folder = folder.to_path_buf();
        let done = hub.relocate(|old| {
            // Only other letters in capitals: that is this very file.
            let wish = folder.join(format!("{}{END}", safe_name(&title)));
            let new = if is_same(old, &wish) { wish } else { free_name(&wish) };
            // Somebody may have put a file by that name there a moment ago. Then the next look finds another one.
            if is_same(old, &new) { home::swap(old, &new)? } else { home::rename_new(old, &new)? }
            if store::files_of(old).is_dir() {
                home::swap(&store::files_of(old), &store::files_of(&new))?;
            }
            if !alone {
                return Ok(new);
            }
            let to = (1..).map(|k| self.home.boards.join(if k == 1 { safe_name(&title) } else { format!("{} {k}", safe_name(&title)) })).find(|f| (!home::is_taken(f) || is_same(&folder, f)) && !is_no_project(f)).unwrap();
            match if is_same(&folder, &to) { home::swap(&folder, &to) } else { home::rename_new(&folder, &to) } {
                Ok(()) => Ok(to.join(new.file_name().unwrap_or_default())),
                Err(_) => Ok(new),
            }
        });
        if done.is_ok() {
            hub.is_named(&title);
            let new = hub.file();
            let to = new.parent().unwrap_or(&new).to_path_buf();
            inner.files.insert(hub.id.clone(), new);
            inner.projects.iter_mut().filter(|p| p.path == folder).for_each(|p| p.path = to.clone());
            self.remember(&mut inner);
        }
    }

    /// True when nobody has been here for a while.
    pub fn is_idle(&self) -> bool {
        let tabs: usize = self.inner().hubs.values().map(|h| h.tabs()).sum();
        if tabs > 0 {
            self.touch();
        }
        self.busy.load(Ordering::Relaxed) == 0 && self.only_in_memory().is_empty() && self.used.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > idle()
    }

    /// Saves everything for the end of the program. Returns what could not be saved.
    pub fn close(&self) -> Vec<String> {
        self.asks.stop_all();
        let hubs: Vec<Arc<Hub>> = self.inner().hubs.values().filter(|h| !h.is_retired()).cloned().collect();
        for h in &hubs {
            h.save();
            h.keep_history();
        }
        self.remember(&mut self.inner());
        hubs.iter().filter_map(|h| h.not_saved()).collect()
    }
    /// What would be lost if this program ended now: work that could be written nowhere.
    pub fn only_in_memory(&self) -> Vec<String> {
        let say = |h: &Arc<Hub>| {
            let words = h.only_in_memory()?;
            Some(format!("\"{}\": {words}", h.state().title))
        };
        self.open_hubs().iter().filter_map(say).collect()
    }
}

/// The part of a text where the first of these words stands.
fn near(text: &str, words: &[String]) -> String {
    let low: Vec<char> = text.to_lowercase().chars().collect();
    let first = words.first().map(|w| w.chars().collect::<Vec<_>>()).unwrap_or_default();
    let at = low.windows(first.len().max(1)).position(|w| w == first.as_slice()).unwrap_or(0);
    if at < 90 {
        return crate::change::short(text, 140);
    }
    let from = text.char_indices().nth(at - 50).map_or(0, |(k, _)| k);
    let from = from + text[from..].find(char::is_whitespace).map_or(0, |k| k + 1);
    format!("...{}", crate::change::short(text[from..].trim(), 140))
}

fn card(id: &str, title: &str, board: &Board, files: &Path) -> Card {
    let said = |i: &crate::model::Item| i.meaning.map_or(i.kind.word(), |m| m.word()).to_string();
    // What is written on the pages of a PDF, and in files behind a box.
    let read = board.solids().filter(|i| !i.src.is_empty()).filter_map(|i| Some((i.id.clone(), crate::files::words(files, &i.src)?, if i.kind == Kind::Image { "PDF page" } else { "file" }.to_string())));
    Card {
        id: id.into(),
        title: title.into(),
        items: board.solids().count(),
        open: board.items.values().filter(|i| i.is_open()).count(),
        words: board.in_order().iter().filter(|i| !i.text.is_empty()).map(|i| (i.id.clone(), i.text.clone(), said(i))).chain(read).collect(),
        mini: mini(board),
        ..Default::default()
    }
}

/// The page as a small picture: only where things are and what colour they have.
fn mini(board: &Board) -> String {
    // Closed boxes, as one sees the page first.
    let board = &board.level(&board.tree(), None);
    let Some(all) = Rect::around(&board.solids().map(|i| i.rect()).collect::<Vec<_>>()) else { return String::new() };
    let all = all.grow(all.w.max(all.h) * 0.03 + 4.0);
    let k = 120.0 / all.w.max(all.h * 1.6);
    let at = |x: f64, y: f64| (((x - all.x) * k * 10.0).round() / 10.0, ((y - all.y) * k * 10.0).round() / 10.0);
    let mut out = format!("<svg viewBox=\"0 0 {:.0} {:.0}\" aria-hidden=\"true\">", all.w * k, all.h * k);
    for i in board.in_order().into_iter().take(400) {
        if i.kind == Kind::Arrow {
            if let (Some(a), Some(b)) = (i.from.as_ref().and_then(|e| board.get(e)), i.to.as_ref().and_then(|e| board.get(e))) {
                let ((x1, y1), (x2, y2)) = (at(a.rect().cx(), a.rect().cy()), at(b.rect().cx(), b.rect().cy()));
                let _ = write!(out, "<path d=\"M{x1} {y1}L{x2} {y2}\" class=\"l\"/>");
            }
            continue;
        }
        let ((x, y), r) = (at(i.x, i.y), i.rect());
        let (w, h) = ((r.w * k).max(1.0), (r.h * k).max(1.0));
        // The page gives them the colours of its look.
        let class = match i.kind {
            Kind::Section => "s",
            Kind::Text | Kind::Pen => "t",
            _ if i.style == Style::Fill && i.color == "ink" => "f",
            _ => "b",
        };
        let _ = write!(out, "<rect x=\"{x}\" y=\"{y}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"1\" class=\"{class}\"/>");
    }
    out + "</svg>"
}
