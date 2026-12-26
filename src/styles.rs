//! Saved styles: how a box or a note looks, under a name. A person saves one from an item, finds it in Insert, and an agent
//! writes its name in brackets, `Mill Lane [VIP]`. Each is one readable file of plain fields and no code, so one from somebody
//! else can do nothing but look bad. An item gets the fields and not the name: a board shows right without the file.

use crate::chalk;
use crate::home::{files_in, safe_name, shared_folder};
use crate::swap::{Put, put};
use crate::house::House;
use crate::hub::Hub;
use crate::model::{Board, Fields, Item, Kind, Rect};
use crate::web::Page;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The folder for them, among the person's boards and in the `.white` of a project.
pub const STYLES: &str = "styles";
const FORMAT: &str = "style 1";
/// How it looks. The words, the place and whether it is done belong to the item alone.
const LOOKS: &[&str] = &["kind", "shape", "color", "style", "size", "font", "align"];
/// What it says by a sign. Only kept if there is one, and one that an item has already stays.
const SIGNS: &[&str] = &["meaning", "state", "icon"];
const LONGEST: usize = 30;
const BYTES: u64 = 4_000;
/// More than anybody can remember. A folder from somebody else could hold any number.
const MOST: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub name: String,
    pub fields: Fields,
    /// How large a new one is when the person puts it on the board.
    pub size: (f64, f64),
    pub file: PathBuf,
    /// It came with the project, so it is not this person's to change.
    pub shared: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Styles {
    pub all: Arc<Vec<Saved>>,
    /// Files that could not be read, and why.
    pub broken: Arc<Vec<String>>,
}

/// A name that can stand in brackets among other details and means nothing there yet.
pub fn good_name(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Give it a name.".into());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("That name is too long. {LONGEST} letters are enough."));
    }
    if !name.starts_with(char::is_alphanumeric) || !name.chars().all(|c| c.is_alphanumeric() || " -_&'".contains(c)) {
        return Err("A name can have letters, numbers, spaces and - _ & ' in it, and begins with a letter or a number.".into());
    }
    if chalk::is_detail(&name) {
        return Err(format!("\"{name}\" already means something in brackets. Take another name."));
    }
    Ok(name)
}

/// Any item can be saved that is a shape with words.
fn from_item(name: &str, i: &Item) -> Result<Saved, String> {
    if !matches!(i.kind, Kind::Box | Kind::Note | Kind::Text) {
        return Err("Only a box, a note or a text has a style of its own.".into());
    }
    let mut fields: Fields = LOOKS.iter().filter(|f| **f != "shape" || i.kind == Kind::Box).map(|f| (f.to_string(), i.get(f))).collect();
    fields.extend(SIGNS.iter().map(|f| (f.to_string(), i.get(f))).filter(|(_, v)| !v.is_null()));
    Ok(Saved { name: good_name(name)?, fields, size: (i.w, i.h), file: PathBuf::new(), shared: false })
}

fn text(s: &Saved) -> String {
    let mut all = json!({ "format": FORMAT, "name": s.name });
    s.fields.iter().filter(|(_, v)| !v.is_null()).for_each(|(k, v)| all[k] = v.clone());
    (all["w"], all["h"]) = (crate::model::number(s.size.0), crate::model::number(s.size.1));
    serde_json::to_string_pretty(&all).unwrap_or_default() + "\n"
}

/// Nothing of the file is taken as it is: every field goes through the same door as one from an agent.
fn read(text: &str) -> Result<Saved, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("it is not valid JSON ({e})"))?;
    if v["format"] != FORMAT {
        return Err("it is not a style (no \"format\")".into());
    }
    let kind = v["kind"].as_str().and_then(Kind::read).unwrap_or(Kind::Box);
    let mut item = Item::new("style", kind);
    for f in LOOKS.iter().chain(SIGNS).chain(&["w", "h"]).filter(|f| !v[**f].is_null()) {
        item.set(f, &v[*f])?;
    }
    (item.w, item.h) = (item.w.min(1200.0), item.h.min(900.0));
    from_item(v["name"].as_str().unwrap_or(""), &item)
}

