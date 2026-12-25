//! Only in debug builds: a window that is tried out by a file, without anybody's hands and without coming to the front.
//! `WHITE_WINDOW_TRY` is a folder. Each line of `do.txt` in it is done in turn, one every fifth of a second, and what comes
//! of it is written into `said.txt`: `js <expression>`, `until <expression>` for ten seconds at most, `key cmd+z`,
//! `type words`, `click 200 300 [2]`, `menu File 1`, `act copy:`, `size 900 700`, `shot <file>`, `wait 5`, `close`.

use super::Said;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSMenuItem, NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSWindow};
use objc2_foundation::{NSDictionary, NSError, NSPoint, NSString};
use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tao::event_loop::EventLoopProxy;
use tao::platform::macos::WindowExtMacOS;
use tao::window::Window;
use wry::{WebView, WebViewExtMacOS};

/// A window that nobody sees is not asked for new pictures.
pub const AWAKE: &str = "window.requestAnimationFrame = (f) => setTimeout(() => f(performance.now()), 16);";

pub fn folder() -> Option<PathBuf> {
    std::env::var_os("WHITE_WINDOW_TRY").map(PathBuf::from)
}

struct Trial {
    lines: Vec<String>,
    next: Instant,
    /// Whether what is waited for has come, and since when.
    came: Arc<AtomicBool>,
    since: Option<Instant>,
}
thread_local!(static TRIAL: RefCell<Option<Trial>> = const { RefCell::new(None) });

pub fn note(words: &str) {
    if let Some(f) = folder().and_then(|f| std::fs::OpenOptions::new().create(true).append(true).open(f.join("said.txt")).ok()) {
        let _ = writeln!(&f, "{words}");
    }
}

/// Wakes the window again and again, because nobody touches it.
pub fn start(to: EventLoopProxy<Said>) {
    let Some(f) = folder() else { return };
    let lines = std::fs::read_to_string(f.join("do.txt")).unwrap_or_default().lines().rev().map(str::to_string).collect();
    TRIAL.set(Some(Trial { lines, next: Instant::now() + Duration::from_millis(1500), came: Arc::default(), since: None }));
    std::thread::spawn(move || while to.send_event(Said::Page("try".into())).is_ok() { std::thread::sleep(Duration::from_millis(50)) });
}

/// Two pictures, because no program may look at the screen for this, and it may be asleep: the page as the engine draws it,
/// and the frame of the window with its three buttons.
fn shot(ns: &NSWindow, view: &WebView, to: PathBuf) {
    if let Some(frame) = ns.contentView().and_then(|v| unsafe { v.superview() }) {
        let all = frame.bounds();
        if let Some(map) = frame.bitmapImageRepForCachingDisplayInRect(all) {
            frame.cacheDisplayInRect_toBitmapImageRep(all, &map);
            write(&map, &to.with_extension("frame.png"));
        }
    }
    let done = block2::RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
        // Safe: the engine gives a whole picture or nothing.
        let map = unsafe { image.as_ref() }.and_then(|i| i.TIFFRepresentation()).and_then(|t| NSBitmapImageRep::imageRepWithData(&t));
        match map {
            Some(m) => write(&m, &to),
            None => note("no picture"),
        }
    });
    unsafe { view.webview().takeSnapshotWithConfiguration_completionHandler(None, &done) };
}
fn write(map: &NSBitmapImageRep, to: &std::path::Path) {
    let png = unsafe { map.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) };
    let _ = std::fs::write(to, png.map(|d| d.to_vec()).unwrap_or_default());
}

/// Behind everything else, and without the keyboard.
pub fn show(window: &Window) {
    // Safe: tao gives the window it has made, and it lives as long as this call.
    let ns: Option<Retained<NSWindow>> = unsafe { Retained::retain(window.ns_window().cast()) };
    ns.inspect(|n| n.orderBack(None));
}

