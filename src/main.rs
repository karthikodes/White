//! `white` opens the board. `white mcp` lets an agent in. Both talk to the one White that runs for this person,
//! and start it if it does not.

#[cfg(target_env = "musl")]
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod agent;
mod arrange;
mod ask;
#[cfg(target_os = "macos")]
mod bundle;
mod cage;
mod compact;
mod chalk;
mod chart;
#[cfg(test)]
mod chart_tests;
mod check;
mod connect;
mod change;
mod clean;
mod desk;
mod door;
mod draw;
mod echarts;
#[cfg(test)]
mod echarts_tests;
mod facts;
mod files;
mod frame;
mod free;
mod home;
mod house;
mod hub;
mod icons;
mod inside;
mod kin;
mod label;
mod look;
mod map;
mod merge;
mod model;
mod office;
mod order;
mod name;
mod page;
#[cfg(test)]
mod page_tests;
mod paint;
mod palette;
mod paste;
mod pdf;
mod picture;
mod plot;
mod rich;
mod rescue;
mod route;
mod setup;
#[cfg(target_os = "macos")]
mod shell;
mod snug;
mod start;
mod store;
mod swap;
#[cfg(test)]
mod swap_tests;
#[cfg(test)]
mod shares_tests;
#[cfg(test)]
mod compact_tests;
#[cfg(test)]
mod free_tests;
#[cfg(test)]
mod facts_tests;
#[cfg(test)]
mod signs_tests;
mod styles;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod chalk_tests;
#[cfg(test)]
mod flow_tests;
mod table;
mod tools;
mod unfold;
#[cfg(test)]
mod unfold_tests;
mod voice;
mod web;
mod window;
#[cfg(windows)]
mod windows;
mod wise;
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
  {PROGRAM} <file>          open one board file, or start a new one there: plan.board.json. Plan alone opens one that is there
  {PROGRAM} <folder>        the boards about this folder. --here keeps them in the folder, for everybody who has it
  {PROGRAM} app [folder]    on a Mac: make {NAME}.app there, a small app for the Dock that is this same program
  {PROGRAM} stop            save and stop. It also stops by itself half an hour after the last tab is closed

For agents and scripts:
  {PROGRAM} setup           the welcome again. Or its answers without the page: --look auto, day, night or notebook, --ideas suggest or draw,
                        --with claude, codex or nobody, --connect claude or codex, --first 'what you are working on'
  {PROGRAM} connect         make {NAME} a tool of Claude Code and Codex. It asks before it changes anything
  {PROGRAM} mcp             what an agent program starts, once for all boards (MCP over stdin and stdout)
  {PROGRAM} draw [file]     draw the lines of {LANGUAGE} that come in, as they come in
  {PROGRAM} look [file]     print the board in {LANGUAGE}
  {PROGRAM} export <file or folder> --to docx    a Word document. Also xlsx, pptx, md, mmd (Mermaid), pdf, png and svg.
                        A folder gives all boards of the project in one file. It is written beside the board, or with
                        --out <file> where you say. --in <box> takes what is inside one box, --level 2 also opens what is in it,
                        --look day, night or notebook is for png and svg
  {PROGRAM} picture <file>  lines of {LANGUAGE} in, a picture beside them out, and no board is kept: {PROGRAM} picture plan.chalk
                        --to png (that is what it is without a word), svg or pdf, --out <file>, --look day, night or notebook,
                        --level 2 for what is in the boxes too, --phone for a tall one. Without a file it reads what comes in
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
  --version, --help      also as {PROGRAM} help

{PROGRAM} draw <<< 'Idea -> Try it -> Ship it'"
    )
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Do {
    Open,
    Mcp,
    Draw,
    Look,
    /// A board or a project as a document or a picture, into a file.
    Export,
    /// Lines in, a picture out, and no board.
    Picture,
    Stop,
    Connect,
    /// The welcome again, or its answers without the page.
    Setup,
    /// The running White itself. Started by the others.
    Serve,
    /// On a Mac: a window of its own, and the app that opens it.
    Window,
    App,
}

