//! `white` opens the board. `white mcp` lets an agent in. Both talk to the one White that runs for this person,
//! and start it if it does not.

mod agent;
mod arrange;
mod ask;
mod chalk;
mod check;
mod connect;
mod change;
mod clean;
mod desk;
mod door;
mod draw;
mod files;
mod frame;
mod home;
mod house;
mod hub;
mod icons;
mod inside;
mod look;
mod map;
mod merge;
mod model;
mod order;
mod name;
mod page;
#[cfg(test)]
mod page_tests;
mod paint;
mod paste;
mod pdf;
mod rich;
mod route;
mod start;
mod store;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod chalk_tests;
mod table;
mod tools;
mod unfold;
#[cfg(test)]
mod unfold_tests;
mod voice;
mod web;
mod window;
mod words;

use name::{LANGUAGE, NAME, PROGRAM};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::net::TcpListener;

const PORT: u16 = 4747;
fn help() -> String {
    format!(
        "\
{NAME}, a whiteboard you and an AI agent use at the same time.

  {PROGRAM}                 open the board you had last, or a new one
  {PROGRAM} <file>          open one board file, or start a new one there
  {PROGRAM} <folder>        the boards about this folder. --here keeps them in the folder, for everybody who has it
  {PROGRAM} stop            save and stop. It also stops by itself half an hour after the last tab is closed

For agents and scripts:
  {PROGRAM} connect         make {NAME} a tool of Claude Code and Codex. It asks before it changes anything
  {PROGRAM} mcp             what an agent program starts, once for all boards (MCP over stdin and stdout)
  {PROGRAM} draw [file]     draw the lines of {LANGUAGE} that come in, as they come in
  {PROGRAM} look [file]     print the board in {LANGUAGE}
  {PROGRAM} map <folder>    print a picture of a codebase in 10 to 20 boxes. --deeper <part> opens one of them
  {PROGRAM} frameworks      standard forms to fill in: contract, decision, architecture and more. --help says how

  --app                 open it in a window of its own
  --no-open             only print the address
  --port <number>       use this port instead of {PORT} or the next free one
  --voice-model <file>  a whisper.cpp model for talking to the board, instead of one it finds itself
  --project <name>, --page <name>    with mcp, draw and look: which board, if not the one in view
  --new                 with draw and --page: make that page
  --as <name>           with draw and look: who is asking, so the person knows
  --wait <seconds>      with mcp: how long this agent lets one call take
  --places, --open, --in <section>   with look: with positions, only what is open, only one section or the inside of a box
  --order               with look: how tidy it is, from 0 to 100, and what costs points
  --level <number>      with look: 2 also says what is inside each box, 3 goes deeper
  --framework <words>   with look: the standard form for what you want to make
  --version, --help

{PROGRAM} draw <<< 'Idea -> Try it -> Ship it'"
    )
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Do {
    Open,
    Mcp,
    Draw,
    Look,
    Stop,
    Connect,
    /// The running White itself. Started by the others.
    Serve,
}

struct Asked {
    what: Do,
    file: Option<PathBuf>,
    port: Option<u16>,
    app: bool,
    show: bool,
    here: bool,
    wait: Option<f64>,
    project: Option<String>,
    /// With `mcp`, from White itself: who this agent is and which page it was called to.
    called: Option<String>,
    /// For `look` and `draw`: the same words as in the tools.
    look: Vec<(&'static str, String)>,
    /// Passed on to the running White when it is started.
    more: Vec<String>,
}

fn read_args(mut args: impl Iterator<Item = String>) -> Result<Option<Asked>, String> {
    let mut asked = Asked { what: Do::Open, file: None, port: None, app: false, show: true, here: false, wait: None, project: None, called: None, look: vec![], more: vec![] };
    let mut words = vec![];
    while let Some(a) = args.next() {
        let mut next = |what: &str| args.next().ok_or(format!("{a} needs {what}"));
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--version" | "-V" => {
                println!("{PROGRAM} {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--port" => asked.port = Some(next("a number")?.parse().map_err(|_| "--port needs a number")?),
            "--app" => asked.app = true,
            "--no-open" => asked.show = false,
            "--here" => asked.here = true,
            "--voice-model" => {
                let file = next("a file")?;
                voice::use_model(file.clone().into());
                asked.more = vec![a, std::path::absolute(&file).map_or(file, |f| f.display().to_string())];
            }
            "--wait" => asked.wait = Some(next("seconds")?.parse().map_err(|_| "--wait needs a number of seconds")?),
            "--project" => asked.project = Some(next("a name or a folder")?),
            "--ask" => asked.called = Some(next("a page")?),
            "--page" => asked.look.push(("page", next("a name")?)),
            "--new" => asked.look.push(("new", "true".into())),
            "--as" => asked.look.push(("as", next("a name")?)),
            "--in" => asked.look.push(("in", next("a section")?)),
            "--framework" => asked.look.push(("framework", next("what you want to make")?)),
            "--level" => asked.look.push(("level", next("a number, or all")?)),
            "--places" => asked.look.push(("places", "true".into())),
            "--open" => asked.look.push(("open", "true".into())),
            "--order" => asked.look.push(("order", "true".into())),
            a if a.starts_with("--") => return Err(format!("There is no option {a}. Try --help.")),
            _ => words.push(a),
        }
    }
    let what = match words.first().map(String::as_str) {
        Some("mcp") => Do::Mcp,
        Some("connect") => Do::Connect,
        Some("draw") => Do::Draw,
        Some("look") => Do::Look,
        Some("stop") => Do::Stop,
        Some("serve") => Do::Serve,
        _ => Do::Open,
    };
    if what != Do::Open {
        asked.what = what;
        words.remove(0);
    }
    match words.len() {
        0 => Ok(Some(asked)),
        1 => {
            asked.file = Some(words.remove(0).into());
            Ok(Some(asked))
        }
        _ => Err("Give one file. If its name has spaces, put it in quotes.".into()),
    }
}

/// The full path of a folder or a board file, also for a file that does not exist yet.
fn full_path(file: &Path) -> Result<PathBuf, String> {
    if file.is_dir() {
        return file.canonicalize().map_err(|e| e.to_string());
    }
    // `plan` finds plan.board.json, and plan.json from before that ending was used.
    let named = |end: &str| {
        let mut name = file.as_os_str().to_os_string();
        name.push(end);
        PathBuf::from(name)
    };
    let short = file.extension().is_none();
    let known = [file.to_path_buf()].into_iter().chain(short.then(|| [named(".board.json"), named(".json")]).into_iter().flatten());
    if let Some(p) = known.into_iter().find_map(|f| f.canonicalize().ok().filter(|p| p.is_file())) {
        return Ok(p);
    }
    let folder = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let folder = folder.canonicalize().map_err(|_| format!("There is no folder {}", folder.display()))?;
    let mut name = file.file_name().ok_or("That is not a file name")?.to_os_string();
    if short {
        name.push(".board.json");
    }
    Ok(folder.join(name))
}

async fn stop_asked() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let [mut int, mut term, mut hang] = [SignalKind::interrupt(), SignalKind::terminate(), SignalKind::hangup()].map(|k| signal(k).expect("signals work"));
        loop {
            // The terminal it was started from may close. That is no reason to stop.
            tokio::select! { _ = int.recv() => return, _ = term.recv() => return, _ = hang.recv() => {} }
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

async fn listen(asked: Option<u16>, before: Option<u16>) -> Result<TcpListener, String> {
    if let Some(p) = asked {
        return TcpListener::bind(("127.0.0.1", p)).await.map_err(|e| format!("Cannot use port {p}: {e}"));
    }
    // The one that made way may need a moment to let go of its port, and open tabs know that one.
    for _ in 0..if before.is_some() { 60 } else { 0 } {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", before.unwrap_or(PORT))).await {
            return Ok(l);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for p in (PORT..PORT + 50).chain([0]) {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", p)).await {
            return Ok(l);
        }
    }
    Err("There is no free port.".into())
}

/// The one White that holds all boards, until it is told to stop or nobody uses it any more.
async fn serve(home: home::Home, port: Option<u16>) -> Result<(), String> {
    let Some(held) = door::hold(&home)? else { return Err(format!("{NAME} is running already.")) };
    let old = door::before(&home);
    let listener = listen(port, old.as_ref().map(|o| o.port)).await?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let (version, built) = door::stamp();
    let key = old.filter(|o| o.port == port).map_or_else(door::secret, |o| o.key);
    let me = door::Running { port, key: key.clone(), pid: std::process::id(), version, built, left: 0 };
    let house = house::House::new(home.clone(), key);
    house.listens_on(port);
    door::write_note(&home, &me).map_err(|e| format!("Cannot write into {}: {e}", home.data.display()))?;
    println!("{NAME} is at http://127.0.0.1:{port}");
    let app = web::router(house.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await });
    let tending = {
        let house = house.clone();
        async move {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let h = house.clone();
                let _ = tokio::task::spawn_blocking(move || h.tend()).await;
                if house.is_idle() {
                    return;
                }
            }
        }
    };
    tokio::select! { () = stop_asked() => {}, () = house.stop.notified() => {}, () = tending => {} }
    // First nobody can change anything any more, then everything is saved, and only then somebody else may start.
    server.abort();
    let _ = server.await;
    let troubles = tokio::task::spawn_blocking({
        let house: Arc<house::House> = house.clone();
        move || house.close()
    })
    .await
    .unwrap_or_default();
    door::leave(&home, &me, house.for_newer.load(Ordering::Relaxed));
    drop(held);
    if troubles.is_empty() { Ok(()) } else { Err(troubles.join("\n")) }
}

async fn run(asked: Asked) -> Result<(), String> {
    let home = home::Home::find()?;
    let file = asked.file.as_deref().map(full_path).transpose()?;
    let folder = std::env::current_dir().ok();
    let answer = |r: Result<Vec<u8>, door::Lost>| match r {
        Ok(a) => Ok(String::from_utf8_lossy(&a).into_owned()),
        Err(door::Lost::No(why)) => Err(why),
        Err(_) => Err(format!("{NAME} does not answer.")),
    };
    let words = || -> String {
        let folder = folder.iter().map(|f| ("folder", f.display().to_string()));
        let more = file.iter().map(|f| ("file", f.display().to_string())).chain(asked.project.iter().map(|p| ("project", p.clone())));
        folder.chain(more).chain(asked.look.iter().cloned()).map(|(k, v)| format!("&{k}={}", door::encode(&v))).collect()
    };
    match asked.what {
        Do::Serve => serve(home, asked.port).await,
        Do::Connect => connect::connect().await,
        Do::Mcp => {
            let start = house::Start { folder, project: asked.project, file };
            agent::serve(home, start, asked.wait, asked.more, asked.called).await
        }
        Do::Stop => match door::running(&home) {
            Some(r) => {
                let asked = tokio::time::timeout(Duration::from_secs(6), door::ask(&r, "POST", "/stop", None)).await;
                if asked.is_err() {
                    // It holds the lock, so it is there, but it does not answer. Asking again would not help either.
                    door::end(&r)?;
                    println!("{NAME} did not answer any more, so it was ended. Everything is there up to its last save.");
                    return Ok(());
                }
                let _ = answer(asked.unwrap_or(Ok(vec![])));
                for _ in 0..200 {
                    if door::running(&home).is_none() {
                        return Ok(());
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(format!("{NAME} is still saving."))
            }
            None => {
                println!("{NAME} is not running.");
                Ok(())
            }
        },
        Do::Look => {
            // A file that nobody has open can be read without starting anything.
            if let (Some(f), None) = (&file, door::running(&home)) {
                if !f.is_dir() {
                    if !f.exists() {
                        return Err(format!("There is no board {}", f.display()));
                    }
                    let (keeper, saved) = store::Keeper::open(f)?;
                    let args = asked.look.iter().map(|(k, v)| (k.to_string(), Value::from(v.as_str()))).collect();
                    let hands = tools::Hands { hub: hub::Hub::new(keeper, saved, "") };
                    println!("{}", hands.look(&web::visitor(None), &args)?);
                    return Ok(());
                }
            }
            if let Some(f) = file.as_ref().filter(|f| !f.exists()) {
                return Err(format!("There is no board {}", f.display()));
            }
            let r = door::reach(&home, asked.port, &asked.more).await?;
            println!("{}", answer(door::ask(&r, "GET", &format!("/look?{}", &words()[1..]), None).await)?);
            Ok(())
        }
        Do::Draw => {
            let r = door::reach(&home, asked.port, &asked.more).await?;
            door::pour(&r, &format!("/lines?{}", &words()[1..])).await
        }
        Do::Open => {
            let r = door::reach(&home, asked.port, &asked.more).await?;
            let ask = json!({ "path": file.as_ref().map(|f| f.display().to_string()), "here": asked.here });
            let opened: Value = serde_json::from_str(&answer(door::ask(&r, "POST", "/open", Some(&ask)).await)?).map_err(|e| e.to_string())?;
            let ticket = answer(door::ask(&r, "POST", "/ticket", None).await)?;
            let address = format!("http://127.0.0.1:{}/p/{}", r.port, opened["page"].as_str().unwrap_or(""));
            println!("{}, kept in {}", opened["title"].as_str().unwrap_or(""), opened["file"].as_str().unwrap_or(""));
            if asked.show {
                let there = window::open(&format!("{address}#t={ticket}"), asked.app);
                println!("{address}");
                return there;
            }
            println!("{address}#t={ticket}\nThis address works once, within a minute.");
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    if let Some(done) = map::command().or_else(frame::command) {
        return done;
    }
    let asked = match read_args(std::env::args().skip(1)) {
        Ok(Some(a)) => a,
        Ok(None) => {
            println!("{}", help());
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("a runtime");
    let result = runtime.block_on(run(asked));
    // Reading stdin cannot be interrupted, so do not wait for it.
    runtime.shutdown_background();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
