//! `white app`: makes White.app, which is this very program with an icon and a page of facts for macOS. Nothing is
//! installed, signed by anybody or sent anywhere. To be rid of it, throw it away.

use crate::draw;
use crate::name::{NAME, PROGRAM};
use std::path::{Path, PathBuf};

/// Whether this program was started as the app and not in a terminal.
pub fn is_app() -> bool {
    std::env::current_exe().is_ok_and(|e| in_app(&e))
}
fn in_app(program: &Path) -> bool {
    program.parent().is_some_and(|p| p.ends_with("Contents/MacOS") && p.ancestors().nth(2).is_some_and(|a| a.extension().is_some_and(|e| e == "app")))
}

/// The icon as macOS wants it: the plate fills four fifths of the square, and the rest is air.
pub fn icon(size: f64) -> Result<Vec<u8>, String> {
    let svg = include_str!("../assets/page/icon.svg");
    let air = 64.0 * (1024.0 / 824.0 - 1.0) / 2.0;
    let framed = svg.replacen("viewBox=\"0 0 64 64\"", &format!("viewBox=\"-{air} -{air} {0} {0}\"", 64.0 + 2.0 * air), 1);
    draw::icon(&framed, size)
}

/// A file with the icon in all sizes that macOS asks for. It holds ordinary PNGs, each with four letters for its size.
fn icns() -> Result<Vec<u8>, String> {
    let mut body: Vec<u8> = vec![];
    for (kind, size) in [("icp4", 16.0), ("icp5", 32.0), ("ic07", 128.0), ("ic08", 256.0), ("ic09", 512.0), ("ic10", 1024.0), ("ic11", 32.0), ("ic12", 64.0), ("ic13", 256.0), ("ic14", 512.0)] {
        let png = icon(size)?;
        body.extend(kind.as_bytes());
        body.extend((png.len() as u32 + 8).to_be_bytes());
        body.extend(png);
    }
    let mut out = b"icns".to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    Ok(out)
}

fn facts() -> String {
    let version = env!("CARGO_PKG_VERSION");
    let pairs = [
        ("CFBundleName", NAME), ("CFBundleDisplayName", NAME), ("CFBundleExecutable", NAME), ("CFBundleIconFile", "icon"), ("CFBundlePackageType", "APPL"),
        ("CFBundleInfoDictionaryVersion", "6.0"), ("CFBundleShortVersionString", version), ("CFBundleVersion", version), ("LSMinimumSystemVersion", "13.3"),
        ("LSApplicationCategoryType", "public.app-category.productivity"), ("NSHumanReadableCopyright", concat!(env!("CARGO_PKG_LICENSE"), " licence")),
    ];
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n");
    out += &format!("  <key>CFBundleIdentifier</key><string>org.{PROGRAM}-board.{PROGRAM}</string>\n");
    pairs.iter().for_each(|(k, v)| out += &format!("  <key>{k}</key><string>{v}</string>\n"));
    // Its page comes from this computer without encryption, which macOS otherwise refuses.
    out += "  <key>NSHighResolutionCapable</key><true/>\n  <key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>\n</dict></plist>\n";
    out
}

/// Seals all of it with a signature that names nobody. Without that the system finds the seal of the program alone in it, and
/// calls the app broken when somebody checks. It runs without it, so nothing is said if it does not work.
fn seal(app: &Path) {
    let name = format!("org.{PROGRAM}-board.{PROGRAM}");
    let mut c = std::process::Command::new("/usr/bin/codesign");
    c.args(["--force", "--sign", "-", "--timestamp=none", "--identifier", &name]).arg(app);
    let _ = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

/// Makes the app in a folder. One that is there is replaced, if it is one of ours.
pub fn make(folder: &Path, program: &Path) -> Result<PathBuf, String> {
    let said = |e: std::io::Error| format!("Cannot make the app in {}: {e}", folder.display());
    let app = folder.join(format!("{NAME}.app"));
    let inside = |a: &Path| std::fs::read_to_string(a.join("Contents/Info.plist")).unwrap_or_default();
    let own = format!("<string>org.{PROGRAM}-board.{PROGRAM}</string>");
    if app.exists() && !inside(&app).contains(&own) {
        return Err(format!("{} is there already and is not this app.", app.display()));
    }
    // Made beside it and then put in its place in one go, so that there is never half an app.
    let new = folder.join(format!(".{NAME}-{}.app", crate::door::secret()));
    let build = || -> Result<(), String> {
        std::fs::create_dir_all(new.join("Contents/MacOS")).map_err(said)?;
        std::fs::create_dir_all(new.join("Contents/Resources")).map_err(said)?;
        std::fs::write(new.join("Contents/Info.plist"), facts()).map_err(said)?;
        std::fs::write(new.join("Contents/Resources/icon.icns"), icns()?).map_err(said)?;
        std::fs::copy(program, new.join("Contents/MacOS").join(NAME)).map_err(said)?;
        seal(&new);
        if app.exists() {
            std::fs::remove_dir_all(&app).map_err(said)?;
        }
        std::fs::rename(&new, &app).map_err(said)
    };
    let done = build();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&new);
    }
    done.map(|()| app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_is_this_program_with_an_icon_and_nothing_foreign_is_replaced() {
        let folder = std::env::temp_dir().join(format!("app-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("built");
        std::fs::write(&program, "one").unwrap();
        let app = make(&folder, &program).unwrap();
        std::fs::write(&program, "two").unwrap();
        assert_eq!(make(&folder, &program).unwrap(), app);
        assert_eq!(std::fs::read_to_string(app.join("Contents/MacOS").join(NAME)).unwrap(), "two");
        let icon = std::fs::read(app.join("Contents/Resources/icon.icns")).unwrap();
        assert!(icon.starts_with(b"icns") && u32::from_be_bytes(icon[4..8].try_into().unwrap()) as usize == icon.len() && icon[16..20] == *b"\x89PNG");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2, "nothing half made is left");
        std::fs::write(app.join("Contents/Info.plist"), "<string>com.somebody.else</string>").unwrap();
        assert!(make(&folder, &program).unwrap_err().contains("is not this app"));
        assert!(in_app(&app.join("Contents/MacOS/White")) && !in_app(Path::new("/usr/local/bin/white")) && !in_app(Path::new("/x/Contents/MacOS/white")));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
