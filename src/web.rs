//! What the running White answers: the page, its live connection, the list of pages, agents and exports. Only to this
//! computer, and only to somebody who has the key.

use crate::chalk::{Reader, Show};
use crate::door::same;
use crate::draw;
use crate::home;
use crate::house::{House, Start};
use crate::hub::{Draw, Drawn, Hub, Mood, Out, Who};
use crate::model::{Fields, Rect, is_file_name};
use crate::name::NAME;
use crate::paint::paint;
use crate::tools::{self, Hands, Tools};
use axum::Router;
use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, FromRequestParts, Path as Part, Query, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The name of the plain connection over which lines to draw come in from the command line.
pub const LINES: &str = "board-lines";
/// What live connections speak. A browser cannot send the key in a header there, so it names it as a second protocol,
/// which stays out of addresses and logs.
pub const PROTOCOL: &str = "white";
/// The largest picture that can be put on a board.
const LARGEST: usize = 25 << 20;

static NEXT: AtomicU64 = AtomicU64::new(1);

macro_rules! page_file {
    ($name:literal) => {
        if cfg!(debug_assertions) {
            // While working on the page, a rebuild shows up without compiling the program again.
            std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/page/", $name))
                .unwrap_or_else(|_| include_bytes!(concat!("../assets/page/", $name)).to_vec())
        } else {
            include_bytes!(concat!("../assets/page/", $name)).to_vec()
        }
    };
}

/// The page a request is about, by its id in `?page=`.
pub struct Page(pub Arc<Hub>);
impl FromRequestParts<Arc<House>> for Page {
    type Rejection = Response;
    async fn from_request_parts(parts: &mut Parts, house: &Arc<House>) -> Result<Self, Response> {
        let Query(q) = Query::<HashMap<String, String>>::from_request_parts(parts, house).await.map_err(IntoResponse::into_response)?;
        let id = q.get("page").map_or("", String::as_str);
        house.page(id).map(Page).map_err(|e| (StatusCode::NOT_FOUND, e).into_response())
    }
}

/// The same for everybody: what the page is made of. It says nothing about anybody's boards.
fn plain() -> Router<Arc<House>> {
    let html = || get(|| async { file("text/html; charset=utf-8", page_file!("index.html")) });
    Router::new()
        .route("/", html())
        .route("/p/{id}", html())
        .route("/app.js", get(|| async { file("text/javascript; charset=utf-8", page_file!("app.js")) }))
        .route("/app.css", get(|| async { file("text/css; charset=utf-8", page_file!("app.css")) }))
        .route("/icon.svg", get(|| async { file("image/svg+xml", page_file!("icon.svg")) }))
        .route("/{font}", get(font))
        .route("/manifest.json", get(manifest))
        .route("/icon-192.png", get(|| icon(192.0)))
        .route("/icon-512.png", get(|| icon(512.0)))
        .merge(crate::voice::tap_route())
        // An address with a ticket was opened: the ticket for the key, once.
        .route("/enter", post(enter))
}

pub fn router(house: Arc<House>) -> Router {
    let mut sessions = LocalSessionManager::default();
    // An agent may sit idle for hours between two questions.
    sessions.session_config.keep_alive = Some(Duration::from_secs(24 * 3600));
    let agents = house.clone();
    let mcp = StreamableHttpService::new(move || Ok(Tools { house: agents.clone() }), Arc::new(sessions), StreamableHttpServerConfig::default());
    let closed = Router::new()
        .route("/hello", get(|| async { axum::Json(json!({ "name": NAME, "version": env!("CARGO_PKG_VERSION") })) }))
        .route("/ws", get(live))
        .route("/list", get(list))
        .route("/open", post(open))
        .route("/new", post(new))
        .route("/trash", get(|State(h): State<Arc<House>>| async move { axum::Json(json!(home::trash(&h.home))) }).post(trash))
        .route("/restore", post(restore))
        .route("/versions", get(versions))
        .route("/version", get(version))
        .route("/bring", post(bring))
        .route("/ticket", post(|State(h): State<Arc<House>>| async move { h.ticket() }))
        .route("/stop", post(stop))
        .route("/agent", post(agent).layer(DefaultBodyLimit::max(LARGEST)))
        .route("/agent/here", get(agent_here))
        .route("/agent/left", post(|State(h): State<Arc<House>>, Query(q): Query<HashMap<String, String>>| async move { h.agent_gone(q.get("key").map_or("", String::as_str)) }))
        .route("/lines", get(lines))
        .route("/look", get(look))
        .route("/chalk", post(chalk))
        .route("/files", post(keep_file).layer(DefaultBodyLimit::max(LARGEST)))
        .route("/files/{name}", get(give_file))
        .route("/export.svg", get(export_svg))
        .route("/export.png", get(export_png))
        .merge(crate::voice::routes())
        .merge(crate::frame::routes())
        .with_state(house.clone())
        .nest_service("/mcp", mcp)
        .layer(middleware::from_fn_with_state(house.clone(), with_key));
    plain().with_state(house).merge(closed).layer(middleware::from_fn(from_here))
}