/// Where this person keeps theirs.
fn own_folder() -> Option<PathBuf> {
    Some(crate::home::boards()?.join(STYLES))
}

impl Styles {
    /// This person's, and the ones that a project shares. Of two with one name the nearer one counts.
    pub fn of(own: Option<&Path>, project: Option<&Path>) -> Styles {
        let (mut all, mut broken) = (Vec::<Saved>::new(), vec![]);
        for (folder, shared) in own.map(|f| (f, false)).into_iter().chain(project.map(|f| (f, true))) {
            for file in files_in(folder, "json", shared).into_iter().take(MOST) {
                let size = std::fs::metadata(&file).map_or(0, |m| m.len());
                let made = if size > BYTES { Err("it is too large for a style".into()) } else { std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| read(&t)) };
                match made {
                    Ok(s) => {
                        all.retain(|o| chalk::norm(&o.name) != chalk::norm(&s.name));
                        all.push(Saved { file, shared, ..s });
                    }
                    Err(e) => broken.push(format!("{}: {e}", file.display())),
                }
            }
        }
        all.sort_by_key(|s| chalk::norm(&s.name));
        Styles { all: all.into(), broken: broken.into() }
    }
    /// For a page: what its project shares. If the page is kept elsewhere, that of the folder it is about.
    pub fn of_page(hub: &Hub) -> Styles {
        let project = hub.file().parent().and_then(|f| shared_folder(f, STYLES)).or_else(|| shared_folder(hub.about.get()?, STYLES));
        Styles::of(own_folder().as_deref(), project.as_deref())
    }

    pub fn get(&self, name: &str) -> Option<&Saved> {
        let name = chalk::norm(name);
        self.all.iter().find(|s| chalk::norm(&s.name) == name)
    }
    /// `[VIP] [Warning]`, for an agent that looks at the board.
    pub fn names(&self) -> Option<String> {
        let names: Vec<String> = self.all.iter().take(40).map(|s| format!("[{}]", s.name)).collect();
        (!names.is_empty()).then(|| names.join(" "))
    }

    /// As long as this lives, brackets that are read on this thread know these names.
    pub fn at_hand(&self) -> AtHand {
        AtHand(NOW.replace(self.clone()))
    }
}

thread_local!(static NOW: RefCell<Styles> = RefCell::default());
pub struct AtHand(Styles);
impl Drop for AtHand {
    fn drop(&mut self) {
        NOW.set(std::mem::take(&mut self.0));
    }
}
/// What a word in brackets stands for, if it is the name of a saved style.
pub fn named(word: &str) -> Option<Fields> {
    NOW.with_borrow(|s| Some(s.get(word)?.fields.clone()))
}
pub fn all_names() -> Vec<String> {
    NOW.with_borrow(|s| s.all.iter().map(|s| chalk::norm(&s.name)).collect())
}

/// What stops a new one from being kept.
#[derive(Debug, PartialEq)]
enum No {
    /// There is one by that name. The person may want that.
    Taken(String),
    Wrong(String),
}
impl From<String> for No {
    fn from(why: String) -> No {
        No::Wrong(why)
    }
}

