//! What the welcome asks once: how White should look, who draws with the person, and whether an AI suggests its ideas or draws
//! them. The answers are kept here and not in a browser, so the browser, the window on a Mac and the plugin share them.
//! `white setup` does the same without the page.

use crate::ask::{self, With};
use crate::chalk::Reader;
use crate::connect::{self, Program};
use crate::house::House;
use crate::hub::{Draw, Hub, Who};
use crate::name::NAME;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FILE: &str = "setup.json";
const LOOKS: &[&str] = &["auto", "day", "night", "notebook"];
const IDEAS: &[&str] = &["suggest", "draw"];
/// The page is not kept waiting longer than this. What comes later is told when it is there.
const WAIT: Duration = Duration::from_millis(250);
/// What a program said about itself is asked again after this.
const OLD: Duration = Duration::from_secs(20);

/// What every board has to know of it.
#[derive(Default)]
pub struct Shared {
    /// An AI draws its ideas right away: `[maybe]` is taken off as its lines come in.
    pub firm: AtomicBool,
    /// Nobody has said yet how White should look, as long as this is `None`.
    look: Mutex<Option<String>>,
}
impl Shared {
    pub fn look(&self) -> Option<String> {
        self.look.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn learn(&self, answers: &Value) {
        self.firm.store(answers["ideas"] == "draw", Ordering::Relaxed);
        *self.look.lock().unwrap_or_else(|e| e.into_inner()) = answers["look"].as_str().map(str::to_string);
    }
}

/// What a running White keeps in mind of it.
#[derive(Default)]
pub struct Setup {
    pub shared: Arc<Shared>,
    signed_in: Mutex<HashMap<&'static str, (Instant, Option<bool>)>>,
    /// A model that runs on this computer: its address and the name of its program.
    local: Mutex<Option<(Instant, Option<(String, String)>)>>,
    /// Two presses on one button do it once.
    one: tokio::sync::Mutex<()>,
}
impl Setup {
    pub fn begin(home: &crate::home::Home) -> Setup {
        let s = Setup::default();
        s.shared.learn(&read(home));
        s
    }
}

/// The answers as they are kept. `look` is `null` until somebody chooses one: a page may have a choice from before.
fn read(home: &crate::home::Home) -> Value {
    tidy(&home.read(FILE))
}
fn tidy(kept: &Value) -> Value {
    let one = |k: &str, of: &[&str]| kept[k].as_str().filter(|w| of.contains(w)).map(str::to_string);
    json!({ "done": kept["done"] == true, "look": one("look", LOOKS), "ideas": one("ideas", IDEAS).unwrap_or(IDEAS[0].into()) })
}

fn user() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}
/// Whether White.app is on this Mac where one looks for it.
fn has_app() -> bool {
    let app = format!("Applications/{NAME}.app");
    cfg!(target_os = "macos") && (user().is_some_and(|u| u.join(&app).exists()) || PathBuf::from("/").join(&app).exists() || is_app())
}
fn is_app() -> bool {
    #[cfg(target_os = "macos")]
    return crate::bundle::is_app();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Stands under the name of the program.
fn needs(p: &Program) -> &'static str {
    match p.with {
        With::Claude => "Not on this computer. Get it at claude.com/claude-code",
        _ => "Not on this computer. Get it at github.com/openai/codex",
    }
}

