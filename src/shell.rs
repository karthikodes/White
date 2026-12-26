//! White in a window of its own on a Mac: a normal small app with its own icon in the Dock, drawn by the web engine that
//! macOS has anyway. Everything else is the same program. It finds the White that runs or starts it, opens the last board,
//! and when the window closes only the window is gone.
//!
//! It asks for no permission: the page gets no microphone here, and a file is saved where the person says so in the panel of
//! macOS, which needs none.

use crate::home::Home;
use crate::name::NAME;
use muda::accelerator::Accelerator;
use muda::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSImage, NSModalResponseOK, NSSavePanel};
use objc2_foundation::{NSData, NSString};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS, WindowBuilderExtMacOS};
use tao::window::{Window, WindowBuilder};
use wry::{NewWindowResponse, PageLoadEvent, PermissionResponse, WebView, WebViewBuilder};

/// What reaches the window from the page, the menu and the web engine.
enum Said {
    /// The page: its top strip is held, or was clicked twice.
    Page(String),
    Menu(String),
    Title(String),
    Loaded,
    /// A file the page has made lies here, waiting for a place.
    Made(PathBuf),
}

/// How the window was when it was closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub full: bool,
}
impl Place {
    pub fn read(text: &str) -> Option<Place> {
        let v: Value = serde_json::from_str(text).ok()?;
        let n = |k: &str| v[k].as_f64().filter(|n| n.is_finite());
        Some(Place { x: n("x")?, y: n("y")?, w: n("w")?.max(LEAST.0), h: n("h")?.max(LEAST.1), full: v["full"].as_bool().unwrap_or(false) })
    }
    pub fn write(&self) -> String {
        json!({ "x": self.x.round(), "y": self.y.round(), "w": self.w.round(), "h": self.h.round(), "full": self.full }).to_string()
    }
    /// Enough of its top strip on one of these screens to take hold of it. A second screen may be gone since. While all of
    /// them are asleep none is known, and then the place is believed.
    pub fn on(&self, screens: &[(f64, f64, f64, f64)]) -> bool {
        screens.is_empty() || screens.iter().any(|(x, y, w, h)| self.x + self.w > x + 120.0 && self.x < x + w - 120.0 && self.y >= *y && self.y < y + h - 60.0)
    }
}

const LEAST: (f64, f64) = (520.0, 400.0);
const USUAL: (f64, f64) = (1240.0, 800.0);

/// Told to the page before anything of it runs. `web/src/shell.ts` knows what to do with it.
const HELLO: &str = "window.shell = 'mac'; Object.defineProperty(navigator, 'mediaDevices', { value: undefined });
    for (const n of ['SpeechRecognition', 'webkitSpeechRecognition']) Object.defineProperty(window, n, { value: undefined });";

/// `http://127.0.0.1:4747` of a whole address. It is another one if White had to start at another port.
fn origin(address: &str) -> String {
    address.splitn(4, '/').take(3).collect::<Vec<_>>().join("/").split(['?', '#']).next().unwrap_or("").to_string()
}
/// Whether the window may go to this address: only White itself, and not another program on this computer.
fn is_ours(address: &str, white: &str) -> bool {
    let page = address.strip_prefix("blob:").unwrap_or(address);
    address == "about:blank" || !white.is_empty() && page.strip_prefix(white).is_some_and(|r| r.is_empty() || r.starts_with(['/', '?', '#']))
}

/// Web addresses go to the browser of the person, and nothing else goes anywhere.
fn elsewhere(address: &str) {
    #[cfg(debug_assertions)]
    if tries::folder().is_some() {
        return tries::note(&format!("for the browser: {address}"));
    }
    if ["http://", "https://", "mailto:"].iter().any(|s| address.starts_with(s)) {
        let run = std::process::Command::new("/usr/bin/open").arg(address).spawn();
        if let Ok(mut child) = run {
            std::thread::spawn(move || child.wait());
        }
    }
}