fn keep(folder: &Path, there: &Styles, new: &Saved, replace: bool) -> Result<PathBuf, No> {
    let old = there.get(&new.name);
    if old.is_some_and(|o| o.shared) {
        return Err(No::Wrong(format!("This project has a style \"{}\" of its own. Take another name.", new.name)));
    }
    if let Some(o) = old.filter(|_| !replace) {
        return Err(No::Taken(format!("There is a style \"{}\" already.", o.name)));
    }
    // Two names can come to the same file name, such as "a&b" and "a b" on some systems.
    let free = || (1..).map(|k| folder.join(if k == 1 { format!("{}.json", safe_name(&new.name)) } else { format!("{} {k}.json", safe_name(&new.name)) })).find(|p| !crate::home::is_taken(p)).unwrap();
    std::fs::create_dir_all(folder).map_err(|e| format!("The style could not be saved: {e}"))?;
    for _ in 0..5 {
        let file = old.map_or_else(free, |o| o.file.clone());
        let known = old.and_then(|_| std::fs::read_to_string(&file).ok());
        match put(&file, known.as_deref(), &text(new)).map_err(|e| format!("The style could not be saved: {e}"))? {
            Put::Done { .. } => return Ok(file),
            // Somebody has changed this very one a moment ago, so the person looks again before it is replaced.
            Put::Other { .. } if old.is_some() => return Err(No::Taken(format!("Somebody has just changed the style \"{}\".", new.name))),
            // Or has taken the name of the file. There are others.
            _ => {}
        }
    }
    Err(No::Wrong("The style could not be saved: its folder changes all the time.".into()))
}

fn remove(there: &Styles, name: &str) -> Result<Saved, String> {
    let s = there.get(name).ok_or("That style is not there any more.")?;
    if s.shared {
        return Err(format!("This style belongs to the project. Its file is {}.", s.file.display()));
    }
    std::fs::remove_file(&s.file).map_err(|e| format!("The style could not be removed: {e}"))?;
    Ok(s.clone())
}

/// How high the sheet for a picture is, for its width.
const SHEET: f64 = 0.4;
/// The style as it is on a board, with its name on it. Every picture has the same size.
fn picture(s: &Saved, look: &str) -> Option<Vec<u8>> {
    let mut i = Item::new("style", Kind::Box);
    s.fields.iter().for_each(|(k, v)| drop(i.set(k, v)));
    i.text = s.name.clone();
    // Large words get a wider sheet, which is then drawn smaller. Around it is room for the shadow and the sign at its corner.
    let wide = [156.0, 200.0, 260.0, 340.0].into_iter().find(|w| {
        i.w = *w;
        crate::look::height_for(&i) <= w * SHEET
    });
    (i.w, i.h) = (wide.unwrap_or(420.0), wide.unwrap_or(420.0) * SHEET);
    let around = i.w * 0.1;
    let (mut board, area) = (Board::default(), Rect::new(-around, -around, i.w + 2.0 * around, i.h + 2.0 * around));
    board.items.insert(i.id.clone(), i);
    let drawn = crate::draw::svg_on(&board, Some(area), crate::paint::paint(look), false, Path::new(""), crate::draw::Ground::Nothing);
    crate::draw::png(&drawn, 8.0, 376.0).ok()
}

// For the page

fn wire(s: &Saved, look: &str) -> Value {
    use base64::Engine;
    let png = picture(s, look).map(|p| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(p)));
    json!({ "name": s.name, "fields": s.fields, "w": s.size.0, "h": s.size.1, "shared": s.shared, "picture": png })
}
async fn list(Page(hub): Page, Query(q): Query<HashMap<String, String>>) -> Response {
    let made = tokio::task::spawn_blocking(move || {
        let (all, look) = (Styles::of_page(&hub), q.get("look").map_or("", String::as_str));
        json!({ "styles": all.all.iter().map(|s| wire(s, look)).collect::<Vec<_>>(), "broken": *all.broken })
    });
    made.await.map_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response(), |v| axum::Json(v).into_response())
}
/// `{name, id, replace}`: how this item looks, under this name. With `was` instead of `id` one comes back that was removed.
async fn save(State(house): State<Arc<House>>, Page(hub): Page, axum::Json(ask): axum::Json<Value>) -> Response {
    let made = (|| {
        let new = match ask["was"].as_object() {
            Some(_) => read(&ask["was"].to_string())?,
            None => {
                let s = hub.state();
                from_item(ask["name"].as_str().unwrap_or(""), s.board.get(ask["id"].as_str().unwrap_or("")).ok_or("It is not on the board any more.".to_string())?)?
            }
        };
        keep(&house.home.boards.join(STYLES), &Styles::of_page(&hub), &new, ask["replace"] == json!(true)).map(|_| new.name)
    })();
    match made {
        Ok(name) => axum::Json(json!({ "name": name })).into_response(),
        Err(No::Taken(why)) => (StatusCode::CONFLICT, why).into_response(),
        Err(No::Wrong(why)) => (StatusCode::BAD_REQUEST, why).into_response(),
    }
}
/// `{name}`. Gives back what it was, for an undo.
async fn forget(Page(hub): Page, axum::Json(ask): axum::Json<Value>) -> Response {
    match remove(&Styles::of_page(&hub), ask["name"].as_str().unwrap_or("")) {
        Ok(s) => axum::Json(json!({ "was": serde_json::from_str::<Value>(&text(&s)).unwrap_or_default() })).into_response(),
        Err(why) => (StatusCode::BAD_REQUEST, why).into_response(),
    }
}

