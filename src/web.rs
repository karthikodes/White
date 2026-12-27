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
use crate::paint::of;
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
/// The largest thing an agent or a script can send at once.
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
        .route("/part.html", get(|| async { crate::cage::page(page_file!("part.js")).await }))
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
        .route("/hello", get(|State(h): State<Arc<House>>| async move { axum::Json(json!({ "name": NAME, "version": env!("CARGO_PKG_VERSION"), "boards": h.open_boards() })) }))
        .route("/ws", get(live))
        .route("/list", get(list))
        .route("/open", post(open))
        .route("/new", post(new))
        .route("/trash/empty", post(empty_trash))
        .route("/trash", get(|State(h): State<Arc<House>>| async move { axum::Json(json!(home::trash(&h.home))) }).post(trash))
        .route("/restore", post(restore))
        .route("/versions", get(versions))
        .route("/version", get(version))
        .route("/ask", get(|State(h): State<Arc<House>>, Page(p): Page| async move { axum::Json(crate::ask::state(&h, &p.id).await) }))
        .route("/ask/again", post(|State(h): State<Arc<House>>, Page(p): Page| async move { crate::ask::call(&h, &p) }))
        .route("/ask/with", post(ask_with))
        .route("/ask/stop", post(|State(h): State<Arc<House>>, Page(p): Page| async move { axum::Json(json!({ "stopped": h.asks.stop(&p.id) })) }))
        .route("/bring", post(bring))
        .route("/ticket", post(|State(h): State<Arc<House>>| async move { h.ticket() }))
        .route("/stop", post(stop))
        .route("/unsaved/new", post(save_as_new))
        .route("/agent", post(agent).layer(DefaultBodyLimit::max(LARGEST)))
        .route("/agent/here", get(agent_here))
        .route("/agent/left", post(|State(h): State<Arc<House>>, Query(q): Query<HashMap<String, String>>| async move { h.agent_gone(q.get("key").map_or("", String::as_str)) }))
        .route("/lines", get(lines))
        .route("/look", get(look))
        .route("/chalk", post(chalk))
        .route("/chart", post(chart).layer(DefaultBodyLimit::max(1 << 20)))
        .route("/files", post(keep_file).layer(DefaultBodyLimit::max(crate::files::LARGEST)))
        .route("/files/open", post(open_file))
        .route("/files/from", post(files_from))
        .route("/files/words", get(file_words))
        .route("/files/{name}", get(give_file))
        .route("/export", post(export))
        .route("/move", post(move_page))
        .route("/unused", get(unused).post(remove_unused))
        .route("/picture/{page}", get(picture_of))
        .route("/export.svg", get(export_svg))
        .route("/export.png", get(export_png))
        .merge(crate::voice::routes())
        .merge(crate::frame::routes())
        .merge(crate::styles::routes())
        .merge(crate::setup::routes())
        .with_state(house.clone())
        .nest_service("/mcp", mcp)
        .layer(middleware::from_fn_with_state(house.clone(), with_key));
    // Who asks there has a ticket for it, and the pretended model says nothing about anybody.
    let probe = Router::new().route("/probe/{ticket}/{*rest}", axum::routing::any(crate::ask::probe_route)).with_state(house.clone());
    plain().with_state(house).merge(closed).merge(probe).layer(middleware::from_fn(from_here))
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
    // The frame of a part may show its one page and nothing else, wherever it would like to go.
    let policy = format!("default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' ws:; frame-src http://{host}/part.html; frame-ancestors 'none'");
    if let Ok(v) = header::HeaderValue::from_str(&policy) {
        h.entry(header::CONTENT_SECURITY_POLICY).or_insert(v);
    }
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

