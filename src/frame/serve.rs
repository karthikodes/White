//! Frameworks for agents, for the command line and for the page.

use super::{FORMS, Form, Is, Library, Standing, advice, find, from_board, own_folder, project_folder, read, save, standing};
use crate::chalk::Reader;
use crate::house::{House, INSIDE};
use crate::hub::{Draw, Hub, State, Who};
use crate::name::PROGRAM;
use crate::web::Page;
use axum::Router;
use axum::extract::{Query, State as With};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use rmcp::model::Tool;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

/// `WHITE_FRAMEWORKS=off` leaves all of it out, for those who do not want it and to measure what it brings.
fn on() -> bool {
    std::env::var("WHITE_FRAMEWORKS").as_deref() != Ok("off")
}

/// What every agent reads on every turn, so each word has to earn its place.
const OFFER: &str = "for a plan, document, decision or architecture, look here first: say what you want to make and get its standard form";

/// Adds the way in to the `look` tool.
pub fn offer(tools: &mut [Tool]) {
    let Some(look) = tools.iter_mut().find(|t| t.name == "look").filter(|_| on()) else { return };
    let mut schema = (*look.input_schema).clone();
    schema["properties"]["framework"] = json!({ "type": "string", "description": OFFER });
    look.input_schema = Arc::new(schema);
}

/// The form as text for somebody who will draw it.
fn told(form: &Form, others: &[Arc<Form>]) -> String {
    let more = others.iter().take(2).map(|f| format!("{} ({})", f.name, f.about)).collect::<Vec<_>>();
    let mut out = vec![
        format!("{}: {}.", form.name, form.about.trim_end_matches('.')),
        "Draw it in one go, each part as a section with this name, and replace every <gap>. In a box stand a few words, as on a note, and never a whole \
         sentence: nobody reads a board full of them. What only the person can know, such as names, dates, prices and numbers, is a ? question in its part, never an invention. What you assume about them is a proposal, so say that it \
         is one. The same words in two parts are two things: an arrow means the one in its own part, and `Part / name` the one in another."
            .into(),
        form.body(),
    ];
    if !more.is_empty() {
        out.push(format!("--- Close to it: {}", more.join("; ")));
    }
    out.join("\n")
}

fn kinds(library: &Library) -> String {
    let line = |(kind, forms): &(&str, Vec<&Arc<Form>>)| format!("{kind}: {}", forms.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join("; "));
    library.kinds().iter().map(line).collect::<Vec<_>>().join("\n")
}

/// Answers `look` with `framework`, and remembers what this agent was given.
pub fn look(hub: &Hub, who: &Who, ask: &str) -> String {
    let library = Library::of_page(hub);
    let found = find(&library.forms, ask);
    let Some(best) = found.first() else {
        return format!("No framework fits \"{}\". There are these:\n{}", crate::change::short(ask, 60), kinds(&library));
    };
    let mut s = hub.state();
    if let Some(a) = s.agents.get_mut(&who.key) {
        a.forms.retain(|f| *f != best.key);
        a.forms.push(best.key.clone());
    }
    let there = s.board.solids().count();
    drop(s);
    let mut out = told(best, &found[1..]);
    if there > 0 {
        out += &format!("\n--- The board has {there} items already. Call look without framework to see them.");
    }
    out
}

/// After somebody drew: which form this board follows, and what is still open.
pub fn left(hub: &Hub, who: &Who) -> Option<String> {
    if !on() {
        return None;
    }
    let library = Library::of_page(hub);
    let s = hub.state();
    let given = s.agents.get(&who.key).map(|a| a.forms.clone()).unwrap_or_default();
    let share = |f: &Arc<Form>, s: &State| standing(f, &s.board, &s.title).share(f);
    let known: Vec<&Arc<Form>> = given.iter().rev().chain([&s.board.form]).filter_map(|k| library.get(k)).collect();
    let mut best: Option<(f64, &Arc<Form>)> = None;
    for f in known {
        let share = share(f, &s);
        if share > best.map_or(0.0, |b| b.0) {
            best = Some((share, f));
        }
    }
    // Drawn from the command line, where nobody remembers who looked. Most of the parts have to be there.
    if given.is_empty() && best.is_none() {
        let fits = library.forms.iter().filter(|f| f.parts.len() > 2).map(|f| (share(f, &s), f)).filter(|b| b.0 > 0.7);
        best = fits.max_by(|a, b| a.0.total_cmp(&b.0));
    }
    let (_, form) = best?;
    let line = standing(form, &s.board, &s.title).line(form);
    drop(s);
    hub.follow(&form.key);
    Some(line)
}