fn menu() -> Menu {
    let about = AboutMetadata { name: Some(NAME.into()), version: Some(env!("CARGO_PKG_VERSION").into()), comments: Some(env!("CARGO_PKG_DESCRIPTION").into()), license: Some(env!("CARGO_PKG_LICENSE").into()), ..Default::default() };
    let own = |id: &str, words: &str, keys: &str| MenuItem::with_id(id, words, true, keys.parse::<Accelerator>().ok());
    let line = PredefinedMenuItem::separator;
    let part = |name: &str, items: &[&dyn muda::IsMenuItem]| {
        let s = Submenu::new(name, true);
        let _ = s.append_items(items);
        s
    };
    let all = Menu::new();
    let _ = all.append_items(&[
        &part(NAME, &[
            &PredefinedMenuItem::about(None, Some(about)), &line(), &PredefinedMenuItem::hide(None), &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None), &line(), &PredefinedMenuItem::quit(None),
        ]),
        &part("File", &[&own("new", "New Board", "Cmd+N"), &own("boards", "All Boards", "Cmd+O"), &own("export", "Export...", "Cmd+E"), &own("browser", "Open in Browser", "Cmd+Shift+O"), &line(), &PredefinedMenuItem::close_window(None)]),
        // Without this menu no key for copying and pasting reaches the page.
        &part("Edit", &[
            &PredefinedMenuItem::undo(None), &PredefinedMenuItem::redo(None), &line(), &PredefinedMenuItem::cut(None), &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None), &PredefinedMenuItem::select_all(None),
        ]),
        &part("View", &[&own("again", "Reload", "Cmd+R"), &line(), &PredefinedMenuItem::fullscreen(None)]),
        &part("Window", &[&PredefinedMenuItem::minimize(None), &PredefinedMenuItem::maximize(None), &line(), &PredefinedMenuItem::bring_all_to_front(None)]),
    ]);
    all
}

/// Asks where a file should go and puts it there. The panel of macOS gives the right to write to that place, so nothing else
/// has to be asked.
fn save(made: &Path) -> Result<(), String> {
    let Some(main) = MainThreadMarker::new() else { return Ok(()) };
    let name = made.file_name().and_then(|n| n.to_str()).unwrap_or("board");
    #[cfg(debug_assertions)]
    if tries::folder().is_some() {
        tries::note(&format!("made {name}, {} bytes", made.metadata().map_or(0, |m| m.len())));
        return tidy_up(made);
    }
    let panel = NSSavePanel::savePanel(main);
    panel.setNameFieldStringValue(&NSString::from_str(name));
    let answer = panel.runModal();
    let to = panel.URL().filter(|_| answer == NSModalResponseOK).and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string()));
    let done = to.map_or(Ok(()), |to| std::fs::copy(made, &to).map(|_| ()).map_err(|e| format!("It could not be saved: {e}")));
    tidy_up(made).and(done)
}
fn tidy_up(made: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(made);
    if let Some(folder) = made.parent() {
        let _ = std::fs::remove_dir(folder);
    }
    Ok(())
}

/// The icon in the Dock, for a window that a terminal has opened. White.app brings its own.
fn dock_icon() {
    let Some(main) = MainThreadMarker::new() else { return };
    if let Ok(png) = crate::bundle::icon(512.0) {
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&png));
        // Safe: the image is a whole one, and this is the main thread.
        unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(image.as_deref()) };
    }
}