/// Everything the welcome shows, from what is known at this moment.
fn all(house: &House) -> Value {
    let own = connect::own_path().unwrap_or_default();
    let signed = house.setup.signed_in.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut programs: Vec<Value> = connect::programs()
        .iter()
        .map(|p| {
            let found = p.path.is_some();
            json!({
                "id": p.with.id(), "name": p.name(), "found": found, "signed_in": signed.get(p.with.id()).and_then(|s| s.1), "connected": p.there(&own).word(),
                "needs": if found { "" } else { needs(p) }, "does": if found { p.does(&own) } else { vec![] }, "undo": p.undo(),
            })
        })
        .collect();
    if let Some((_, Some((url, name)))) = &*house.setup.local.lock().unwrap_or_else(|e| e.into_inner()) {
        programs.push(json!({ "id": "local", "name": name, "url": url, "found": true, "signed_in": true, "connected": "yes", "needs": "", "does": [], "undo": "" }));
    }
    let mut v = read(&house.home);
    let more = json!({ "with": ask::chosen(house), "mac": cfg!(target_os = "macos"), "app": has_app(), "programs": programs, "other": { "command": own, "args": ["mcp"], "line": connect::typed(&[own.clone(), "mcp".into()]) } });
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

fn tell(house: &House) {
    let mut m = all(house);
    m["t"] = json!("setup");
    house.open_hubs().iter().for_each(|h| h.tell_all(&m));
}

/// Asks the programs who is signed in, and looks for a model on this computer. True if there was something to ask.
async fn look_again(house: Arc<House>) -> bool {
    let is_old = |at: Option<Instant>| at.is_none_or(|t| t.elapsed() > OLD);
    let mut work = tokio::task::JoinSet::new();
    for p in connect::programs().into_iter().filter(|p| p.path.is_some()) {
        let mut known = house.setup.signed_in.lock().unwrap_or_else(|e| e.into_inner());
        let before = known.get(p.with.id()).copied();
        if is_old(before.map(|b| b.0)) {
            // Marked at once, so that a second question meanwhile does not start it again.
            known.insert(p.with.id(), (Instant::now(), before.and_then(|b| b.1)));
            let house = house.clone();
            work.spawn(async move {
                let is = p.is_signed_in().await;
                house.setup.signed_in.lock().unwrap_or_else(|e| e.into_inner()).insert(p.with.id(), (Instant::now(), is));
            });
        }
    }
    {
        let mut local = house.setup.local.lock().unwrap_or_else(|e| e.into_inner());
        if is_old(local.as_ref().map(|l| l.0)) {
            *local = Some((Instant::now(), local.take().and_then(|l| l.1)));
            let house = house.clone();
            work.spawn(async move {
                let found = ask::running().await.into_iter().next();
                *house.setup.local.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), found));
            });
        }
    }
    let some = !work.is_empty();
    while work.join_next().await.is_some() {}
    some
}

/// `GET /setup`: at once, or after a quarter of a second at most. The rest is told to the pages as `{"t": "setup", ...}`.
async fn give(State(house): State<Arc<House>>) -> Response {
    let mut looking = tokio::spawn(look_again(house.clone()));
    if tokio::time::timeout(WAIT, &mut looking).await.is_err() {
        let house = house.clone();
        tokio::spawn(async move {
            if looking.await.unwrap_or(false) {
                tell(&house);
            }
        });
    }
    axum::Json(all(&house)).into_response()
}

/// Keeps some of the answers. Says in one line each what is so now.
pub fn answer(house: &House, new: &Value) -> Result<Vec<String>, String> {
    let (mut change, mut said) = (serde_json::Map::new(), vec![]);
    let word = |k: &str, of: &[&str]| match &new[k] {
        Value::Null => Ok(None),
        v => v.as_str().filter(|w| of.contains(w)).map(|w| Some(w.to_string())).ok_or(format!("{k} can be {}, not {v}.", of.join(", "))),
    };
    let (look, ideas) = (word("look", LOOKS)?, word("ideas", IDEAS)?);
    let with = match new.get("with") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => Some(Some(v.as_str().and_then(With::read).ok_or("with can be claude, codex or local, or null for nobody.")?)),
    };
    if !matches!(new["done"], Value::Null | Value::Bool(_)) {
        return Err("done can be true or false.".into());
    }
    // Everything is right, so all of it is done.
    if let Some(with) = with {
        let local = house.setup.local.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|l| l.1.clone());
        ask::prefer(house, with, new["url"].as_str().map(str::to_string).or(local.map(|l| l.0)))?;
        said.push(with.map_or("Nobody is called when you write on a board.".into(), |w| format!("{} answers when you write on a board and nobody listens.", w.program())));
    }
    if let Some(l) = look {
        said.insert(0, match l.as_str() { "auto" => "The board looks as this computer does, light or dark.".into(), l => format!("The board has its {l} look.") });
        change.insert("look".into(), json!(l));
    }
    if let Some(i) = ideas {
        said.push(if i == "draw" { "An AI draws its ideas right away.".into() } else { "An AI suggests its ideas, and you keep or drop them.".into() });
        change.insert("ideas".into(), json!(i));
    }
    if let Some(d) = new["done"].as_bool() {
        change.insert("done".into(), json!(d));
    }
    house.home.make()?;
    // Only what was answered now: the welcome sends its answers one by one, and two can come at the same moment.
    let kept = |v: &mut Value| {
        let mut whole = tidy(v);
        whole.as_object_mut().unwrap().extend(change);
        *v = whole;
    };
    let kept = house.home.update(FILE, kept).map_err(|e| format!("The answers could not be kept: {e}"))?;
    house.setup.shared.learn(&kept);
    tell(house);
    Ok(said)
}