impl Do {
    /// Its word, and the options it knows. Those that start White also know its port and its model for talking.
    fn knows(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Do::Open | Do::Window => ("", &["--app", "--no-open", "--here", "--port", "--voice-model"]),
            Do::Mcp => ("mcp", &["--project", "--wait", "--plugin", "--ask", "--port", "--voice-model"]),
            Do::Draw => ("draw", &["--project", "--page", "--new", "--as", "--port", "--voice-model"]),
            Do::Look => ("look", &["--project", "--page", "--as", "--in", "--places", "--open", "--order", "--level", "--framework", "--port", "--voice-model"]),
            Do::Export => ("export", &["--to", "--out", "--in", "--level", "--look", "--port", "--voice-model"]),
            Do::Picture => ("picture", &["--to", "--out", "--look", "--level", "--phone"]),
            Do::Setup => ("setup", &["--look", "--ideas", "--with", "--connect", "--first", "--app", "--no-open", "--port", "--voice-model"]),
            Do::Stop => ("stop", &["--anyway"]),
            Do::Serve => ("serve", &["--port", "--voice-model"]),
            Do::Connect => ("connect", &[]),
            Do::App => ("app", &[]),
        }
    }
    fn check(self, given: &[String]) -> Result<(), String> {
        let (word, known) = self.knows();
        let Some(wrong) = given.iter().find(|g| !known.contains(&g.as_str())) else { return Ok(()) };
        let command = format!("{PROGRAM} {word}");
        // Two are only for the programs that start this one.
        let said: Vec<&str> = known.iter().copied().filter(|k| !["--plugin", "--ask"].contains(k)).collect();
        let said = if said.is_empty() { "It takes no options".into() } else { format!("It knows {}", said.join(", ")) };
        Err(format!("`{}` does not know {wrong}. {said}.", command.trim_end()))
    }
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
    /// For `export`: as what, and into which file.
    to: Option<String>,
    out: Option<PathBuf>,
    /// For `picture`: tall and narrow.
    phone: bool,
    /// For `setup`: the answers.
    setup: Vec<(&'static str, String)>,
    /// For `stop`: also if something would be lost.
    anyway: bool,
    /// For `mcp`: Claude Code started it for the plugin.
    plugin: bool,
    /// Passed on to the running White when it is started.
    more: Vec<String>,
}

fn read_args(mut args: impl Iterator<Item = String>) -> Result<Option<Asked>, String> {
    let mut asked = Asked { what: Do::Open, file: None, port: None, app: false, show: true, here: false, wait: None, project: None, called: None, look: vec![], setup: vec![], plugin: false, anyway: false, to: None, out: None, phone: false, more: vec![] };
    let (mut words, mut given) = (vec![], vec![]);
    while let Some(a) = args.next() {
        if a.starts_with("--") {
            given.push(a.clone());
        }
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
            "--anyway" => asked.anyway = true,
            "--phone" => asked.phone = true,
            "--voice-model" => {
                let file = next("a file")?;
                voice::use_model(file.clone().into());
                asked.more = vec![a, std::path::absolute(&file).map_or(file, |f| f.display().to_string())];
            }
            "--plugin" => asked.plugin = true,
            "--wait" => asked.wait = Some(next("seconds")?.parse().map_err(|_| "--wait needs a number of seconds")?),
            "--look" => asked.setup.push(("look", next("auto, day, night or notebook")?)),
            "--ideas" => asked.setup.push(("ideas", next("suggest or draw")?)),
            "--with" => asked.setup.push(("with", next("claude, codex or nobody")?)),
            "--connect" => asked.setup.push(("connect", next("claude or codex")?)),
            "--first" => asked.setup.push(("first", next("a few words")?)),
            "--project" => asked.project = Some(next("a name or a folder")?),
            "--ask" => asked.called = Some(next("a page")?),
            "--to" => asked.to = Some(next("docx, xlsx, pptx, md, mmd, pdf, png or svg")?),
            "--out" => asked.out = Some(next("a file")?.into()),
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
        Some("help") => return Ok(None),
        Some("mcp") => Do::Mcp,
        Some("connect") => Do::Connect,
        Some("setup") => Do::Setup,
        Some("draw") => Do::Draw,
        Some("look") => Do::Look,
        Some("export") => Do::Export,
        Some("picture") => Do::Picture,
        Some("stop") => Do::Stop,
        Some("serve") => Do::Serve,
        Some("window") if cfg!(target_os = "macos") => Do::Window,
        Some("app") if cfg!(target_os = "macos") => Do::App,
        _ => Do::Open,
    };
    if what != Do::Open {
        asked.what = what;
        words.remove(0);
    }
    what.check(&given)?;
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
        return home::true_name(file).map_err(|e| e.to_string());
    }
    // `plan` finds plan.board.json, and plan.json from before that ending was used.
    let named = |end: &str| {
        let mut name = file.as_os_str().to_os_string();
        name.push(end);
        PathBuf::from(name)
    };
    let short = file.extension().is_none();
    let known = [file.to_path_buf()].into_iter().chain(short.then(|| [named(".board.json"), named(".json")]).into_iter().flatten());
    if let Some(p) = known.into_iter().filter(|f| swap::is_there(f)).find_map(|f| home::true_name(&f).ok().filter(|p| p.is_file())) {
        return Ok(p);
    }
    let folder = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let folder = home::true_name(folder).map_err(|_| format!("There is no folder {}", folder.display()))?;
    let mut name = file.file_name().ok_or("That is not a file name")?.to_os_string();
    if short {
        name.push(".board.json");
    }
    Ok(folder.join(name))
}