/// `open` finds the running White or starts it, and gives an address with a key that works once.
pub fn show(home: &Home, open: impl Fn() -> Result<String, String> + 'static) -> ! {
    let mut events = EventLoopBuilder::<Said>::with_user_event().build();
    // A trial stays behind the windows of the person who works here.
    #[cfg(debug_assertions)]
    let front = tries::folder().is_none();
    #[cfg(not(debug_assertions))]
    let front = true;
    if !front {
        events.set_activation_policy(ActivationPolicy::Accessory);
        events.set_activate_ignoring_other_apps(false);
    }
    let to_loop = events.create_proxy();
    let kept = home.data.join("window.json");
    let place = std::fs::read_to_string(&kept).ok().and_then(|t| Place::read(&t));
    let screens: Vec<(f64, f64, f64, f64)> = events
        .available_monitors()
        .map(|m| {
            let (p, s) = (m.position().to_logical::<f64>(m.scale_factor()), m.size().to_logical::<f64>(m.scale_factor()));
            (p.x, p.y, s.width, s.height)
        })
        .collect();
    let place = place.filter(|p| p.on(&screens));

    let mut build = WindowBuilder::new()
        .with_title(NAME)
        .with_min_inner_size(LogicalSize::new(LEAST.0, LEAST.1))
        .with_inner_size(place.map_or(LogicalSize::new(USUAL.0, USUAL.1), |p| LogicalSize::new(p.w, p.h)))
        // Seen when the page is there, so that nothing flashes white.
        .with_visible(false)
        .with_focused(front)
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
        .with_traffic_light_inset(LogicalPosition::new(20.0, 37.0));
    if let Some(p) = place {
        build = build.with_position(LogicalPosition::new(p.x, p.y));
    }
    let window = Rc::new(build.build(&events).expect("a window"));
    let menu = menu();
    menu.init_for_nsapp();
    let send = |to: &EventLoopProxy<Said>| {
        let to = to.clone();
        move |s: Said| drop(to.send_event(s))
    };
    let tell = send(&to_loop);
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| tell(Said::Menu(e.id().0.clone())))));
    if !crate::bundle::is_app() {
        dock_icon();
    }

    let first = open();
    let white = Rc::new(RefCell::new(first.as_deref().map(origin).unwrap_or_default()));
    let view = Rc::new(web_view(&window, &to_loop, first, &white));
    let place = RefCell::new(place);
    let (mut seen, mut turns, from) = (false, 0, Instant::now());
    #[cfg(debug_assertions)]
    tries::start(to_loop.clone());
    events.run(move |event, _, flow| {
        // A page that never comes to its end is shown as it is.
        *flow = if seen { ControlFlow::Wait } else { ControlFlow::WaitUntil(from + Duration::from_secs(3)) };
        let mut show = || {
            if !std::mem::replace(&mut seen, true) {
                #[cfg(debug_assertions)]
                if !front {
                    return tries::show(&window);
                }
                window.set_visible(true);
                window.set_focus();
                if place.borrow().is_some_and(|p| p.full) {
                    window.set_fullscreen(Some(tao::window::Fullscreen::Borderless(None)));
                }
            }
        };
        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => show(),
            Event::UserEvent(Said::Loaded) => {
                show();
                tell_full(&window, &view);
            }
            Event::UserEvent(Said::Title(t)) => window.set_title(&t),
            Event::UserEvent(Said::Page(p)) => match p.as_str() {
                "hold" => drop(window.drag_window()),
                "twice" => window.set_maximized(!window.is_maximized()),
                _ => {}
            },
            Event::UserEvent(Said::Made(file)) => {
                if let Err(e) = save(&file) {
                    say(&view, &e);
                }
            }
            Event::UserEvent(Said::Menu(id)) if id == "again" => {
                turns += 1;
                match open() {
                    Ok(a) => {
                        *white.borrow_mut() = origin(&a);
                        // Another address each time, or the page would only take the new words behind the `#`.
                        let _ = view.load_url(&a.replacen('#', &format!("?again={turns}#"), 1));
                    }
                    Err(e) => say(&view, &e),
                }
            }
            Event::UserEvent(Said::Menu(id)) if id == "browser" => match open() {
                Ok(a) => elsewhere(&a),
                Err(e) => say(&view, &e),
            },
            Event::UserEvent(Said::Menu(id)) => drop(view.evaluate_script(&format!("dispatchEvent(new CustomEvent('shell', {{ detail: {} }}))", json!(id)))),
            Event::Reopen { .. } => {
                window.set_visible(true);
                window.set_focus();
            }
            Event::WindowEvent { event: WindowEvent::Resized(_) | WindowEvent::Moved(_), .. } if seen => {
                let full = window.fullscreen().is_some();
                let scale = window.scale_factor();
                if let (false, Ok(at)) = (full, window.outer_position()) {
                    // The page fills all of the window. Its inner size is that of a view the web engine has replaced.
                    let (at, size) = (at.to_logical::<f64>(scale), window.outer_size().to_logical::<f64>(scale));
                    *place.borrow_mut() = Some(Place { x: at.x, y: at.y, w: size.width, h: size.height, full });
                } else if let Some(p) = place.borrow_mut().as_mut() {
                    p.full = full;
                }
                tell_full(&window, &view);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                window.set_visible(false);
                *flow = ControlFlow::Exit;
            }
            Event::LoopDestroyed => {
                if let Some(p) = *place.borrow() {
                    let _ = std::fs::write(&kept, p.write());
                }
            }
            _ => {}
        }
        #[cfg(debug_assertions)]
        if tries::step(&window, &view) {
            *flow = ControlFlow::Exit;
        }
    })
}

/// The buttons of the window are away in full screen, so the page needs no room for them.
fn tell_full(window: &Window, view: &WebView) {
    let _ = view.evaluate_script(&format!("document.documentElement.classList.toggle('full', {})", window.fullscreen().is_some()));
}

/// Words of the program on the page, or as a page of their own when there is none.
fn say(view: &WebView, words: &str) {
    let _ = view.evaluate_script(&format!("dispatchEvent(new CustomEvent('shell', {{ detail: {} }}))", json!(format!("say {words}"))));
}

/// Shown when White could not be started.
fn trouble(why: &str) -> String {
    let why = why.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        "<!doctype html><meta name=color-scheme content='light dark'><style>body{{display:grid;place-content:center;height:90vh;margin:0 12vw;font:17px/1.5 -apple-system;text-align:center}}</style>\
         <div><h2>{NAME} could not open your boards</h2><p>{why}</p><p>Press Command R to try again.</p></div>"
    )
}