pub fn routes() -> axum::Router<Arc<House>> {
    axum::Router::new().route("/styles", get(list).post(save)).route("/styles/remove", post(forget))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chalk::Reader;
    use crate::hub::Draw;
    use crate::tests::{claude, hub};

    fn vip() -> Saved {
        let mut i = Item::new("a", Kind::Box);
        for (k, v) in [("shape", "pill"), ("color", "#aa3366"), ("style", "fill"), ("size", "l"), ("font", "hand"), ("icon", "star"), ("text", "Mill Lane")] {
            i.set(k, &json!(v)).unwrap();
        }
        (i.w, i.h, i.done) = (240.0, 96.0, Some(false));
        from_item(" Very  VIP ", &i).unwrap()
    }
    fn styles(all: Vec<Saved>) -> Styles {
        Styles { all: all.into(), broken: Default::default() }
    }

    #[test]
    fn a_name_is_plain_and_means_nothing_yet() {
        for good in ["VIP", "Very VIP", "Müller & Söhne", "3rd party", "Bob's", "日本"] {
            assert_eq!(good_name(good).as_deref(), Ok(good));
        }
        for bad in ["", "  ", "red", "Later", "db", "icon star", "at 3", "in a box", "near it", "on the page", "200x100", "3 open", "a, b", "a]", "id=x", "a\"b", "../x", "-x", "# x", "a\nb: c"] {
            assert!(good_name(bad).is_err(), "{bad:?}");
        }
        assert!(good_name(&"x".repeat(31)).is_err() && good_name(&"x".repeat(30)).is_ok());
    }

    #[test]
    fn a_file_says_how_it_looks_and_nothing_else() {
        let s = vip();
        assert_eq!((s.name.as_str(), s.size), ("Very VIP", (240.0, 96.0)));
        let t = text(&s);
        assert!(!t.contains("Mill Lane") && !t.contains("done"), "{t}");
        assert_eq!(read(&t).unwrap(), s);
        // From somebody else, with anything in it.
        let odd = read(r##"{"format":"style 1","name":"Odd","kind":"note","color":"#fff","text":"<script>","src":"../../key","inside":"x","w":99999,"by":"me","done":true}"##).unwrap();
        assert_eq!((odd.fields.keys().map(String::as_str).collect::<Vec<_>>(), odd.size.0), (vec!["kind", "color", "style", "size", "font", "align"], 1200.0));
        for bad in ["", "[]", "{}", r#"{"format":"style 2","name":"x"}"#, r#"{"format":"style 1","name":"red"}"#, r#"{"format":"style 1","name":"x","kind":"arrow"}"#, r#"{"format":"style 1","name":"x","color":"url(http://a)"}"#, r#"{"format":"style 1"}"#] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_agent_writes_the_name_in_brackets() {
        let h = hub("styles-draw");
        let draw = |lines: &str| {
            let mut r = Reader::default();
            r.styles = styles(vec![vip()]);
            let l = r.number(lines);
            h.draw(&claude(), &mut r, l, Draw::default())
        };
        let get = |id: &str| h.state().board.items[id].clone();
        let d = draw("Mill Lane [very vip]\nLong Road [Very VIP, green, code]\nHarbour [note, Very VIP]\n! Rain [Very VIP]\nPlain [Very VIPs]\nBread [nothing like it]");
        let (a, b, c, e) = (get("mill-lane"), get("long-road"), get("harbour"), get("rain"));
        assert_eq!((a.kind.word(), a.shape.word(), a.color.as_str(), a.font.word(), a.icon.as_str(), a.text.as_str()), ("box", "pill", "#aa3366", "hand", "star", "Mill Lane"));
        // What stands beside the name wins, wherever it stands.
        assert_eq!((b.color.as_str(), b.font.word(), b.shape.word()), ("green", "code", "pill"));
        assert_eq!((c.kind.word(), c.color.as_str()), ("note", "#aa3366"));
        assert_eq!(e.meaning.map(|m| m.word()), Some("pain"));
        assert!(d.problems.iter().any(|p| p.1.contains("Did you mean \"very vip\"")), "{:?}", d.problems);
        assert_eq!(get("bread-nothing-like-it").text, "Bread [nothing like it]");
        // Sent again it changes nothing. On something that is there it changes the look, and leaves what it means.
        assert_eq!(draw("Mill Lane [Very VIP]").report.edited.len(), 0);
        draw("? Who drives on Sunday [later]");
        draw("Who drives on Sunday [Very VIP]");
        let w = get("who-drives-on-sunday");
        assert_eq!((w.kind.word(), w.color.as_str(), w.meaning.map(|m| m.word()), w.state.map(|s| s.word())), ("box", "#aa3366", Some("question"), Some("later")));
        // Nobody else on this thread knows the name.
        assert_eq!((named("Very VIP"), all_names().len()), (None, 0));
    }

    #[test]
    fn one_is_kept_replaced_and_removed_and_the_projects_own_are_left_alone() {
        let d = std::env::temp_dir().join(format!("white-styles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (own, project) = (d.join("home/styles"), d.join("repo/.white/styles"));
        let all = || Styles::of(Some(&own), Some(&project));
        let file = keep(&own, &all(), &vip(), false).unwrap();
        assert!(file.ends_with("home/styles/Very VIP.json"));
        let other = Saved { name: "very vip".into(), size: (100.0, 50.0), ..vip() };
        assert_eq!(keep(&own, &all(), &other, false), Err(No::Taken("There is a style \"Very VIP\" already.".into())));
        assert_eq!(keep(&own, &all(), &other, true), Ok(file));
        assert_eq!((all().all.len(), all().all[0].name.clone(), all().names()), (1, "very vip".into(), Some("[very vip]".into())));
        // What came with the project counts there, and is not ours to change.
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("vip.json"), text(&Saved { name: "Very VIP".into(), ..vip() })).unwrap();
        std::fs::write(project.join("bad.json"), "{").unwrap();
        std::fs::write(project.join("large.json"), " ".repeat(5000)).unwrap();
        assert!((all().all.len(), all().all[0].shared, all().broken.len()) == (1, true, 2), "{:?}", all());
        assert!(matches!(keep(&own, &all(), &vip(), true), Err(No::Wrong(w)) if w.contains("of its own")));
        assert!(remove(&all(), "Very VIP").unwrap_err().contains("belongs to the project"));
        std::fs::remove_dir_all(&project).unwrap();
        assert_eq!(remove(&all(), "VERY vip").unwrap().size, (100.0, 50.0));
        assert!(all().all.is_empty() && remove(&all(), "Very VIP").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn its_picture_is_what_a_board_would_show() {
        let mut large = vip();
        large.fields.insert("size".into(), json!("xl"));
        large.name = "A very large heading".into();
        for s in [vip(), large] {
            let png = picture(&s, "night").unwrap();
            assert_eq!((u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap())), (376, 188), "{}", s.name);
        }
    }
}