async fn take(State(house): State<Arc<House>>, axum::Json(new): axum::Json<Value>) -> Response {
    match answer(&house, &new) {
        Ok(said) => {
            if new["with"] == With::Codex.id() {
                // It takes a while to see that it can do nothing beyond the board. The first call would have to wait for that.
                tokio::spawn(ask::look_ahead(house.clone()));
            }
            let mut v = all(&house);
            v["said"] = json!(said);
            axum::Json(v).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
    }
}

/// `{id}`: does what `does` says for this program, and nothing if it is there already.
async fn connect_one(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Value>) -> Response {
    let _one = house.setup.one.lock().await;
    let wrong = |why: String, next: &str, run: String| axum::Json(json!({ "wrong": why, "next": next, "run": run })).into_response();
    let id = ask["id"].as_str().unwrap_or("");
    let Some(p) = connect::programs().into_iter().find(|p| p.with.id() == id) else { return wrong(format!("I do not know \"{id}\"."), "by hand", String::new()) };
    if p.path.is_none() {
        return wrong(format!("{}: {}", p.name(), needs(&p)), "by hand", String::new());
    }
    let own = match connect::own_path() {
        Ok(o) => o,
        Err(e) => return wrong(e, "by hand", String::new()),
    };
    let does = p.does(&own);
    if let Err(e) = p.connect(&own).await {
        return wrong(e.why, e.next, e.run);
    }
    tell(&house);
    let signed_in = house.setup.signed_in.lock().unwrap_or_else(|e| e.into_inner()).get(p.with.id()).and_then(|s| s.1);
    if signed_in == Some(false) {
        let how = if p.with == With::Claude { "claude auth login" } else { "codex login" };
        return axum::Json(json!({ "ok": true, "did": does, "wrong": format!("{NAME} is a tool of {} now, but nobody is signed in there. In a terminal: {how}", p.name()), "next": "login", "run": how })).into_response();
    }
    axum::Json(json!({ "ok": true, "did": does })).into_response()
}

/// White.app in this person's own Applications folder.
async fn app(State(house): State<Arc<House>>) -> Response {
    match make_app() {
        Ok(at) => {
            tell(&house);
            axum::Json(json!({ "ok": true, "path": at })).into_response()
        }
        Err(e) => axum::Json(json!({ "wrong": e, "next": "by hand" })).into_response(),
    }
}
#[cfg(target_os = "macos")]
fn make_app() -> Result<String, String> {
    let folder = user().ok_or("I cannot find your home folder.")?.join("Applications");
    std::fs::create_dir_all(&folder).map_err(|e| format!("Cannot make {}: {e}", folder.display()))?;
    let at = crate::bundle::make(&folder, &std::env::current_exe().map_err(|e| e.to_string())?)?;
    Ok(at.display().to_string())
}
#[cfg(not(target_os = "macos"))]
fn make_app() -> Result<String, String> {
    Err("There is an app only for the Mac.".into())
}

/// The first board, named after one line of what somebody works on. It is empty otherwise: a form that only shares a word with that
/// line would be worse than none, and an AI that comes next chooses with more care.
pub fn first(house: &Arc<House>, words: &str) -> Result<Arc<Hub>, String> {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        return Err("Say in a few words what you are working on.".into());
    }
    let hub = house.new_board()?;
    let who = Who { key: "person:setup".into(), name: "You".into(), agent: false };
    let mut reader = Reader::default();
    let lines = reader.number(&format!("# {}", crate::change::short(&words, 60)));
    hub.draw(&who, &mut reader, lines, Draw::default());
    hub.save();
    hub.not_saved().map_or(Ok(hub), Err)
}
async fn begin(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Value>) -> Response {
    match tokio::task::block_in_place(|| first(&house, ask["words"].as_str().unwrap_or(""))) {
        Ok(hub) => axum::Json(json!({ "page": hub.id, "title": hub.state().title, "file": hub.file().display().to_string() })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
    }
}

pub fn routes() -> axum::Router<Arc<House>> {
    axum::Router::new().route("/setup", get(give).post(take)).route("/setup/connect", post(connect_one)).route("/setup/app", post(app)).route("/setup/first", post(begin))
}

/// `white setup` with some of the answers. `ask` talks to the running White. Says in one line each what it did.
pub async fn from_terminal<F: Future<Output = Result<Value, String>>>(given: &[(&'static str, String)], ask: impl Fn(&'static str, Value) -> F) -> Result<Option<String>, String> {
    let mut new = json!({ "done": true });
    for (k, v) in given.iter().filter(|(k, _)| ["look", "ideas", "with"].contains(k)) {
        new[*k] = if *k == "with" && ["nobody", "none"].contains(&v.as_str()) { Value::Null } else { json!(v) };
    }
    let answered = ask("/setup", new).await?;
    answered["said"].as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|l| println!("{l}"));
    for (_, id) in given.iter().filter(|(k, _)| *k == "connect") {
        let name = With::read(id).map_or(id.clone(), |w| w.program().to_string());
        let r = ask("/setup/connect", json!({ "id": id })).await?;
        r["did"].as_array().into_iter().flatten().filter_map(Value::as_str).for_each(|d| println!("  {d}"));
        match (r["ok"] == true, r["wrong"].as_str()) {
            (true, None) => println!("{NAME} is a tool of {name}. It is there in the next chat."),
            (_, why) => println!("{}", why.unwrap_or("That did not work.")),
        }
        if r["ok"] != true {
            return Err(format!("{name} was not connected."));
        }
    }
    let Some((_, words)) = given.iter().find(|(k, _)| *k == "first") else { return Ok(None) };
    let r = ask("/setup/first", json!({ "words": words })).await?;
    println!("The board \"{}\" is there. It is kept in {}", r["title"].as_str().unwrap_or(""), r["file"].as_str().unwrap_or(""));
    Ok(r["page"].as_str().map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::Home;

    fn house(name: &str) -> (Arc<House>, PathBuf) {
        let d = std::env::temp_dir().join(format!("white-setup-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        (House::new(Home { boards: d.join("boards"), data: d.join("data") }, "k".into()), d)
    }

    #[test]
    fn answers_are_kept_and_nonsense_changes_nothing() {
        let (h, d) = house("answers");
        assert_eq!((read(&h.home), h.setup.shared.look()), (json!({ "done": false, "look": null, "ideas": "suggest" }), None));
        assert_eq!(answer(&h, &json!({ "look": "night", "ideas": "draw", "done": true })).unwrap(), ["The board has its night look.", "An AI draws its ideas right away."]);
        for bad in [json!({ "look": "pink", "ideas": "suggest" }), json!({ "ideas": 3 }), json!({ "ideas": "suggest", "with": "gpt" }), json!({ "ideas": "suggest", "done": "yes" })] {
            assert!(answer(&h, &bad).is_err(), "{bad}");
        }
        assert_eq!(read(&h.home), json!({ "done": true, "look": "night", "ideas": "draw" }));
        for s in [&h.setup, &Setup::begin(&h.home)] {
            assert_eq!((s.shared.firm.load(Ordering::Relaxed), s.shared.look().as_deref()), (true, Some("night")));
        }
        // A file somebody has written in by hand.
        std::fs::write(d.join("data/setup.json"), r#"{"look":"pink","ideas":[],"done":"yes","more":1}"#).unwrap();
        assert_eq!(read(&h.home), json!({ "done": false, "look": null, "ideas": "suggest" }));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn answers_that_come_at_the_same_moment_are_all_kept() {
        let (h, d) = house("at-once");
        for _ in 0..60 {
            let _ = std::fs::remove_file(d.join("data/setup.json"));
            std::thread::scope(|s| {
                for one in [json!({ "look": "night" }), json!({ "ideas": "draw" }), json!({ "done": true })] {
                    let h = &h;
                    s.spawn(move || answer(h, &one).unwrap());
                }
            });
            assert_eq!(read(&h.home), json!({ "done": true, "look": "night", "ideas": "draw" }));
        }
        assert!(std::fs::read_dir(d.join("data")).unwrap().all(|f| !f.unwrap().file_name().to_string_lossy().contains(".tmp-")));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn ideas_are_drawn_right_away_if_that_is_the_wish() {
        let (h, d) = house("ideas");
        let hub = h.new_board().unwrap();
        let claude = Who { key: "pipe:1".into(), name: "Claude".into(), agent: true };
        let draw = |lines: &str| {
            let mut r = Reader::default();
            let l = r.number(lines);
            hub.draw(&claude, &mut r, l, Draw::default());
        };
        let maybe = |words: &str| hub.state().board.items.values().find(|i| i.text == words).map(|i| i.maybe);
        draw("Shop -> Gift card: pay [maybe]\nGift card [maybe]");
        assert_eq!(maybe("Gift card"), Some(true));
        answer(&h, &json!({ "ideas": "draw" })).unwrap();
        draw("Voucher [maybe, green]\n* Loyalty points [maybe]");
        assert_eq!((maybe("Voucher"), maybe("Loyalty points"), maybe("Gift card")), (Some(false), Some(false), Some(true)));
        answer(&h, &json!({ "ideas": "suggest" })).unwrap();
        draw("Wallet [maybe]");
        assert_eq!(maybe("Wallet"), Some(true));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_first_board_has_the_name_and_nothing_else() {
        let (h, d) = house("first");
        let hub = first(&h, "  how a   coffee machine works ").unwrap();
        let (title, items) = { let s = hub.state(); (s.title.clone(), s.board.items.len()) };
        assert_eq!((title.as_str(), items, hub.file().is_file()), ("how a coffee machine works", 0, true));
        assert!(first(&h, " \n ").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