/// The rows of every form, for the layout. Those that this agent has asked for, or that the board follows, are sure.
pub fn rows(hub: &Hub, who: &str) -> Vec<crate::page::Rows> {
    if !on() {
        return vec![];
    }
    let library = Library::of_page(hub);
    let s = hub.state();
    let asked = s.agents.get(who).map(|a| a.forms.clone()).unwrap_or_default();
    let sure = |f: &Form| asked.contains(&f.key) || s.board.form == f.key;
    library.forms.iter().filter(|f| !f.rows.is_empty()).map(|f| crate::page::Rows { sure: sure(f), rows: f.rows.clone() }).collect()
}

/// For `look` at a board that follows a form.
pub fn words(s: &State, hub: &Hub) -> Option<String> {
    if s.board.form.is_empty() || !on() {
        return None;
    }
    let library = Library::of_page(hub);
    let form = library.get(&s.board.form)?;
    let stand = standing(form, &s.board, &s.title);
    let (done, of) = stand.done(form);
    let more = if done < of { format!(" look with framework \"{}\" says what belongs in them.", form.name) } else { String::new() };
    Some(stand.line(form) + &more)
}

// On the command line

const HELP: &str = "Use: frameworks                          all of them, by kind
     frameworks <what you want to make>    the one that fits, in plain words
     frameworks --check <file>             is this file right?
     frameworks --save <board> [name]      a new one from a good board, for you. With --project for everybody in this project";

/// `<program> frameworks`, if that is what was asked for.
pub fn command() -> Option<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("frameworks") {
        return None;
    }
    let (options, words): (Vec<&str>, Vec<&str>) = args[1..].iter().map(String::as_str).partition(|a| a.starts_with("--"));
    let done = match options.first() {
        None if words.is_empty() => Ok(list()),
        None => search(&words.join(" ")),
        Some(&"--check") if !words.is_empty() => check(&words),
        Some(&"--save") | Some(&"--project") if options.contains(&"--save") && !words.is_empty() => keep(words[0], &words[1..].join(" "), options.contains(&"--project")),
        _ => Err(HELP.replace("Use: ", &format!("Use: {PROGRAM} ")).replace("     frameworks", &format!("     {PROGRAM} frameworks"))),
    };
    Some(match done {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(text) => {
            eprintln!("{text}");
            ExitCode::FAILURE
        }
    })
}

fn here() -> Library {
    Library::here()
}
fn broken(library: &Library) -> String {
    library.broken.iter().map(|b| format!("\nLeft out {b}")).collect()
}

fn list() -> String {
    let library = here();
    let mut out = vec![];
    for (kind, forms) in library.kinds() {
        out.push(format!("{kind}"));
        out.extend(forms.iter().map(|f| format!("  {:<24}{}{}", f.name, f.about, if f.from == "built in" { String::new() } else { format!(" ({})", f.from) })));
    }
    out.join("\n") + &broken(&library)
}

fn search(ask: &str) -> Result<String, String> {
    let library = here();
    let found = find(&library.forms, ask);
    let best = found.first().ok_or_else(|| format!("No framework fits \"{ask}\". There are these:\n{}{}", kinds(&library), broken(&library)))?;
    Ok(format!("{}\n--- Source: {}. Licence: {}{}", told(best, &found[1..]), best.source, best.licence, broken(&library)))
}

fn check(files: &[&str]) -> Result<String, String> {
    let (mut out, mut bad) = (vec![], false);
    for file in files {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
        let key = Path::new(file).file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string());
        match read(&key, &text) {
            Ok(form) => {
                let must = form.parts.iter().filter(|p| !p.optional).count();
                out.push(format!("{file}: {}, {} parts, {must} of them needed", form.name, form.parts.len()));
                out.extend(advice(&form, &text).into_iter().map(|a| format!("  {a}")));
            }
            Err(wrong) => {
                bad = true;
                out.extend(wrong.iter().map(|(n, m)| if *n == 0 { format!("{file}: {m}") } else { format!("{file} line {n}: {m}") }));
            }
        }
    }
    if bad { Err(out.join("\n")) } else { Ok(out.join("\n")) }
}

fn keep(file: &str, name: &str, project: bool) -> Result<String, String> {
    let path = [file.to_string(), format!("{file}.board.json"), format!("{file}.json")].into_iter().map(PathBuf::from).find(|p| p.is_file());
    let path = path.ok_or(format!("There is no board {file}"))?;
    let saved = crate::store::read(&std::fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?).map_err(|e| format!("Cannot open {file}: {e}"))?;
    let title = if saved.title.is_empty() { crate::store::stem(&path) } else { saved.title };
    let library = here();
    let name = if name.is_empty() { title.split(':').next().unwrap_or("").trim() } else { name };
    let text = from_board(&saved.board, &title, name, library.get(&saved.board.form).map(|f| &**f))?;
    let folder = if project {
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        // Only a project that uses White already: a new folder in a repository is the person's decision.
        project_folder(&here).or_else(|| here.ancestors().map(|a| a.join(INSIDE)).find(|p| p.is_dir()).map(|p| p.join(FORMS)))
            .ok_or("There is no .white folder here. Make one, and run this again.")?
    } else {
        own_folder().ok_or("I cannot find your home folder.")?
    };
    let path = save(&folder, name, &text)?;
    Ok(format!("Saved as {}. It has words from this board in it, so read it before you share it.", path.display()))
}