async fn unused(State(house): State<Arc<House>>) -> Response {
    tokio::task::spawn_blocking(move || house.unused()).await.map_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response(), |v| axum::Json(v).into_response())
}
/// `[{page, name}]`: exactly what the person was shown when they said yes. Whatever is needed again by now stays.
async fn remove_unused(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Vec<Value>>) -> Response {
    let asked: Vec<(String, String)> = ask.iter().filter_map(|f| Some((f["page"].as_str()?.into(), f["name"].as_str()?.into()))).collect();
    match tokio::task::spawn_blocking(move || house.remove_unused(&asked)).await {
        Ok(Ok((gone, freed))) => axum::Json(json!({ "gone": gone, "freed": freed })).into_response(),
        Ok(Err(e)) => refused(e),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `{page, project, before}`: where somebody let go of a page on the wall. No project makes it a board of its own.
async fn move_page(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Value>) -> Response {
    let made = tokio::task::spawn_blocking(move || house.move_page(ask["page"].as_str().unwrap_or(""), ask["project"].as_str(), ask["before"].as_str()));
    match made.await {
        Ok(Ok(())) => axum::Json(json!({})).into_response(),
        Ok(Err(e)) => refused(e),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
/// A page as a small picture for the wall, in the look of whoever asks. The board does not have to be open for it.
async fn picture_of(State(house): State<Arc<House>>, axum::extract::Path(page): axum::extract::Path<String>, Query(q): Asked) -> Response {
    let made = tokio::task::spawn_blocking(move || {
        let (board, files) = house.shown(&page)?;
        let board = crate::unfold::unfold(&board, &board.tree(), None, 1, &Default::default()).board;
        // Always the shape of the frame it hangs in, and never larger than on the screen. Of a very wide or long board one
        // sees the beginning, as all of it would be too small to know it by.
        let all = board.bounds()?.grow(36.0);
        let w = all.w.max(all.h * 1.6).clamp(720.0, 1700.0);
        let place = |from: f64, long: f64, room: f64| if long > room { from } else { from + (long - room) / 2.0 };
        let area = crate::model::Rect::new(place(all.x, all.w, w), place(all.y, all.h, w / 1.6), w, w / 1.6);
        draw::png(&draw::svg_on(&board, Some(area), of(&board, q.get("look").map_or("", String::as_str)), false, &files, draw::Ground::Whole), 2.0, 640.0).ok()
    });
    match made.await {
        Ok(Some(png)) => ([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "no-store")], png).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn trash(State(house): State<Arc<House>>, Page(hub): Page) -> Response {
    house.trash(&hub.id).map_or_else(refused, |(name, next)| axum::Json(json!({ "name": name, "next": next.id })).into_response())
}
/// `{names}`: exactly what the person was shown when they said yes.
async fn empty_trash(State(house): State<Arc<House>>, axum::Json(ask): axum::Json<Value>) -> Response {
    let names: Vec<String> = ask["names"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(str::to_string)).collect();
    house.empty_trash(&names).map_or_else(refused, |gone| axum::Json(json!({ "gone": gone })).into_response())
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

/// `{with, model, url}`: who is called from now on. What was written meanwhile and nobody read goes there at once.
async fn ask_with(State(house): State<Arc<House>>, Page(hub): Page, axum::Json(ask): axum::Json<Value>) -> Response {
    if let Err(e) = crate::ask::choose(&house, &hub.id, &ask).await {
        return refused(e);
    }
    if hub.waits_for_answer() {
        crate::ask::call(&house, &hub);
    }
    axum::Json(crate::ask::state(&house, &hub.id).await).into_response()
}

/// The person takes an agent to a page.
async fn bring(State(house): State<Arc<House>>, Page(hub): Page, axum::Json(ask): axum::Json<Value>) -> Response {
    house.bring(ask["agent"].as_str().unwrap_or(""), &hub.id).map_or_else(refused, |()| StatusCode::OK.into_response())
}

async fn stop(State(house): State<Arc<House>>, Query(q): Asked) -> Response {
    let lost = house.only_in_memory();
    if !lost.is_empty() && !q.contains_key("anyway") {
        return (StatusCode::CONFLICT, format!("{NAME} goes on, because this would be lost:\n{}", lost.join("\n"))).into_response();
    }
    house.for_newer.store(q.get("for").is_some_and(|f| f == "newer"), Ordering::Relaxed);
    house.stop.notify_one();
    StatusCode::OK.into_response()
}

/// Goes on in a new file with a board that cannot be saved.
async fn save_as_new(State(house): State<Arc<House>>, Page(hub): Page) -> Response {
    match tokio::task::block_in_place(|| house.save_as_new(&hub.id)) {
        Ok(new) => axum::Json(json!({ "page": new.id })).into_response(),
        Err(e) => (StatusCode::CONFLICT, e).into_response(),
    }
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
        "svg" => "image/svg+xml",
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

/// Something the person dropped, pasted or chose. The answer says what it turned out to be.
async fn keep_file(Page(hub): Page, Query(q): Query<HashMap<String, String>>, bytes: axum::body::Bytes) -> Response {
    let name = crate::change::short(q.get("name").map_or("file", String::as_str), 200);
    let kept = tokio::task::spawn_blocking(move || {
        let size = bytes.len();
        crate::files::keep(&hub.files(), &bytes, &name).map(|k| (k, size, crate::files::weight(&hub.files())))
    });
    match kept.await.unwrap_or_else(|_| Err("The file could not be saved.".into())) {
        Ok((k, size, all)) => axum::Json(json!({ "src": k.src, "kind": k.kind, "pages": k.pages, "size": size, "heavy": (all > crate::files::HEAVY).then_some(all) })).into_response(),
        Err(e) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, e).into_response(),
    }
}
/// A picture, or with `page` one page of a PDF, `wide` points wide.
async fn give_file(Page(hub): Page, Part(name): Part<String>, Query(q): Query<HashMap<String, String>>) -> Response {
    let pdf = crate::files::is_pdf(&name);
    let Some(kind) = picture_type(&name).or(pdf.then_some("image/png")).filter(|_| is_file_name(&name)) else { return StatusCode::NOT_FOUND.into_response() };
    let read = tokio::task::spawn_blocking(move || {
        let wide = q.get("wide").and_then(|w| w.parse().ok()).unwrap_or(1024.0f32).clamp(32.0, 8000.0);
        let src = if pdf { format!("{name}#{}", q.get("sheet").map_or("1", String::as_str)) } else { name };
        crate::files::picture(&hub.files(), &src, wide)
    });
    match read.await {
        // The name comes from what is in it, so it never changes.
        Ok(Some(bytes)) => ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "max-age=31536000, immutable")], bytes).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
/// What is written on each page of a PDF, and how large the pages are.
async fn file_words(Page(hub): Page, Query(q): Query<HashMap<String, String>>) -> Response {
    let name = q.get("name").cloned().unwrap_or_default();
    if !is_file_name(&name) || !crate::files::is_pdf(&name) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let read = tokio::task::spawn_blocking(move || crate::files::again(&hub.files(), &name).map(|k| {
        let words: Vec<String> = (1..=k.pages.len()).map(|n| crate::files::words(&hub.files(), &format!("{}#{n}", k.src)).unwrap_or_default()).collect();
        json!({ "pages": k.pages, "words": words })
    }));
    read.await.ok().flatten().map_or(StatusCode::NOT_FOUND.into_response(), |v| axum::Json(v).into_response())
}
/// Opening files and bringing them over from another board is only for a person who has this board open and clicked.
/// No tool leads here, and a script or an agent with the key has no live page to name.
fn by_hand(headers: &HeaderMap, hub: &Hub, ask: &Value) -> Result<(), Response> {
    let same = headers.get("sec-fetch-site").is_some_and(|s| s == "same-origin");
    let page = ask["conn"].as_u64().is_some_and(|c| hub.has_page(c));
    if same && page { Ok(()) } else { Err((StatusCode::FORBIDDEN, "Only the page itself can do this.").into_response()) }
}
/// Opens the file behind a box with what this computer has for it.
async fn open_file(Page(hub): Page, headers: HeaderMap, axum::Json(ask): axum::Json<Value>) -> Response {
    if let Err(no) = by_hand(&headers, &hub, &ask) {
        return no;
    }
    crate::files::open(&hub.files(), ask["src"].as_str().unwrap_or("")).map_or_else(refused, |opened| axum::Json(json!({ "opened": opened })).into_response())
}
/// Items that were copied on another board bring their files along.
async fn files_from(State(house): State<Arc<House>>, Page(hub): Page, headers: HeaderMap, axum::Json(ask): axum::Json<Value>) -> Response {
    if let Err(no) = by_hand(&headers, &hub, &ask) {
        return no;
    }
    let from = match house.page(ask["from"].as_str().unwrap_or("")) {
        Ok(h) => h.files(),
        Err(e) => return refused(e),
    };
    let done = tokio::task::spawn_blocking(move || {
        let names: Vec<&str> = ask["names"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        crate::files::bring(&from, &hub.files(), &names)
    });
    done.await.unwrap_or_else(|_| Err("The files could not be brought along.".into())).map_or_else(refused, |()| StatusCode::OK.into_response())
}

/// A chart that ECharts draws, as a picture without letters that need a font. It is made of what the page sends and of nothing
/// on the board, so the page can ask for what it shows while it is still being changed.
async fn chart(axum::Json(ask): axum::Json<Value>) -> Response {
    let made = tokio::task::spawn_blocking(move || -> Result<String, String> {
        let mut i = crate::model::Item::new("chart", crate::model::Kind::Table);
        for k in ["text", "style", "with", "goal", "w", "h", "size", "font", "color"] {
            i.set(k, &ask[k])?;
        }
        (i.w, i.h) = (i.w.clamp(24.0, 8000.0), i.h.clamp(24.0, 8000.0));
        crate::draw::outlined(&i, crate::paint::paint(ask["look"].as_str().unwrap_or("day")))
    }).await.unwrap_or_else(|_| Err("White could not draw it".into()));
    match made {
        Ok(svg) => ([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response(),
        Err(why) => (StatusCode::UNPROCESSABLE_ENTITY, why).into_response(),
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
    hub.tell_one(conn, &crate::ask::now(&house, &hub.id));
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
                crate::ask::heard(house, hub, conn);
            }
        }
        "view" => {
            let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
            hub.view(conn, Rect::new(n("x"), n("y"), n("w"), n("h")), v["inside"].as_str().map(str::to_string));
        }
        "name" => hub.rename(conn, &tidy_name(v["name"].as_str().unwrap_or(""))),
        "wrote" => hub.person_wrote(conn, word("id"), word("gesture")),
        "palette" => hub.set_palette(conn, v["palette"].as_str().unwrap_or("")),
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
    let p = draw::svg(&board, None, of(&board, q.get("look").map_or("", String::as_str)), true, &hub.files());
    download(&hub, "image/svg+xml", "svg", p.svg.into_bytes())
}

async fn export_png(Page(hub): Page, Query(q): Query<HashMap<String, String>>) -> Response {
    let board = shown(&hub, &q);
    let look = of(&board, q.get("look").map_or("", String::as_str));
    let files = hub.files();
    match tokio::task::spawn_blocking(move || draw::png(&draw::svg(&board, None, look, false, &files), 2.0, 8000.0)).await {
        Ok(Ok(png)) => download(&hub, "image/png", "png", png),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, "Could not draw the picture.").into_response(),
    }
}

/// A page as a document wants it: everything on it, also what is closed now. `ids` for some things only, and what is in them.
fn whole(hub: &Hub, ask: &Value) -> crate::office::Page {
    let (title, board) = {
        let s = hub.state();
        (s.title.clone(), s.board.kept().painted().into_owned())
    };
    let mut p = crate::office::Page { from: ask["inside"].as_str().filter(|b| board.get(b).is_some()).map(str::to_string), title, board, files: hub.files() };
    if let Some(from) = p.from.as_deref().and_then(|f| p.board.get(f)) {
        p.title = crate::office::called(from);
    }
    if let Some(ids) = ask["ids"].as_array() {
        let mut keep: std::collections::HashSet<String> = ids.iter().filter_map(Value::as_str).map(str::to_string).collect();
        keep.extend(keep.clone().iter().flat_map(|i| p.board.deep(i)));
        keep.extend(p.from.clone());
        p.board.items.retain(|id, i| keep.contains(id) || i.kind == crate::model::Kind::Arrow && [&i.from, &i.to].into_iter().all(|e| e.as_ref().is_some_and(|e| keep.contains(e))));
    }
    p
}
async fn document(house: Arc<House>, hub: Arc<Hub>, ask: Value) -> Response {
    let mut pages = vec![whole(&hub, &ask)];
    if ask["all"] == json!(true) {
        let none = json!({});
        pages = house.pages_of(&hub).iter().filter_map(|id| house.page(id).ok()).map(|h| whole(&h, &none)).filter(|p| p.board.solids().next().is_some()).collect();
    }
    let title = if let [one] = pages.as_slice() { one.title.clone() } else { house.project_of(&hub).name() };
    let kind = ask["kind"].as_str().unwrap_or("").to_string();
    let Some((end, what)) = crate::office::KINDS.iter().find(|k| k.0 == kind) else { return refused("There is no such document.".into()) };
    // Only what will be in it, to look at before one saves it.
    if ask["contents"] == json!(true) {
        return match tokio::task::spawn_blocking(move || crate::office::contents(&kind, &pages, &title)).await {
            Ok(list) => axum::Json(list).into_response(),
            Err(_) => refused("Could not read the board.".into()),
        };
    }
    match tokio::task::spawn_blocking(move || crate::office::make(&kind, &pages, &title)).await {
        Ok(Ok(bytes)) => download(&hub, what, end, bytes),
        Ok(Err(e)) => refused(e),
        Err(_) => refused("Could not write the document.".into()),
    }
}

/// What the Export window asks for: `kind` png, pdf or svg, or one of the documents (docx, xlsx, pptx, md, mmd), `ids` for some items only, `all` for every page of the project,
/// `inside`, `level` and `open` for the level somebody is on and the boxes that are open for them, `sharp` for how many points one of ours becomes, `most` for a small preview, `ground` false for nothing behind it.
/// `in` is the same as `inside`, in words, for the command line.
async fn export(State(house): State<Arc<House>>, Page(hub): Page, axum::Json(mut ask): axum::Json<Value>) -> Response {
    if let Some(words) = ask["in"].as_str() {
        let board = hub.state().board.clone();
        match crate::change::find_on(&board, words) {
            Ok(id) if board.items.values().any(|i| i.inside.as_deref() == Some(board.source(&id))) => ask["inside"] = json!(board.source(&id)),
            // A section lies on the page itself, so it is its things that are taken.
            Ok(id) if board.items[&id].kind == crate::model::Kind::Section => {
                let home = board.items[&id].inside.clone();
                let mut ids: std::collections::HashSet<String> = board.contents(&id).into_iter().map(|i| i.to_string()).collect();
                ids.extend(ids.clone().iter().flat_map(|i| board.deep(i)));
                ids.insert(id);
                let joins = |a: &crate::model::Item| [&a.from, &a.to].into_iter().all(|e| e.as_ref().is_some_and(|e| ids.contains(e)));
                let arrows: Vec<String> = board.arrows().filter(|a| joins(a)).map(|a| a.id.clone()).collect();
                ids.extend(arrows);
                ask["ids"] = json!(ids);
                if let Some(home) = home {
                    ask["inside"] = json!(home);
                }
            }
            Ok(id) => return refused(format!("\"{}\" has nothing inside.", crate::office::called(&board.items[&id]))),
            Err(e) => return refused(e),
        }
    }
    if crate::office::KINDS.iter().any(|k| ask["kind"] == k.0) {
        return document(house, hub, ask).await;
    }
    // The title in a statement of its own: in one with the rest, its page would still be held when it is asked for again.
    let title = |h: &Hub| -> String { h.state().title.clone() };
    let seen = |h: &Hub| {
        let board = h.state().board.clone();
        let inside = ask["inside"].as_str().filter(|b| board.get(b).is_some());
        let open = ask["open"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v == &json!(true))).collect()).unwrap_or_default();
        let mut seen = crate::unfold::unfold(&board, &board.tree(), inside, ask["level"].as_u64().unwrap_or(1) as usize, &open).board;
        // On paper nobody sees whose inside it is, so it says that itself.
        if let Some(i) = inside.and_then(|b| board.get(b)).filter(|_| ask["ids"].is_null()) {
            crate::compact::head(&mut seen, i);
        }
        seen
    };
    let name = title(&hub);
    let board = seen(&hub);
    let mut pages = vec![(name, board, hub.files())];
    if ask["all"] == json!(true) {
        pages.clear();
        for id in house.pages_of(&hub) {
            let Ok(h) = house.page(&id) else { continue };
            let board = shown(&h, &HashMap::new());
            if board.solids().next().is_some() {
                pages.push((title(&h), board, h.files()));
            }
        }
    }
    let ids: Option<std::collections::HashSet<String>> = ask["ids"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
    if let (Some(ids), [one]) = (ids, pages.as_mut_slice()) {
        one.1.items.retain(|id, _| ids.contains(id));
    }
    let kind = ask["kind"].as_str().unwrap_or("png").to_string();
    let title = if pages.len() == 1 { pages[0].0.clone() } else { house.project_of(&hub).name() };
    let made = tokio::task::spawn_blocking(move || -> Result<(&'static str, &'static str, (f64, f64), Vec<u8>), String> {
        let sharp = ask["sharp"].as_f64().unwrap_or(2.0).clamp(0.1, 8.0);
        let behind = match (ask["ground"] == json!(false) || kind == "pdf", sharp > 2.0) {
            (true, _) => draw::Ground::Nothing,
            (_, true) => draw::Ground::Smooth,
            _ => draw::Ground::Whole,
        };
        // Paper is white, unless somebody has chosen the colours of this board.
        let own = pages[0].1.snug && (kind == "pdf" || ask["paper"] == json!(true));
        let behind = if own && kind == "pdf" && !pages[0].1.palette.is_empty() { draw::Ground::Plain } else { behind };
        let look = if own { of(&pages[0].1, "day") } else if kind == "pdf" || ask["paper"] == json!(true) { crate::paint::paper() } else { of(&pages[0].1, ask["look"].as_str().unwrap_or("")) };
        let all: Vec<draw::Picture> = pages.iter().map(|(_, b, files)| draw::svg_on(b, None, look, kind == "svg", files, behind)).collect();
        let one = all.first().ok_or("There is nothing on it yet.")?;
        let size = (one.area.w, one.area.h);
        Ok(match kind.as_str() {
            "pdf" => ("application/pdf", "pdf", size, crate::pdf::write(&all, &title)?),
            "svg" => ("image/svg+xml", "svg", size, one.svg.clone().into_bytes()),
            _ => ("image/png", "png", size, draw::png(one, sharp, ask["most"].as_f64().unwrap_or(16_000.0).clamp(16.0, 16_000.0))?),
        })
    });
    match made.await.unwrap_or_else(|_| Err("Could not draw it.".into())) {
        Ok((kind, end, (w, h), bytes)) => {
            let mut r = download(&hub, kind, end, bytes);
            if let Ok(v) = format!("{w:.0} {h:.0}").parse() {
                r.headers_mut().insert("x-size", v);
            }
            r
        }
        Err(e) => refused(e),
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
            // Asked for at the end: a title in the lines changes the name.
            let before = q.contains_key("page").then(|| hub.state().title.clone());
            let place = |hub: &Hub| {
                let new = tools::new_name(hub, before.as_deref()).map(|l| format!("\n{l}")).unwrap_or_default();
                if q.contains_key("file") { new } else { format!(" {}{new}", tools::place(&house, hub)) }
            };
            serve_lines(hub, who.clone(), read, write, place).await;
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
pub async fn serve_lines<R, W>(hub: Arc<Hub>, who: Who, mut read: R, mut write: W, place: impl Fn(&Hub) -> String)
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    hub.agent(&who, Mood::Working, "Drawing");
    let mut reader = Reader::on(&hub);
    let (mut rest, mut chunk) = (vec![], vec![0u8; 64 * 1024]);
    let mut all = Drawn::default();
    let before = hub.state().board.clone();
    loop {
        let got = read.read(&mut chunk).await.unwrap_or(0);
        rest.extend_from_slice(&chunk[..got]);
        // Whole lines only, except at the end.
        let whole = if got == 0 { rest.len() } else { rest.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1) };
        if whole > 0 || got == 0 {
            let lines = String::from_utf8_lossy(&rest[..whole]).into_owned();
            rest.drain(..whole);
            let made = reader.made();
            let mut numbered = reader.number(&lines);
            if got == 0 {
                numbered.extend(reader.end());
            }
            let d = tokio::task::block_in_place(|| hub.draw(&who, &mut reader, numbered, Draw { more: Some(who.key.clone()), ..Default::default() }));
            // What is wrong is said at once: the rest may take a while.
            let said: String = tools::remarks(&d).iter().map(|l| format!("{l}\n")).collect();
            if write.write_all(said.as_bytes()).await.is_err() {
                break;
            }
            let _ = write.flush().await;
            all.add(d, &made);
        }
        if got == 0 {
            break;
        }
    }
    let mut missing = tokio::task::block_in_place(|| tools::undrawn(&hub, &all));
    // The same look at what this made worse as an agent with tools gets.
    if all.step != 0 {
        let after = hub.state().board.clone();
        missing.extend(tokio::task::block_in_place(|| crate::check::worse(&before, &after, false)));
    }
    let _ = write.write_all(missing.iter().map(|l| format!("{l}\n")).collect::<String>().as_bytes()).await;
    // Whoever reads the file next finds it there.
    let form = tokio::task::block_in_place(|| {
        let form = crate::frame::left(&hub, &who).map(|l| format!("{l}\n")).unwrap_or_default();
        hub.save();
        form
    });
    let trouble = hub.not_saved().map(|l| format!("{l}\n")).unwrap_or_default();
    let _ = write.write_all(format!("{trouble}{}{}\n{form}", tools::summary(&all), place(&hub)).as_bytes()).await;
    let _ = write.shutdown().await;
}