/// Somebody at the keyboard, or the system, which waits only a few seconds.
#[derive(PartialEq)]
enum End {
    Key,
    System,
}

/// Hears what asks this program to end from outside.
struct Ends {
    #[cfg(unix)]
    signals: [tokio::signal::unix::Signal; 3],
}
impl Ends {
    #[cfg(unix)]
    fn new() -> Ends {
        use tokio::signal::unix::{SignalKind, signal};
        Ends { signals: [SignalKind::interrupt(), SignalKind::terminate(), SignalKind::hangup()].map(|k| signal(k).expect("signals work")) }
    }
    #[cfg(unix)]
    async fn next(&mut self) -> End {
        let [int, term, hang] = &mut self.signals;
        loop {
            // The terminal it was started from may close. That is no reason to stop.
            tokio::select! { _ = int.recv() => return End::Key, _ = term.recv() => return End::System, _ = hang.recv() => {} }
        }
    }
    #[cfg(windows)]
    fn new() -> Ends {
        Ends {}
    }
    /// The window it runs in is closed, or the computer goes off.
    #[cfg(windows)]
    async fn next(&mut self) -> End {
        use tokio::signal::windows::{ctrl_c, ctrl_close, ctrl_shutdown};
        let (Ok(mut c), Ok(mut close), Ok(mut off)) = (ctrl_c(), ctrl_close(), ctrl_shutdown()) else { return std::future::pending().await };
        tokio::select! { _ = c.recv() => End::Key, _ = close.recv() => End::System, _ = off.recv() => End::System }
    }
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
    let _ = std::io::Write::write_all(&mut std::io::stdout(), format!("{NAME} is at http://127.0.0.1:{port}\n").as_bytes());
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
    let (mut ends, mut warned) = (Ends::new(), false);
    tokio::pin!(tending);
    loop {
        tokio::select! {
            end = ends.next() => {
                let lost = house.only_in_memory();
                if end == End::Key && !warned && !lost.is_empty() {
                    home::log(format_args!("This would be lost:\n{}\nPress Ctrl+C again to end {NAME} anyway.", lost.join("\n")));
                    warned = true;
                    continue;
                }
                // A disk that hangs, or a second Ctrl+C, does not hold up anybody.
                tokio::spawn(async move {
                    tokio::select! { () = tokio::time::sleep(Duration::from_secs(5)) => {}, _ = ends.next() => {} }
                    home::log(format_args!("{NAME} ends before everything is saved."));
                    std::process::exit(1);
                });
            }
            () = house.stop.notified() => {}
            () = &mut tending => {}
        }
        break;
    }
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

/// Opens the board that is asked for in the running White, or in one that starts for it. Gives its address, the key that
/// works once, and what to say about it.
async fn opened(home: &home::Home, asked: &Asked, file: Option<&Path>) -> Result<(String, String, String), String> {
    let r = door::reach(home, asked.port, &asked.more).await?;
    let answer = |r: Result<Vec<u8>, door::Lost>| match r {
        Ok(a) => Ok(String::from_utf8_lossy(&a).into_owned()),
        Err(door::Lost::No(why)) => Err(why),
        Err(_) => Err(format!("{NAME} does not answer.")),
    };
    let ask = json!({ "path": file.map(|f| f.display().to_string()), "here": asked.here });
    let opened: Value = serde_json::from_str(&answer(door::ask(&r, "POST", "/open", Some(&ask)).await)?).map_err(|e| e.to_string())?;
    let ticket = answer(door::ask(&r, "POST", "/ticket", None).await)?;
    let address = format!("http://127.0.0.1:{}/p/{}", r.port, opened["page"].as_str().unwrap_or(""));
    Ok((address, ticket, format!("{}, kept in {}", opened["title"].as_str().unwrap_or(""), opened["file"].as_str().unwrap_or(""))))
}

/// A window of its own on a Mac. It never comes back from this: the window belongs to the main thread until it closes.
#[cfg(target_os = "macos")]
fn in_window(asked: Asked, runtime: tokio::runtime::Runtime) -> Result<(), String> {
    let home = home::Home::find()?;
    let file = asked.file.as_deref().map(full_path).transpose()?;
    let at = home.clone();
    shell::show(&home, move || runtime.block_on(opened(&at, &asked, file.as_deref())).map(|(address, ticket, _)| format!("{address}#t={ticket}")))
}
#[cfg(not(target_os = "macos"))]
fn in_window(_: Asked, _: tokio::runtime::Runtime) -> Result<(), String> {
    Err("Only on a Mac.".into())
}

/// The same from a terminal, which gets its prompt back.
fn window_beside() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).filter(|a| a != "--app").collect();
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = std::process::Command::new(me);
    c.arg("window").args(words).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c.spawn().map(|_| ()).map_err(|e| format!("The window did not open: {e}"))
}