// For the page

/// The way a board stands with its form, for the mark beside the title.
fn stand_wire(form: &Form, stand: &Standing) -> Value {
    let (done, of) = stand.done(form);
    let word = |is: Is| match is {
        Is::Done => "done",
        Is::Empty => "empty",
        Is::Thin => "thin",
        Is::Waiting => "waiting",
    };
    let parts = stand.parts.iter().map(|s| {
        let p = &form.parts[s.part];
        json!({ "name": p.name, "is": word(s.is), "sections": s.sections, "items": s.items, "open": s.open, "least": p.least, "optional": p.optional, "ask": p.question() })
    });
    json!({ "key": form.key, "name": form.name, "done": done, "of": of, "line": stand.line(form), "gaps": stand.gaps, "parts": parts.collect::<Vec<_>>() })
}

fn board_wire(hub: &Hub, library: &Library) -> Value {
    let s = hub.state();
    library.get(&s.board.form).map_or(Value::Null, |f| stand_wire(f, &standing(f, &s.board, &s.title)))
}

fn form_wire(f: &Form) -> Value {
    let parts = f.parts.iter().map(|p| json!({ "name": p.name, "ask": p.question(), "least": p.least, "most": p.most, "joined": p.joined, "optional": p.optional }));
    json!({ "key": f.key, "name": f.name, "kind": f.kind, "use": f.about, "words": f.words, "source": f.source, "licence": f.licence, "from": f.from, "parts": parts.collect::<Vec<_>>() })
}

/// `GET /frameworks`: all of them, and how this board stands. With `?find=` only those that fit, best first.
async fn all(Page(hub): Page, Query(q): Query<HashMap<String, String>>) -> Response {
    let library = Library::of_page(&hub);
    let forms = match q.get("find").filter(|f| !f.trim().is_empty()) {
        Some(ask) => find(&library.forms, ask),
        None => library.forms.clone(),
    };
    let forms: Vec<Value> = forms.iter().map(|f| form_wire(f)).collect();
    axum::Json(json!({ "frameworks": forms, "board": board_wire(&hub, &library), "broken": library.broken })).into_response()
}

/// `GET /frameworks/board`: only how this board stands, or null. Small enough to ask after every change.
async fn board(Page(hub): Page) -> Response {
    axum::Json(board_wire(&hub, &Library::of_page(&hub))).into_response()
}

/// `POST /frameworks/start` with `{key, me, name, x, y}`: the empty parts on the board, as one step of this person.
async fn start(Page(hub): Page, axum::Json(ask): axum::Json<Value>) -> Response {
    let word = |k: &str| ask[k].as_str().unwrap_or("").to_string();
    let library = Library::of_page(&hub);
    let Some(form) = library.get(&word("key")) else { return (StatusCode::NOT_FOUND, "There is no such framework.").into_response() };
    let who = Who { key: format!("person:{}", word("me")), name: word("name"), agent: false };
    // A board with something on it keeps its title.
    hub.follow(&form.key);
    let empty = hub.state().board.items.is_empty();
    let mut reader = Reader::default();
    let start = form.start();
    let lines = reader.number(if empty { &start } else { start.split_once('\n').map_or("", |s| s.1) });
    let drawn = hub.draw(&who, &mut reader, lines, Draw { at: ask["x"].as_f64().zip(ask["y"].as_f64()), ..Default::default() });
    axum::Json(json!({ "made": drawn.report.added, "board": board_wire(&hub, &library) })).into_response()
}

/// `POST /frameworks/save` with `{name}`: a new form of this person's from this board.
async fn keep_board(With(house): With<Arc<House>>, Page(hub): Page, axum::Json(ask): axum::Json<Value>) -> Response {
    let made = {
        let s = hub.state();
        let library = Library::of_page(&hub);
        let name = ask["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&s.title).to_string();
        from_board(&s.board, &s.title, &name, library.get(&s.board.form).map(|f| &**f)).map(|t| (name, t))
    };
    match made.and_then(|(name, text)| save(&house.home.boards.join(FORMS), &name, &text)) {
        Ok(path) => axum::Json(json!({ "path": path.display().to_string() })).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
    }
}

pub fn routes() -> Router<Arc<House>> {
    Router::new()
        .route("/frameworks", get(all))
        .route("/frameworks/board", get(board))
        .route("/frameworks/start", post(start))
        .route("/frameworks/save", post(keep_board))
}