pub fn step(window: &Window, view: &WebView) -> bool {
    let line = TRIAL.with_borrow_mut(|t| {
        let t = t.as_mut().filter(|t| Instant::now() >= t.next)?;
        t.next = Instant::now() + Duration::from_millis(200);
        let line = t.lines.pop()?;
        if let Some(s) = line.strip_prefix("wait ").and_then(|s| s.parse::<f64>().ok()) {
            t.next += Duration::from_secs_f64(s);
        }
        Some(line)
    });
    let Some(line) = line else { return false };
    let main = MainThreadMarker::new().unwrap();
    // Safe: tao gives the window it has made, and it lives as long as this call.
    let ns: Retained<NSWindow> = unsafe { Retained::retain(window.ns_window().cast()) }.unwrap();
    let (what, rest) = line.split_once(' ').unwrap_or((&line, ""));
    match what {
        "id" => note(&format!("id {}", ns.windowNumber())),
        "until" => TRIAL.with_borrow_mut(|t| {
            let t = t.as_mut().unwrap();
            let since = *t.since.get_or_insert_with(Instant::now);
            if t.came.swap(false, Relaxed) || since.elapsed() > Duration::from_secs(10) {
                note(&format!("{line} after {:.1} s", since.elapsed().as_secs_f64()));
                t.since = None;
                return;
            }
            let came = t.came.clone();
            let _ = view.evaluate_script_with_callback(rest, move |got| came.store(got == "true", Relaxed));
            t.lines.push(line.clone());
        }),
        "js" => {
            let asked = rest.to_string();
            let _ = view.evaluate_script_with_callback(rest, move |got| note(&format!("{asked} = {got}")));
        }
        "key" | "type" => {
            let mut flags = NSEventModifierFlags::empty();
            let keys: Vec<String> = if what == "type" { rest.chars().map(String::from).collect() } else {
                rest.split('+').filter_map(|k| {
                    match k { "cmd" => flags |= NSEventModifierFlags::Command, "shift" => flags |= NSEventModifierFlags::Shift, k => return Some(k.to_string()) }
                    None
                }).collect()
            };
            for k in keys {
                let (words, code) = match k.as_str() { "esc" => ("\u{1b}", 53), "enter" => ("\r", 36), "a" => ("a", 0), "c" => ("c", 8), "v" => ("v", 9), "x" => ("x", 7), "z" => ("z", 6), k => (k, 49) };
                for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
                    let words = NSString::from_str(words);
                    let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                        kind, NSPoint::new(0.0, 0.0), flags, 0.0, ns.windowNumber(), None, &words, &words, false, code).unwrap();
                    // The way of macOS: a key with Command goes to the page first and then to the menu.
                    let menu = || NSApplication::sharedApplication(main).mainMenu().is_some_and(|m| m.performKeyEquivalent(&event));
                    let taken = kind == NSEventType::KeyDown && flags.contains(NSEventModifierFlags::Command) && (ns.performKeyEquivalent(&event) || menu());
                    if !taken {
                        if flags.contains(NSEventModifierFlags::Command) && kind == NSEventType::KeyDown {
                            note(&format!("nobody takes {rest}, the window has the keyboard: {}", ns.isKeyWindow()));
                        }
                        ns.sendEvent(&event);
                    }
                }
            }
        }
        "click" => {
            let n: Vec<f64> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
            let high = ns.contentView().map_or(0.0, |v| v.frame().size.height);
            for count in 1..=n.get(2).map_or(1, |c| *c as isize) {
                for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
                    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                        kind, NSPoint::new(n[0], high - n[1]), NSEventModifierFlags::empty(), 0.0, ns.windowNumber(), None, 0, count, 1.0).unwrap();
                    ns.sendEvent(&event);
                }
            }
        }
        "shot" => shot(&ns, view, PathBuf::from(rest)),
        // What the menu does to the page, for a window that has not got the keyboard: `act copy:`.
        "act" => {
            let sel = objc2::runtime::Sel::register(&std::ffi::CString::new(rest).unwrap_or_default());
            let item = NSMenuItem::new(main);
            unsafe { item.setAction(Some(sel)) };
            let page = view.webview();
            let may: bool = unsafe { objc2::msg_send![&*page, validateUserInterfaceItem: &*item] };
            let done = may && unsafe { page.tryToPerform_with(sel, None) };
            note(&format!("{rest} may {may} done {done}"));
        }
        // One of the menu, by its place: `menu File 1`.
        "menu" => {
            let (name, nth) = rest.split_once(' ').unwrap_or((rest, "0"));
            let bar = NSApplication::sharedApplication(main).mainMenu();
            let sub = bar.and_then(|b| b.itemWithTitle(&NSString::from_str(name))).and_then(|i| i.submenu());
            match sub {
                // Pressed when this event is over, as by a person. Quit would wait for itself in the middle of one.
                Some(s) => {
                    let item = s.itemAtIndex(nth.parse().unwrap_or(0));
                    if let Some((i, act)) = item.and_then(|i| i.action().map(|a| (i, a))) {
                        let to = i.target();
                        let app = NSApplication::sharedApplication(main);
                        match to {
                            Some(t) => unsafe { objc2::msg_send![&*t, performSelector: act, withObject: &*i, afterDelay: 0.0f64] },
                            None if act == objc2::sel!(performClose:) => unsafe { objc2::msg_send![&*ns, performSelector: act, withObject: &*i, afterDelay: 0.0f64] },
                            None => unsafe { objc2::msg_send![&*app, performSelector: act, withObject: &*i, afterDelay: 0.0f64] },
                        }
                    }
                }
                None => note(&format!("no menu {name}")),
            }
        }
        "size" => {
            let n: Vec<f64> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
            window.set_inner_size(tao::dpi::LogicalSize::new(n[0], n[1]));
        }
        "close" => return true,
        _ => {}
    }
    false
}