fn make_app(folder: Option<PathBuf>) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let folder = folder.unwrap_or_else(|| ".".into()).canonicalize().map_err(|e| format!("There is no such folder: {e}"))?;
        let app = bundle::make(&folder, &std::env::current_exe().map_err(|e| e.to_string())?)?;
        println!("{} is made. Drag it into the Dock or into Applications, or throw it away: nothing else belongs to it.", app.display());
        return Ok(());
    }
    #[cfg(not(target_os = "macos"))]
    Err(format!("There is only a Mac app, and not for this folder {folder:?}. `{PROGRAM} --app` opens a window here."))
}

/// Which look a picture gets, and how many levels of it are seen, from the words on the command line.
fn how_seen(asked: &Asked, kind: &str, ask: &mut Value) -> Result<(), String> {
    if let Some((_, look)) = asked.setup.iter().find(|a| a.0 == "look") {
        if !["png", "svg"].contains(&kind) {
            return Err("--look is for png and svg. Everything else is made for white paper.".into());
        }
        if !["day", "night", "notebook"].contains(&look.as_str()) {
            return Err(format!("--look can be day, night or notebook, not {look}."));
        }
        ask["look"] = json!(look);
    }
    if let Some((_, level)) = asked.look.iter().find(|l| l.0 == "level") {
        ask["level"] = json!(if level == "all" { 99 } else { level.parse::<u64>().map_err(|_| "--level needs a number, or all")? });
    }
    Ok(())
}
/// What a file is called says what it is, unless it is said.
fn kind_of(asked: &Asked) -> Option<String> {
    asked.to.clone().or_else(|| Some(asked.out.as_deref()?.extension()?.to_str()?.to_string())).map(|k| k.to_lowercase())
}
/// Where a file goes when nobody says it: never over something that is there already.
fn free_name(folder: &Path, stem: &str, end: &str) -> PathBuf {
    (1..).map(|k| folder.join(if k == 1 { format!("{stem}.{end}") } else { format!("{stem} {k}.{end}") })).find(|p| !p.exists()).unwrap()
}