// Who gets in

/// Everything: only from this computer, and never on behalf of a website.
async fn from_here(request: Request, next: Next) -> Response {
    let headers = request.headers();
    let word = |h: header::HeaderName| headers.get(h).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (host, origin) = (word(header::HOST).unwrap_or_default(), word(header::ORIGIN));
    let local = |host: &str| {
        let name = host.rsplit_once(':').map_or(host, |(n, _)| n);
        matches!(name, "127.0.0.1" | "localhost" | "[::1]")
    };
    let same = origin.as_deref().is_none_or(|o| o.strip_prefix("http://") == Some(&host));
    // A page elsewhere may link to a board, but not load or ask for anything.
    let path = request.uri().path();
    let stranger = headers.get("sec-fetch-site").is_some_and(|s| s != "same-origin" && s != "none") && !(path == "/" || path.starts_with("/p/"));
    if !local(&host) || !same || stranger {
        return (StatusCode::FORBIDDEN, "This board only answers to this computer.").into_response();
    }
    let mut response = next.run(request).await;
    let h = response.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, header::HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, header::HeaderValue::from_static("no-referrer"));
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        header::HeaderValue::from_static(
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' ws:; frame-ancestors 'none'",
        ),
    );
    response
}

/// Everything about anybody's boards: only with the key, which other users of this computer do not have.
async fn with_key(State(house): State<Arc<House>>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let word = |h: &str| headers.get(h).and_then(|v| v.to_str().ok());
    let named = word("sec-websocket-protocol").and_then(|p| p.split(',').find_map(|p| p.trim().strip_prefix("key.")));
    let key = word("x-key").or(word("authorization").and_then(|a| a.strip_prefix("Bearer "))).or(named);
    if !key.is_some_and(|k| same(k, &house.key)) {
        return (StatusCode::UNAUTHORIZED, format!("This needs the key. Start {NAME} on this computer, it opens the page with it.")).into_response();
    }
    if request.method() == axum::http::Method::DELETE && request.uri().path() == "/mcp" {
        if let Some(id) = word("mcp-session-id") {
            house.agent_gone(&format!("session:{id}"));
        }
    }
    next.run(request).await
}

async fn enter(State(house): State<Arc<House>>, ticket: String) -> Response {
    if house.take_ticket(ticket.trim()) {
        axum::Json(json!({ "key": house.key })).into_response()
    } else {
        (StatusCode::UNAUTHORIZED, "This address has been used already.").into_response()
    }
}

// Pages

type Asked = Query<HashMap<String, String>>;
fn refused(e: String) -> Response {
    (StatusCode::BAD_REQUEST, e).into_response()
}

