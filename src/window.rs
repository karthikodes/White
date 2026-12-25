//! Opens the page: in a window of its own without browser bars if a browser that can do that is installed,
//! otherwise in the normal browser.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A program with what to give it.
#[derive(Debug, PartialEq)]
pub struct Start {
    pub program: OsString,
    pub words: Vec<OsString>,
}

fn start<const N: usize>(program: impl Into<OsString>, words: [&str; N]) -> Start {
    Start { program: program.into(), words: words.iter().map(OsString::from).collect() }
}

/// What to run, best first. `there` says whether a file or folder exists, `var` reads the environment.
fn ways(system: &str, address: &str, own: bool, there: &dyn Fn(&Path) -> bool, var: &dyn Fn(&str) -> Option<OsString>) -> Vec<Start> {
    let app = format!("--app={address}");
    let mut out = vec![];
    // A browser somebody chose on purpose.
    if let Some(browser) = var("BROWSER").filter(|b| there(Path::new(b))) {
        out.push(start(browser, [if own { &app } else { address }]));
    }
    // Without a wish for a window of its own, the normal browser does.
    let there = &|p: &Path| own && there(p);
    match system {
        "macos" => {
            let home = var("HOME").map(PathBuf::from).unwrap_or_default();
            for name in ["Google Chrome", "Microsoft Edge", "Brave Browser", "Chromium"] {
                let bundle = format!("{name}.app");
                if there(&Path::new("/Applications").join(&bundle)) || there(&home.join("Applications").join(&bundle)) {
                    // A new start hands the address to the browser that is running, if there is one.
                    out.push(start("open", ["-na", name, "--args", &app]));
                }
            }
            out.push(start("open", [address]));
        }
        "windows" => {
            let places = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"];
            for path in [r"Google\Chrome\Application\chrome.exe", r"Microsoft\Edge\Application\msedge.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe", r"Chromium\Application\chrome.exe"] {
                for p in places.iter().filter_map(|p| var(p)) {
                    let full = PathBuf::from(format!(r"{}\{path}", p.to_string_lossy()));
                    if there(&full) {
                        out.push(start(full, [&app]));
                    }
                }
            }
            out.push(start("rundll32", ["url.dll,FileProtocolHandler", address]));
        }
        _ => {
            let path = var("PATH").unwrap_or_default();
            for name in ["google-chrome", "google-chrome-stable", "microsoft-edge", "microsoft-edge-stable", "brave-browser", "chromium", "chromium-browser"] {
                if let Some(full) = std::env::split_paths(&path).map(|p| p.join(name)).find(|p| there(p)) {
                    out.push(start(full, [&app]));
                }
            }
            out.push(start("xdg-open", [address]));
        }
    }
    out
}

/// Opens the address. `Err` if nothing on this computer could be started.
pub fn open(address: &str, own: bool) -> Result<(), String> {
    for w in ways(std::env::consts::OS, address, own, &|p| p.exists(), &|v| std::env::var_os(v)) {
        let run = Command::new(&w.program).args(&w.words).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        if let Ok(mut child) = run {
            // Nobody waits for the window, but somebody has to notice when it ends.
            std::thread::spawn(move || child.wait());
            return Ok(());
        }
    }
    Err(format!("I could not open a browser. The address is {address}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = "http://127.0.0.1:4747";
    fn first(system: &str, files: &[&str], vars: &[(&str, &str)]) -> Vec<String> {
        let there = |p: &Path| files.contains(&p.to_str().unwrap());
        let var = |v: &str| vars.iter().find(|(k, _)| *k == v).map(|(_, x)| OsString::from(x));
        let w = ways(system, HERE, true, &there, &var).remove(0);
        [w.program].into_iter().chain(w.words).map(|s| s.into_string().unwrap()).collect()
    }

    #[test]
    fn a_window_of_its_own_where_there_is_a_browser_for_it() {
        let app = format!("--app={HERE}");
        let edge = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
        assert_eq!(first("windows", &[edge], &[("ProgramFiles", r"C:\Program Files"), ("ProgramFiles(x86)", r"C:\Program Files (x86)")]), [edge, &app]);
        assert_eq!(first("windows", &[], &[]), ["rundll32", "url.dll,FileProtocolHandler", HERE]);
        // The paths of a Mac and of Linux are put together with a stroke that Windows writes the other way round.
        if cfg!(windows) {
            return;
        }
        assert_eq!(first("macos", &["/Applications/Google Chrome.app", "/Applications/Microsoft Edge.app"], &[]), ["open", "-na", "Google Chrome", "--args", &app]);
        assert_eq!(first("macos", &["/Users/k/Applications/Brave Browser.app"], &[("HOME", "/Users/k")]), ["open", "-na", "Brave Browser", "--args", &app]);
        assert_eq!(first("macos", &[], &[]), ["open", HERE]);
        assert_eq!(first("linux", &["/usr/bin/chromium"], &[("PATH", "/bin:/usr/bin")]), ["/usr/bin/chromium", &app]);
        assert_eq!(first("linux", &[], &[]), ["xdg-open", HERE]);
        assert_eq!(first("linux", &["/opt/mine"], &[("BROWSER", "/opt/mine")]), ["/opt/mine", &app]);
        assert_eq!(ways("macos", HERE, false, &|_| true, &|_| None), [start("open", [HERE])]);
    }
}