fn web_view(window: &Rc<Window>, to_loop: &EventLoopProxy<Said>, first: Result<String, String>, white: &Rc<RefCell<String>>) -> WebView {
    let sender = || {
        let to = to_loop.clone();
        move |s: Said| drop(to.send_event(s))
    };
    let (page, title, load, made) = (sender(), sender(), sender(), sender());
    // The engine does not say where a file went, so it is remembered here.
    let coming: Rc<RefCell<Vec<(String, PathBuf)>>> = Rc::default();
    let done = coming.clone();
    let (from, to) = (white.clone(), white.clone());
    let build = WebViewBuilder::new()
        .with_initialization_script(HELLO)
        .with_accept_first_mouse(true)
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |m| if is_ours(&m.uri().to_string(), &from.borrow()) { page(Said::Page(m.body().clone())) })
        .with_document_title_changed_handler(move |t| title(Said::Title(t)))
        .with_on_page_load_handler(move |e, _| if matches!(e, PageLoadEvent::Finished) { load(Said::Loaded) })
        .with_permission_handler(|_| PermissionResponse::Deny)
        // A link that somebody clicks comes as a new window, below. This is asked for frames, too, so nothing goes from here to
        // the browser: a part that found a way to move its frame could put anything into the address.
        .with_navigation_handler(move |address| is_ours(&address, &to.borrow()))
        .with_new_window_req_handler(|address, _| {
            elsewhere(&address);
            NewWindowResponse::Deny
        })
        .with_download_started_handler(move |from, to| {
            // First into a folder of its own, and then where the person wants it: the page lets go of it after a while.
            let name = to.file_name().map_or_else(|| "board".into(), |n| n.to_os_string());
            let folder = std::env::temp_dir().join(format!("{}-{}", crate::name::PROGRAM, crate::door::secret()));
            if std::fs::create_dir(&folder).is_err() {
                return false;
            }
            *to = folder.join(name);
            coming.borrow_mut().push((from, to.clone()));
            true
        })
        .with_download_completed_handler(move |from, _, well| {
            let mut all = done.borrow_mut();
            if let Some(k) = all.iter().position(|(f, _)| *f == from) {
                let (_, file) = all.remove(k);
                if well {
                    made(Said::Made(file));
                }
            }
        });
    #[cfg(debug_assertions)]
    let build = if tries::folder().is_some() { build.with_initialization_script(tries::AWAKE) } else { build };
    let build = match first {
        Ok(address) => build.with_url(address),
        Err(why) => build.with_html(trouble(&why)),
    };
    build.build(&**window).expect("the web engine of macOS")
}

#[cfg(debug_assertions)]
mod tries;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_goes_nowhere_but_to_white() {
        let white = origin("http://127.0.0.1:4747/p/1#t=x");
        assert_eq!((white.as_str(), origin("http://127.0.0.1:4747#t=x").as_str()), ("http://127.0.0.1:4747", "http://127.0.0.1:4747"));
        for a in ["http://127.0.0.1:4747/p/1?again=2#t=x", "http://127.0.0.1:4747", "about:blank", "blob:http://127.0.0.1:4747/1-2"] {
            assert!(is_ours(a, &white), "{a}");
        }
        for a in ["https://127.0.0.1:4747/", "http://127.0.0.1.evil.com/", "http://127.0.0.1:4747.evil.com/", "http://127.0.0.1:4747@evil.com/", "http://127.0.0.1:47471/", "http://127.0.0.1:3000/", "http://localhost:4747/", "file:///etc/passwd", "javascript:alert(1)", "http://127.0.0.1/", ""] {
            assert!(!is_ours(a, &white), "{a}");
        }
        assert!(!is_ours("http://127.0.0.1:4747/", "") && is_ours("about:blank", ""), "before White is there");
    }

    #[test]
    fn a_window_comes_back_where_it_was_unless_that_screen_is_gone() {
        let p = Place { x: 2000.0, y: 100.0, w: 900.0, h: 700.0, full: false };
        assert_eq!(Place::read(&p.write()), Some(p));
        assert!(p.on(&[(0.0, 0.0, 1512.0, 982.0), (1512.0, 0.0, 1920.0, 1080.0)]) && !p.on(&[(0.0, 0.0, 1512.0, 982.0)]));
        assert!(Place { x: -20.0, ..p }.on(&[(0.0, 0.0, 1512.0, 982.0)]) && !Place { y: 990.0, x: 0.0, ..p }.on(&[(0.0, 0.0, 1512.0, 982.0)]));
        assert!(p.on(&[]), "the screen is asleep");
        for bad in ["", "{}", "[]", r#"{"x":1,"y":2,"w":"a","h":3}"#] {
            assert_eq!(Place::read(bad), None);
        }
        assert_eq!(Place::read(r#"{"x":1,"y":2,"w":3,"h":4}"#).map(|p| (p.w, p.h)), Some(LEAST));
    }
}