async fn list(State(house): State<Arc<House>>, Page(here): Page, Query(q): Asked) -> Response {
    let find = q.get("find").cloned().unwrap_or_default();
    match tokio::task::spawn_blocking(move || house.list(&here, &find)).await {
        Ok(v) => axum::Json(v).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// For the command line and for the start of the page: which page is meant.
async fn open(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Value>) -> Response {
    let path = ask["path"].as_str().map(std::path::PathBuf::from);
    match house.open(path.as_deref(), ask["here"] == json!(true)) {
        Ok(h) => {
            house.looks_at(&h);
            axum::Json(json!({ "page": h.id, "title": h.state().title, "file": h.file().display().to_string(), "project": house.project_of(&h).name() })).into_response()
        }
        Err(e) => refused(e),
    }
}

async fn new(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Value>) -> Response {
    let made = match ask["project"].as_str() {
        Some(id) => house.project(id).ok_or("This project is not there any more.".to_string()).and_then(|p| house.new_page(&p, ask["title"].as_str().unwrap_or(""))),
        None => house.new_board(),
    };
    made.map_or_else(refused, |h| axum::Json(json!({ "page": h.id })).into_response())
}

async fn trash(State(house): State<Arc<House>>, Page(hub): Page) -> Response {
    house.trash(&hub.id).map_or_else(refused, |(name, next)| axum::Json(json!({ "name": name, "next": next.id })).into_response())
}
async fn restore(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Value>) -> Response {
    house.from_trash(ask["name"].as_str().unwrap_or("")).map_or_else(refused, |h| axum::Json(json!({ "page": h.id })).into_response())
}

async fn versions(State(house): State<Arc<House>>, Page(hub): Page) -> Response {
    let folder = house.home.page(&hub.id);
    let all: Vec<Value> = home::versions(&folder).into_iter().map(|v| json!({ "at": v.at, "why": v.why })).collect();
    axum::Json(json!({ "versions": all, "now": crate::store::now().0 })).into_response()
}
async fn version(State(house): State<Arc<House>>, Page(hub): Page, Query(q): Asked) -> Response {
    let at = q.get("at").and_then(|a| a.parse().ok()).unwrap_or(0);
    let old = home::version(&house.home.page(&hub.id), at).and_then(|t| crate::store::read(&t).ok());
    let Some(old) = old else { return (StatusCode::NOT_FOUND, "That version is not there any more.").into_response() };
    axum::Json(json!({ "title": old.title, "items": old.board.in_order().iter().map(|i| i.fields()).collect::<Vec<_>>() })).into_response()
}

/// The person takes an agent to a page.
async fn bring(State(house): State<Arc<House>>, Page(hub): Page, axum::Json(ask): axum::Json<Value>) -> Response {
    house.bring(ask["agent"].as_str().unwrap_or(""), &hub.id).map_or_else(refused, |()| StatusCode::OK.into_response())
}

async fn stop(State(house): State<Arc<House>>, Query(q): Asked) -> StatusCode {
    house.for_newer.store(q.get("for").is_some_and(|f| f == "newer"), Ordering::Relaxed);
    house.stop.notify_one();
    StatusCode::OK
}

// Agents that come in through `white mcp`

async fn agent(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Value>) -> Response {
    let word = |k: &str| ask[k].as_str().map(str::to_string);
    let Some(key) = word("key").filter(|k| k.starts_with("mcp:")) else { return refused("Who are you?".into()) };
    let who = Who { key, name: tidy_name(ask["name"].as_str().unwrap_or("Agent")), agent: true };
    let start = Start { folder: word("folder").map(Into::into), project: word("project"), file: word("file").map(Into::into) };
    let args: Fields = ask["args"].as_object().cloned().unwrap_or_default();
    // If the program on the other side goes away, this whole call is dropped, and with it the listening.
    let (result, page) = tools::call(&house, &who, &start, ask["page"].as_str(), ask["tool"].as_str().unwrap_or(""), &args, std::future::pending()).await;
    axum::Json(json!({ "result": result, "page": page })).into_response()
}

/// Stays open for as long as the agent's program runs.
async fn agent_here(State(house): State<Arc<House>>, Query(q): Asked) -> Response {
    struct Here(Arc<House>, String);
    impl Drop for Here {
        fn drop(&mut self) {
            self.0.agent_gone(&self.1);
        }
    }
    let _here = Here(house, q.get("key").cloned().unwrap_or_default());
    std::future::pending().await
}

/// The letters. A page asks only for those its look and its board use.
async fn font(Part(name): Part<String>) -> Response {
    match name.strip_suffix(".ttf").and_then(|n| draw::FONTS.iter().find(|f| f.0 == n)) {
        Some((_, data)) => file("font/ttf", data.to_vec()),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The kinds of picture a board can hold, by the end of the file name.
pub fn picture_type(name: &str) -> Option<&'static str> {
    Some(match name.rsplit_once('.')?.1 {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    })
}

/// So the page can be installed as an app from the browser.
async fn manifest() -> Response {
    let icon = |size: u32| json!({ "src": format!("/icon-{size}.png"), "sizes": format!("{size}x{size}"), "type": "image/png" });
    let m = json!({
        "name": NAME, "short_name": NAME, "description": "A whiteboard you and an AI agent use at the same time",
        "start_url": "/", "display": "standalone", "background_color": "#f3f0f9", "theme_color": "#f3f0f9",
        "icons": [icon(192), icon(512), { "src": "/icon.svg", "sizes": "any", "type": "image/svg+xml" }],
    });
    file("application/manifest+json", m.to_string().into_bytes())
}
async fn icon(size: f64) -> Response {
    match draw::icon(&String::from_utf8_lossy(&page_file!("icon.svg")), size) {
        Ok(png) => file("image/png", png),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn keep_file(Page(hub): Page, bytes: axum::body::Bytes) -> Response {
    let kept = tokio::task::spawn_blocking(move || crate::store::keep_picture(&hub.files(), &bytes)).await;
    match kept.unwrap_or_else(|_| Err("The picture could not be saved.".into())) {
        Ok(name) => axum::Json(json!({ "src": name })).into_response(),
        Err(e) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, e).into_response(),
    }
}
async fn give_file(Page(hub): Page, Part(name): Part<String>) -> Response {
    let Some(kind) = picture_type(&name).filter(|_| is_file_name(&name)) else { return StatusCode::NOT_FOUND.into_response() };
    let path = hub.files().join(&name);
    match tokio::task::spawn_blocking(move || std::fs::read(path)).await {
        // The name comes from what is in it, so it never changes.
        Ok(Ok(bytes)) => ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "max-age=31536000, immutable")], bytes).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The board, or some items of it, as lines.
async fn chalk(Page(hub): Page, axum::Json(ask): axum::Json<Value>) -> String {
    let mut only: Option<std::collections::HashSet<String>> = ask["ids"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
    let s = hub.state();
    // What is in a box comes along.
    if let Some(ids) = &mut only {
        let deep: Vec<String> = ids.iter().filter(|i| s.board.get(i).is_some()).flat_map(|i| s.board.deep(i)).collect();
        ids.extend(deep);
    }
    let title = only.is_none().then_some(s.title.as_str()).filter(|t| !t.is_empty());
    crate::chalk::write(&s.board, &Show { title, only: only.as_ref(), ..Default::default() })
}

/// Which page the command line means: a file, a page by name, or the one the folder it runs in belongs to.
fn meant(house: &Arc<House>, who: &Who, q: &HashMap<String, String>) -> Result<Arc<Hub>, String> {
    let path = |k: &str| q.get(k).map(std::path::PathBuf::from);
    let start = Start { folder: path("folder"), project: q.get("project").cloned(), file: path("file") };
    let args = q.iter().filter(|(k, _)| *k == "page" || *k == "new").map(|(k, v)| (k.clone(), json!(v))).collect();
    house.page_for(who, &start, &args, None)
}

/// What the `look` tool says, for the command line.
async fn look(State(house): State<Arc<House>>, Query(q): Asked) -> Response {
    let _busy = house.busy();
    let who = visitor(q.get("as"));
    let hub = match meant(&house, &who, &q) {
        Ok(h) => h,
        Err(e) => return refused(e),
    };
    let args = q.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
    // Who named a file knows where it is.
    let place = if q.contains_key("file") { String::new() } else { format!("\n--- {}", tools::place(&house, &hub)) };
    let answer = Hands { hub }.look(&who, &args).map(|a| a + &place);
    house.agent_gone(&who.key);
    answer.map_or_else(refused, IntoResponse::into_response)
}

/// An agent or a script that comes by for one thing.
pub fn visitor(name: Option<&String>) -> Who {
    let name = name.map(|n| tidy_name(n)).filter(|n| n != "Person").unwrap_or("Script".into());
    Who { key: format!("visit:{}", NEXT.fetch_add(1, Ordering::Relaxed)), name, agent: true }
}

fn file(kind: &'static str, bytes: Vec<u8>) -> Response {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-cache")], bytes).into_response()
}

async fn live(State(house): State<Arc<House>>, Page(hub): Page, Query(q): Asked, up: WebSocketUpgrade) -> Response {
    let key = q.get("me").cloned().unwrap_or_default();
    let name = tidy_name(q.get("name").map_or("", String::as_str));
    up.protocols([PROTOCOL]).max_message_size(16 << 20).on_upgrade(move |socket| page(house, hub, socket, key, name))
}

fn tidy_name(name: &str) -> String {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(30).collect();
    if name.is_empty() { "Person".into() } else { name }
}

async fn page(house: Arc<House>, hub: Arc<Hub>, mut socket: WebSocket, key: String, name: String) {
    let conn = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut feed = hub.join(conn, &key, &name, house.elsewhere());
    let mut beat = tokio::time::interval(Duration::from_secs(20));
    loop {
        tokio::select! {
            out = feed.recv() => match out {
                Ok(Out { only, text }) => {
                    if only.is_none_or(|c| c == conn) && socket.send(Message::Text(text.as_ref().into())).await.is_err() {
                        break;
                    }
                }
                // Too far behind: close, and the page asks for the whole board again.
                Err(_) => break,
            },
            got = socket.recv() => match got {
                Some(Ok(Message::Text(t))) => if let Ok(v) = serde_json::from_str::<Value>(&t) && !crate::start::hear(&hub, conn, &v) { hear(&house, &hub, conn, &v) },
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => {}
            },
            _ = beat.tick() => if socket.send(Message::Ping(Default::default())).await.is_err() { break },
        }
    }
    hub.leave(conn);
    house.touch();
}

fn hear(house: &Arc<House>, hub: &Arc<Hub>, conn: u64, v: &Value) {
    let ids = || v["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string);
    let word = |k: &str| v[k].as_str().unwrap_or("");
    let n = v["n"].as_u64().unwrap_or(0);
    let spot = || Some((v["x"].as_f64()?, v["y"].as_f64()?));
    match word("t") {
        // The person has this tab in front.
        "here" => house.looks_at(hub),
        "back" => {
            if let Err(e) = hub.go_back(conn, v["at"].as_u64().unwrap_or(0)) {
                hub.tell_one(conn, &json!({ "t": "note", "text": e }));
            }
        }
        "paste" => hub.person_paste(conn, n, word("text"), spot()),
        "branch" => hub.person_branch(conn, n, word("from"), v["next"] == json!(true), word("side"), word("gesture")),
        "tidy" => hub.person_tidy(conn, n, &ids().collect::<Vec<_>>(), word("as")),
        "change" => {
            let ops = v["ops"].as_array().cloned().unwrap_or_default();
            hub.person_change(conn, n, &ops, v["gesture"].as_str().map(str::to_string));
        }
        "hold" => hub.hold(conn, ids().collect()),
        "select" => hub.select(conn, ids().collect()),
        "undo" if !word("gesture").is_empty() => hub.person_takes_back(conn, word("gesture")),
        "undo" => hub.person_undo(conn, true, v["step"].as_u64()),
        "redo" => hub.person_undo(conn, false, v["step"].as_u64()),
        "say" => {
            let text: String = v["text"].as_str().unwrap_or("").trim().chars().take(4000).collect();
            if !text.is_empty() {
                hub.person_says(conn, &text, &ids().collect::<Vec<_>>(), spot());
                house.call_over(hub);
            }
        }
        "view" => {
            let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
            hub.view(conn, Rect::new(n("x"), n("y"), n("w"), n("h")), v["inside"].as_str().map(str::to_string));
        }
        "name" => hub.rename(conn, &tidy_name(v["name"].as_str().unwrap_or(""))),
        "title" => {
            let title: String = v["title"].as_str().unwrap_or("").trim().chars().take(80).collect();
            if !title.is_empty() {
                hub.set_title(conn, &title);
            }
        }
        _ => {}
    }
}

fn download(hub: &Hub, kind: &'static str, end: &str, bytes: Vec<u8>) -> Response {
    let title: String = hub.state().title.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let name = title.trim_matches('-');
    let name = if name.is_empty() { "board" } else { name };
    (
        [
            (header::CONTENT_TYPE, kind.to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}.{end}\"")),
        ],
        bytes,
    )
        .into_response()
}

/// The board as a picture shows it: `level` deep, and from the box `inside` on.
fn shown(hub: &Hub, q: &HashMap<String, String>) -> crate::model::Board {
    let board = hub.state().board.clone();
    let level = q.get("level").map_or(1, |l| if l == "all" { 1000 } else { l.parse().unwrap_or(1) });
    let inside = q.get("inside").map(String::as_str).filter(|b| board.get(b).is_some());
    crate::unfold::unfold(&board, &board.tree(), inside, level, &Default::default()).board
}

async fn export_svg(Page(hub): Page, Query(q): Query<HashMap<String, String>>) -> Response {
    let board = shown(&hub, &q);
    let p = draw::svg(&board, None, paint(q.get("look").map_or("", String::as_str)), true, &hub.files());
    download(&hub, "image/svg+xml", "svg", p.svg.into_bytes())
}

async fn export_png(Page(hub): Page, Query(q): Query<HashMap<String, String>>) -> Response {
    let board = shown(&hub, &q);
    let look = paint(q.get("look").map_or("", String::as_str));
    let files = hub.files();
    match tokio::task::spawn_blocking(move || draw::png(&draw::svg(&board, None, look, false, &files), 2.0, 8000.0)).await {
        Ok(Ok(png)) => download(&hub, "image/png", "png", png),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, "Could not draw the picture.").into_response(),
    }
}

/// A plain stream of lines from the command line, and what came of them back.
async fn lines(State(house): State<Arc<House>>, Query(q): Asked, headers: HeaderMap, request: Request) -> Response {
    if headers.get(header::UPGRADE).and_then(|v| v.to_str().ok()) != Some(LINES) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let who = visitor(q.get("as"));
    let hub = match meant(&house, &who, &q) {
        Ok(h) => h,
        Err(e) => return refused(e),
    };
    tokio::spawn(async move {
        let _busy = house.busy();
        if let Ok(stream) = hyper::upgrade::on(request).await {
            let (read, write) = tokio::io::split(hyper_util::rt::TokioIo::new(stream));
            let place = if q.contains_key("file") { String::new() } else { format!(" {}", tools::place(&house, &hub)) };
            serve_lines(hub, who.clone(), read, write, &place).await;
        }
        house.agent_gone(&who.key);
    });
    Response::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header(header::CONNECTION, "upgrade")
        .header(header::UPGRADE, LINES)
        .body(Body::empty())
        .unwrap()
}

/// Draws lines as they come in, all as one step, and says what came of them.
pub async fn serve_lines<R, W>(hub: Arc<Hub>, who: Who, mut read: R, mut write: W, place: &str)
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    hub.agent(&who, Mood::Working, "Drawing");
    let mut reader = Reader::default();
    let (mut rest, mut chunk) = (vec![], vec![0u8; 64 * 1024]);
    let mut all = Drawn::default();
    loop {
        let got = read.read(&mut chunk).await.unwrap_or(0);
        rest.extend_from_slice(&chunk[..got]);
        // Whole lines only, except at the end.
        let whole = if got == 0 { rest.len() } else { rest.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1) };
        if whole > 0 {
            let lines = String::from_utf8_lossy(&rest[..whole]).into_owned();
            rest.drain(..whole);
            let made = reader.made();
            let numbered = reader.number(&lines);
            let d = tokio::task::block_in_place(|| hub.draw(&who, &mut reader, numbered, Draw { more: Some(who.key.clone()), ..Default::default() }));
            // What is wrong is said at once: the rest may take a while.
            let said: String = tools::remarks(&d).iter().map(|l| format!("{l}\n")).collect();
            if write.write_all(said.as_bytes()).await.is_err() {
                break;
            }
            let _ = write.flush().await;
            all.items += d.items;
            all.arrows += d.arrows;
            all.step = all.step.max(d.step);
            all.problems.extend(d.problems);
            for id in d.report.edited {
                if !made.contains(&id) && !all.report.edited.contains(&id) {
                    all.report.edited.push(id);
                }
            }
            all.report.removed.extend(d.report.removed);
            all.report.refused.extend(d.report.refused);
        }
        if got == 0 {
            break;
        }
    }
    // Whoever reads the file next finds it there.
    let form = tokio::task::block_in_place(|| {
        let form = crate::frame::left(&hub, &who).map(|l| format!("{l}\n")).unwrap_or_default();
        hub.save();
        form
    });
    let _ = write.write_all(format!("{}{place}\n{form}", tools::summary(&all)).as_bytes()).await;
    let _ = write.shutdown().await;
}