/// `white picture`: what is wrong with the lines goes to the side, and the only answer is where the picture is.
fn picture(asked: Asked) -> Result<(), String> {
    let kind = kind_of(&asked).unwrap_or("png".into());
    if !["png", "svg", "pdf"].contains(&kind.as_str()) {
        return Err(format!("A picture can be png, svg or pdf, not {kind}. For documents there is `{PROGRAM} export`."));
    }
    let mut ask = json!({ "kind": kind, "sharp": if asked.phone { 3 } else { 2 } });
    how_seen(&asked, &kind, &mut ask)?;
    let lines = match &asked.file {
        Some(f) => {
            let text = std::fs::read(f).map_err(|e| format!("Cannot read {}: {e}", f.display()))?;
            if store::read(&String::from_utf8_lossy(&text)).is_ok() {
                return Err(format!("{0} is a board and not lines of {LANGUAGE}. Its picture: {PROGRAM} export {0} --to {kind}", f.display()));
            }
            text
        }
        None if std::io::IsTerminal::is_terminal(&std::io::stdin()) => return Err(format!("Which lines? Give a file, such as `{PROGRAM} picture plan.chalk`, or send them in.")),
        None => {
            let mut text = vec![];
            std::io::Read::read_to_end(&mut std::io::stdin(), &mut text).map_err(|e| format!("Cannot read what comes in: {e}"))?;
            text
        }
    };
    let stem = asked.file.as_deref().and_then(Path::file_stem).map_or("picture".into(), |s| s.to_string_lossy().into_owned());
    let (bytes, said) = picture::of_lines(&String::from_utf8_lossy(&lines), &stem, asked.phone, &ask)?;
    said.iter().for_each(home::log);
    let to = asked.out.unwrap_or_else(|| free_name(asked.file.as_deref().and_then(Path::parent).unwrap_or(Path::new("")), &stem, &kind));
    std::fs::write(&to, bytes).map_err(|e| format!("Cannot write {}: {e}", to.display()))?;
    println!("{}", std::path::absolute(&to).unwrap_or(to).display());
    Ok(())
}

async fn run(asked: Asked) -> Result<(), String> {
    // Nothing is started and no folder of White is needed for this one.
    if asked.what == Do::Picture {
        return tokio::task::block_in_place(|| picture(asked));
    }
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
        Do::App => make_app(asked.file),
        // It has taken another way, in `main`.
        Do::Window | Do::Picture => Ok(()),
        Do::Connect => connect::connect().await,
        Do::Setup => {
            let r = door::reach(&home, asked.port, &asked.more).await?;
            let page = if asked.setup.is_empty() {
                None
            } else {
                let ask = |path: &'static str, body: Value| {
                    let r = &r;
                    async move { serde_json::from_str(&answer(door::ask(r, "POST", path, Some(&body)).await)?).map_err(|e| e.to_string()) }
                };
                let Some(page) = setup::from_terminal(&asked.setup, ask).await? else { return Ok(()) };
                Some(page)
            };
            if !asked.show {
                return Ok(());
            }
            let ticket = answer(door::ask(&r, "POST", "/ticket", None).await)?;
            let address = match page {
                Some(p) => format!("http://127.0.0.1:{}/p/{p}", r.port),
                None => format!("{}?setup", opened(&home, &asked, None).await?.0),
            };
            let there = window::open(&format!("{address}#t={ticket}"), asked.app);
            println!("{address}");
            there
        }
        Do::Mcp => {
            let start = house::Start { folder, project: asked.project, file };
            agent::serve(home, start, asked.wait, asked.more, asked.called, asked.plugin && connect::is_tool_of_claude()).await
        }
        Do::Stop => match door::running(&home) {
            Some(r) => {
                let asked = tokio::time::timeout(Duration::from_secs(6), door::ask(&r, "POST", if asked.anyway { "/stop?anyway" } else { "/stop" }, None)).await;
                if asked.is_err() {
                    // It holds the lock, so it is there, but it does not answer. Asking again would not help either.
                    door::end(&r)?;
                    println!("{NAME} did not answer any more, so it was ended. Everything is there up to its last save.");
                    return Ok(());
                }
                if let Ok(Err(door::Lost::No(why))) = asked {
                    return Err(format!("{why}\nTo end it all the same, and lose that: {PROGRAM} stop --anyway"));
                }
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
        Do::Export => {
            let file = file.ok_or("Which board? Give its file, or the folder of a project.")?;
            if !file.exists() {
                return Err(format!("There is no board {}", file.display()));
            }
            let kind = kind_of(&asked).ok_or("As what? Say --to docx, xlsx, pptx, md, mmd, pdf, png or svg.")?;
            let r = door::reach(&home, asked.port, &asked.more).await?;
            let opened: Value = serde_json::from_str(&answer(door::ask(&r, "POST", "/open", Some(&json!({ "path": file.display().to_string() }))).await)?).map_err(|e| e.to_string())?;
            if !["pdf", "png", "svg"].contains(&kind.as_str()) && !office::KINDS.iter().any(|k| k.0 == kind) {
                return Err(format!("There is no export to {kind}. There are docx, xlsx, pptx, md, mmd, pdf, png and svg."));
            }
            let mut ask = json!({ "kind": kind, "all": file.is_dir(), "sharp": 4 });
            let inside = asked.look.iter().find(|l| l.0 == "in").map(|l| l.1.trim().to_string());
            how_seen(&asked, &kind, &mut ask)?;
            if let Some(box_) = &inside {
                if file.is_dir() {
                    return Err("--in is for one board. Give its file and not a folder.".into());
                }
                ask["in"] = json!(box_);
            }
            let bytes = door::ask(&r, "POST", &format!("/export?page={}", opened["page"].as_str().unwrap_or("")), Some(&ask)).await.map_err(|e| answer(Err(e)).unwrap_err())?;
            let to = asked.out.unwrap_or_else(|| {
                // Beside the board, where one looks for it, and never over something that is there already.
                let stem = if file.is_dir() { file.file_name().and_then(|n| n.to_str()).unwrap_or("project").to_string() } else { store::stem(&file) };
                // What is inside a box is called after it.
                let stem = inside.as_deref().map_or(stem.clone(), |i| format!("{stem}, {}", home::safe_name(&i.replace('"', ""))));
                let folder = if file.is_dir() { file.as_path() } else { file.parent().unwrap_or(Path::new("")) };
                free_name(folder, &stem, &kind)
            });
            std::fs::write(&to, bytes).map_err(|e| format!("Cannot write {}: {e}", to.display()))?;
            println!("{}", std::path::absolute(&to).unwrap_or(to).display());
            Ok(())
        }
        Do::Draw => {
            let r = door::reach(&home, asked.port, &asked.more).await?;
            door::pour(&r, &format!("/lines?{}", &words()[1..])).await
        }
        Do::Open => {
            // `exprot` is a slip and no new board. One has a whole name or a place.
            if let (Some(word), Some(f)) = (asked.file.as_deref().and_then(Path::to_str), file.as_deref()) {
                if !f.exists() && !word.contains(['/', '\\', '.']) {
                    return Err(format!("There is no command and no board \"{word}\" here. A new board begins with `{PROGRAM} {word}.board.json`.\n\n{}", help()));
                }
            }
            // A browser that somebody chose on purpose comes first, as before.
            if asked.app && asked.show && cfg!(target_os = "macos") && !std::env::var_os("BROWSER").is_some_and(|b| Path::new(&b).exists()) {
                return window_beside();
            }
            let (address, ticket, about) = opened(&home, &asked, file.as_deref()).await?;
            println!("{about}");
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
    #[cfg(windows)]
    windows::keep_our_output_to_ourselves();
    if let Some(done) = map::command().or_else(frame::command) {
        return done;
    }
    #[allow(unused_mut)]
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    // White.app starts without a word, and has no terminal to say anything in.
    #[cfg(target_os = "macos")]
    if words.is_empty() && bundle::is_app() {
        words.push("window".into());
    }
    let asked = match read_args(words.into_iter()) {
        Ok(Some(a)) => a,
        Ok(None) => {
            println!("{}", help());
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            home::log(e);
            return ExitCode::FAILURE;
        }
    };
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("a runtime");
    if asked.what == Do::Window {
        if let Err(e) = in_window(asked, runtime) {
            home::log(e);
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    let result = runtime.block_on(run(asked));
    // Reading stdin cannot be interrupted, so do not wait for it.
    runtime.shutdown_background();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            home::log(e);
            ExitCode::FAILURE
        }
    }
}
